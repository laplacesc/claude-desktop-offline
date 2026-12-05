use crate::constants::{
    CHROME_USER_AGENT, MIN_MSIX_SIZE_BYTES, msix_filename_for_arch, msix_redirect_url,
    normalize_arch,
};
use crate::error::AppError;
use crate::msix::{
    SignatureInfo, read_msix_manifest, validate_msix_size, verify_package_contract,
};
use futures_util::StreamExt;
use md5::{Digest, Md5};
use reqwest::header::{CONTENT_LENGTH, ETAG, LOCATION, USER_AGENT};
use reqwest::redirect::Policy;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

pub trait AuthenticodeVerifier: Send + Sync {
    fn verify_file(&self, path: &Path) -> Result<SignatureInfo, AppError>;
}

#[derive(Debug, Clone, Default)]
pub struct DownloadSourceOverrides {
    pub redirect_url: Option<String>,
    pub min_msix_size_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedRelease {
    pub target_url: String,
    pub version: Option<String>,
    pub expected_size: Option<u64>,
    pub expected_md5: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgressEvent {
    pub file: String,
    pub phase: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub speed_bytes_per_sec: f64,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadResult {
    pub arch: String,
    pub msix_path: String,
    pub version: String,
    pub size_bytes: u64,
    pub reused: bool,
    pub resolved_url: String,
}

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Extracts version segment from Anthropic release URLs like:
/// `https://downloads.claude.ai/releases/win32/x64/18.35363.2/Claude-<hash>.msix`
pub fn extract_version_from_url(url: &str) -> Option<String> {
    let path_part = url.split('?').next().unwrap_or(url);
    let segments: Vec<&str> = path_part.split('/').collect();
    for seg in segments.iter().rev().skip(1) {
        let parts: Vec<&str> = seg.split('.').collect();
        if parts.len() >= 2 && parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())) {
            return Some((*seg).to_string());
        }
    }
    None
}

/// Extracts a 32-character lowercase hex MD5 string from a CDN `ETag` header if present.
pub fn parse_hex_md5_etag(etag: &str) -> Option<String> {
    let cleaned = etag
        .trim()
        .trim_start_matches("W/")
        .trim_matches('"')
        .trim();
    if cleaned.len() == 32 && cleaned.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(cleaned.to_ascii_lowercase())
    } else {
        None
    }
}

pub fn compute_file_md5(path: &Path) -> Result<String, AppError> {
    let mut file = File::open(path)?;
    let mut hasher = Md5::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    Ok(format!("{digest:x}"))
}

/// Stage 1 & 2 of the official Claude Desktop download protocol:
/// 1) `GET` (never `HEAD`, since `claude.ai` returns 405 for `HEAD`) without auto-follow to capture 307 Location.
/// 2) `HEAD` against the resolved `downloads.claude.ai` CDN URL to query `Content-Length` and hex MD5 `ETag`.
pub async fn resolve_official_release(
    arch: &str,
    overrides: &DownloadSourceOverrides,
) -> Result<ResolvedRelease, AppError> {
    let norm_arch = normalize_arch(arch).ok_or_else(|| AppError::UnsupportedArch {
        arch: arch.to_string(),
    })?;
    let entry_url = overrides
        .redirect_url
        .clone()
        .or_else(|| msix_redirect_url(norm_arch).map(str::to_string))
        .ok_or_else(|| AppError::UnsupportedArch {
            arch: arch.to_string(),
        })?;

    let no_redirect_client = reqwest::Client::builder()
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| AppError::DownloadFailed(e.to_string()))?;

    let resp = no_redirect_client
        .get(&entry_url)
        .header(USER_AGENT, CHROME_USER_AGENT)
        .send()
        .await
        .map_err(|e| AppError::DownloadFailed(format!("Redirect probe failed: {e}")))?;

    let status = resp.status();
    let target_url = if status.is_redirection() {
        let loc = resp
            .headers()
            .get(LOCATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| {
                AppError::DownloadFailed(format!(
                    "Redirect response ({status}) missing Location header"
                ))
            })?;
        reqwest::Url::parse(&entry_url)
            .and_then(|base| base.join(loc))
            .map(|u| u.to_string())
            .unwrap_or_else(|_| loc.to_string())
    } else if status.is_success() {
        entry_url.clone()
    } else {
        return Err(AppError::DownloadFailed(format!(
            "Official redirect endpoint returned HTTP {}",
            status.as_u16()
        )));
    };
    drop(resp);

    let version = extract_version_from_url(&target_url);

    let cdn_client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| AppError::DownloadFailed(e.to_string()))?;

    let mut expected_size = None;
    let mut expected_md5 = None;
    if let Ok(head_resp) = cdn_client
        .head(&target_url)
        .header(USER_AGENT, CHROME_USER_AGENT)
        .send()
        .await
    {
        if head_resp.status().is_success() {
            expected_size = head_resp
                .headers()
                .get(CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok())
                .filter(|&len| len > 0);
            expected_md5 = head_resp
                .headers()
                .get(ETAG)
                .and_then(|v| v.to_str().ok())
                .and_then(parse_hex_md5_etag);
        }
    }

    Ok(ResolvedRelease {
        target_url,
        version,
        expected_size,
        expected_md5,
    })
}

