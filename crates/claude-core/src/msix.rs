use crate::constants::{
    APP_FAMILY_NAME, APP_PACKAGE_NAME, APP_PUBLISHER, LEGACY_MSIX_FILENAME, MIN_MSIX_SIZE_BYTES,
    PINNED_PUBLISHER_C, PINNED_PUBLISHER_CN, PINNED_PUBLISHER_O, PINNED_PUBLISHER_SERIAL,
    msix_filename_for_arch, normalize_arch,
};
use crate::error::AppError;
use quick_xml::events::Event;
use quick_xml::Reader;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use zip::ZipArchive;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MsixManifestInfo {
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub architecture: String,
    pub display_name: String,
    pub requires_service_elevation: bool,
    pub service_names: Vec<String>,
    pub execution_aliases: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SignatureInfo {
    pub is_valid: bool,
    pub status: String,
    pub signer_subject: Option<String>,
    pub detail: String,
}

/// Discovers a local `.msix` package inside `pkg_dir`.
/// Priority: `Claude-<arch>.msix` -> `Claude.msix` -> newest `.msix` by mtime.
pub fn discover_local_msix(pkg_dir: &Path, host_arch: &str) -> Result<PathBuf, AppError> {
    if !pkg_dir.is_dir() {
        return Err(AppError::PackageNotFound {
            dir: pkg_dir.display().to_string(),
        });
    }

    if let Some(norm_arch) = normalize_arch(host_arch) {
        let arch_candidate = pkg_dir.join(msix_filename_for_arch(norm_arch));
        if arch_candidate.is_file() {
            return Ok(arch_candidate);
        }
    }

    let legacy_candidate = pkg_dir.join(LEGACY_MSIX_FILENAME);
    if legacy_candidate.is_file() {
        return Ok(legacy_candidate);
    }

    let mut candidates: Vec<(std::time::SystemTime, String, PathBuf)> = Vec::new();
    let rd = fs::read_dir(pkg_dir).map_err(|_| AppError::PackageNotFound {
        dir: pkg_dir.display().to_string(),
    })?;
    for entry in rd.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_msix = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("msix"))
            .unwrap_or(false);
        if !is_msix {
            continue;
        }
        let mtime = entry
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(std::time::UNIX_EPOCH);
        let name = entry.file_name().to_string_lossy().to_string();
        candidates.push((mtime, name, path));
    }

    candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    candidates
        .into_iter()
        .next()
        .map(|(_, _, p)| p)
        .ok_or_else(|| AppError::PackageNotFound {
            dir: pkg_dir.display().to_string(),
        })
}

/// Validates minimum package size (default 100 MiB) unless a custom threshold is passed.
pub fn validate_msix_size(path: &Path, min_size_bytes: u64) -> Result<u64, AppError> {
    if !path.is_file() {
        return Err(AppError::PackageNotFound {
            dir: path
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .display()
                .to_string(),
        });
    }
    let size = fs::metadata(path)?.len();
    if size < min_size_bytes {
        return Err(AppError::InvalidPackageFile {
            path: path.display().to_string(),
            size,
        });
    }
    Ok(size)
}

pub fn read_msix_manifest(path: &Path) -> Result<MsixManifestInfo, AppError> {
    let file = File::open(path).map_err(|e| AppError::ManifestError(e.to_string()))?;
    let mut archive =
        ZipArchive::new(file).map_err(|e| AppError::ManifestError(format!("Invalid ZIP/MSIX archive: {e}")))?;

    let mut manifest_xml = String::new();
    let mut found = false;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| AppError::ManifestError(e.to_string()))?;
        if entry.name().eq_ignore_ascii_case("AppxManifest.xml") {
            entry
                .read_to_string(&mut manifest_xml)
                .map_err(|e| AppError::ManifestError(e.to_string()))?;
            found = true;
            break;
        }
    }
    if !found {
        return Err(AppError::ManifestError(
            "AppxManifest.xml not found in MSIX archive".to_string(),
        ));
    }
    parse_appx_manifest_xml(&manifest_xml)
}

