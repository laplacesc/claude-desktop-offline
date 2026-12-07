use crate::i18n::Language;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StructuredError {
    pub code: String,
    pub message: String,
    pub hint: Option<String>,
    pub hresult: Option<String>,
}

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Unsupported Windows version (build {build}). Windows 10 2004 (build 19041) or later is required.")]
    UnsupportedOs { build: u32 },

    #[error("Unsupported architecture: {arch}. Only 64-bit x64 and arm64 are supported.")]
    UnsupportedArch { arch: String },

    #[error("Insufficient disk space on {drive}: {free_bytes} bytes free, need at least {required_bytes} bytes (3 GiB).")]
    InsufficientDiskSpace {
        drive: String,
        free_bytes: u64,
        required_bytes: u64,
    },

    #[error("Invalid target drive '{drive}': {reason}")]
    InvalidDrive { drive: String, reason: String },

    #[error("No valid Claude MSIX package found in {dir}")]
    PackageNotFound { dir: String },

    #[error("Invalid or incomplete MSIX package '{path}' (size: {size} bytes)")]
    InvalidPackageFile { path: String, size: u64 },

    #[error("Failed to read or parse AppxManifest.xml: {0}")]
    ManifestError(String),

    #[error("Architecture mismatch: expected {expected}, package is {actual}")]
    ArchitectureMismatch { expected: String, actual: String },

    #[error("Untrusted package publisher: expected official Anthropic EV identity ({expected}), found '{actual}'")]
    UntrustedPublisher { expected: String, actual: String },

    #[error("Authenticode signature verification failed ({status}): {detail}")]
    InvalidSignature { status: String, detail: String },

    #[error("Administrator elevation required: {reason}")]
    ElevationRequired { reason: String },

    #[error("This package registers CoworkVMService (windows.service) and requires Administrator privileges (0x80073D28).")]
    ServicePrivilegeRequired,

    #[error("System reboot required before continuing: {reason}")]
    PendingRebootRequired { reason: String },

    #[error("Downgrade confirmation required: installed {installed}, target {target}")]
    DowngradeConfirmationRequired { installed: String, target: String },

    #[error("In-place downgrade is unsupported on this host: {reason}")]
    DowngradeUnsupported { reason: String },

    #[error("Windows Appx deployment failed ({hresult}): {detail}")]
    AppxDeployment { hresult: String, detail: String },

    #[error("Download failed: {0}")]
    DownloadFailed(String),

    #[error("Download cancelled by user")]
    DownloadCancelled,

    #[error("Uninstall blocked: {reason}")]
    UninstallBlocked { reason: String },

    #[error("CoworkVMService cleanup incomplete (SCM code={query_code}, state={state})")]
    ServiceCleanupIncomplete { query_code: u32, state: String },

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("{0}")]
    Other(String),

    #[error("{0}")]
    Structured(StructuredError),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnsupportedOs { .. } => "E_UNSUPPORTED_OS",
            Self::UnsupportedArch { .. } => "E_UNSUPPORTED_ARCH",
            Self::InsufficientDiskSpace { .. } => "E_INSUFFICIENT_SPACE",
            Self::InvalidDrive { .. } => "E_INVALID_DRIVE",
            Self::PackageNotFound { .. } => "E_PACKAGE_NOT_FOUND",
            Self::InvalidPackageFile { .. } => "E_INVALID_PACKAGE",
            Self::ManifestError(_) => "E_MANIFEST_INVALID",
            Self::ArchitectureMismatch { .. } => "E_ARCH_MISMATCH",
            Self::UntrustedPublisher { .. } => "E_UNTRUSTED_PUBLISHER",
            Self::InvalidSignature { .. } => "E_INVALID_SIGNATURE",
            Self::ElevationRequired { .. } => "E_ELEVATION_REQUIRED",
            Self::ServicePrivilegeRequired => "E_SERVICE_PRIVILEGE",
            Self::PendingRebootRequired { .. } => "E_REBOOT_REQUIRED",
            Self::DowngradeConfirmationRequired { .. } => "E_DOWNGRADE_CONFIRM",
            Self::DowngradeUnsupported { .. } => "E_DOWNGRADE_UNSUPPORTED",
            Self::AppxDeployment { .. } => "E_APPX_DEPLOYMENT",
            Self::DownloadFailed(_) => "E_DOWNLOAD_FAILED",
            Self::DownloadCancelled => "E_DOWNLOAD_CANCELLED",
            Self::UninstallBlocked { .. } => "E_UNINSTALL_BLOCKED",
            Self::ServiceCleanupIncomplete { .. } => "E_SERVICE_CLEANUP",
            Self::Io(_) => "E_IO",
            Self::Other(_) => "E_INTERNAL",
            Self::Structured(_) => "E_ELEVATED_WORKER",
        }
    }

    pub fn hresult(&self) -> Option<String> {
        match self {
            Self::ServicePrivilegeRequired => Some("0x80073D28".to_string()),
            Self::AppxDeployment { hresult, .. } => Some(hresult.clone()),
            Self::Structured(s) => s.hresult.clone(),
            _ => extract_hresult(&self.to_string()),
        }
    }

    pub fn to_structured(&self, lang: Language) -> StructuredError {
        if let Self::Structured(s) = self {
            return s.clone();
        }
        let hresult = self.hresult();
        let hint = hresult
            .as_deref()
            .and_then(|hr| explain_appx_hresult(hr, lang).map(str::to_string))
            .or_else(|| self.default_hint(lang).map(str::to_string));

        StructuredError {
            code: self.code().to_string(),
            message: self.to_string(),
            hint,
            hresult,
        }
    }

    fn default_hint(&self, lang: Language) -> Option<&'static str> {
        match (self, lang) {
            (Self::PendingRebootRequired { .. }, Language::ZhCn) => Some(
                "检测到 Windows Servicing 待重启状态或 CoworkVMService 处于待删除状态 (1072)，请重启电脑后重新执行安装。",
            ),
            (Self::PendingRebootRequired { .. }, Language::EnUs) => Some(
                "Pending Windows Servicing reboot or CoworkVMService marked-for-delete (1072) detected. Restart Windows and re-run installation.",
            ),
            (Self::ServiceCleanupIncomplete { .. }, Language::ZhCn) => Some(
                "请关闭持有服务句柄的进程（如服务管理器或事件查看器），或重启电脑以完成 CoworkVMService 清除。",
            ),
            (Self::ServiceCleanupIncomplete { .. }, Language::EnUs) => Some(
                "Close processes holding SCM handles (such as Services MMC) or reboot Windows to finish deleting CoworkVMService.",
            ),
            (Self::UntrustedPublisher { .. } | Self::InvalidSignature { .. }, Language::ZhCn) => {
                Some("请仅使用从 claude.ai 官方渠道获取且未经篡改的 Anthropic EV 签名 Claude.msix 安装包。")
            }
            (Self::UntrustedPublisher { .. } | Self::InvalidSignature { .. }, Language::EnUs) => {
                Some("Use only an unmodified official Anthropic EV-signed Claude.msix obtained from claude.ai.")
            }
            _ => None,
        }
    }
}

