use claude_core::constants::{
    APP_FAMILY_NAME, APP_PACKAGE_NAME, APP_PUBLISHER, APP_SERVICE_NAME, REQUIRED_FREE_BYTES,
};
use claude_core::downloader::{
    AuthenticodeVerifier, DownloadSourceOverrides, download_official_package,
    extract_version_from_url, parse_hex_md5_etag,
};
use claude_core::error::{AppError, extract_hresult};
use claude_core::i18n::{Language, MsgKey, msg};
use claude_core::msix::{
    SignatureInfo, discover_local_msix, dns_equivalent_for_anthropic, matches_pinned_anthropic_ev,
    parse_appx_manifest_xml, parse_x500_rdns, verify_package_contract,
};
use claude_core::platform::{
    DriveInfo, HostStatus, InstallRequest, InstalledPackage, PlatformAdapter, ProcessRecord,
    ServiceStatus, ServicingStatus, SquirrelStatus, SquirrelUninstallOutcome, UninstallRequest,
    build_uninstall_inventory, check_free_space, execute_install_with_min_size, execute_uninstall,
    is_app_owned_process,
};
use claude_core::portable::{PortableConfig, PortablePaths, RunLogger};
use md5::{Digest, Md5};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use zip::write::SimpleFileOptions;

const SAMPLE_MANIFEST_X64: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
         xmlns:uap5="http://schemas.microsoft.com/appx/manifest/uap/windows10/5"
         xmlns:desktop6="http://schemas.microsoft.com/appx/manifest/desktop/windows10/6">
  <Identity Name="Claude"
            ProcessorArchitecture="x64"
            Publisher="CN=&quot;Anthropic, PBC&quot;, O=&quot;Anthropic, PBC&quot;, L=San Francisco, S=California, C=US, SERIALNUMBER=4860621, OID.2.5.4.15=Private Organization, OID.1.3.6.1.4.1.311.60.2.1.2=Delaware, OID.1.3.6.1.4.1.311.60.2.1.3=US"
            Version="18.35363.2.0" />
  <Properties>
    <DisplayName>Claude</DisplayName>
  </Properties>
  <Applications>
    <Application Id="Claude" Executable="app\Claude.exe">
      <Extensions>
        <uap5:Extension Category="windows.appExecutionAlias">
          <uap5:AppExecutionAlias><uap5:ExecutionAlias Alias="claude-desktop.exe" /></uap5:AppExecutionAlias>
        </uap5:Extension>
        <desktop6:Extension Category="windows.service">
          <desktop6:Service Name="CoworkVMService" Executable="app\resources\cowork-svc.exe" />
        </desktop6:Extension>
      </Extensions>
    </Application>
  </Applications>
</Package>"#;