pub fn parse_appx_manifest_xml(xml: &str) -> Result<MsixManifestInfo, AppError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut buf = Vec::new();
    let mut name = String::new();
    let mut publisher = String::new();
    let mut version = String::new();
    let mut architecture = String::new();
    let mut display_name = String::new();
    let mut requires_service_elevation = false;
    let mut service_names: Vec<String> = Vec::new();
    let mut execution_aliases: Vec<String> = Vec::new();
    let mut in_display_name = false;
    loop {
        match &reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let is_empty = matches!(
                    reader.decoder().decode(e.name().as_ref()),
                    Ok(_)
                );
                let _ = is_empty;
                let local = local_name(e.name().as_ref());
                match local.as_str() {
                    "Identity" => {
                        for attr in e.attributes().flatten() {
                            let key = local_name(attr.key.as_ref());
                            let val = attr
                                .unescape_value()
                                .map(|v| v.into_owned())
                                .unwrap_or_default();
                            match key.as_str() {
                                "Name" => name = val,
                                "Publisher" => publisher = val,
                                "Version" => version = val,
                                "ProcessorArchitecture" => architecture = val,
                                _ => {}
                            }
                        }
                    }
                    "DisplayName" => {
                        in_display_name = true;
                    }
                    "Extension" => {
                        for attr in e.attributes().flatten() {
                            if local_name(attr.key.as_ref()) == "Category" {
                                if let Ok(val) = attr.unescape_value() {
                                    if val.eq_ignore_ascii_case("windows.service") {
                                        requires_service_elevation = true;
                                    }
                                }
                            }
                        }
                    }
                    "Service" => {
                        for attr in e.attributes().flatten() {
                            if local_name(attr.key.as_ref()) == "Name" {
                                if let Ok(val) = attr.unescape_value() {
                                    let s = val.into_owned();
                                    if !s.is_empty() && !service_names.contains(&s) {
                                        service_names.push(s);
                                    }
                                }
                            }
                        }
                    }
                    "ExecutionAlias" => {
                        for attr in e.attributes().flatten() {
                            if local_name(attr.key.as_ref()) == "Alias" {
                                if let Ok(val) = attr.unescape_value() {
                                    let s = val.into_owned();
                                    if !s.is_empty() && !execution_aliases.contains(&s) {
                                        execution_aliases.push(s);
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(e)) => {
                if in_display_name && display_name.is_empty() {
                    if let Ok(text) = e.unescape() {
                        display_name = text.into_owned();
                    }
                }
            }
            Ok(Event::End(e)) => {
                if local_name(e.name().as_ref()) == "DisplayName" {
                    in_display_name = false;
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                return Err(AppError::ManifestError(format!(
                    "XML parse error at position {}: {e}",
                    reader.error_position()
                )));
            }
            _ => {}
        }
        buf.clear();
    }

    if name.is_empty() || publisher.is_empty() || version.is_empty() {
        return Err(AppError::ManifestError(
            "AppxManifest.xml missing required Identity attributes (Name, Publisher, Version)"
                .to_string(),
        ));
    }

    Ok(MsixManifestInfo {
        name,
        publisher,
        version,
        architecture: if architecture.is_empty() {
            "neutral".to_string()
        } else {
            architecture.to_ascii_lowercase()
        },
        display_name: if display_name.is_empty() {
            "Claude".to_string()
        } else {
            display_name
        },
        requires_service_elevation,
        service_names,
        execution_aliases,
    })
}

fn local_name(raw: &[u8]) -> String {
    let s = String::from_utf8_lossy(raw);
    match s.rsplit_once(':') {
        Some((_, local)) => local.to_string(),
        None => s.into_owned(),
    }
}

/// Parses an X.500 Distinguished Name into normalized `KEY -> VALUE` pairs.
/// Handles RFC 2253 / Windows `CertNameToStrW` comma-separated DNs with quoted commas
/// (e.g. `CN="Anthropic, PBC", S=California`) as well as OpenSSL `ST=` / OID synonyms.
pub fn parse_x500_rdns(dn: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let chars: Vec<char> = dn.chars().collect();
    let mut i = 0;
    let n = chars.len();

    while i < n {
        while i < n && (chars[i].is_whitespace() || chars[i] == ',' || chars[i] == ';') {
            i += 1;
        }
        if i >= n {
            break;
        }

        let key_start = i;
        while i < n && chars[i] != '=' {
            i += 1;
        }
        if i >= n {
            break;
        }
        let raw_key: String = chars[key_start..i].iter().collect();
        i += 1; // skip '='

        while i < n && chars[i].is_whitespace() {
            i += 1;
        }

        let mut value = String::new();
        if i < n && chars[i] == '"' {
            i += 1;
            while i < n {
                if chars[i] == '"' {
                    if i + 1 < n && chars[i + 1] == '"' {
                        value.push('"');
                        i += 2;
                    } else {
                        i += 1;
                        break;
                    }
                } else if chars[i] == '\\' && i + 1 < n {
                    value.push(chars[i + 1]);
                    i += 2;
                } else {
                    value.push(chars[i]);
                    i += 1;
                }
            }
            while i < n && chars[i] != ',' && chars[i] != ';' {
                i += 1;
            }
        } else {
            while i < n {
                if chars[i] == ',' || chars[i] == ';' {
                    // If the next segment up to the following ','/';' contains no '=',
                    // it is part of the current value (e.g. unquoted `O=Anthropic, PBC, CN=...`).
                    let mut look = i + 1;
                    let mut has_eq = false;
                    while look < n && chars[look] != ',' && chars[look] != ';' {
                        if chars[look] == '=' {
                            has_eq = true;
                            break;
                        }
                        look += 1;
                    }
                    if has_eq {
                        break;
                    }
                    value.push(chars[i]);
                    i += 1;
                } else if chars[i] == '\\' && i + 1 < n {
                    value.push(chars[i + 1]);
                    i += 2;
                } else {
                    value.push(chars[i]);
                    i += 1;
                }
            }
        }

        let norm_key = normalize_rdn_key(raw_key.trim());
        let norm_val = value.trim().to_string();
        if !norm_key.is_empty() && !norm_val.is_empty() {
            map.insert(norm_key, norm_val);
        }
    }
    map
}

fn normalize_rdn_key(raw: &str) -> String {
    let upper = raw
        .trim()
        .trim_start_matches("OID.")
        .trim_start_matches("oid.")
        .to_ascii_uppercase();
    match upper.as_str() {
        "CN" | "2.5.4.3" => "CN".to_string(),
        "O" | "2.5.4.10" => "O".to_string(),
        "L" | "2.5.4.7" => "L".to_string(),
        "S" | "ST" | "2.5.4.8" => "S".to_string(),
        "C" | "2.5.4.6" => "C".to_string(),
        "SERIALNUMBER" | "2.5.4.5" => "SERIALNUMBER".to_string(),
        "BUSINESSCATEGORY" | "2.5.4.15" => "OID.2.5.4.15".to_string(),
        "JURISDICTIONST" | "JURISDICTIONSTATEORPROVINCENAME" | "1.3.6.1.4.1.311.60.2.1.2" => {
            "OID.1.3.6.1.4.1.311.60.2.1.2".to_string()
        }
        "JURISDICTIONC" | "JURISDICTIONCOUNTRYNAME" | "1.3.6.1.4.1.311.60.2.1.3" => {
            "OID.1.3.6.1.4.1.311.60.2.1.3".to_string()
        }
        other => other.to_string(),
    }
}

/// Checks whether a parsed X.500 DN satisfies Anthropic's pinned EV identity:
/// `CN="Anthropic, PBC"`, `O="Anthropic, PBC"`, `SERIALNUMBER=4860621`, `C=US`.
pub fn matches_pinned_anthropic_ev(dn: &str) -> bool {
    let rdns = parse_x500_rdns(dn);
    let cn_ok = rdns
        .get("CN")
        .map(|v| v == PINNED_PUBLISHER_CN)
        .unwrap_or(false);
    let o_ok = rdns
        .get("O")
        .map(|v| v == PINNED_PUBLISHER_O)
        .unwrap_or(false);
    let serial_ok = rdns
        .get("SERIALNUMBER")
        .map(|v| v == PINNED_PUBLISHER_SERIAL)
        .unwrap_or(false);
    let c_ok = rdns
        .get("C")
        .map(|v| v.eq_ignore_ascii_case(PINNED_PUBLISHER_C))
        .unwrap_or(false);
    cn_ok && o_ok && serial_ok && c_ok
}

/// Verifies whether two DNs share the same normalized EV identity and no conflicting shared RDN fields.
pub fn dns_equivalent_for_anthropic(manifest_publisher: &str, signer_subject: &str) -> bool {
    if !matches_pinned_anthropic_ev(manifest_publisher)
        || !matches_pinned_anthropic_ev(signer_subject)
    {
        return false;
    }
    let m = parse_x500_rdns(manifest_publisher);
    let s = parse_x500_rdns(signer_subject);
    for (k, mv) in &m {
        if let Some(sv) = s.get(k) {
            if !mv.eq_ignore_ascii_case(sv) {
                return false;
            }
        }
    }
    true
}

/// Verifies the full manifest + Authenticode + architecture contract for an official Claude MSIX.
/// Security invariant: NEVER bypassable by any `--force` flag.
pub fn verify_package_contract(
    manifest: &MsixManifestInfo,
    sig: &SignatureInfo,
    expected_arch: &str,
) -> Result<(), AppError> {
    if manifest.name != APP_PACKAGE_NAME {
        return Err(AppError::UntrustedPublisher {
            expected: format!("Name={APP_PACKAGE_NAME}"),
            actual: format!("Name={}", manifest.name),
        });
    }

    let pinned_rdns = parse_x500_rdns(APP_PUBLISHER);
    let manifest_rdns = parse_x500_rdns(&manifest.publisher);
    if !matches_pinned_anthropic_ev(&manifest.publisher)
        || pinned_rdns
            .iter()
            .any(|(k, v)| manifest_rdns.get(k).map(|mv| !mv.eq_ignore_ascii_case(v)).unwrap_or(true))
    {
        return Err(AppError::UntrustedPublisher {
            expected: APP_PUBLISHER.to_string(),
            actual: manifest.publisher.clone(),
        });
    }

    let norm_expected = normalize_arch(expected_arch).ok_or_else(|| AppError::UnsupportedArch {
        arch: expected_arch.to_string(),
    })?;
    let norm_pkg = normalize_arch(&manifest.architecture).ok_or_else(|| {
        AppError::ArchitectureMismatch {
            expected: norm_expected.to_string(),
            actual: manifest.architecture.clone(),
        }
    })?;
    if norm_pkg != norm_expected {
        return Err(AppError::ArchitectureMismatch {
            expected: norm_expected.to_string(),
            actual: norm_pkg.to_string(),
        });
    }

    if !sig.is_valid {
        return Err(AppError::InvalidSignature {
            status: sig.status.clone(),
            detail: sig.detail.clone(),
        });
    }

    let signer = sig.signer_subject.as_deref().unwrap_or_default();
    if !dns_equivalent_for_anthropic(&manifest.publisher, signer) {
        return Err(AppError::UntrustedPublisher {
            expected: APP_PUBLISHER.to_string(),
            actual: signer.to_string(),
        });
    }

    Ok(())
}

/// Compares 4-part dotted MSIX version strings (e.g. `18.35363.2.0`).
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let parse_tuple = |v: &str| -> [u64; 4] {
        let mut parts = [0u64; 4];
        for (idx, seg) in v.trim().split('.').take(4).enumerate() {
            parts[idx] = seg.parse::<u64>().unwrap_or(0);
        }
        parts
    };
    parse_tuple(a).cmp(&parse_tuple(b))
}

pub fn expected_family_name() -> &'static str {
    APP_FAMILY_NAME
}

pub fn default_min_msix_size() -> u64 {
    MIN_MSIX_SIZE_BYTES
}