pub async fn download_official_package<F>(
    arch: &str,
    out_dir: &Path,
    force: bool,
    verifier: &dyn AuthenticodeVerifier,
    cancel: CancellationToken,
    overrides: &DownloadSourceOverrides,
    mut on_progress: F,
) -> Result<DownloadResult, AppError>
where
    F: FnMut(DownloadProgressEvent),
{
    let norm_arch = normalize_arch(arch).ok_or_else(|| AppError::UnsupportedArch {
        arch: arch.to_string(),
    })?;
    let min_size = overrides.min_msix_size_bytes.unwrap_or(MIN_MSIX_SIZE_BYTES);
    let file_name = msix_filename_for_arch(norm_arch);
    let dest_path = out_dir.join(&file_name);

    fs::create_dir_all(out_dir)?;

    on_progress(DownloadProgressEvent {
        file: file_name.clone(),
        phase: "resolving".to_string(),
        downloaded_bytes: 0,
        total_bytes: None,
        speed_bytes_per_sec: 0.0,
        version: None,
    });

    let resolved = tokio::select! {
        _ = cancel.cancelled() => return Err(AppError::DownloadCancelled),
        res = resolve_official_release(norm_arch, overrides) => res?,
    };

    // Reuse existing local file ONLY if size, MD5 (when known), manifest, arch, and Authenticode ALL pass.
    if !force && dest_path.is_file() {
        if let Ok(reused_res) = try_verify_existing(
            &dest_path,
            norm_arch,
            min_size,
            &resolved,
            verifier,
        ) {
            on_progress(DownloadProgressEvent {
                file: file_name.clone(),
                phase: "reused".to_string(),
                downloaded_bytes: reused_res.size_bytes,
                total_bytes: Some(reused_res.size_bytes),
                speed_bytes_per_sec: 0.0,
                version: Some(reused_res.version.clone()),
            });
            return Ok(reused_res);
        }
    }

    let stage_dir = out_dir.join(format!(".claude-offline-dl-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&stage_dir)?;
    let _guard = TempDirGuard(stage_dir.clone());
    let temp_file_path = stage_dir.join(format!("{file_name}.part"));

    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| AppError::DownloadFailed(e.to_string()))?;

    let resp = tokio::select! {
        _ = cancel.cancelled() => return Err(AppError::DownloadCancelled),
        res = client
            .get(&resolved.target_url)
            .header(USER_AGENT, CHROME_USER_AGENT)
            .send() => res.map_err(|e| AppError::DownloadFailed(e.to_string()))?,
    };

    if !resp.status().is_success() {
        return Err(AppError::DownloadFailed(format!(
            "CDN returned HTTP {}",
            resp.status().as_u16()
        )));
    }

    let get_content_len = resp.content_length().filter(|&v| v > 0);
    let expected_total = resolved.expected_size.or(get_content_len);
    let get_etag_md5 = resp
        .headers()
        .get(ETAG)
        .and_then(|v| v.to_str().ok())
        .and_then(parse_hex_md5_etag);
    let expected_md5 = resolved.expected_md5.clone().or(get_etag_md5);

    let mut out_file = File::create(&temp_file_path)?;
    let mut hasher = Md5::new();
    let mut downloaded: u64 = 0;
    let started = Instant::now();
    let mut last_emit = Instant::now() - Duration::from_secs(1);

    let mut stream = resp.bytes_stream();
    loop {
        let next_chunk = tokio::select! {
            _ = cancel.cancelled() => return Err(AppError::DownloadCancelled),
            chunk = stream.next() => chunk,
        };
        let Some(chunk_res) = next_chunk else {
            break;
        };
        let chunk = chunk_res.map_err(|e| AppError::DownloadFailed(e.to_string()))?;
        out_file.write_all(&chunk)?;
        hasher.update(&chunk);
        downloaded += chunk.len() as u64;

        if last_emit.elapsed() >= Duration::from_millis(120) {
            let elapsed = started.elapsed().as_secs_f64().max(0.001);
            on_progress(DownloadProgressEvent {
                file: file_name.clone(),
                phase: "downloading".to_string(),
                downloaded_bytes: downloaded,
                total_bytes: expected_total,
                speed_bytes_per_sec: downloaded as f64 / elapsed,
                version: resolved.version.clone(),
            });
            last_emit = Instant::now();
        }
    }
    out_file.flush()?;
    drop(out_file);

    on_progress(DownloadProgressEvent {
        file: file_name.clone(),
        phase: "verifying".to_string(),
        downloaded_bytes: downloaded,
        total_bytes: expected_total.or(Some(downloaded)),
        speed_bytes_per_sec: downloaded as f64 / started.elapsed().as_secs_f64().max(0.001),
        version: resolved.version.clone(),
    });

    if let Some(exp_len) = expected_total {
        if downloaded != exp_len {
            return Err(AppError::DownloadFailed(format!(
                "Content-Length mismatch: expected {exp_len} bytes, received {downloaded} bytes"
            )));
        }
    }

    if let Some(exp_md5) = expected_md5 {
        let actual_md5 = format!("{:x}", hasher.finalize());
        if !actual_md5.eq_ignore_ascii_case(&exp_md5) {
            return Err(AppError::DownloadFailed(format!(
                "MD5 checksum mismatch: expected {exp_md5}, got {actual_md5}"
            )));
        }
    }

    let size_bytes = validate_msix_size(&temp_file_path, min_size)?;
    let manifest = read_msix_manifest(&temp_file_path)?;
    let sig = verifier.verify_file(&temp_file_path)?;
    verify_package_contract(&manifest, &sig, norm_arch)?;

    atomic_replace_file(&temp_file_path, &dest_path)?;

    on_progress(DownloadProgressEvent {
        file: file_name,
        phase: "verified".to_string(),
        downloaded_bytes: size_bytes,
        total_bytes: Some(size_bytes),
        speed_bytes_per_sec: 0.0,
        version: Some(manifest.version.clone()),
    });

    Ok(DownloadResult {
        arch: norm_arch.to_string(),
        msix_path: dest_path.display().to_string(),
        version: manifest.version,
        size_bytes,
        reused: false,
        resolved_url: resolved.target_url,
    })
}

fn try_verify_existing(
    dest_path: &Path,
    expected_arch: &str,
    min_size: u64,
    resolved: &ResolvedRelease,
    verifier: &dyn AuthenticodeVerifier,
) -> Result<DownloadResult, AppError> {
    let size = validate_msix_size(dest_path, min_size)?;
    if let Some(exp_size) = resolved.expected_size {
        if size != exp_size {
            return Err(AppError::DownloadFailed("local size mismatch".to_string()));
        }
    }
    if let Some(exp_md5) = resolved.expected_md5.as_deref() {
        let local_md5 = compute_file_md5(dest_path)?;
        if !local_md5.eq_ignore_ascii_case(exp_md5) {
            return Err(AppError::DownloadFailed("local md5 mismatch".to_string()));
        }
    }
    let manifest = read_msix_manifest(dest_path)?;
    let sig = verifier.verify_file(dest_path)?;
    verify_package_contract(&manifest, &sig, expected_arch)?;
    Ok(DownloadResult {
        arch: expected_arch.to_string(),
        msix_path: dest_path.display().to_string(),
        version: manifest.version,
        size_bytes: size,
        reused: true,
        resolved_url: resolved.target_url.clone(),
    })
}

fn atomic_replace_file(src: &Path, dst: &Path) -> Result<(), AppError> {
    match fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(_) => {
            // On Windows, fs::rename fails if destination exists; swap safely via backup file.
            let backup = dst.with_extension("msix.bak");
            let had_existing = dst.exists();
            if had_existing {
                let _ = fs::remove_file(&backup);
                fs::rename(dst, &backup)?;
            }
            match fs::rename(src, dst) {
                Ok(()) => {
                    if had_existing {
                        let _ = fs::remove_file(&backup);
                    }
                    Ok(())
                }
                Err(e) => {
                    if had_existing && backup.exists() {
                        let _ = fs::rename(&backup, dst);
                    }
                    Err(AppError::Io(e))
                }
            }
        }
    }
}
