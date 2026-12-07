pub mod elevation;
pub mod native;
pub mod protocol;

use claude_core::downloader::AuthenticodeVerifier;
use claude_core::error::AppError;
use claude_core::i18n::Language;
use claude_core::msix::SignatureInfo;
use claude_core::platform::{
    DriveInfo, HostStatus, InstalledPackage, PlatformAdapter, ProcessRecord, ServiceStatus,
    ServicingStatus, SquirrelStatus, SquirrelUninstallOutcome,
};
use claude_core::portable::PortablePaths;
use std::path::{Path, PathBuf};

#[cfg(windows)]
pub fn create_platform_adapter() -> Box<dyn PlatformAdapter> {
    Box::new(native::WindowsPlatform)
}

#[cfg(not(windows))]
pub fn create_platform_adapter() -> Box<dyn PlatformAdapter> {
    Box::new(NonWindowsStub)
}

/// WebView2 registers its version as `pv`; Microsoft documents an empty value or `0.0.0.0`
/// as "not installed" (left behind by an uninstall or a failed install).
pub fn webview2_version_is_usable(pv: &str) -> bool {
    let pv = pv.trim();
    !pv.is_empty() && pv != "0.0.0.0"
}

/// Ensures Microsoft Edge WebView2 Runtime is available before launching the GUI,
/// showing a missing-runtime dialog in `lang` otherwise.
#[cfg(windows)]
pub fn ensure_webview2_or_notify(lang: Language) -> bool {
    use claude_core::i18n::{MsgKey, msg};
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    use windows::core::{HSTRING, PCWSTR, w};

    fn registered_version(root: HKEY, subkey: PCWSTR) -> Option<String> {
        let mut buf = [0u16; 64];
        let mut bytes = std::mem::size_of_val(&buf) as u32;
        let status = unsafe {
            RegGetValueW(
                root,
                subkey,
                w!("pv"),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut bytes),
            )
        };
        if status.is_err() {
            return None;
        }
        let len = (bytes as usize / 2).min(buf.len());
        let end = buf[..len].iter().position(|&c| c == 0).unwrap_or(len);
        Some(String::from_utf16_lossy(&buf[..end]))
    }

    let wow64 = w!(
        "SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
    );
    let native = w!(
        "SOFTWARE\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
    );

    let found = [
        (HKEY_LOCAL_MACHINE, wow64),
        (HKEY_LOCAL_MACHINE, native),
        (HKEY_CURRENT_USER, native),
    ]
    .into_iter()
    .any(|(root, key)| registered_version(root, key).is_some_and(|pv| webview2_version_is_usable(&pv)));

    if !found {
        let body = HSTRING::from(msg(lang, MsgKey::WebView2MissingBody));
        let title = HSTRING::from(msg(lang, MsgKey::WebView2MissingTitle));
        unsafe {
            MessageBoxW(None, &body, &title, MB_OK | MB_ICONERROR);
        }
        return false;
    }
    true
}

#[cfg(not(windows))]
pub fn ensure_webview2_or_notify(_lang: Language) -> bool {
    true
}

/// Attaches to the parent console when invoked with CLI subcommands from cmd/PowerShell.
#[cfg(windows)]
pub fn attach_parent_console_if_needed() {
    use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
pub fn attach_parent_console_if_needed() {}

/// Non-Windows stub adapter used only so workspace compilation and cross-platform
/// protocol/core tests run cleanly on macOS/Linux hosts.
pub struct NonWindowsStub;

impl AuthenticodeVerifier for NonWindowsStub {
    fn verify_file(&self, _path: &Path) -> Result<SignatureInfo, AppError> {
        Ok(SignatureInfo {
            is_valid: false,
            status: "UnsupportedHost".to_string(),
            signer_subject: None,
            detail: "Authenticode verification requires Windows".to_string(),
        })
    }
}

impl PlatformAdapter for NonWindowsStub {
    fn host_status(&self, paths: &PortablePaths) -> Result<HostStatus, AppError> {
        Ok(HostStatus {
            os_build: 0,
            os_caption: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            is_elevated: false,
            user_sid: String::new(),
            sideloading_enabled: false,
            drives: Vec::new(),
            installed_packages: Vec::new(),
            provisioned_present: false,
            service_status: ServiceStatus::default(),
            squirrel_status: SquirrelStatus::default(),
            servicing_status: ServicingStatus::default(),
            portable_paths: paths.clone(),
            read_only_warning: Some("Non-Windows host: native MSIX actions disabled.".to_string()),
        })
    }

    fn drive_info(&self, _drive_root: &str) -> Result<DriveInfo, AppError> {
        Err(AppError::UnsupportedOs { build: 0 })
    }

    fn enable_sideloading(&self) -> Result<(), AppError> {
        Err(AppError::UnsupportedOs { build: 0 })
    }

    fn find_installed_packages(&self) -> Result<Vec<InstalledPackage>, AppError> {
        Ok(Vec::new())
    }

    fn find_provisioned_packages(&self) -> Result<Vec<String>, AppError> {
        Ok(Vec::new())
    }

    fn add_package(
        &self,
        _msix_path: &Path,
        _target_drive_root: Option<&str>,
        _force_update_from_any_version: bool,
        _on_progress: &mut dyn FnMut(u8),
    ) -> Result<(), AppError> {
        Err(AppError::UnsupportedOs { build: 0 })
    }

    fn move_package_to_drive(
        &self,
        _full_name: &str,
        _drive_root: &str,
        _on_progress: &mut dyn FnMut(u8),
    ) -> Result<(), AppError> {
        Err(AppError::UnsupportedOs { build: 0 })
    }

    fn add_provisioned_package(&self, _msix_path: &Path) -> Result<(), AppError> {
        Err(AppError::UnsupportedOs { build: 0 })
    }

    fn remove_provisioned_package(&self, _pkg_name: &str) -> Result<(), AppError> {
        Err(AppError::UnsupportedOs { build: 0 })
    }

    fn remove_package(&self, _full_name: &str) -> Result<(), AppError> {
        Err(AppError::UnsupportedOs { build: 0 })
    }

    fn query_service(&self, _service_name: &str) -> Result<ServiceStatus, AppError> {
        Ok(ServiceStatus::default())
    }

    fn stop_and_delete_service(&self, _service_name: &str) -> Result<ServiceStatus, AppError> {
        Err(AppError::UnsupportedOs { build: 0 })
    }

    fn list_processes(&self) -> Result<Vec<ProcessRecord>, AppError> {
        Ok(Vec::new())
    }

    fn terminate_process(&self, _pid: u32) -> Result<(), AppError> {
        Err(AppError::UnsupportedOs { build: 0 })
    }

    fn clean_execution_aliases(&self, _family_name: &str) -> Result<(), AppError> {
        Ok(())
    }

    fn detect_squirrel(&self) -> SquirrelStatus {
        SquirrelStatus::default()
    }

    fn uninstall_squirrel(&self) -> Result<SquirrelUninstallOutcome, AppError> {
        Ok(SquirrelUninstallOutcome::default())
    }

    fn detect_anthropic_env_vars(&self) -> Vec<String> {
        Vec::new()
    }

    fn clean_anthropic_env_vars(&self) -> Result<Vec<String>, AppError> {
        Ok(Vec::new())
    }

    fn remove_dir_if_exists(&self, _path: &Path) -> Result<bool, AppError> {
        Ok(false)
    }

    fn user_data_dirs(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    fn cli_config_dir(&self) -> Option<PathBuf> {
        None
    }
}