impl std::fmt::Display for StructuredError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

impl From<StructuredError> for AppError {
    fn from(value: StructuredError) -> Self {
        Self::Structured(value)
    }
}

pub fn extract_hresult(text: &str) -> Option<String> {
    text.as_bytes().windows(10).find_map(|w| {
        let (prefix, digits) = w.split_at(2);
        let is_hex = prefix[0] == b'0'
            && prefix[1].eq_ignore_ascii_case(&b'x')
            && digits.iter().all(u8::is_ascii_hexdigit);
        // All-ASCII hex digits, so the bytes are valid UTF-8 one-to-one.
        is_hex.then(|| format!("0x{}", String::from_utf8_lossy(digits).to_ascii_uppercase()))
    })
}

pub fn explain_appx_hresult(hresult: &str, lang: Language) -> Option<&'static str> {
    let norm = hresult.trim().trim_start_matches("0x").trim_start_matches("0X");
    match (norm.to_ascii_uppercase().as_str(), lang) {
        ("80073CF3", Language::ZhCn) => Some(
            "包依赖项、冲突或验证失败：请先彻底退出 Claude Desktop，并检查系统组件完整性。",
        ),
        ("80073CF3", Language::EnUs) => Some(
            "Package dependency, conflict, or validation failed: close Claude Desktop and verify Windows prerequisites.",
        ),
        ("80073CF6", Language::ZhCn) => Some(
            "包注册失败（常见于 CoworkVMService 服务注册冲突或 Windows Servicing 待重启）：请先重启电脑，再以管理员权限重试安装。",
        ),
        ("80073CF6", Language::EnUs) => Some(
            "Package registration failed (commonly caused by CoworkVMService conflict or pending Windows Servicing reboot): reboot Windows and retry as Administrator.",
        ),
        ("80073CF9", Language::ZhCn) => Some(
            "安装部署失败：请检查系统盘/目标盘空间与 AppX Deployment Service (AppXSvc) 运行状态。",
        ),
        ("80073CF9", Language::EnUs) => Some(
            "Deployment failed: verify target volume free space and ensure AppX Deployment Service (AppXSvc) is healthy.",
        ),
        ("80073D02", Language::ZhCn) => Some(
            "应用进程正在占用文件：请关闭所有 Claude Desktop / Cowork 窗口与托盘进程后重试。",
        ),
        ("80073D02", Language::EnUs) => Some(
            "Resources are in use: close all Claude Desktop and Cowork processes and retry.",
        ),
        ("80073D06", Language::ZhCn) => Some(
            "系统已安装更高版本的 Claude Desktop：如需安装旧版本，请确认原地降级或添加 --force。",
        ),
        ("80073D06", Language::EnUs) => Some(
            "A newer version of Claude Desktop is already installed: confirm in-place downgrade or pass --force.",
        ),
        ("80073D19", Language::ZhCn) => Some(
            "用户登出或存储卷操作被中断：请确保目标盘在线且未被锁定后重新尝试。",
        ),
        ("80073D19", Language::EnUs) => Some(
            "Volume or user session operation interrupted: verify target drive availability and retry.",
        ),
        ("80073D28", Language::ZhCn) => Some(
            "该安装包包含 CoworkVMService 系统服务扩展，必须通过管理员权限（UAC）部署。",
        ),
        ("80073D28", Language::EnUs) => Some(
            "This package registers CoworkVMService (windows.service) and must be deployed with Administrator privileges.",
        ),
        ("80070005", Language::ZhCn) => Some(
            "权限被拒绝（Access Denied）：请以管理员身份运行，或检查安全软件是否拦截了 MSIX 注册。",
        ),
        ("80070005", Language::EnUs) => Some(
            "Access Denied: run elevated as Administrator and verify antivirus software is not blocking MSIX registration.",
        ),
        ("800B0109", Language::ZhCn) => Some(
            "证书链不受系统信任：离线机器可能缺少 DigiCert 根证书，请检查根证书存储。",
        ),
        ("800B0109", Language::EnUs) => Some(
            "Untrusted certificate root: this offline host may be missing the DigiCert root CA certificate.",
        ),
        _ => None,
    }
}
