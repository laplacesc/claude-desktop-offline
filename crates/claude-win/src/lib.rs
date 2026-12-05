pub mod elevation;
pub mod native;
pub mod protocol;

use claude_core::constants::APP_SERVICE_NAME;
use claude_core::downloader::AuthenticodeVerifier;
use claude_core::error::AppError;
use claude_core::msix::SignatureInfo;
use claude_core::platform::{
    DriveInfo, HostStatus, InstalledPackage, PlatformAdapter, ProcessRecord, ServiceStatus,
    ServicingStatus, SquirrelStatus,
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

/// Ensures Microsoft Edge WebView2 Runtime is available before launching the GUI.
#[cfg(windows)]
pub fn ensure_webview2_or_notify() -> bool {
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_VALUE_TYPE, RegCloseKey,
        RegOpenKeyExW, RegQueryValueExW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    use windows::core::{PCWSTR, w};

    fn has_webview2_key(root: HKEY, subkey: PCWSTR) -> bool {
        unsafe {
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(root, subkey, 0, KEY_READ, &mut hkey).is_err() {
                return false;
            }
            let mut ty = REG_VALUE_TYPE::default();
            let mut bytes = 0u32;
            let ok = RegQueryValueExW(hkey, w!("pv"), None, Some(&mut ty), None, Some(&mut bytes))
                .is_ok()
                && bytes > 2;
            let _ = RegCloseKey(hkey);
            ok
        }
    }

    let wow64 = w!(
        "SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
    );
    let native = w!(
        "SOFTWARE\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
    );

    let found = has_webview2_key(HKEY_LOCAL_MACHINE, wow64)
        || has_webview2_key(HKEY_LOCAL_MACHINE, native)
        || has_webview2_key(HKEY_CURRENT_USER, native);

    if !found {
        unsafe {
            MessageBoxW(
                None,
                w!(
                    "Microsoft Edge WebView2 Runtime is not installed on this Windows machine.\n\nPlease install the Evergreen WebView2 Runtime or run Claude-Offline.exe from a command prompt with CLI subcommands (status / download / install / uninstall)."
                ),
                w!("Claude Offline — WebView2 Runtime Missing"),
                MB_OK | MB_ICONERROR,
            );
        }
        return false;
    }
    true
}

#[cfg(not(windows))]
pub fn ensure_webview2_or_notify() -> bool {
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
        let _ = APP_SERVICE_NAME;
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

    fn uninstall_squirrel(&self) -> Result<bool, AppError> {
        Ok(false)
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
