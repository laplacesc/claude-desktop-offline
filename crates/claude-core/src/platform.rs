use crate::constants::{
    APP_FAMILY_NAME, APP_PACKAGE_NAME, APP_SERVICE_EXE_HINT, APP_SERVICE_NAME, MIN_MSIX_SIZE_BYTES,
    MIN_WINDOWS_BUILD, REQUIRED_FREE_BYTES, normalize_arch,
};
use crate::downloader::AuthenticodeVerifier;
use crate::error::AppError;
use crate::i18n::{Language, MsgKey, msg};
use crate::msix::{
    MsixManifestInfo, SignatureInfo, compare_versions, discover_local_msix,
    matches_pinned_anthropic_ev, read_msix_manifest, validate_msix_size, verify_package_contract,
};
use crate::portable::{PortablePaths, RunLogger};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DriveInfo {
    pub letter: String,
    pub root: String,
    pub volume_name: String,
    pub file_system: String,
    pub is_fixed: bool,
    pub free_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstalledPackage {
    pub name: String,
    pub family_name: String,
    pub full_name: String,
    pub version: String,
    pub publisher: String,
    pub architecture: String,
    pub install_location: Option<String>,
    pub status_ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ServiceStatus {
    pub exists: bool,
    pub state: String,
    /// Win32 SCM error code: 0 = queried, 1060 = ERROR_SERVICE_DOES_NOT_EXIST, 1072 = ERROR_SERVICE_MARKED_FOR_DELETE.
    pub query_code: u32,
    pub orphan_registry_present: bool,
}

impl Default for ServiceStatus {
    fn default() -> Self {
        Self {
            exists: false,
            state: "Absent".to_string(),
            query_code: 1060,
            orphan_registry_present: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct SquirrelStatus {
    pub installed: bool,
    pub update_exe: Option<String>,
    pub app_dir: Option<String>,
}

/// Result of running the legacy Squirrel uninstaller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SquirrelUninstallOutcome {
    pub removed: bool,
    /// `Update.exe --uninstall` exceeded `SQUIRREL_UNINSTALL_TIMEOUT_SECS` and was terminated.
    pub timed_out: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct ServicingStatus {
    pub pending_reboot: bool,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProcessRecord {
    pub pid: u32,
    pub name: String,
    pub exe_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostStatus {
    pub os_build: u32,
    pub os_caption: String,
    pub arch: String,
    pub is_elevated: bool,
    pub user_sid: String,
    pub sideloading_enabled: bool,
    pub drives: Vec<DriveInfo>,
    pub installed_packages: Vec<InstalledPackage>,
    pub provisioned_present: bool,
    pub service_status: ServiceStatus,
    pub squirrel_status: SquirrelStatus,
    pub servicing_status: ServicingStatus,
    pub portable_paths: PortablePaths,
    pub read_only_warning: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VersionRelation {
    Fresh,
    Upgrade,
    Same,
    Downgrade,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InspectedPackage {
    pub path: String,
    pub size_bytes: u64,
    pub manifest: MsixManifestInfo,
    pub signature: SignatureInfo,
    pub trusted: bool,
    pub trust_error: Option<String>,
    pub relation: VersionRelation,
    pub installed_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeploymentStepEvent {
    pub step: u8,
    pub total_steps: u8,
    pub phase: String,
    pub message: String,
    pub progress_pct: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallRequest {
    pub package_path: Option<String>,
    pub drive: Option<String>,
    pub force: bool,
    pub skip_provision: bool,
    pub allow_downgrade: bool,
    #[serde(default)]
    pub lang: Language,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallResult {
    pub action: String,
    pub installed_version: String,
    pub target_drive: Option<String>,
    pub install_location: Option<String>,
    pub provisioned: bool,
    pub warning: Option<String>,
    pub log_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UninstallRequest {
    pub force: bool,
    pub remove_user_data: bool,
    pub remove_cli_config: bool,
    pub clean_env_vars: bool,
    pub clean_firewall: bool,
    #[serde(default)]
    pub lang: Language,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UninstallInventory {
    pub installed_packages: Vec<InstalledPackage>,
    pub provisioned_present: bool,
    pub service_status: ServiceStatus,
    pub squirrel_status: SquirrelStatus,
    pub running_owned_pids: Vec<u32>,
    pub user_data_dirs: Vec<String>,
    pub cli_config_dir: Option<String>,
    pub detected_env_vars: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UninstallResult {
    pub removed_packages: Vec<String>,
    pub removed_provisioned: bool,
    pub removed_squirrel: bool,
    pub service_absent_verified: bool,
    pub service_query_code: u32,
    pub terminated_pids: Vec<u32>,
    pub removed_user_data_dirs: Vec<String>,
    pub removed_cli_config: bool,
    pub removed_env_vars: Vec<String>,
    pub firewall_notice: String,
    pub appx_data_warning: String,
    pub log_path: Option<String>,
}

pub trait PlatformAdapter: AuthenticodeVerifier {
    fn host_status(&self, paths: &PortablePaths) -> Result<HostStatus, AppError>;
    fn drive_info(&self, drive_root: &str) -> Result<DriveInfo, AppError>;
    fn enable_sideloading(&self) -> Result<(), AppError>;
    fn find_installed_packages(&self) -> Result<Vec<InstalledPackage>, AppError>;
    fn find_provisioned_packages(&self) -> Result<Vec<String>, AppError>;
    fn add_package(
        &self,
        msix_path: &Path,
        target_drive_root: Option<&str>,
        force_update_from_any_version: bool,
        on_progress: &mut dyn FnMut(u8),
    ) -> Result<(), AppError>;
    fn move_package_to_drive(
        &self,
        full_name: &str,
        drive_root: &str,
        on_progress: &mut dyn FnMut(u8),
    ) -> Result<(), AppError>;
    /// Provisions the installed Claude Desktop package machine-wide without an external license XML.
    fn add_provisioned_package(&self, msix_path: &Path) -> Result<(), AppError>;
    fn remove_provisioned_package(&self, pkg_name: &str) -> Result<(), AppError>;
    fn remove_package(&self, full_name: &str) -> Result<(), AppError>;
    fn query_service(&self, service_name: &str) -> Result<ServiceStatus, AppError>;
    fn stop_and_delete_service(&self, service_name: &str) -> Result<ServiceStatus, AppError>;
    fn list_processes(&self) -> Result<Vec<ProcessRecord>, AppError>;
    fn terminate_process(&self, pid: u32) -> Result<(), AppError>;
    fn clean_execution_aliases(&self, family_name: &str) -> Result<(), AppError>;
    fn detect_squirrel(&self) -> SquirrelStatus;
    fn uninstall_squirrel(&self) -> Result<SquirrelUninstallOutcome, AppError>;
    fn detect_anthropic_env_vars(&self) -> Vec<String>;
    fn clean_anthropic_env_vars(&self) -> Result<Vec<String>, AppError>;
    fn remove_dir_if_exists(&self, path: &Path) -> Result<bool, AppError>;
    fn user_data_dirs(&self) -> Vec<PathBuf>;
    fn cli_config_dir(&self) -> Option<PathBuf>;
}

pub fn normalize_drive_root(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.is_empty() {
        return Err(AppError::InvalidDrive {
            drive: raw.to_string(),
            reason: "Drive cannot be empty".to_string(),
        });
    }
    let ch = bytes[0] as char;
    if !ch.is_ascii_alphabetic() {
        return Err(AppError::InvalidDrive {
            drive: raw.to_string(),
            reason: "Drive must start with an ASCII drive letter".to_string(),
        });
    }
    let valid_rest = match trimmed.len() {
        1 => true,
        2 => bytes[1] == b':',
        3 => bytes[1] == b':' && (bytes[2] == b'\\' || bytes[2] == b'/'),
        _ => false,
    };
    if !valid_rest {
        return Err(AppError::InvalidDrive {
            drive: raw.to_string(),
            reason: "Expected drive format like D, D:, or D:\\".to_string(),
        });
    }
    Ok(format!("{}:\\", ch.to_ascii_uppercase()))
}

pub fn extract_drive_root_from_path(path: &str) -> Option<String> {
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && (bytes[0] as char).is_ascii_alphabetic() && bytes[1] == b':' {
        Some(format!("{}:\\", (bytes[0] as char).to_ascii_uppercase()))
    } else {
        None
    }
}

pub fn is_official_installed_package(pkg: &InstalledPackage) -> bool {
    pkg.name == APP_PACKAGE_NAME
        && pkg.family_name.eq_ignore_ascii_case(APP_FAMILY_NAME)
        && matches_pinned_anthropic_ev(&pkg.publisher)
}

/// Strictly verifies process ownership by checking whether the process's executable path
/// resides inside confirmed official `Claude` install roots (or verified WindowsApps family path for cowork-svc).
/// Explicitly excludes external processes such as `claude-code-helper` or unreadable paths.
pub fn is_app_owned_process(proc_rec: &ProcessRecord, verified_roots: &[String]) -> bool {
    let Some(raw_path) = proc_rec.exe_path.as_deref() else {
        return false;
    };
    let lower_name = proc_rec.name.to_ascii_lowercase();
    if lower_name.contains("claude-code-helper") {
        return false;
    }

    let norm_path = raw_path.replace('/', "\\").to_ascii_lowercase();
    for root in verified_roots {
        let norm_root = root
            .trim_end_matches(['\\', '/'])
            .replace('/', "\\")
            .to_ascii_lowercase();
        if norm_root.is_empty() {
            continue;
        }
        if norm_path == norm_root || norm_path.starts_with(&format!("{norm_root}\\")) {
            return true;
        }
    }

    if lower_name.contains(APP_SERVICE_EXE_HINT) {
        return norm_path.contains(&format!(
            "\\windowsapps\\{}",
            APP_FAMILY_NAME.to_ascii_lowercase()
        ));
    }

    false
}

pub fn check_free_space(drive: &DriveInfo) -> Result<(), AppError> {
    if !drive.is_fixed {
        return Err(AppError::InvalidDrive {
            drive: drive.root.clone(),
            reason: "Target drive must be a fixed local drive".to_string(),
        });
    }
    if !drive.file_system.eq_ignore_ascii_case("NTFS") {
        return Err(AppError::InvalidDrive {
            drive: drive.root.clone(),
            reason: format!("Target drive filesystem {} is not NTFS", drive.file_system),
        });
    }
    // Exact byte comparison: e.g. 2.96 GiB must NOT round up to 3 GiB.
    if drive.free_bytes < REQUIRED_FREE_BYTES {
        return Err(AppError::InsufficientDiskSpace {
            drive: drive.root.clone(),
            free_bytes: drive.free_bytes,
            required_bytes: REQUIRED_FREE_BYTES,
        });
    }
    Ok(())
}

pub fn inspect_msix_with_host(
    path: &Path,
    host_arch: &str,
    installed: &[InstalledPackage],
    verifier: &dyn AuthenticodeVerifier,
    min_size_override: Option<u64>,
) -> Result<InspectedPackage, AppError> {
    let min_size = min_size_override.unwrap_or(MIN_MSIX_SIZE_BYTES);
    let size_bytes = validate_msix_size(path, min_size)?;
    let manifest = read_msix_manifest(path)?;
    let signature = verifier.verify_file(path)?;

    let (trusted, trust_error) = match verify_package_contract(&manifest, &signature, host_arch) {
        Ok(()) => (true, None),
        Err(e) => (false, Some(e.to_string())),
    };

    let official_installed = installed.iter().find(|p| is_official_installed_package(p));
    let relation = match official_installed {
        None => VersionRelation::Fresh,
        Some(existing) => match compare_versions(&manifest.version, &existing.version) {
            Ordering::Greater => VersionRelation::Upgrade,
            Ordering::Equal => VersionRelation::Same,
            Ordering::Less => VersionRelation::Downgrade,
        },
    };

    Ok(InspectedPackage {
        path: path.display().to_string(),
        size_bytes,
        manifest,
        signature,
        trusted,
        trust_error,
        relation,
        installed_version: official_installed.map(|p| p.version.clone()),
    })
}

pub fn execute_install<F>(
    adapter: &dyn PlatformAdapter,
    paths: &PortablePaths,
    req: &InstallRequest,
    mut on_event: F,
) -> Result<InstallResult, AppError>
where
    F: FnMut(DeploymentStepEvent),
{
    execute_install_with_min_size(adapter, paths, req, MIN_MSIX_SIZE_BYTES, &mut on_event)
}

pub fn execute_install_with_min_size<F>(
    adapter: &dyn PlatformAdapter,
    paths: &PortablePaths,
    req: &InstallRequest,
    min_msix_size: u64,
    on_event: &mut F,
) -> Result<InstallResult, AppError>
where
    F: FnMut(DeploymentStepEvent),
{
    let mut logger = RunLogger::try_create(&paths.log_dir, "install");
    let log_path = logger.as_ref().map(|l| l.path().display().to_string());

    let emit = |step: u8, phase: &str, message: String, pct: Option<u8>, logger: &mut Option<RunLogger>, cb: &mut F| {
        if let Some(l) = logger.as_mut() {
            l.info(&format!("[{step}/6 {phase}] {message}"));
        }
        cb(DeploymentStepEvent {
            step,
            total_steps: 6,
            phase: phase.to_string(),
            message,
            progress_pct: pct,
        });
    };

    // Step 1: Preflight host, servicing reboot state, ghost service, and drive checks
    emit(1, "preflight", "Checking host prerequisites and disk space".to_string(), Some(5), &mut logger, on_event);
    let host = adapter.host_status(paths)?;
    if host.os_build < MIN_WINDOWS_BUILD {
        return Err(AppError::UnsupportedOs {
            build: host.os_build,
        });
    }
    let host_arch = normalize_arch(&host.arch).ok_or_else(|| AppError::UnsupportedArch {
        arch: host.arch.clone(),
    })?;

    if host.service_status.query_code == 1072 {
        return Err(AppError::PendingRebootRequired {
            reason: format!(
                "{APP_SERVICE_NAME} is marked for deletion (SCM 1072); reboot Windows before installing"
            ),
        });
    }
    if host.service_status.orphan_registry_present && !host.service_status.exists {
        return Err(AppError::PendingRebootRequired {
            reason: format!(
                "Ghost registry entry detected for {APP_SERVICE_NAME}; reboot Windows to clear stale service state"
            ),
        });
    }
    if host.servicing_status.pending_reboot {
        return Err(AppError::PendingRebootRequired {
            reason: if host.servicing_status.reasons.is_empty() {
                "Windows Servicing has a pending reboot".to_string()
            } else {
                format!(
                    "Windows Servicing pending reboot: {}",
                    host.servicing_status.reasons.join(", ")
                )
            },
        });
    }

    let target_drive = match req.drive.as_deref() {
        Some(raw) if !raw.trim().is_empty() => Some(normalize_drive_root(raw)?),
        _ => None,
    };
    let check_drive_root = target_drive.as_deref().unwrap_or("C:\\");
    let drive_info = adapter.drive_info(check_drive_root)?;
    check_free_space(&drive_info)?;

    // Step 2: Resolve & trust-verify MSIX package (never bypassable by force)
    emit(2, "verify", "Inspecting MSIX manifest and Anthropic EV signature".to_string(), Some(15), &mut logger, on_event);
    let msix_path = match req.package_path.as_deref() {
        Some(p) if !p.trim().is_empty() => PathBuf::from(p),
        _ => discover_local_msix(&paths.pkg_dir, host_arch)?,
    };
    let _size = validate_msix_size(&msix_path, min_msix_size)?;
    let manifest = read_msix_manifest(&msix_path)?;
    let sig = adapter.verify_file(&msix_path)?;
    verify_package_contract(&manifest, &sig, host_arch)?;

    // Step 3: Plan version transition & privilege guard
    emit(
        3,
        "plan",
        format!(
            "Planning deployment for {} v{} ({})",
            manifest.name, manifest.version, manifest.architecture
        ),
        Some(25),
        &mut logger,
        on_event,
    );

    if manifest.requires_service_elevation && !host.is_elevated {
        return Err(AppError::ServicePrivilegeRequired);
    }

    let official_installed: Vec<InstalledPackage> = adapter
        .find_installed_packages()?
        .into_iter()
        .filter(is_official_installed_package)
        .collect();
    let existing = official_installed.first();

    let mut action = "fresh_install".to_string();
    let mut is_downgrade = false;
    let mut only_migrate = false;

    if let Some(inst) = existing {
        match compare_versions(&manifest.version, &inst.version) {
            Ordering::Greater => {
                action = "upgrade".to_string();
            }
            Ordering::Equal => {
                let current_drive = inst
                    .install_location
                    .as_deref()
                    .and_then(extract_drive_root_from_path)
                    .unwrap_or_else(|| "C:\\".to_string());
                let wants_move = target_drive
                    .as_deref()
                    .map(|td| !td.eq_ignore_ascii_case(&current_drive))
                    .unwrap_or(false);
                if wants_move && !req.force {
                    action = "migrate".to_string();
                    only_migrate = true;
                } else if !req.force {
                    emit(
                        6,
                        "done",
                        format!("Claude v{} is already installed on {}", inst.version, current_drive),
                        Some(100),
                        &mut logger,
                        on_event,
                    );
                    return Ok(InstallResult {
                        action: "already_installed".to_string(),
                        installed_version: inst.version.clone(),
                        target_drive: Some(current_drive),
                        install_location: inst.install_location.clone(),
                        provisioned: host.provisioned_present,
                        warning: None,
                        log_path,
                    });
                } else {
                    action = "reinstall".to_string();
                }
            }
            Ordering::Less => {
                if !req.force && !req.allow_downgrade {
                    return Err(AppError::DowngradeConfirmationRequired {
                        installed: inst.version.clone(),
                        target: manifest.version.clone(),
                    });
                }
                action = "downgrade".to_string();
                is_downgrade = true;
            }
        }
    }

    // Step 4: Ensure sideloading policy when elevated
    if host.is_elevated && !host.sideloading_enabled {
        emit(4, "sideload", "Enabling Windows trusted app sideloading policy".to_string(), Some(35), &mut logger, on_event);
        adapter.enable_sideloading()?;
    } else {
        emit(4, "sideload", "Sideloading policy check complete".to_string(), Some(35), &mut logger, on_event);
    }

    // Step 5: Deploy or migrate via native WinRT PackageManager
    emit(5, "deploy", format!("Executing {action} for Claude v{}", manifest.version), Some(45), &mut logger, on_event);
    if only_migrate {
        let inst = existing.expect("existing package required for migration");
        let td = target_drive.as_deref().expect("target drive required for migration");
        adapter.move_package_to_drive(&inst.full_name, td, &mut |pct| {
            let scaled = 45 + (pct as u16 * 40 / 100) as u8;
            on_event(DeploymentStepEvent {
                step: 5,
                total_steps: 6,
                phase: "deploy".to_string(),
                message: format!("Moving Claude Desktop to {td} ({pct}%)"),
                progress_pct: Some(scaled),
            });
        })?;
    } else {
        let force_update_any = is_downgrade || (action == "reinstall");
        adapter.add_package(
            &msix_path,
            target_drive.as_deref(),
            force_update_any,
            &mut |pct| {
                let scaled = 45 + (pct as u16 * 40 / 100) as u8;
                on_event(DeploymentStepEvent {
                    step: 5,
                    total_steps: 6,
                    phase: "deploy".to_string(),
                    message: format!("Deploying Claude Desktop MSIX ({pct}%)"),
                    progress_pct: Some(scaled),
                });
            },
        )?;
    }

    let post_packages: Vec<InstalledPackage> = adapter
        .find_installed_packages()?
        .into_iter()
        .filter(is_official_installed_package)
        .collect();
    let installed_after = post_packages.first().ok_or_else(|| {
        AppError::AppxDeployment {
            hresult: "0x80073CF9".to_string(),
            detail: "Deployment reported success but Claude package was not found afterwards"
                .to_string(),
        }
    })?;

    let mut warning: Option<String> = None;
    if !installed_after.status_ok {
        let w = "Installed package reported non-Ok servicing status; a Windows reboot may be required.".to_string();
        if let Some(l) = logger.as_mut() {
            l.warn(&w);
        }
        warning = Some(w);
    }

    // Step 6: License-less machine-wide provisioning (non-fatal if it fails)
    let mut provisioned = false;
    let should_provision = host.is_elevated
        && !req.skip_provision
        && !is_downgrade
        && target_drive.is_none()
        && !only_migrate;

    if should_provision {
        emit(6, "provision", "Provisioning Claude Desktop for all users".to_string(), Some(90), &mut logger, on_event);
        match adapter.add_provisioned_package(&msix_path) {
            Ok(()) => {
                provisioned = true;
            }
            Err(e) => {
                let warn_msg = format!(
                    "{} ({e})",
                    msg(req.lang, MsgKey::ProvisionFailedNonFatal)
                );
                if let Some(l) = logger.as_mut() {
                    l.warn(&warn_msg);
                }
                warning = Some(match warning {
                    Some(prev) => format!("{prev} | {warn_msg}"),
                    None => warn_msg,
                });
            }
        }
    } else {
        emit(6, "provision", "Skipping machine-wide provisioning per plan".to_string(), Some(95), &mut logger, on_event);
    }

    let final_drive = installed_after
        .install_location
        .as_deref()
        .and_then(extract_drive_root_from_path)
        .or(target_drive)
        .or_else(|| Some("C:\\".to_string()));

    emit(
        6,
        "done",
        format!("Deployment verified: Claude v{}", installed_after.version),
        Some(100),
        &mut logger,
        on_event,
    );

    Ok(InstallResult {
        action,
        installed_version: installed_after.version.clone(),
        target_drive: final_drive,
        install_location: installed_after.install_location.clone(),
        provisioned,
        warning,
        log_path,
    })
}

pub fn build_uninstall_inventory(adapter: &dyn PlatformAdapter) -> Result<UninstallInventory, AppError> {
    let installed_packages: Vec<InstalledPackage> = adapter
        .find_installed_packages()?
        .into_iter()
        .filter(is_official_installed_package)
        .collect();
    let provisioned = adapter.find_provisioned_packages()?;
    let service_status = adapter.query_service(APP_SERVICE_NAME)?;
    let squirrel_status = adapter.detect_squirrel();

    let verified_roots: Vec<String> = installed_packages
        .iter()
        .filter_map(|p| p.install_location.clone())
        .collect();
    let processes = adapter.list_processes()?;
    let running_owned_pids: Vec<u32> = processes
        .iter()
        .filter(|p| is_app_owned_process(p, &verified_roots))
        .map(|p| p.pid)
        .collect();

    let user_data_dirs = adapter
        .user_data_dirs()
        .into_iter()
        .map(|p| p.display().to_string())
        .collect();
    let cli_config_dir = adapter.cli_config_dir().map(|p| p.display().to_string());
    let detected_env_vars = adapter.detect_anthropic_env_vars();

    Ok(UninstallInventory {
        installed_packages,
        provisioned_present: !provisioned.is_empty(),
        service_status,
        squirrel_status,
        running_owned_pids,
        user_data_dirs,
        cli_config_dir,
        detected_env_vars,
    })
}

pub fn execute_uninstall<F>(
    adapter: &dyn PlatformAdapter,
    paths: &PortablePaths,
    req: &UninstallRequest,
    mut on_event: F,
) -> Result<UninstallResult, AppError>
where
    F: FnMut(DeploymentStepEvent),
{
    let mut logger = RunLogger::try_create(&paths.log_dir, "uninstall");
    let log_path = logger.as_ref().map(|l| l.path().display().to_string());

    let emit = |step: u8, phase: &str, message: String, pct: Option<u8>, logger: &mut Option<RunLogger>, cb: &mut F| {
        if let Some(l) = logger.as_mut() {
            l.info(&format!("[{step}/6 {phase}] {message}"));
        }
        cb(DeploymentStepEvent {
            step,
            total_steps: 6,
            phase: phase.to_string(),
            message,
            progress_pct: pct,
        });
    };

    // Step 1: Inventory
    emit(1, "inventory", "Scanning Claude Desktop packages, CoworkVMService, and Squirrel".to_string(), Some(10), &mut logger, &mut on_event);
    let installed_packages: Vec<InstalledPackage> = adapter
        .find_installed_packages()?
        .into_iter()
        .filter(is_official_installed_package)
        .collect();
    let provisioned_pkgs = adapter.find_provisioned_packages()?;
    let verified_roots: Vec<String> = installed_packages
        .iter()
        .filter_map(|p| p.install_location.clone())
        .collect();

    // Step 2: Path-verified process termination
    emit(2, "processes", "Checking running Claude Desktop processes inside verified install roots".to_string(), Some(20), &mut logger, &mut on_event);
    let processes = adapter.list_processes()?;
    let owned: Vec<&ProcessRecord> = processes
        .iter()
        .filter(|p| is_app_owned_process(p, &verified_roots))
        .collect();

    if !owned.is_empty() && !req.force {
        let pids: Vec<String> = owned.iter().map(|p| format!("{} ({})", p.name, p.pid)).collect();
        return Err(AppError::UninstallBlocked {
            reason: format!(
                "Claude Desktop processes are running: {}. Close them or pass --force.",
                pids.join(", ")
            ),
        });
    }

    let mut terminated_pids = Vec::new();
    for p in owned {
        adapter.terminate_process(p.pid)?;
        terminated_pids.push(p.pid);
    }

    // Step 3: Remove machine-wide provisioned & user MSIX packages, then confirm zero remaining
    emit(3, "packages", "Removing provisioned and installed Claude MSIX packages".to_string(), Some(40), &mut logger, &mut on_event);
    let mut removed_provisioned = false;
    for prov in &provisioned_pkgs {
        adapter.remove_provisioned_package(prov)?;
        removed_provisioned = true;
    }

    let mut removed_packages = Vec::new();
    for pkg in &installed_packages {
        adapter.remove_package(&pkg.full_name)?;
        removed_packages.push(pkg.full_name.clone());
    }

    let remaining: Vec<InstalledPackage> = adapter
        .find_installed_packages()?
        .into_iter()
        .filter(is_official_installed_package)
        .collect();
    if !remaining.is_empty() {
        return Err(AppError::UninstallBlocked {
            reason: format!(
                "Package removal incomplete; {} official Claude package(s) still installed. Halting before service/alias cleanup.",
                remaining.len()
            ),
        });
    }

    // Step 4: Detect and remove legacy Squirrel installer (non-blocking if absent)
    emit(4, "squirrel", "Checking for legacy Squirrel installation".to_string(), Some(58), &mut logger, &mut on_event);
    let squirrel = adapter.detect_squirrel();
    let removed_squirrel = if squirrel.installed {
        let outcome = adapter.uninstall_squirrel()?;
        if let Some(l) = logger.as_mut() {
            if outcome.timed_out {
                l.warn(msg(req.lang, MsgKey::SquirrelUninstallTimedOut));
            }
            if outcome.removed {
                l.info(msg(req.lang, MsgKey::SquirrelRemoved));
            }
        }
        outcome.removed
    } else {
        false
    };

    // Step 5: Stop/delete CoworkVMService & strictly verify SCM 1060 absence + clean aliases
    emit(5, "service", format!("Stopping and verifying removal of {APP_SERVICE_NAME} and aliases"), Some(75), &mut logger, &mut on_event);
    let initial_svc = adapter.query_service(APP_SERVICE_NAME)?;
    if initial_svc.exists || initial_svc.orphan_registry_present {
        let _ = adapter.stop_and_delete_service(APP_SERVICE_NAME)?;
    }
    let post_svc = adapter.query_service(APP_SERVICE_NAME)?;
    let service_absent_verified =
        post_svc.query_code == 1060 && !post_svc.exists && !post_svc.orphan_registry_present;
    if !service_absent_verified {
        return Err(AppError::ServiceCleanupIncomplete {
            query_code: post_svc.query_code,
            state: post_svc.state,
        });
    }

    adapter.clean_execution_aliases(APP_FAMILY_NAME)?;

    // Step 6: Three explicit opt-in cleanup boundaries + unmanaged firewall preservation
    emit(6, "cleanup", "Applying explicit opt-in cleanup boundaries".to_string(), Some(92), &mut logger, &mut on_event);
    let mut removed_user_data_dirs = Vec::new();
    if req.remove_user_data {
        for dir in adapter.user_data_dirs() {
            if adapter.remove_dir_if_exists(&dir)? {
                removed_user_data_dirs.push(dir.display().to_string());
            }
        }
    }

    let mut removed_cli_config = false;
    if req.remove_cli_config {
        if let Some(cli_dir) = adapter.cli_config_dir() {
            removed_cli_config = adapter.remove_dir_if_exists(&cli_dir)?;
        }
    }

    let mut removed_env_vars = Vec::new();
    if req.clean_env_vars {
        removed_env_vars = adapter.clean_anthropic_env_vars()?;
        if let Some(l) = logger.as_mut() {
            l.info(&format!("Removed ANTHROPIC env vars: {removed_env_vars:?}"));
        }
    }

    let firewall_notice = if req.clean_firewall {
        msg(req.lang, MsgKey::FirewallFlagDeprecated).to_string()
    } else {
        msg(req.lang, MsgKey::FirewallPreserved).to_string()
    };
    let appx_data_warning = msg(req.lang, MsgKey::AppxDataRemovalWarning).to_string();

    if let Some(l) = logger.as_mut() {
        l.info(&firewall_notice);
    }

    emit(
        6,
        "done",
        "Uninstall complete and CoworkVMService verified absent (SCM 1060)".to_string(),
        Some(100),
        &mut logger,
        &mut on_event,
    );

    Ok(UninstallResult {
        removed_packages,
        removed_provisioned,
        removed_squirrel,
        service_absent_verified,
        service_query_code: post_svc.query_code,
        terminated_pids,
        removed_user_data_dirs,
        removed_cli_config,
        removed_env_vars,
        firewall_notice,
        appx_data_warning,
        log_path,
    })
}
