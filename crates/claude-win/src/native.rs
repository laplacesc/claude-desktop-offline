#[cfg(windows)]
mod win_native {
    use claude_core::constants::{
        ANTHROPIC_ENV_VARS, APP_EXECUTION_ALIASES, APP_FAMILY_NAME, APP_PACKAGE_NAME,
        APP_SERVICE_NAME, SQUIRREL_UNINSTALL_TIMEOUT_SECS,
    };
    use claude_core::downloader::AuthenticodeVerifier;
    use claude_core::error::{AppError, extract_hresult};
    use claude_core::i18n::{MsgKey, msg};
    use claude_core::msix::SignatureInfo;
    use claude_core::platform::{
        DriveInfo, HostStatus, InstalledPackage, PlatformAdapter, ProcessRecord, ServiceStatus,
        ServicingStatus, SquirrelStatus, SquirrelUninstallOutcome,
    };
    use claude_core::portable::{PortableConfig, PortablePaths};
    use std::ffi::c_void;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU8, Ordering};
    use std::time::{Duration, Instant};
    use windows::ApplicationModel::Package;
    use windows::Foundation::{
        AsyncOperationProgressHandler, AsyncStatus, IAsyncOperationWithProgress, Uri,
    };
    use windows::Management::Deployment::{
        AddPackageOptions, DeploymentOptions, DeploymentProgress, DeploymentResult, PackageManager,
        PackageVolume,
    };
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_INVALID_PARAMETER, ERROR_NO_MORE_FILES, ERROR_SERVICE_DOES_NOT_EXIST,
        ERROR_SERVICE_MARKED_FOR_DELETE, GetLastError, HANDLE, HLOCAL, HWND, LPARAM, LocalFree,
        MAX_PATH, WPARAM,
    };
    use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows::Win32::Security::Cryptography::{
        CERT_QUERY_CONTENT_FLAG_PKCS7_SIGNED_EMBED, CERT_QUERY_FORMAT_FLAG_BINARY,
        CERT_QUERY_OBJECT_FILE, CERT_X500_NAME_STR, CMSG_SIGNER_INFO, CMSG_SIGNER_INFO_PARAM,
        CertCloseStore, CertFindCertificateInStore, CertFreeCertificateContext, CertNameToStrW,
        CryptMsgClose, CryptMsgGetParam, CryptQueryObject, HCERTSTORE, PKCS_7_ASN_ENCODING,
        X509_ASN_ENCODING,
    };
    use windows::Win32::Security::WinTrust::{
        WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO,
        WTD_CHOICE_FILE, WTD_REVOKE_WHOLECHAIN, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY,
        WTD_UI_NONE, WinVerifyTrust,
    };
    use windows::Win32::Security::{
        GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TOKEN_USER, TokenElevation, TokenUser,
    };
    use windows::Win32::Storage::FileSystem::{
        GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDriveStringsW, GetVolumeInformationW,
    };
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE, REG_DWORD,
        REG_VALUE_TYPE, RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW,
        RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    };
    use windows::Win32::System::Services::{
        CloseServiceHandle, ControlService, DeleteService, OpenSCManagerW, OpenServiceW,
        QueryServiceStatusEx, SC_MANAGER_ALL_ACCESS, SC_MANAGER_CONNECT, SC_STATUS_PROCESS_INFO,
        SERVICE_ALL_ACCESS, SERVICE_CONTROL_STOP, SERVICE_QUERY_STATUS, SERVICE_RUNNING,
        SERVICE_STATUS, SERVICE_STATUS_PROCESS, SERVICE_STOP, SERVICE_STOP_PENDING,
        SERVICE_STOPPED,
    };
    use windows::Win32::System::SystemInformation::{
        GetNativeSystemInfo, PROCESSOR_ARCHITECTURE_AMD64, PROCESSOR_ARCHITECTURE_ARM64,
        SYSTEM_INFO,
    };
    use windows::Win32::System::Threading::{
        CREATE_NO_WINDOW, GetCurrentProcess, OpenProcess, OpenProcessToken,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, QueryFullProcessImageNameW,
        TerminateProcess,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
    };
    use windows::core::{GUID, HSTRING, PCWSTR, PWSTR, w};
    use std::os::windows::process::CommandExt;

    pub struct WindowsPlatform;

    const DRIVE_FIXED: u32 = 3;

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn wide_buf_to_string(buf: &[u16]) -> String {
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
    }

    struct HandleGuard(HANDLE);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                unsafe {
                    let _ = CloseHandle(self.0);
                }
            }
        }
    }

    /// Joins the process MTA for WinRT calls. Never uninitializes: tearing down the
    /// apartment while another worker thread still uses WinRT fails with
    /// `0x80080008` (MTA shutting down), and blocking `.get()` requires MTA anyway.
    struct ComGuard;
    impl ComGuard {
        fn init() -> Self {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            Self
        }
    }

    pub fn query_current_process_identity() -> Result<(bool, String), AppError> {
        unsafe {
            let mut token = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)
                .map_err(|e| AppError::Other(format!("OpenProcessToken failed: {e}")))?;
            let _guard = HandleGuard(token);

            let mut elevation = TOKEN_ELEVATION::default();
            let mut ret_len = 0u32;
            GetTokenInformation(
                token,
                TokenElevation,
                Some(&mut elevation as *mut _ as *mut c_void),
                std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                &mut ret_len,
            )
            .map_err(|e| AppError::Other(format!("GetTokenInformation(Elevation) failed: {e}")))?;

            let mut user_len = 0u32;
            let _ = GetTokenInformation(token, TokenUser, None, 0, &mut user_len);
            let mut buf = vec![0u8; user_len as usize];
            GetTokenInformation(
                token,
                TokenUser,
                Some(buf.as_mut_ptr() as *mut c_void),
                user_len,
                &mut user_len,
            )
            .map_err(|e| AppError::Other(format!("GetTokenInformation(TokenUser) failed: {e}")))?;

            let token_user = &*(buf.as_ptr() as *const TOKEN_USER);
            let mut sid_pwstr = PWSTR::null();
            ConvertSidToStringSidW(token_user.User.Sid, &mut sid_pwstr)
                .map_err(|e| AppError::Other(format!("ConvertSidToStringSidW failed: {e}")))?;
            let sid_str = sid_pwstr.to_string().unwrap_or_default();
            let _ = LocalFree(HLOCAL(sid_pwstr.0 as *mut c_void));

            Ok((elevation.TokenIsElevated != 0, sid_str))
        }
    }

    unsafe fn read_reg_sz(hkey: HKEY, name: PCWSTR) -> Option<String> {
        let mut ty = REG_VALUE_TYPE::default();
        let mut bytes = 0u32;
        if RegQueryValueExW(hkey, name, None, Some(&mut ty), None, Some(&mut bytes)).is_err()
            || bytes == 0
        {
            return None;
        }
        let mut buf = vec![0u16; (bytes as usize).div_ceil(2)];
        if RegQueryValueExW(
            hkey,
            name,
            None,
            Some(&mut ty),
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut bytes),
        )
        .is_err()
        {
            return None;
        }
        Some(wide_buf_to_string(&buf))
    }

    fn reg_key_exists(root: HKEY, subkey: PCWSTR) -> bool {
        unsafe {
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(root, subkey, 0, KEY_READ, &mut hkey).is_ok() {
                let _ = RegCloseKey(hkey);
                true
            } else {
                false
            }
        }
    }

    fn reg_value_exists(root: HKEY, subkey: PCWSTR, value_name: PCWSTR) -> bool {
        unsafe {
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(root, subkey, 0, KEY_READ, &mut hkey).is_err() {
                return false;
            }
            let mut bytes = 0u32;
            let ok = RegQueryValueExW(hkey, value_name, None, None, None, Some(&mut bytes)).is_ok()
                && bytes > 0;
            let _ = RegCloseKey(hkey);
            ok
        }
    }

    fn read_os_build_and_caption() -> (u32, String) {
        unsafe {
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
                0,
                KEY_READ,
                &mut hkey,
            )
            .is_err()
            {
                return (0, "Windows".to_string());
            }
            let build_str = read_reg_sz(hkey, w!("CurrentBuildNumber")).unwrap_or_default();
            let product =
                read_reg_sz(hkey, w!("ProductName")).unwrap_or_else(|| "Windows".to_string());
            let _ = RegCloseKey(hkey);
            let build = build_str.trim().parse::<u32>().unwrap_or(0);
            (build, product)
        }
    }

    fn read_sideloading_enabled() -> bool {
        unsafe {
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                w!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\AppModelUnlock"),
                0,
                KEY_READ,
                &mut hkey,
            )
            .is_err()
            {
                return false;
            }
            let mut ty = REG_VALUE_TYPE::default();
            let mut val = 0u32;
            let mut size = std::mem::size_of::<u32>() as u32;
            let ok = RegQueryValueExW(
                hkey,
                w!("AllowAllTrustedApps"),
                None,
                Some(&mut ty),
                Some(&mut val as *mut u32 as *mut u8),
                Some(&mut size),
            )
            .is_ok()
                && ty == REG_DWORD
                && val == 1;
            let _ = RegCloseKey(hkey);
            ok
        }
    }

    fn detect_servicing_status() -> ServicingStatus {
        let mut reasons = Vec::new();
        if reg_key_exists(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Component Based Servicing\\RebootPending"),
        ) {
            reasons.push("ComponentBasedServicing\\RebootPending".to_string());
        }
        if reg_key_exists(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\WindowsUpdate\\Auto Update\\RebootRequired"),
        ) {
            reasons.push("WindowsUpdate\\RebootRequired".to_string());
        }
        ServicingStatus {
            pending_reboot: !reasons.is_empty(),
            reasons,
        }
    }

    fn native_arch() -> String {
        unsafe {
            let mut si = SYSTEM_INFO::default();
            GetNativeSystemInfo(&mut si);
            let arch = si.Anonymous.Anonymous.wProcessorArchitecture;
            if arch == PROCESSOR_ARCHITECTURE_AMD64 {
                "x64".to_string()
            } else if arch == PROCESSOR_ARCHITECTURE_ARM64 {
                "arm64".to_string()
            } else {
                "unknown".to_string()
            }
        }
    }

    fn query_drive_info_native(drive_root: &str) -> Result<DriveInfo, AppError> {
        let root_w = to_wide_null(drive_root);
        let drive_type = unsafe { GetDriveTypeW(PCWSTR(root_w.as_ptr())) };
        let is_fixed = drive_type == DRIVE_FIXED;

        let mut vol_name = [0u16; MAX_PATH as usize + 1];
        let mut fs_name = [0u16; MAX_PATH as usize + 1];
        unsafe {
            GetVolumeInformationW(
                PCWSTR(root_w.as_ptr()),
                Some(&mut vol_name),
                None,
                None,
                None,
                Some(&mut fs_name),
            )
            .map_err(|e| AppError::InvalidDrive {
                drive: drive_root.to_string(),
                reason: e.to_string(),
            })?;
        }

        let mut free_avail = 0u64;
        let mut total = 0u64;
        unsafe {
            GetDiskFreeSpaceExW(
                PCWSTR(root_w.as_ptr()),
                Some(&mut free_avail),
                Some(&mut total),
                None,
            )
            .map_err(|e| AppError::InvalidDrive {
                drive: drive_root.to_string(),
                reason: e.to_string(),
            })?;
        }

        Ok(DriveInfo {
            letter: drive_root
                .chars()
                .next()
                .unwrap_or('C')
                .to_ascii_uppercase()
                .to_string(),
            root: drive_root.to_string(),
            volume_name: wide_buf_to_string(&vol_name),
            file_system: wide_buf_to_string(&fs_name),
            is_fixed,
            free_bytes: free_avail,
            total_bytes: total,
        })
    }

    fn list_all_drives() -> Vec<DriveInfo> {
        let mut buf = [0u16; 512];
        let len = unsafe { GetLogicalDriveStringsW(Some(&mut buf)) } as usize;
        if len == 0 || len >= buf.len() {
            return Vec::new();
        }
        let mut drives = Vec::new();
        let mut start = 0usize;
        while start < len {
            let end = buf[start..len]
                .iter()
                .position(|&c| c == 0)
                .map(|p| start + p)
                .unwrap_or(len);
            if end == start {
                break;
            }
            let root = String::from_utf16_lossy(&buf[start..end]);
            if let Ok(info) = query_drive_info_native(&root) {
                if info.is_fixed {
                    drives.push(info);
                }
            }
            start = end + 1;
        }
        drives
    }

    fn extract_signer_subject(path: &Path) -> Option<String> {
        let path_w = to_wide_null(&path.to_string_lossy());
        unsafe {
            let mut h_store = HCERTSTORE::default();
            let mut h_msg: *mut c_void = std::ptr::null_mut();
            let ok = CryptQueryObject(
                CERT_QUERY_OBJECT_FILE,
                path_w.as_ptr() as *const c_void,
                CERT_QUERY_CONTENT_FLAG_PKCS7_SIGNED_EMBED,
                CERT_QUERY_FORMAT_FLAG_BINARY,
                0,
                None,
                None,
                None,
                Some(&mut h_store),
                Some(&mut h_msg),
                None,
            )
            .is_ok();
            if !ok || h_msg.is_null() || h_store.is_invalid() {
                if !h_msg.is_null() {
                    let _ = CryptMsgClose(Some(h_msg));
                }
                if !h_store.is_invalid() {
                    let _ = CertCloseStore(h_store, 0);
                }
                return None;
            }

            let mut signer_size = 0u32;
            let _ = CryptMsgGetParam(h_msg, CMSG_SIGNER_INFO_PARAM, 0, None, &mut signer_size);
            if signer_size == 0 {
                let _ = CryptMsgClose(Some(h_msg));
                let _ = CertCloseStore(h_store, 0);
                return None;
            }
            let mut signer_buf = vec![0u8; signer_size as usize];
            if CryptMsgGetParam(
                h_msg,
                CMSG_SIGNER_INFO_PARAM,
                0,
                Some(signer_buf.as_mut_ptr() as *mut c_void),
                &mut signer_size,
            )
            .is_err()
            {
                let _ = CryptMsgClose(Some(h_msg));
                let _ = CertCloseStore(h_store, 0);
                return None;
            }
            let signer_info = &*(signer_buf.as_ptr() as *const CMSG_SIGNER_INFO);
            let cert_info = windows::Win32::Security::Cryptography::CERT_INFO {
                Issuer: signer_info.Issuer,
                SerialNumber: signer_info.SerialNumber,
                ..Default::default()
            };
            let cert_ctx = CertFindCertificateInStore(
                h_store,
                X509_ASN_ENCODING | PKCS_7_ASN_ENCODING,
                0,
                windows::Win32::Security::Cryptography::CERT_FIND_SUBJECT_CERT,
                Some(&cert_info as *const _ as *const c_void),
                None,
            );
            let subject = if !cert_ctx.is_null() {
                let mut name_buf = [0u16; 1024];
                let n = CertNameToStrW(
                    X509_ASN_ENCODING,
                    &(*(*cert_ctx).pCertInfo).Subject,
                    CERT_X500_NAME_STR,
                    Some(&mut name_buf),
                );
                let _ = CertFreeCertificateContext(Some(cert_ctx));
                if n > 1 {
                    Some(wide_buf_to_string(&name_buf))
                } else {
                    None
                }
            } else {
                None
            };

            let _ = CryptMsgClose(Some(h_msg));
            let _ = CertCloseStore(h_store, 0);
            subject
        }
    }

    fn verify_authenticode_native(path: &Path) -> SignatureInfo {
        let path_w = to_wide_null(&path.to_string_lossy());
        let mut file_info = WINTRUST_FILE_INFO {
            cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
            pcwszFilePath: PCWSTR(path_w.as_ptr()),
            ..Default::default()
        };
        let mut data = WINTRUST_DATA {
            cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
            dwUIChoice: WTD_UI_NONE,
            fdwRevocationChecks: WTD_REVOKE_WHOLECHAIN,
            dwUnionChoice: WTD_CHOICE_FILE,
            Anonymous: WINTRUST_DATA_0 {
                pFile: &mut file_info,
            },
            dwStateAction: WTD_STATEACTION_VERIFY,
            ..Default::default()
        };
        let mut action: GUID = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let status = unsafe {
            WinVerifyTrust(
                HWND::default(),
                &mut action,
                &mut data as *mut _ as *mut c_void,
            )
        };
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        unsafe {
            let _ = WinVerifyTrust(
                HWND::default(),
                &mut action,
                &mut data as *mut _ as *mut c_void,
            );
        }

        let signer_subject = extract_signer_subject(path);
        if status == 0 {
            SignatureInfo {
                is_valid: true,
                status: "Valid".to_string(),
                signer_subject,
                detail: "Authenticode signature verified by WinVerifyTrust".to_string(),
            }
        } else {
            SignatureInfo {
                is_valid: false,
                status: format!("0x{:08X}", status as u32),
                signer_subject,
                detail: format!("WinVerifyTrust failed with status 0x{:08X}", status as u32),
            }
        }
    }
    /// Waits for a deployment operation, forwarding the percentages Windows reports.
    fn await_deployment(
        op: &IAsyncOperationWithProgress<DeploymentResult, DeploymentProgress>,
        fallback_label: &str,
        on_progress: &mut dyn FnMut(u8),
    ) -> Result<(), AppError> {
        // u8::MAX marks "no progress reported yet".
        let latest = Arc::new(AtomicU8::new(u8::MAX));
        let sink = Arc::clone(&latest);
        let handler = AsyncOperationProgressHandler::new(move |_, prog: &DeploymentProgress| {
            sink.store(prog.percentage.min(100) as u8, Ordering::Relaxed);
            Ok(())
        });
        let _ = op.SetProgress(&handler);
        let mut last_sent = u8::MAX;
        let mut forward_progress = |on_progress: &mut dyn FnMut(u8)| {
            let pct = latest.load(Ordering::Relaxed);
            if pct != u8::MAX && pct != last_sent {
                last_sent = pct;
                on_progress(pct);
            }
        };

        loop {
            match op.Status() {
                Ok(AsyncStatus::Completed) => {
                    if let Ok(res) = op.GetResults() {
                        if let Ok(ext) = res.ExtendedErrorCode() {
                            if ext.is_err() {
                                let hr = format!("0x{:08X}", ext.0 as u32);
                                let text = res
                                    .ErrorText()
                                    .map(|s| s.to_string_lossy())
                                    .unwrap_or_else(|_| format!("{fallback_label} failed"));
                                return Err(AppError::AppxDeployment {
                                    hresult: hr,
                                    detail: text,
                                });
                            }
                        }
                    }
                    forward_progress(on_progress);
                    if last_sent != 100 {
                        on_progress(100);
                    }
                    return Ok(());
                }
                Ok(AsyncStatus::Error) | Ok(AsyncStatus::Canceled) | Err(_) => {
                    let (hr, detail) = match op.GetResults() {
                        Ok(res) => {
                            let code = res
                                .ExtendedErrorCode()
                                .map(|h| format!("0x{:08X}", h.0 as u32))
                                .unwrap_or_else(|_| "0x80004005".to_string());
                            let text = res
                                .ErrorText()
                                .map(|s| s.to_string_lossy())
                                .unwrap_or_else(|_| format!("{fallback_label} failed"));
                            (code, text)
                        }
                        Err(e) => {
                            let msg = e.message().to_string();
                            let code = extract_hresult(&msg)
                                .unwrap_or_else(|| format!("0x{:08X}", e.code().0 as u32));
                            (code, msg)
                        }
                    };
                    return Err(AppError::AppxDeployment { hresult: hr, detail });
                }
                _ => {
                    forward_progress(on_progress);
                    std::thread::sleep(Duration::from_millis(80));
                }
            }
        }
    }

    /// Returns the package volume on `drive_root`, registering one when the drive has none yet.
    fn find_or_add_volume(pm: &PackageManager, drive_root: &str) -> Result<PackageVolume, AppError> {
        let want = drive_root.trim_end_matches(['\\', '/']).to_ascii_lowercase();
        let normalize = |s: windows::core::HSTRING| {
            s.to_string_lossy()
                .trim_end_matches(['\\', '/'])
                .to_ascii_lowercase()
        };
        if let Ok(vols) = pm.FindPackageVolumes() {
            for v in vols {
                let on_drive = v.MountPoint().map(normalize).is_ok_and(|mp| mp == want)
                    || v.PackageStorePath()
                        .map(normalize)
                        .is_ok_and(|p| p.starts_with(&format!("{want}\\")));
                if on_drive {
                    return Ok(v);
                }
            }
        }
        let invalid = |e: windows::core::Error| AppError::InvalidDrive {
            drive: drive_root.to_string(),
            reason: format!("Registering a package volume failed: {}", e.message()),
        };
        // AddPackageVolumeAsync rejects a trailing backslash ("D:\"), so pass "D:".
        pm.AddPackageVolumeAsync(&HSTRING::from(drive_root.trim_end_matches(['\\', '/'])))
            .and_then(|op| op.get())
            .map_err(invalid)
    }

    fn package_to_installed(pkg: &Package) -> Option<InstalledPackage> {
        let id = pkg.Id().ok()?;
        let name = id.Name().map(|s| s.to_string_lossy()).unwrap_or_default();
        let family_name = id
            .FamilyName()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default();
        let full_name = id
            .FullName()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default();
        let publisher = id
            .Publisher()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default();
        let architecture = id
            .Architecture()
            .map(|a| match a.0 {
                9 => "x64".to_string(),
                12 => "arm64".to_string(),
                0 => "x86".to_string(),
                11 => "neutral".to_string(),
                other => format!("arch({other})"),
            })
            .unwrap_or_default();
        let version = id
            .Version()
            .map(|v| format!("{}.{}.{}.{}", v.Major, v.Minor, v.Build, v.Revision))
            .unwrap_or_default();
        let install_location = pkg
            .InstalledLocation()
            .and_then(|f| f.Path())
            .map(|p| p.to_string_lossy())
            .ok();
        let status_ok = pkg.Status().and_then(|s| s.VerifyIsOK()).unwrap_or(true);
        Some(InstalledPackage {
            name,
            family_name,
            full_name,
            version,
            publisher,
            architecture,
            install_location,
            status_ok,
        })
    }

    /// Read-only provisioning check for non-elevated callers: `FindProvisionedPackages`
    /// needs Administrator rights, but `AppxAllUserStore\Applications` is world-readable and
    /// has one subkey per provisioned package full name (`Name_Version_Arch_Resource_PublisherId`).
    fn provisioned_in_all_user_store() -> bool {
        let (_, publisher_id) = APP_FAMILY_NAME
            .rsplit_once('_')
            .expect("APP_FAMILY_NAME is Name_PublisherId");
        let name_prefix = format!("{}_", APP_PACKAGE_NAME.to_ascii_lowercase());
        let publisher_suffix = format!("_{}", publisher_id.to_ascii_lowercase());
        let mut found = false;
        unsafe {
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                w!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Appx\\AppxAllUserStore\\Applications"),
                0,
                KEY_READ,
                &mut hkey,
            )
            .is_err()
            {
                return false;
            }
            let mut index = 0u32;
            loop {
                let mut name_buf = [0u16; 256];
                let mut name_len = name_buf.len() as u32;
                if RegEnumKeyExW(
                    hkey,
                    index,
                    PWSTR(name_buf.as_mut_ptr()),
                    &mut name_len,
                    None,
                    PWSTR::null(),
                    None,
                    None,
                )
                .is_err()
                {
                    break;
                }
                let key = String::from_utf16_lossy(&name_buf[..name_len as usize]).to_ascii_lowercase();
                if key.starts_with(&name_prefix) && key.ends_with(&publisher_suffix) {
                    found = true;
                    break;
                }
                index += 1;
            }
            let _ = RegCloseKey(hkey);
        }
        found
    }

    fn service_registry_exists(service_name: &str) -> bool {
        let subkey = format!("SYSTEM\\CurrentControlSet\\Services\\{service_name}");
        let subkey_w = to_wide_null(&subkey);
        reg_key_exists(HKEY_LOCAL_MACHINE, PCWSTR(subkey_w.as_ptr()))
    }

    fn remove_service_registry_key(service_name: &str) {
        let subkey = format!("SYSTEM\\CurrentControlSet\\Services\\{service_name}");
        let subkey_w = to_wide_null(&subkey);
        unsafe {
            let _ = RegDeleteTreeW(HKEY_LOCAL_MACHINE, PCWSTR(subkey_w.as_ptr()));
        }
    }

    impl AuthenticodeVerifier for WindowsPlatform {
        fn verify_file(&self, path: &Path) -> Result<SignatureInfo, AppError> {
            Ok(verify_authenticode_native(path))
        }
    }

    impl PlatformAdapter for WindowsPlatform {
        fn host_status(&self, paths: &PortablePaths) -> Result<HostStatus, AppError> {
            let (os_build, os_caption) = read_os_build_and_caption();
            let arch = native_arch();
            let (is_elevated, user_sid) =
                query_current_process_identity().unwrap_or((false, String::new()));
            let sideloading_enabled = read_sideloading_enabled();
            let drives = list_all_drives();
            let installed_packages = self.find_installed_packages().unwrap_or_default();
            let provisioned_present = !self
                .find_provisioned_packages()
                .unwrap_or_default()
                .is_empty();
            let service_status = self.query_service(APP_SERVICE_NAME).unwrap_or_default();
            let squirrel_status = self.detect_squirrel();
            let servicing_status = detect_servicing_status();
            let read_only_warning = paths.read_only_mode.then(|| {
                let lang = PortableConfig::load(&paths.config_path).language;
                msg(lang, MsgKey::ReadOnlyFallbackWarning).to_string()
            });

            Ok(HostStatus {
                os_build,
                os_caption,
                arch,
                is_elevated,
                user_sid,
                sideloading_enabled,
                drives,
                installed_packages,
                provisioned_present,
                service_status,
                squirrel_status,
                servicing_status,
                portable_paths: paths.clone(),
                read_only_warning,
            })
        }

        fn drive_info(&self, drive_root: &str) -> Result<DriveInfo, AppError> {
            query_drive_info_native(drive_root)
        }

        fn enable_sideloading(&self) -> Result<(), AppError> {
            unsafe {
                let mut hkey = HKEY::default();
                let mut disp = 0u32;
                RegCreateKeyExW(
                    HKEY_LOCAL_MACHINE,
                    w!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\AppModelUnlock"),
                    0,
                    None,
                    Default::default(),
                    KEY_WRITE,
                    None,
                    &mut hkey,
                    Some(&mut disp as *mut u32 as *mut _),
                )
                .ok()
                .map_err(|e| AppError::ElevationRequired {
                    reason: format!("Cannot open AppModelUnlock key: {e}"),
                })?;
                let val = 1u32;
                let res = RegSetValueExW(
                    hkey,
                    w!("AllowAllTrustedApps"),
                    0,
                    REG_DWORD,
                    Some(&val.to_le_bytes()),
                );
                let _ = RegCloseKey(hkey);
                res.ok().map_err(|e| AppError::ElevationRequired {
                    reason: format!("Cannot write AllowAllTrustedApps: {e}"),
                })?;
                Ok(())
            }
        }

        fn find_installed_packages(&self) -> Result<Vec<InstalledPackage>, AppError> {
            let _com = ComGuard::init();
            let pm = PackageManager::new()
                .map_err(|e| AppError::Other(format!("PackageManager::new failed: {e}")))?;
            let pkgs = pm
                .FindPackagesByUserSecurityIdPackageFamilyName(
                    &HSTRING::new(),
                    &HSTRING::from(APP_FAMILY_NAME),
                )
                .map_err(|e| {
                    AppError::Other(format!(
                        "FindPackagesByUserSecurityIdPackageFamilyName failed: {e}"
                    ))
                })?;
            Ok(pkgs.into_iter().filter_map(|p| package_to_installed(&p)).collect())
        }

        fn find_provisioned_packages(&self) -> Result<Vec<String>, AppError> {
            let _com = ComGuard::init();
            let pm = PackageManager::new()
                .map_err(|e| AppError::Other(format!("PackageManager::new failed: {e}")))?;
            let pkgs = match pm.FindProvisionedPackages() {
                Ok(p) => p,
                Err(_) => {
                    let is_elevated = matches!(query_current_process_identity(), Ok((true, _)));
                    let provisioned = !is_elevated && provisioned_in_all_user_store();
                    return Ok(if provisioned {
                        vec![APP_FAMILY_NAME.to_string()]
                    } else {
                        Vec::new()
                    });
                }
            };
            let mut out = Vec::new();
            for pkg in pkgs {
                let Ok(id) = pkg.Id() else { continue };
                let name = id.Name().map(|s| s.to_string_lossy()).unwrap_or_default();
                let family = id
                    .FamilyName()
                    .map(|s| s.to_string_lossy())
                    .unwrap_or_default();
                if name.eq_ignore_ascii_case(APP_PACKAGE_NAME)
                    || family.eq_ignore_ascii_case(APP_FAMILY_NAME)
                {
                    if !family.is_empty() {
                        out.push(family);
                    } else if !name.is_empty() {
                        out.push(name);
                    }
                }
            }
            Ok(out)
        }

        fn add_package(
            &self,
            msix_path: &Path,
            target_drive_root: Option<&str>,
            force_update_from_any_version: bool,
            on_progress: &mut dyn FnMut(u8),
        ) -> Result<(), AppError> {
            let _com = ComGuard::init();
            let pm = PackageManager::new()
                .map_err(|e| AppError::Other(format!("PackageManager::new failed: {e}")))?;
            let abs = std::fs::canonicalize(msix_path).unwrap_or_else(|_| msix_path.to_path_buf());
            let uri_str = abs.to_string_lossy().replace("\\\\?\\", "");
            let uri = Uri::CreateUri(&HSTRING::from(format!(
                "file:///{}",
                uri_str.replace('\\', "/")
            )))
            .map_err(|e| AppError::Other(format!("Uri::CreateUri failed: {e}")))?;

            let add_opts = AddPackageOptions::new()
                .map_err(|e| AppError::Other(format!("AddPackageOptions::new failed: {e}")))?;
            let _ = add_opts.SetForceAppShutdown(true);
            let _ = add_opts.SetForceTargetAppShutdown(true);
            if force_update_from_any_version {
                if let Err(e) = add_opts.SetForceUpdateFromAnyVersion(true) {
                    return Err(AppError::DowngradeUnsupported {
                        reason: format!("Host lacks ForceUpdateFromAnyVersion: {e}"),
                    });
                }
            }
            if let Some(drive_root) = target_drive_root {
                let vol = find_or_add_volume(&pm, drive_root)?;
                add_opts
                    .SetTargetVolume(&vol)
                    .map_err(|e| AppError::InvalidDrive {
                        drive: drive_root.to_string(),
                        reason: e.to_string(),
                    })?;
            }

            let op = pm.AddPackageByUriAsync(&uri, &add_opts).map_err(|e| {
                let msg = e.message().to_string();
                let hr = extract_hresult(&msg)
                    .unwrap_or_else(|| format!("0x{:08X}", e.code().0 as u32));
                AppError::AppxDeployment {
                    hresult: hr,
                    detail: msg,
                }
            })?;

            await_deployment(&op, "AddPackageByUriAsync", on_progress)
        }

        fn move_package_to_drive(
            &self,
            full_name: &str,
            drive_root: &str,
            on_progress: &mut dyn FnMut(u8),
        ) -> Result<(), AppError> {
            let _com = ComGuard::init();
            let pm = PackageManager::new()
                .map_err(|e| AppError::Other(format!("PackageManager::new failed: {e}")))?;
            let vol = find_or_add_volume(&pm, drive_root)?;
            let op = pm
                .MovePackageToVolumeAsync(
                    &HSTRING::from(full_name),
                    DeploymentOptions::ForceApplicationShutdown,
                    &vol,
                )
                .map_err(|e| {
                    let msg = e.message().to_string();
                    let hr = extract_hresult(&msg)
                        .unwrap_or_else(|| format!("0x{:08X}", e.code().0 as u32));
                    AppError::AppxDeployment {
                        hresult: hr,
                        detail: msg,
                    }
                })?;
            await_deployment(&op, "MovePackageToVolumeAsync", on_progress)
        }

        fn add_provisioned_package(&self, _msix_path: &Path) -> Result<(), AppError> {
            let _com = ComGuard::init();
            let pm = PackageManager::new()
                .map_err(|e| AppError::Other(format!("PackageManager::new failed: {e}")))?;
            let op = pm
                .ProvisionPackageForAllUsersAsync(&HSTRING::from(APP_FAMILY_NAME))
                .map_err(|e| {
                    let msg = e.message().to_string();
                    let hr = extract_hresult(&msg)
                        .unwrap_or_else(|| format!("0x{:08X}", e.code().0 as u32));
                    AppError::AppxDeployment {
                        hresult: hr,
                        detail: msg,
                    }
                })?;
            await_deployment(&op, "ProvisionPackageForAllUsersAsync", &mut |_| {})
        }

        fn remove_provisioned_package(&self, pkg_name: &str) -> Result<(), AppError> {
            let _com = ComGuard::init();
            let pm = PackageManager::new()
                .map_err(|e| AppError::Other(format!("PackageManager::new failed: {e}")))?;
            let op = pm
                .DeprovisionPackageForAllUsersAsync(&HSTRING::from(pkg_name))
                .map_err(|e| {
                    let msg = e.message().to_string();
                    let hr = extract_hresult(&msg)
                        .unwrap_or_else(|| format!("0x{:08X}", e.code().0 as u32));
                    AppError::AppxDeployment {
                        hresult: hr,
                        detail: msg,
                    }
                })?;
            await_deployment(&op, "DeprovisionPackageForAllUsersAsync", &mut |_| {})
        }

        fn remove_package(&self, full_name: &str) -> Result<(), AppError> {
            let _com = ComGuard::init();
            let pm = PackageManager::new()
                .map_err(|e| AppError::Other(format!("PackageManager::new failed: {e}")))?;
            let op = pm
                .RemovePackageAsync(&HSTRING::from(full_name))
                .map_err(|e| {
                    let msg = e.message().to_string();
                    let hr = extract_hresult(&msg)
                        .unwrap_or_else(|| format!("0x{:08X}", e.code().0 as u32));
                    AppError::AppxDeployment {
                        hresult: hr,
                        detail: msg,
                    }
                })?;
            await_deployment(&op, "RemovePackageAsync", &mut |_| {})
        }

        fn query_service(&self, service_name: &str) -> Result<ServiceStatus, AppError> {
            let svc_w = to_wide_null(service_name);
            let orphan_reg = service_registry_exists(service_name);
            unsafe {
                let scm = OpenSCManagerW(None, None, SC_MANAGER_CONNECT);
                let Ok(scm) = scm else {
                    return Ok(ServiceStatus {
                        exists: false,
                        state: "Unknown".to_string(),
                        query_code: GetLastError().0,
                        orphan_registry_present: orphan_reg,
                    });
                };
                let svc = OpenServiceW(scm, PCWSTR(svc_w.as_ptr()), SERVICE_QUERY_STATUS);
                let res = match svc {
                    Ok(h) => {
                        let mut ssp = SERVICE_STATUS_PROCESS::default();
                        let mut needed = 0u32;
                        let q = QueryServiceStatusEx(
                            h,
                            SC_STATUS_PROCESS_INFO,
                            Some(std::slice::from_raw_parts_mut(
                                &mut ssp as *mut _ as *mut u8,
                                std::mem::size_of::<SERVICE_STATUS_PROCESS>(),
                            )),
                            &mut needed,
                        );
                        let _ = CloseServiceHandle(h);
                        if q.is_ok() {
                            let state = match ssp.dwCurrentState {
                                SERVICE_RUNNING => "Running",
                                SERVICE_STOPPED => "Stopped",
                                SERVICE_STOP_PENDING => "StopPending",
                                _ => "Present",
                            };
                            ServiceStatus {
                                exists: true,
                                state: state.to_string(),
                                query_code: 0,
                                orphan_registry_present: orphan_reg,
                            }
                        } else {
                            let code = GetLastError().0;
                            ServiceStatus {
                                exists: code != ERROR_SERVICE_DOES_NOT_EXIST.0,
                                state: if code == ERROR_SERVICE_MARKED_FOR_DELETE.0 {
                                    "MarkedForDelete".to_string()
                                } else {
                                    "Unknown".to_string()
                                },
                                query_code: code,
                                orphan_registry_present: orphan_reg,
                            }
                        }
                    }
                    Err(_) => {
                        let code = GetLastError().0;
                        ServiceStatus {
                            exists: code != ERROR_SERVICE_DOES_NOT_EXIST.0,
                            state: if code == ERROR_SERVICE_DOES_NOT_EXIST.0 {
                                "Absent".to_string()
                            } else if code == ERROR_SERVICE_MARKED_FOR_DELETE.0 {
                                "MarkedForDelete".to_string()
                            } else {
                                "Error".to_string()
                            },
                            query_code: code,
                            orphan_registry_present: orphan_reg,
                        }
                    }
                };
                let _ = CloseServiceHandle(scm);
                Ok(res)
            }
        }

        fn stop_and_delete_service(&self, service_name: &str) -> Result<ServiceStatus, AppError> {
            let svc_w = to_wide_null(service_name);
            unsafe {
                if let Ok(scm) = OpenSCManagerW(None, None, SC_MANAGER_ALL_ACCESS) {
                    if let Ok(h) = OpenServiceW(scm, PCWSTR(svc_w.as_ptr()), SERVICE_ALL_ACCESS) {
                        let mut status = SERVICE_STATUS::default();
                        let _ = ControlService(h, SERVICE_CONTROL_STOP, &mut status);
                        for _ in 0..40 {
                            let mut ssp = SERVICE_STATUS_PROCESS::default();
                            let mut needed = 0u32;
                            if QueryServiceStatusEx(
                                h,
                                SC_STATUS_PROCESS_INFO,
                                Some(std::slice::from_raw_parts_mut(
                                    &mut ssp as *mut _ as *mut u8,
                                    std::mem::size_of::<SERVICE_STATUS_PROCESS>(),
                                )),
                                &mut needed,
                            )
                            .is_ok()
                                && ssp.dwCurrentState == SERVICE_STOPPED
                            {
                                break;
                            }
                            std::thread::sleep(Duration::from_millis(250));
                        }
                        let _ = DeleteService(h);
                        let _ = CloseServiceHandle(h);
                    }
                    let _ = CloseServiceHandle(scm);
                }
            }
            remove_service_registry_key(service_name);
            // SCM may report 1072 (marked for delete) briefly after DeleteService; poll until
            // it confirms absence (1060) or the deadline passes.
            let deadline = Instant::now() + Duration::from_secs(6);
            loop {
                let status = self.query_service(service_name)?;
                if status.query_code == ERROR_SERVICE_DOES_NOT_EXIST.0 || Instant::now() >= deadline {
                    return Ok(status);
                }
                std::thread::sleep(Duration::from_millis(300));
            }
        }

        fn list_processes(&self) -> Result<Vec<ProcessRecord>, AppError> {
            unsafe {
                let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)
                    .map_err(|e| AppError::Other(format!("CreateToolhelp32Snapshot failed: {e}")))?;
                let _guard = HandleGuard(snap);
                let mut entry = PROCESSENTRY32W {
                    dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                    ..Default::default()
                };
                let mut records = Vec::new();
                if Process32FirstW(snap, &mut entry).is_ok() {
                    loop {
                        let pid = entry.th32ProcessID;
                        let name = wide_buf_to_string(&entry.szExeFile);
                        let exe_path = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
                            .ok()
                            .and_then(|ph| {
                                let _pg = HandleGuard(ph);
                                let mut path_buf = [0u16; 1024];
                                let mut len = path_buf.len() as u32;
                                if QueryFullProcessImageNameW(
                                    ph,
                                    Default::default(),
                                    PWSTR(path_buf.as_mut_ptr()),
                                    &mut len,
                                )
                                .is_ok()
                                {
                                    Some(String::from_utf16_lossy(&path_buf[..len as usize]))
                                } else {
                                    None
                                }
                            });
                        records.push(ProcessRecord {
                            pid,
                            name,
                            exe_path,
                        });
                        if Process32NextW(snap, &mut entry).is_err() {
                            if GetLastError() == ERROR_NO_MORE_FILES {
                                break;
                            }
                            break;
                        }
                    }
                }
                Ok(records)
            }
        }

        fn terminate_process(&self, pid: u32) -> Result<(), AppError> {
            let svc_w = to_wide_null(APP_SERVICE_NAME);
            let stopped_via_scm = unsafe {
                let mut stopped = false;
                if let Ok(scm) = OpenSCManagerW(None, None, SC_MANAGER_CONNECT) {
                    if let Ok(h) = OpenServiceW(
                        scm,
                        PCWSTR(svc_w.as_ptr()),
                        SERVICE_QUERY_STATUS | SERVICE_STOP,
                    ) {
                        let mut ssp = SERVICE_STATUS_PROCESS::default();
                        let mut needed = 0u32;
                        let matched = QueryServiceStatusEx(
                            h,
                            SC_STATUS_PROCESS_INFO,
                            Some(std::slice::from_raw_parts_mut(
                                &mut ssp as *mut _ as *mut u8,
                                std::mem::size_of::<SERVICE_STATUS_PROCESS>(),
                            )),
                            &mut needed,
                        )
                        .is_ok()
                            && ssp.dwProcessId == pid
                            && ssp.dwProcessId != 0;
                        if matched {
                            let mut status = SERVICE_STATUS::default();
                            let _ = ControlService(h, SERVICE_CONTROL_STOP, &mut status);
                            for _ in 0..40 {
                                let mut cur = SERVICE_STATUS_PROCESS::default();
                                let mut n = 0u32;
                                if QueryServiceStatusEx(
                                    h,
                                    SC_STATUS_PROCESS_INFO,
                                    Some(std::slice::from_raw_parts_mut(
                                        &mut cur as *mut _ as *mut u8,
                                        std::mem::size_of::<SERVICE_STATUS_PROCESS>(),
                                    )),
                                    &mut n,
                                )
                                .is_ok()
                                    && (cur.dwCurrentState == SERVICE_STOPPED
                                        || cur.dwProcessId == 0)
                                {
                                    stopped = true;
                                    break;
                                }
                                std::thread::sleep(std::time::Duration::from_millis(250));
                            }
                        }
                        let _ = CloseServiceHandle(h);
                    }
                    let _ = CloseServiceHandle(scm);
                }
                stopped
            };
            if stopped_via_scm {
                return Ok(());
            }

            unsafe {
                let ph = match OpenProcess(PROCESS_TERMINATE, false, pid) {
                    Ok(h) => h,
                    Err(e) => {
                        if GetLastError() == ERROR_INVALID_PARAMETER {
                            return Ok(());
                        }
                        return Err(AppError::Other(format!("OpenProcess({pid}) failed: {e}")));
                    }
                };
                let _guard = HandleGuard(ph);
                TerminateProcess(ph, 1)
                    .map_err(|e| AppError::Other(format!("TerminateProcess({pid}) failed: {e}")))?;
            }
            Ok(())
        }

        fn clean_execution_aliases(&self, family_name: &str) -> Result<(), AppError> {
            let Ok(local_app) = std::env::var("LOCALAPPDATA") else {
                return Ok(());
            };
            let winapps = Path::new(&local_app).join("Microsoft").join("WindowsApps");
            for alias in APP_EXECUTION_ALIASES {
                let top = winapps.join(alias);
                if top.exists() {
                    let _ = std::fs::remove_file(&top);
                }
                let scoped = winapps.join(family_name).join(alias);
                if scoped.exists() {
                    let _ = std::fs::remove_file(&scoped);
                }
            }
            Ok(())
        }

        fn detect_squirrel(&self) -> SquirrelStatus {
            let Ok(local_app) = std::env::var("LOCALAPPDATA") else {
                return SquirrelStatus::default();
            };
            let app_dir = Path::new(&local_app).join("AnthropicClaude");
            let update_exe = app_dir.join("Update.exe");
            SquirrelStatus {
                installed: update_exe.is_file() || app_dir.is_dir(),
                update_exe: update_exe
                    .is_file()
                    .then(|| update_exe.to_string_lossy().to_string()),
                app_dir: app_dir
                    .is_dir()
                    .then(|| app_dir.to_string_lossy().to_string()),
            }
        }

        fn uninstall_squirrel(&self) -> Result<SquirrelUninstallOutcome, AppError> {
            let status = self.detect_squirrel();
            if !status.installed {
                return Ok(SquirrelUninstallOutcome::default());
            }
            let mut timed_out = false;
            if let Some(update_exe) = &status.update_exe {
                if let Ok(mut child) = Command::new(update_exe)
                    .args(["--uninstall", "-s"])
                    .creation_flags(CREATE_NO_WINDOW.0)
                    .spawn()
                {
                    let deadline = Instant::now() + Duration::from_secs(SQUIRREL_UNINSTALL_TIMEOUT_SECS);
                    loop {
                        match child.try_wait() {
                            Ok(Some(_)) | Err(_) => break,
                            Ok(None) if Instant::now() >= deadline => {
                                timed_out = true;
                                let _ = child.kill();
                                let _ = child.wait();
                                break;
                            }
                            Ok(None) => std::thread::sleep(Duration::from_millis(250)),
                        }
                    }
                }
            }
            if let Some(app_dir) = &status.app_dir {
                let p = Path::new(app_dir);
                if p.exists() {
                    let _ = std::fs::remove_dir_all(p);
                }
            }
            Ok(SquirrelUninstallOutcome {
                removed: true,
                timed_out,
            })
        }

        fn detect_anthropic_env_vars(&self) -> Vec<String> {
            let mut found = Vec::new();
            for var in ANTHROPIC_ENV_VARS {
                let var_w = to_wide_null(var);
                let in_user = reg_value_exists(HKEY_CURRENT_USER, w!("Environment"), PCWSTR(var_w.as_ptr()));
                let in_sys = reg_value_exists(
                    HKEY_LOCAL_MACHINE,
                    w!("SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Environment"),
                    PCWSTR(var_w.as_ptr()),
                );
                if in_user || in_sys {
                    found.push((*var).to_string());
                }
            }
            found
        }

        fn clean_anthropic_env_vars(&self) -> Result<Vec<String>, AppError> {
            let mut removed = Vec::new();
            for var in ANTHROPIC_ENV_VARS {
                let var_w = to_wide_null(var);
                let mut deleted = false;
                unsafe {
                    let mut hkey = HKEY::default();
                    if RegOpenKeyExW(HKEY_CURRENT_USER, w!("Environment"), 0, KEY_WRITE, &mut hkey).is_ok() {
                        if RegDeleteValueW(hkey, PCWSTR(var_w.as_ptr())).is_ok() {
                            deleted = true;
                        }
                        let _ = RegCloseKey(hkey);
                    }
                    if RegOpenKeyExW(
                        HKEY_LOCAL_MACHINE,
                        w!("SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Environment"),
                        0,
                        KEY_WRITE,
                        &mut hkey,
                    )
                    .is_ok()
                    {
                        if RegDeleteValueW(hkey, PCWSTR(var_w.as_ptr())).is_ok() {
                            deleted = true;
                        }
                        let _ = RegCloseKey(hkey);
                    }
                }
                if deleted {
                    removed.push((*var).to_string());
                }
            }
            if !removed.is_empty() {
                let env_w = to_wide_null("Environment");
                unsafe {
                    let _ = SendMessageTimeoutW(
                        HWND_BROADCAST,
                        WM_SETTINGCHANGE,
                        WPARAM(0),
                        LPARAM(env_w.as_ptr() as isize),
                        SMTO_ABORTIFHUNG,
                        1000,
                        None,
                    );
                }
            }
            Ok(removed)
        }

        fn remove_dir_if_exists(&self, path: &Path) -> Result<bool, AppError> {
            if path.exists() {
                std::fs::remove_dir_all(path)?;
                Ok(true)
            } else {
                Ok(false)
            }
        }

        fn user_data_dirs(&self) -> Vec<PathBuf> {
            let mut dirs = Vec::new();
            if let Ok(appdata) = std::env::var("APPDATA") {
                dirs.push(PathBuf::from(appdata).join("Claude"));
            }
            if let Ok(local) = std::env::var("LOCALAPPDATA") {
                let l = PathBuf::from(&local);
                dirs.push(l.join("Claude"));
                dirs.push(l.join("Claude-3p"));
                dirs.push(l.join("Claude-Data"));
                dirs.push(l.join("Programs").join("Claude"));
                dirs.push(l.join("AnthropicClaude"));
                let packages = l.join("Packages");
                if let Ok(rd) = std::fs::read_dir(&packages) {
                    for entry in rd.flatten() {
                        let name = entry.file_name().to_string_lossy().to_string();
                        if name.starts_with("Claude_") || name.starts_with("AnthropicPBC.Claude_") {
                            dirs.push(entry.path());
                        }
                    }
                }
            }
            if let Ok(pd) = std::env::var("ProgramData") {
                dirs.push(PathBuf::from(pd).join("Claude"));
            }
            dirs
        }

        fn cli_config_dir(&self) -> Option<PathBuf> {
            std::env::var("USERPROFILE")
                .ok()
                .map(|home| PathBuf::from(home).join(".claude"))
        }
    }
}

#[cfg(windows)]
pub use win_native::{WindowsPlatform, query_current_process_identity};
