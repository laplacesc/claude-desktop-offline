pub const APP_DISPLAY_NAME: &str = "Claude Desktop";
pub const APP_TOOL_NAME: &str = "Claude Offline";
pub const APP_EXE_NAME: &str = "Claude-Offline.exe";
pub const APP_PORTABLE_FALLBACK_DIR: &str = "Claude-Offline";
pub const APP_PIPE_PREFIX: &str = r"\\.\pipe\claude-offline-";

pub const APP_PACKAGE_NAME: &str = "Claude";
pub const APP_FAMILY_NAME: &str = "Claude_pzs8sxrjxfjjc";
pub const APP_PUBLISHER: &str = r#"CN="Anthropic, PBC", O="Anthropic, PBC", L=San Francisco, S=California, C=US, SERIALNUMBER=4860621, OID.2.5.4.15=Private Organization, OID.1.3.6.1.4.1.311.60.2.1.2=Delaware, OID.1.3.6.1.4.1.311.60.2.1.3=US"#;

pub const PINNED_PUBLISHER_CN: &str = "Anthropic, PBC";
pub const PINNED_PUBLISHER_O: &str = "Anthropic, PBC";
pub const PINNED_PUBLISHER_SERIAL: &str = "4860621";
pub const PINNED_PUBLISHER_C: &str = "US";

pub const APP_SERVICE_NAME: &str = "CoworkVMService";
pub const APP_SERVICE_EXE_HINT: &str = "cowork-svc";

pub const APP_EXECUTION_ALIASES: &[&str] = &[
    "claude-desktop.exe",
    "claude-ssh-askpass.exe",
    "claude-ssh-proxy.exe",
    "claude-make-data-folder.exe",
];

pub const ANTHROPIC_ENV_VARS: &[&str] = &[
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_BASE_URL",
    "ANTHROPIC_MODEL",
    "ANTHROPIC_DEFAULT_HAIKU_MODEL",
    "ANTHROPIC_DEFAULT_SONNET_MODEL",
    "ANTHROPIC_DEFAULT_OPUS_MODEL",
];

pub const MIN_WINDOWS_BUILD: u32 = 19041;
pub const MIN_MSIX_SIZE_BYTES: u64 = 100 * 1024 * 1024;
pub const REQUIRED_FREE_BYTES: u64 = 3 * 1024 * 1024 * 1024;
pub const SQUIRREL_UNINSTALL_TIMEOUT_SECS: u64 = 45;

pub const LEGACY_MSIX_FILENAME: &str = "Claude.msix";
pub const CHROME_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

pub const MSIX_REDIRECT_X64: &str =
    "https://claude.ai/api/desktop/win32/x64/msix/latest/redirect";
pub const MSIX_REDIRECT_ARM64: &str =
    "https://claude.ai/api/desktop/win32/arm64/msix/latest/redirect";

pub fn msix_redirect_url(arch: &str) -> Option<&'static str> {
    match arch.to_ascii_lowercase().as_str() {
        "x64" | "amd64" | "x86_64" => Some(MSIX_REDIRECT_X64),
        "arm64" | "aarch64" => Some(MSIX_REDIRECT_ARM64),
        _ => None,
    }
}

pub fn normalize_arch(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "x64" | "amd64" | "x86_64" => Some("x64"),
        "arm64" | "aarch64" => Some("arm64"),
        _ => None,
    }
}

pub fn msix_filename_for_arch(arch: &str) -> String {
    format!("Claude-{}.msix", arch.to_ascii_lowercase())
}
