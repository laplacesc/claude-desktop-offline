use crate::constants::APP_PORTABLE_FALLBACK_DIR;
use crate::i18n::{Language, ThemeMode};
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PortablePaths {
    pub exe_dir: PathBuf,
    pub pkg_dir: PathBuf,
    pub log_dir: PathBuf,
    pub config_path: PathBuf,
    pub webview_udf_dir: PathBuf,
    pub read_only_mode: bool,
}

impl PortablePaths {
    pub fn resolve_current() -> Self {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        Self::resolve_from(&exe_dir, &std::env::temp_dir())
    }

    pub fn resolve_from(exe_dir: &Path, temp_base: &Path) -> Self {
        let writable = probe_dir_writable(exe_dir);
        let pkg_dir = exe_dir.join("pkg");

        if writable {
            let log_dir = exe_dir.join("log");
            let config_path = exe_dir.join("config.json");
            let webview_udf_dir = temp_base.join(APP_PORTABLE_FALLBACK_DIR).join("webview2");
            Self {
                exe_dir: exe_dir.to_path_buf(),
                pkg_dir,
                log_dir,
                config_path,
                webview_udf_dir,
                read_only_mode: false,
            }
        } else {
            let fallback_root = temp_base.join(APP_PORTABLE_FALLBACK_DIR);
            Self {
                exe_dir: exe_dir.to_path_buf(),
                pkg_dir,
                log_dir: fallback_root.join("log"),
                config_path: fallback_root.join("config.json"),
                webview_udf_dir: fallback_root.join("webview2"),
                read_only_mode: true,
            }
        }
    }
}

pub fn probe_dir_writable(dir: &Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    let probe = dir.join(format!(".claude-offline-write-probe-{}", uuid::Uuid::new_v4()));
    match OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(mut f) => {
            let ok = f.write_all(b"ok").is_ok();
            drop(f);
            let _ = fs::remove_file(&probe);
            ok
        }
        Err(_) => false,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PortableConfig {
    #[serde(default)]
    pub language: Language,
    #[serde(default)]
    pub theme: ThemeMode,
    #[serde(default)]
    pub last_drive: Option<String>,
}

impl Default for PortableConfig {
    fn default() -> Self {
        Self {
            language: Language::ZhCn,
            theme: ThemeMode::System,
            last_drive: None,
        }
    }
}

impl PortableConfig {
    pub fn load(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), std::io::Error> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let body = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, body)?;
        fs::rename(&tmp, path)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntrySummary {
    pub file_name: String,
    pub path: String,
    pub size_bytes: u64,
    pub modified_epoch_secs: u64,
}

pub fn list_log_files(log_dir: &Path) -> Vec<LogEntrySummary> {
    let Ok(rd) = fs::read_dir(log_dir) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for entry in rd.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) != Some("log") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let modified_epoch_secs = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        items.push(LogEntrySummary {
            file_name: entry.file_name().to_string_lossy().to_string(),
            path: path.display().to_string(),
            size_bytes: meta.len(),
            modified_epoch_secs,
        });
    }
    items.sort_by(|a, b| {
        b.modified_epoch_secs
            .cmp(&a.modified_epoch_secs)
            .then_with(|| b.file_name.cmp(&a.file_name))
    });
    items
}

pub struct RunLogger {
    path: PathBuf,
    file: File,
}

impl RunLogger {
    /// Creates a new timestamped UTF-8 log file in `log_dir`.
    /// Returns `None` if directory or file creation fails (never fabricates a log path).
    pub fn try_create(log_dir: &Path, operation: &str) -> Option<Self> {
        if log_dir.is_file() {
            return None;
        }
        if fs::create_dir_all(log_dir).is_err() {
            return None;
        }
        let ts = Local::now().format("%Y%m%d-%H%M%S");
        let suffix = &uuid::Uuid::new_v4().simple().to_string()[..6];
        let file_name = format!("{operation}-{ts}-{suffix}.log");
        let path = log_dir.join(file_name);
        let file = OpenOptions::new().create_new(true).write(true).open(&path).ok()?;
        let mut logger = Self { path, file };
        logger.info(&format!("=== Claude Offline :: {operation} ==="));
        Some(logger)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn info(&mut self, msg: &str) {
        self.write_line("INFO", msg);
    }

    pub fn warn(&mut self, msg: &str) {
        self.write_line("WARN", msg);
    }

    pub fn error(&mut self, msg: &str) {
        self.write_line("ERROR", msg);
    }

    fn write_line(&mut self, level: &str, msg: &str) {
        let ts = Local::now().format("%Y-%m-%d %H:%M:%S%.3f");
        let _ = writeln!(self.file, "[{ts}] [{level}] {msg}");
        let _ = self.file.flush();
    }
}
