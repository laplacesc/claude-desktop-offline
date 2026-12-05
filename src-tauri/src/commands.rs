use claude_core::downloader::{download_official_package, DownloadResult, DownloadSourceOverrides};
use claude_core::error::{AppError, StructuredError};
use claude_core::i18n::Language;
use claude_core::msix::{
    compare_versions, discover_local_msix, read_msix_manifest, verify_package_contract,
    MsixManifestInfo, SignatureInfo,
};
use claude_core::platform::{
    build_uninstall_inventory, execute_install, execute_uninstall, is_official_installed_package,
    HostStatus, InstallRequest, InstallResult, UninstallInventory, UninstallRequest,
    UninstallResult,
};
use claude_core::portable::{list_log_files, LogEntrySummary, PortableConfig, PortablePaths};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, State};
use tokio_util::sync::CancellationToken;

pub struct AppState {
    pub paths: PortablePaths,
    pub download_cancel: Mutex<Option<CancellationToken>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VersionRelation {
    Fresh,
    Upgrade,
    Same,
    Downgrade,
}

#[derive(Debug, Clone, Serialize)]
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

#[derive(Debug, Clone, Serialize)]
pub struct AppBootstrap {
    pub host: HostStatus,
    pub config: PortableConfig,
    pub detected_package: Option<InspectedPackage>,
    pub detect_error: Option<String>,
}

fn inspect_path_internal(
    path: PathBuf,
    host: &HostStatus,
    lang: Language,
) -> Result<InspectedPackage, StructuredError> {
    let adapter = claude_win::create_platform_adapter();
    let size_bytes = std::fs::metadata(&path)
        .map_err(|e| AppError::Io(e).to_structured(lang))?
        .len();
    let manifest = read_msix_manifest(&path).map_err(|e| e.to_structured(lang))?;
    let signature = adapter
        .verify_file(&path)
        .map_err(|e| e.to_structured(lang))?;

    let (trusted, trust_error) = match verify_package_contract(&manifest, &signature, &host.arch) {
        Ok(()) => (true, None),
        Err(e) => (false, Some(e.to_structured(lang).message)),
    };

    let installed = host
        .installed_packages
        .iter()
        .find(|p| is_official_installed_package(p));

    let (relation, installed_version) = match installed {
        None => (VersionRelation::Fresh, None),
        Some(pkg) => {
            let rel = match compare_versions(&manifest.version, &pkg.version) {
                std::cmp::Ordering::Greater => VersionRelation::Upgrade,
                std::cmp::Ordering::Equal => VersionRelation::Same,
                std::cmp::Ordering::Less => VersionRelation::Downgrade,
            };
            (rel, Some(pkg.version.clone()))
        }
    };

    Ok(InspectedPackage {
        path: path.display().to_string(),
        size_bytes,
        manifest,
        signature,
        trusted,
        trust_error,
        relation,
        installed_version,
    })
}

#[tauri::command]
pub fn get_app_bootstrap(state: State<'_, AppState>) -> Result<AppBootstrap, StructuredError> {
    let config = PortableConfig::load(&state.paths.config_path);
    let lang = config.language;
    let adapter = claude_win::create_platform_adapter();
    let host = adapter
        .host_status(&state.paths)
        .map_err(|e| e.to_structured(lang))?;

    let (detected_package, detect_error) =
        match discover_local_msix(&state.paths.pkg_dir, &host.arch) {
            Ok(path) => match inspect_path_internal(path, &host, lang) {
                Ok(inspected) => (Some(inspected), None),
                Err(e) => (None, Some(e.message)),
            },
            Err(AppError::PackageNotFound { .. }) => (None, None),
            Err(e) => (None, Some(e.to_structured(lang).message)),
        };

    Ok(AppBootstrap {
        host,
        config,
        detected_package,
        detect_error,
    })
}

#[tauri::command]
pub fn inspect_package(
    state: State<'_, AppState>,
    path: String,
    lang: Language,
) -> Result<InspectedPackage, StructuredError> {
    let adapter = claude_win::create_platform_adapter();
    let host = adapter
        .host_status(&state.paths)
        .map_err(|e| e.to_structured(lang))?;
    inspect_path_internal(PathBuf::from(path), &host, lang)
}

#[tauri::command]
pub fn update_config(
    state: State<'_, AppState>,
    config: PortableConfig,
) -> Result<PortableConfig, StructuredError> {
    config
        .save(&state.paths.config_path)
        .map_err(|e| AppError::Io(e).to_structured(config.language))?;
    Ok(config)
}

#[tauri::command]
pub async fn start_download(
    app: AppHandle,
    state: State<'_, AppState>,
    arch: String,
    force: bool,
    lang: Language,
) -> Result<DownloadResult, StructuredError> {
    let token = CancellationToken::new();
    {
        let mut guard = state.download_cancel.lock().unwrap();
        if let Some(prev) = guard.take() {
            prev.cancel();
        }
        *guard = Some(token.clone());
    }

    let adapter = claude_win::create_platform_adapter();
    let overrides = DownloadSourceOverrides::default();
    let app_clone = app.clone();
    let res = download_official_package(
        &arch,
        &state.paths.pkg_dir,
        force,
        adapter.as_ref(),
        token,
        &overrides,
        move |ev| {
            let _ = app_clone.emit("download://progress", ev);
        },
    )
    .await;

    {
        let mut guard = state.download_cancel.lock().unwrap();
        *guard = None;
    }

    res.map_err(|e| e.to_structured(lang))
}

#[tauri::command]
pub fn cancel_download(state: State<'_, AppState>) {
    let mut guard = state.download_cancel.lock().unwrap();
    if let Some(token) = guard.take() {
        token.cancel();
    }
}

#[tauri::command]
pub async fn start_install(
    app: AppHandle,
    state: State<'_, AppState>,
    request: InstallRequest,
) -> Result<InstallResult, StructuredError> {
    let paths = state.paths.clone();
    let lang = request.lang;

    tauri::async_runtime::spawn_blocking(move || {
        let adapter = claude_win::create_platform_adapter();
        let (is_elevated, user_sid) = match adapter.host_status(&paths) {
            Ok(h) => (h.is_elevated, h.user_sid),
            Err(_) => (false, String::new()),
        };

        let app_ev = app.clone();
        let mut on_event = move |ev: claude_core::platform::DeploymentStepEvent| {
            let _ = app_ev.emit("deploy://progress", ev);
        };

        let res: Result<InstallResult, AppError> = if cfg!(windows) && !is_elevated {
            claude_win::elevation::run_elevated_worker(
                &claude_win::protocol::WorkerCommand::Install { request },
                &user_sid,
                &mut on_event,
            )
            .and_then(|val| serde_json::from_value(val).map_err(|e| AppError::Other(e.to_string())))
        } else {
            execute_install(adapter.as_ref(), &paths, &request, &mut on_event)
        };

        res.map_err(|e| e.to_structured(lang))
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()).to_structured(lang))?
}

#[tauri::command]
pub fn get_uninstall_inventory(
    state: State<'_, AppState>,
    lang: Language,
) -> Result<UninstallInventory, StructuredError> {
    let _ = state;
    let adapter = claude_win::create_platform_adapter();
    build_uninstall_inventory(adapter.as_ref()).map_err(|e| e.to_structured(lang))
}

#[tauri::command]
pub async fn start_uninstall(
    app: AppHandle,
    state: State<'_, AppState>,
    request: UninstallRequest,
) -> Result<UninstallResult, StructuredError> {
    let paths = state.paths.clone();
    let lang = request.lang;

    tauri::async_runtime::spawn_blocking(move || {
        let adapter = claude_win::create_platform_adapter();
        let (is_elevated, user_sid) = match adapter.host_status(&paths) {
            Ok(h) => (h.is_elevated, h.user_sid),
            Err(_) => (false, String::new()),
        };

        let app_ev = app.clone();
        let mut on_event = move |ev: claude_core::platform::DeploymentStepEvent| {
            let _ = app_ev.emit("deploy://progress", ev);
        };

        let res: Result<UninstallResult, AppError> = if cfg!(windows) && !is_elevated {
            claude_win::elevation::run_elevated_worker(
                &claude_win::protocol::WorkerCommand::Uninstall { request },
                &user_sid,
                &mut on_event,
            )
            .and_then(|val| serde_json::from_value(val).map_err(|e| AppError::Other(e.to_string())))
        } else {
            execute_uninstall(adapter.as_ref(), &paths, &request, &mut on_event)
        };

        res.map_err(|e| e.to_structured(lang))
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()).to_structured(lang))?
}

#[tauri::command]
pub fn list_logs(state: State<'_, AppState>) -> Vec<LogEntrySummary> {
    list_log_files(&state.paths.log_dir)
}

#[tauri::command]
pub fn read_log(
    state: State<'_, AppState>,
    name: String,
    lang: Language,
) -> Result<String, StructuredError> {
    if name.contains('/') || name.contains('\\') || name.contains("..") {
        return Err(AppError::Other("Invalid log filename".to_string()).to_structured(lang));
    }
    let path = state.paths.log_dir.join(&name);
    std::fs::read_to_string(&path).map_err(|e| AppError::Io(e).to_structured(lang))
}