fn build_test_msix(path: &Path, manifest_xml: &str, pad_bytes: usize) {
    let file = fs::File::create(path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip.start_file("AppxManifest.xml", opts).unwrap();
    zip.write_all(manifest_xml.as_bytes()).unwrap();
    if pad_bytes > 0 {
        zip.start_file("payload.bin", opts).unwrap();
        let buf = vec![0x42u8; pad_bytes];
        zip.write_all(&buf).unwrap();
    }
    zip.finish().unwrap();
}

#[derive(Default)]
struct MockState {
    os_build: u32,
    arch: String,
    is_elevated: bool,
    sideloading_enabled: bool,
    drives: Vec<DriveInfo>,
    installed: Vec<InstalledPackage>,
    provisioned: Vec<String>,
    service: ServiceStatus,
    squirrel: SquirrelStatus,
    servicing: ServicingStatus,
    processes: Vec<ProcessRecord>,
    env_vars: Vec<String>,
    sig_valid: bool,
    sig_subject: Option<String>,
    calls: Vec<String>,
    fail_downgrade_api: bool,
    fail_provision: bool,
    keep_pkg_after_remove: bool,
    service_stays_1072: bool,
    squirrel_times_out: bool,
}

struct MockPlatform {
    state: Arc<Mutex<MockState>>,
    user_data_dirs: Vec<PathBuf>,
    cli_dir: Option<PathBuf>,
}

impl MockPlatform {
    fn new(state: MockState) -> Self {
        Self {
            state: Arc::new(Mutex::new(state)),
            user_data_dirs: Vec::new(),
            cli_dir: None,
        }
    }
}

impl AuthenticodeVerifier for MockPlatform {
    fn verify_file(&self, path: &Path) -> Result<SignatureInfo, AppError> {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        if ext != "msix" && ext != "msixbundle" {
            return Ok(SignatureInfo {
                is_valid: false,
                status: "0x800B0003".to_string(),
                signer_subject: None,
                detail: "WinVerifyTrust failed with status 0x800B0003 (requires .msix/.msixbundle)".to_string(),
            });
        }
        let s = self.state.lock().unwrap();
        Ok(SignatureInfo {
            is_valid: s.sig_valid,
            status: if s.sig_valid { "Valid" } else { "Invalid" }.to_string(),
            signer_subject: s.sig_subject.clone(),
            detail: "mock".to_string(),
        })
    }
}

impl PlatformAdapter for MockPlatform {
    fn host_status(&self, paths: &PortablePaths) -> Result<HostStatus, AppError> {
        let s = self.state.lock().unwrap();
        Ok(HostStatus {
            os_build: s.os_build,
            os_caption: "Windows 11".to_string(),
            arch: s.arch.clone(),
            is_elevated: s.is_elevated,
            user_sid: "S-1-5-21-1000".to_string(),
            sideloading_enabled: s.sideloading_enabled,
            drives: s.drives.clone(),
            installed_packages: s.installed.clone(),
            provisioned_present: !s.provisioned.is_empty(),
            service_status: s.service.clone(),
            squirrel_status: s.squirrel.clone(),
            servicing_status: s.servicing.clone(),
            portable_paths: paths.clone(),
            read_only_warning: None,
        })
    }

    fn drive_info(&self, drive_root: &str) -> Result<DriveInfo, AppError> {
        let s = self.state.lock().unwrap();
        s.drives
            .iter()
            .find(|d| d.root.eq_ignore_ascii_case(drive_root))
            .cloned()
            .ok_or_else(|| AppError::InvalidDrive {
                drive: drive_root.to_string(),
                reason: "Drive not found".to_string(),
            })
    }

    fn enable_sideloading(&self) -> Result<(), AppError> {
        let mut s = self.state.lock().unwrap();
        s.calls.push("enable_sideloading".to_string());
        s.sideloading_enabled = true;
        Ok(())
    }

    fn find_installed_packages(&self) -> Result<Vec<InstalledPackage>, AppError> {
        Ok(self.state.lock().unwrap().installed.clone())
    }

    fn find_provisioned_packages(&self) -> Result<Vec<String>, AppError> {
        Ok(self.state.lock().unwrap().provisioned.clone())
    }

    fn add_package(
        &self,
        msix_path: &Path,
        target_drive_root: Option<&str>,
        force_update_from_any_version: bool,
        on_progress: &mut dyn FnMut(u8),
    ) -> Result<(), AppError> {
        let mut s = self.state.lock().unwrap();
        s.calls.push(format!(
            "add_package(drive={target_drive_root:?},force_any={force_update_from_any_version})"
        ));
        if force_update_from_any_version && s.fail_downgrade_api {
            return Err(AppError::DowngradeUnsupported {
                reason: "Host lacks ForceUpdateFromAnyVersion".to_string(),
            });
        }
        on_progress(50);
        let manifest = claude_core::msix::read_msix_manifest(msix_path)?;
        let drive = target_drive_root.unwrap_or("C:\\");
        s.installed = vec![InstalledPackage {
            name: manifest.name,
            family_name: APP_FAMILY_NAME.to_string(),
            full_name: format!("Claude_{}_x64__pzs8sxrjxfjjc", manifest.version),
            version: manifest.version,
            publisher: manifest.publisher,
            architecture: manifest.architecture,
            install_location: Some(format!("{drive}Program Files\\WindowsApps\\Claude")),
            status_ok: true,
        }];
        on_progress(100);
        Ok(())
    }

    fn move_package_to_drive(
        &self,
        full_name: &str,
        drive_root: &str,
        on_progress: &mut dyn FnMut(u8),
    ) -> Result<(), AppError> {
        let mut s = self.state.lock().unwrap();
        s.calls.push(format!("move_package({full_name} -> {drive_root})"));
        on_progress(100);
        if let Some(pkg) = s.installed.first_mut() {
            pkg.install_location = Some(format!("{drive_root}WpSystem\\WindowsApps\\Claude"));
        }
        Ok(())
    }

    fn add_provisioned_package(&self, _msix_path: &Path) -> Result<(), AppError> {
        let mut s = self.state.lock().unwrap();
        s.calls.push("add_provisioned_package".to_string());
        if s.fail_provision {
            return Err(AppError::Other("Provision error".to_string()));
        }
        s.provisioned = vec![APP_FAMILY_NAME.to_string()];
        Ok(())
    }

    fn remove_provisioned_package(&self, pkg_name: &str) -> Result<(), AppError> {
        let mut s = self.state.lock().unwrap();
        s.calls.push(format!("remove_provisioned({pkg_name})"));
        s.provisioned.clear();
        Ok(())
    }

    fn remove_package(&self, full_name: &str) -> Result<(), AppError> {
        let mut s = self.state.lock().unwrap();
        s.calls.push(format!("remove_package({full_name})"));
        if !s.keep_pkg_after_remove {
            s.installed.clear();
        }
        Ok(())
    }

    fn query_service(&self, service_name: &str) -> Result<ServiceStatus, AppError> {
        let s = self.state.lock().unwrap();
        let _ = service_name;
        Ok(s.service.clone())
    }

    fn stop_and_delete_service(&self, service_name: &str) -> Result<ServiceStatus, AppError> {
        let mut s = self.state.lock().unwrap();
        s.calls.push(format!("stop_and_delete_service({service_name})"));
        if s.service_stays_1072 {
            s.service = ServiceStatus {
                exists: true,
                state: "MarkedForDelete".to_string(),
                query_code: 1072,
                orphan_registry_present: true,
            };
        } else {
            s.service = ServiceStatus {
                exists: false,
                state: "Absent".to_string(),
                query_code: 1060,
                orphan_registry_present: false,
            };
        }
        Ok(s.service.clone())
    }

    fn list_processes(&self) -> Result<Vec<ProcessRecord>, AppError> {
        Ok(self.state.lock().unwrap().processes.clone())
    }

    fn terminate_process(&self, pid: u32) -> Result<(), AppError> {
        let mut s = self.state.lock().unwrap();
        s.calls.push(format!("terminate_process({pid})"));
        s.processes.retain(|p| p.pid != pid);
        Ok(())
    }

    fn clean_execution_aliases(&self, family_name: &str) -> Result<(), AppError> {
        self.state
            .lock()
            .unwrap()
            .calls
            .push(format!("clean_execution_aliases({family_name})"));
        Ok(())
    }

    fn detect_squirrel(&self) -> SquirrelStatus {
        self.state.lock().unwrap().squirrel.clone()
    }

    fn uninstall_squirrel(&self) -> Result<SquirrelUninstallOutcome, AppError> {
        let mut s = self.state.lock().unwrap();
        s.calls.push("uninstall_squirrel".to_string());
        s.squirrel.installed = false;
        Ok(SquirrelUninstallOutcome {
            removed: true,
            timed_out: s.squirrel_times_out,
        })
    }

    fn detect_anthropic_env_vars(&self) -> Vec<String> {
        self.state.lock().unwrap().env_vars.clone()
    }

    fn clean_anthropic_env_vars(&self) -> Result<Vec<String>, AppError> {
        let mut s = self.state.lock().unwrap();
        s.calls.push("clean_anthropic_env_vars".to_string());
        let removed = std::mem::take(&mut s.env_vars);
        Ok(removed)
    }

    fn remove_dir_if_exists(&self, path: &Path) -> Result<bool, AppError> {
        self.state
            .lock()
            .unwrap()
            .calls
            .push(format!("remove_dir({})", path.display()));
        if path.exists() {
            fs::remove_dir_all(path)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    fn user_data_dirs(&self) -> Vec<PathBuf> {
        self.user_data_dirs.clone()
    }

    fn cli_config_dir(&self) -> Option<PathBuf> {
        self.cli_dir.clone()
    }
}

fn base_mock_state() -> MockState {
    MockState {
        os_build: 22631,
        arch: "x64".to_string(),
        is_elevated: true,
        sideloading_enabled: false,
        drives: vec![
            DriveInfo {
                letter: "C".to_string(),
                root: "C:\\".to_string(),
                volume_name: "System".to_string(),
                file_system: "NTFS".to_string(),
                is_fixed: true,
                free_bytes: 20 * 1024 * 1024 * 1024,
                total_bytes: 100 * 1024 * 1024 * 1024,
            },
            DriveInfo {
                letter: "D".to_string(),
                root: "D:\\".to_string(),
                volume_name: "Data".to_string(),
                file_system: "NTFS".to_string(),
                is_fixed: true,
                free_bytes: 50 * 1024 * 1024 * 1024,
                total_bytes: 200 * 1024 * 1024 * 1024,
            },
        ],
        sig_valid: true,
        sig_subject: Some(
            "jurisdictionCountryName=US, jurisdictionStateOrProvinceName=Delaware, businessCategory=Private Organization, serialNumber=4860621, C=US, ST=California, L=San Francisco, O=Anthropic, PBC, CN=Anthropic, PBC".to_string(),
        ),
        ..Default::default()
    }
}

#[test]
fn x500_rdn_normalization_matches_reordered_ev_cert() {
    let cert_subject = r#"OID.1.3.6.1.4.1.311.60.2.1.3=US, OID.1.3.6.1.4.1.311.60.2.1.2=Delaware, OID.2.5.4.15=Private Organization, SERIALNUMBER=4860621, C=US, ST=California, L=San Francisco, O="Anthropic, PBC", CN="Anthropic, PBC""#;
    let parsed = parse_x500_rdns(cert_subject);
    assert_eq!(parsed.get("CN").map(String::as_str), Some("Anthropic, PBC"));
    assert_eq!(parsed.get("S").map(String::as_str), Some("California"));
    assert!(matches_pinned_anthropic_ev(cert_subject));
    assert!(dns_equivalent_for_anthropic(APP_PUBLISHER, cert_subject));

    // Reject a valid EV cert issued to someone else
    let fake_signer = r#"CN="Evil Corp", O="Evil Corp", SERIALNUMBER=999999, C=US"#;
    assert!(!matches_pinned_anthropic_ev(fake_signer));
    assert!(!dns_equivalent_for_anthropic(APP_PUBLISHER, fake_signer));
}

#[test]
fn manifest_parser_and_pkg_discovery_priority() {
    let manifest = parse_appx_manifest_xml(SAMPLE_MANIFEST_X64).unwrap();
    assert_eq!(manifest.name, APP_PACKAGE_NAME);
    assert_eq!(manifest.version, "18.35363.2.0");
    assert_eq!(manifest.architecture, "x64");
    assert!(manifest.requires_service_elevation);
    assert_eq!(manifest.service_names, vec![APP_SERVICE_NAME]);
    assert_eq!(manifest.execution_aliases, vec!["claude-desktop.exe"]);

    let sig = SignatureInfo {
        is_valid: true,
        status: "Valid".to_string(),
        signer_subject: Some(APP_PUBLISHER.to_string()),
        detail: "ok".to_string(),
    };
    verify_package_contract(&manifest, &sig, "x64").unwrap();
    assert!(matches!(
        verify_package_contract(&manifest, &sig, "arm64"),
        Err(AppError::ArchitectureMismatch { .. })
    ));

    let tmp = TempDir::new().unwrap();
    let pkg_dir = tmp.path().join("pkg");
    fs::create_dir_all(&pkg_dir).unwrap();
    let other = pkg_dir.join("custom.msix");
    let legacy = pkg_dir.join("Claude.msix");
    let arch_specific = pkg_dir.join("Claude-x64.msix");

    fs::write(&other, b"1").unwrap();
    assert_eq!(discover_local_msix(&pkg_dir, "x64").unwrap(), other);
    fs::write(&legacy, b"2").unwrap();
    assert_eq!(discover_local_msix(&pkg_dir, "x64").unwrap(), legacy);
    fs::write(&arch_specific, b"3").unwrap();
    assert_eq!(discover_local_msix(&pkg_dir, "x64").unwrap(), arch_specific);
}

#[test]
fn disk_space_threshold_rejects_2_96_gib() {
    let almost_3g = DriveInfo {
        letter: "C".to_string(),
        root: "C:\\".to_string(),
        volume_name: "Sys".to_string(),
        file_system: "NTFS".to_string(),
        is_fixed: true,
        free_bytes: REQUIRED_FREE_BYTES - 40 * 1024 * 1024, // ~2.96 GiB
        total_bytes: 100 * 1024 * 1024 * 1024,
    };
    assert!(matches!(
        check_free_space(&almost_3g),
        Err(AppError::InsufficientDiskSpace { .. })
    ));

    let fat32 = DriveInfo {
        file_system: "FAT32".to_string(),
        free_bytes: REQUIRED_FREE_BYTES * 4,
        ..almost_3g
    };
    assert!(matches!(
        check_free_space(&fat32),
        Err(AppError::InvalidDrive { .. })
    ));
}

#[test]
fn portable_readonly_fallback_and_logger_integrity() {
    let tmp = TempDir::new().unwrap();
    // On Windows NTFS, FILE_ATTRIBUTE_READONLY on a directory does not block file creation,
    // so use a regular file path to deterministically fail the directory write probe cross-platform.
    let ro_exe_dir = tmp.path().join("ro_unwritable");
    fs::write(&ro_exe_dir, b"not-a-directory").unwrap();

    let temp_base = tmp.path().join("temp");
    fs::create_dir_all(&temp_base).unwrap();
    let paths = PortablePaths::resolve_from(&ro_exe_dir, &temp_base);
    assert!(paths.read_only_mode);
    assert_eq!(paths.pkg_dir, ro_exe_dir.join("pkg"));
    assert!(paths.log_dir.starts_with(&temp_base));

    // Logger returns None when target log path is occupied by a regular file
    let bad_log_path = tmp.path().join("blocked_log");
    fs::write(&bad_log_path, b"occupied").unwrap();
    assert!(RunLogger::try_create(&bad_log_path, "test").is_none());

    // Config persistence roundtrip
    let cfg_path = tmp.path().join("config.json");
    let cfg = PortableConfig {
        language: Language::EnUs,
        theme: claude_core::i18n::ThemeMode::Dark,
        last_drive: Some("D:\\".to_string()),
    };
    cfg.save(&cfg_path).unwrap();
    assert_eq!(PortableConfig::load(&cfg_path), cfg);
}

#[test]
fn install_prechecks_downgrade_and_provision_fallback() {
    let tmp = TempDir::new().unwrap();
    let pkg_dir = tmp.path().join("pkg");
    fs::create_dir_all(&pkg_dir).unwrap();
    let msix = pkg_dir.join("Claude-x64.msix");
    build_test_msix(&msix, SAMPLE_MANIFEST_X64, 4096);
    let paths = PortablePaths::resolve_from(tmp.path(), tmp.path());

    // 1. Servicing pending reboot blocks install
    let mut state = base_mock_state();
    state.servicing.pending_reboot = true;
    state.servicing.reasons.push("ComponentBasedServicing".to_string());
    let adapter = MockPlatform::new(state);
    let err = execute_install_with_min_size(
        &adapter,
        &paths,
        &InstallRequest {
            package_path: None,
            drive: None,
            force: false,
            skip_provision: false,
            allow_downgrade: false,
            lang: Language::EnUs,
        },
        1024,
        &mut |_| {},
    )
    .unwrap_err();
    assert!(matches!(err, AppError::PendingRebootRequired { .. }));

    // 2. Non-elevated blocked with 0x80073D28 when manifest declares CoworkVMService
    let mut state = base_mock_state();
    state.is_elevated = false;
    let adapter = MockPlatform::new(state);
    let err = execute_install_with_min_size(
        &adapter,
        &paths,
        &InstallRequest {
            package_path: None,
            drive: None,
            force: false,
            skip_provision: false,
            allow_downgrade: false,
            lang: Language::EnUs,
        },
        1024,
        &mut |_| {},
    )
    .unwrap_err();
    assert!(matches!(err, AppError::ServicePrivilegeRequired));

    // 3. Downgrade unsupported refuses in-place downgrade without uninstalling existing version
    let mut state = base_mock_state();
    state.fail_downgrade_api = true;
    state.installed.push(InstalledPackage {
        name: APP_PACKAGE_NAME.to_string(),
        family_name: APP_FAMILY_NAME.to_string(),
        full_name: "Claude_19.0.0.0_x64__pzs8sxrjxfjjc".to_string(),
        version: "19.0.0.0".to_string(),
        publisher: APP_PUBLISHER.to_string(),
        architecture: "x64".to_string(),
        install_location: Some("C:\\Program Files\\WindowsApps\\Claude".to_string()),
        status_ok: true,
    });
    let adapter = MockPlatform::new(state);
    let err = execute_install_with_min_size(
        &adapter,
        &paths,
        &InstallRequest {
            package_path: None,
            drive: None,
            force: false,
            skip_provision: false,
            allow_downgrade: true,
            lang: Language::EnUs,
        },
        1024,
        &mut |_| {},
    )
    .unwrap_err();
    assert!(matches!(err, AppError::DowngradeUnsupported { .. }));
    assert_eq!(adapter.find_installed_packages().unwrap()[0].version, "19.0.0.0");

    // 4. Fresh install succeeds even if license-less machine provisioning fails (non-fatal warning)
    let mut state = base_mock_state();
    state.fail_provision = true;
    let adapter = MockPlatform::new(state);
    let res = execute_install_with_min_size(
        &adapter,
        &paths,
        &InstallRequest {
            package_path: None,
            drive: None,
            force: false,
            skip_provision: false,
            allow_downgrade: false,
            lang: Language::ZhCn,
        },
        1024,
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(res.action, "fresh_install");
    assert_eq!(res.installed_version, "18.35363.2.0");
    assert!(!res.provisioned);
    assert!(res.warning.is_some());
}

#[test]
fn uninstall_process_ownership_squirrel_1060_and_opt_in_boundaries() {
    let tmp = TempDir::new().unwrap();
    let paths = PortablePaths::resolve_from(tmp.path(), tmp.path());
    let data_dir = tmp.path().join("AppDataClaude");
    let cli_dir = tmp.path().join("dot_claude");
    fs::create_dir_all(&data_dir).unwrap();
    fs::create_dir_all(&cli_dir).unwrap();

    let mut state = base_mock_state();
    state.installed.push(InstalledPackage {
        name: APP_PACKAGE_NAME.to_string(),
        family_name: APP_FAMILY_NAME.to_string(),
        full_name: "Claude_18.35363.2.0_x64__pzs8sxrjxfjjc".to_string(),
        version: "18.35363.2.0".to_string(),
        publisher: APP_PUBLISHER.to_string(),
        architecture: "x64".to_string(),
        install_location: Some("C:\\Program Files\\WindowsApps\\Claude_18.35363.2.0_x64__pzs8sxrjxfjjc".to_string()),
        status_ok: true,
    });
    state.provisioned.push(APP_FAMILY_NAME.to_string());
    state.service = ServiceStatus {
        exists: true,
        state: "Running".to_string(),
        query_code: 0,
        orphan_registry_present: false,
    };
    state.squirrel = SquirrelStatus {
        installed: true,
        update_exe: Some("C:\\Users\\test\\AppData\\Local\\AnthropicClaude\\Update.exe".to_string()),
        app_dir: Some("C:\\Users\\test\\AppData\\Local\\AnthropicClaude".to_string()),
    };
    // Hung Update.exe: the uninstall must still finish and record a warning.
    state.squirrel_times_out = true;
    state.env_vars = vec!["ANTHROPIC_API_KEY".to_string()];
    state.processes = vec![
        ProcessRecord {
            pid: 101,
            name: "Claude.exe".to_string(),
            exe_path: Some("C:\\Program Files\\WindowsApps\\Claude_18.35363.2.0_x64__pzs8sxrjxfjjc\\app\\Claude.exe".to_string()),
        },
        ProcessRecord {
            pid: 202,
            name: "claude-code-helper.exe".to_string(),
            exe_path: Some("C:\\Users\\test\\.local\\bin\\claude-code-helper.exe".to_string()),
        },
    ];

    assert!(is_app_owned_process(
        &state.processes[0],
        &["C:\\Program Files\\WindowsApps\\Claude_18.35363.2.0_x64__pzs8sxrjxfjjc".to_string()]
    ));
    assert!(!is_app_owned_process(
        &state.processes[1],
        &["C:\\Program Files\\WindowsApps\\Claude_18.35363.2.0_x64__pzs8sxrjxfjjc".to_string()]
    ));

    let mut adapter = MockPlatform::new(state);
    adapter.user_data_dirs = vec![data_dir.clone()];
    adapter.cli_dir = Some(cli_dir.clone());

    let inv = build_uninstall_inventory(&adapter).unwrap();
    assert_eq!(inv.running_owned_pids, vec![101]);

    // Default uninstall preserves user data, ~/.claude, ANTHROPIC_*, and firewall
    let res = execute_uninstall(
        &adapter,
        &paths,
        &UninstallRequest {
            force: true,
            remove_user_data: false,
            remove_cli_config: false,
            clean_env_vars: false,
            clean_firewall: true,
            lang: Language::EnUs,
        },
        &mut |_| {},
    )
    .unwrap();

    assert_eq!(res.terminated_pids, vec![101]);
    assert!(res.removed_squirrel);
    let log = fs::read_to_string(res.log_path.as_deref().expect("uninstall log")).unwrap();
    assert!(log.contains("[WARN] Legacy Squirrel Update.exe --uninstall did not exit in time"));
    assert!(res.service_absent_verified);
    assert_eq!(res.service_query_code, 1060);
    assert!(data_dir.exists());
    assert!(cli_dir.exists());
    assert!(res.removed_env_vars.is_empty());
    assert!(res.firewall_notice.contains("preserved"));
    // claude-code-helper remained untouched
    assert_eq!(adapter.list_processes().unwrap().len(), 1);
}

#[test]
fn extract_hresult_handles_multibyte_text() {
    // "0x" followed by multi-byte characters must not panic on a char boundary.
    assert_eq!(extract_hresult("错误 0x中文消息的一部分"), None);
    assert_eq!(extract_hresult("尾部 0x"), None);
    assert_eq!(
        extract_hresult("部署失败（错误 0x80073cf3）：程序包无法更新"),
        Some("0x80073CF3".to_string())
    );
    assert_eq!(
        extract_hresult("0x8007中文 then 0X80070005"),
        Some("0x80070005".to_string())
    );
}

#[test]
fn read_only_and_webview2_messages_exist_in_both_languages() {
    for key in [
        MsgKey::ReadOnlyFallbackWarning,
        MsgKey::WebView2MissingTitle,
        MsgKey::WebView2MissingBody,
        MsgKey::SquirrelUninstallTimedOut,
    ] {
        let zh = msg(Language::ZhCn, key);
        let en = msg(Language::EnUs, key);
        assert!(!zh.is_empty() && !en.is_empty());
        assert_ne!(zh, en, "{key:?} must be localized");
    }
}

#[tokio::test]
async fn downloader_two_stage_307_reuse_and_cancel() {
    let tmp = TempDir::new().unwrap();
    let payload_file = tmp.path().join("source.msix");
    build_test_msix(&payload_file, SAMPLE_MANIFEST_X64, 4096);
    let payload = fs::read(&payload_file).unwrap();
    let expected_md5 = format!("{:x}", Md5::digest(&payload));

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let payload_clone = payload.clone();
    let md5_clone = expected_md5.clone();

    let server_handle = tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let body = payload_clone.clone();
            let etag = md5_clone.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 2048];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first_line = req.lines().next().unwrap_or("");
                if first_line.starts_with("HEAD /redirect") {
                    let _ = socket
                        .write_all(b"HTTP/1.1 405 Method Not Allowed\r\nAllow: GET\r\nContent-Length: 0\r\n\r\n")
                        .await;
                } else if first_line.starts_with("GET /redirect") {
                    let resp = format!(
                        "HTTP/1.1 307 Temporary Redirect\r\nLocation: http://{addr}/releases/win32/x64/18.35363.2/Claude-abc.msix\r\nContent-Length: 0\r\n\r\n"
                    );
                    let _ = socket.write_all(resp.as_bytes()).await;
                } else if first_line.starts_with("HEAD /releases/") {
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nETag: \"{etag}\"\r\n\r\n",
                        body.len()
                    );
                    let _ = socket.write_all(resp.as_bytes()).await;
                } else if first_line.starts_with("GET /releases/") {
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nETag: \"{etag}\"\r\n\r\n",
                        body.len()
                    );
                    let _ = socket.write_all(resp.as_bytes()).await;
                    let _ = socket.write_all(&body).await;
                }
            });
        }
    });

    assert_eq!(
        extract_version_from_url("https://downloads.claude.ai/releases/win32/x64/18.35363.2/Claude-abc.msix").as_deref(),
        Some("18.35363.2")
    );
    assert_eq!(
        parse_hex_md5_etag("\"b14750161620e01b5ae702a472839846\"").as_deref(),
        Some("b14750161620e01b5ae702a472839846")
    );

    let state = base_mock_state();
    let verifier = MockPlatform::new(state);
    let out_dir = tmp.path().join("out");
    let overrides = DownloadSourceOverrides {
        redirect_url: Some(format!("http://{addr}/redirect")),
        min_msix_size_bytes: Some(1024),
    };

    // 1. Fresh download succeeds and verifies
    let res1 = download_official_package(
        "x64",
        &out_dir,
        false,
        &verifier,
        CancellationToken::new(),
        &overrides,
        |_| {},
    )
    .await
    .unwrap();
    assert!(!res1.reused);
    assert_eq!(res1.version, "18.35363.2.0");

    // 2. Second download reuses verified local file
    let res2 = download_official_package(
        "x64",
        &out_dir,
        false,
        &verifier,
        CancellationToken::new(),
        &overrides,
        |_| {},
    )
    .await
    .unwrap();
    assert!(res2.reused);

    // 3. Cancelled download leaves no temp dirs and preserves existing valid file
    let cancel = CancellationToken::new();
    cancel.cancel();
    let err = download_official_package(
        "x64",
        &out_dir,
        true,
        &verifier,
        cancel,
        &overrides,
        |_| {},
    )
    .await
    .unwrap_err();
    assert!(matches!(err, AppError::DownloadCancelled));
    assert!(Path::new(&res1.msix_path).is_file());

    server_handle.abort();
}
