export type Language = "zh-CN" | "en-US";
export type ThemeMode = "system" | "light" | "dark";
export type NavTab = "install" | "download" | "uninstall" | "logs";

export interface PortablePaths {
  exe_dir: string;
  pkg_dir: string;
  log_dir: string;
  config_path: string;
  webview_udf_dir: string;
  read_only_mode: boolean;
}

export interface PortableConfig {
  language: Language;
  theme: ThemeMode;
  last_drive: string | null;
}

export interface DriveInfo {
  letter: string;
  root: string;
  volume_name: string;
  file_system: string;
  is_fixed: boolean;
  free_bytes: number;
  total_bytes: number;
}

export interface InstalledPackage {
  name: string;
  family_name: string;
  full_name: string;
  version: string;
  publisher: string;
  architecture: string;
  install_location: string | null;
  status_ok: boolean;
}

export interface ServiceStatus {
  exists: boolean;
  state: string;
  query_code: number;
  orphan_registry_present: boolean;
}

export interface SquirrelStatus {
  installed: boolean;
  update_exe: string | null;
  app_dir: string | null;
}

export interface ServicingStatus {
  pending_reboot: boolean;
  reasons: string[];
}

export interface HostStatus {
  os_build: number;
  os_caption: string;
  arch: string;
  is_elevated: boolean;
  user_sid: string;
  sideloading_enabled: boolean;
  drives: DriveInfo[];
  installed_packages: InstalledPackage[];
  provisioned_present: boolean;
  service_status: ServiceStatus;
  squirrel_status: SquirrelStatus;
  servicing_status: ServicingStatus;
  portable_paths: PortablePaths;
  read_only_warning: string | null;
}

export interface MsixManifestInfo {
  name: string;
  publisher: string;
  version: string;
  architecture: string;
  display_name: string;
  requires_service_elevation: boolean;
  service_names: string[];
  execution_aliases: string[];
}

export interface SignatureInfo {
  is_valid: boolean;
  status: string;
  signer_subject: string | null;
  detail: string;
}

export type VersionRelation = "fresh" | "upgrade" | "same" | "downgrade";

export interface InspectedPackage {
  path: string;
  size_bytes: number;
  manifest: MsixManifestInfo;
  signature: SignatureInfo;
  trusted: boolean;
  trust_error: string | null;
  relation: VersionRelation;
  installed_version: string | null;
}

export interface AppBootstrap {
  host: HostStatus;
  config: PortableConfig;
  detected_package: InspectedPackage | null;
  detect_error: string | null;
}

export interface InstallRequest {
  package_path: string | null;
  drive: string | null;
  force: boolean;
  skip_provision: boolean;
  allow_downgrade: boolean;
  lang: Language;
}

export interface InstallResult {
  action: string;
  installed_version: string;
  target_drive: string | null;
  install_location: string | null;
  provisioned: boolean;
  warning: string | null;
  log_path: string | null;
}

export interface DeploymentStepEvent {
  step: number;
  total_steps: number;
  phase: string;
  message: string;
  progress_pct: number | null;
}

export interface DownloadProgressEvent {
  file: string;
  phase: string;
  downloaded_bytes: number;
  total_bytes: number | null;
  speed_bytes_per_sec: number;
  version: string | null;
}

export interface DownloadResult {
  arch: string;
  msix_path: string;
  version: string;
  size_bytes: number;
  reused: boolean;
  resolved_url: string;
}
export interface UninstallInventory {
  installed_packages: InstalledPackage[];
  provisioned_present: boolean;
  service_status: ServiceStatus;
  squirrel_status: SquirrelStatus;
  running_owned_pids: number[];
  user_data_dirs: string[];
  cli_config_dir: string | null;
  detected_env_vars: string[];
}
export interface UninstallRequest {
  force: boolean;
  remove_user_data: boolean;
  remove_cli_config: boolean;
  clean_env_vars: boolean;
  clean_firewall: boolean;
  lang: Language;
}

export interface UninstallResult {
  removed_packages: string[];
  removed_provisioned: boolean;
  removed_squirrel: boolean;
  service_absent_verified: boolean;
  service_query_code: number;
  terminated_pids: number[];
  removed_user_data_dirs: string[];
  removed_cli_config: boolean;
  removed_env_vars: string[];
  firewall_notice: string;
  appx_data_warning: string;
  log_path: string | null;
}

export interface LogFileEntry {
  file_name: string;
  path: string;
  size_bytes: number;
  modified_epoch_secs: number;
}

export interface StructuredError {
  code: string;
  message: string;
  hint: string | null;
  hresult: string | null;
}

export function parseStructuredError(err: unknown): StructuredError {
  if (typeof err === "object" && err !== null) {
    const rec = err as Record<string, unknown>;
    if (typeof rec.code === "string" && typeof rec.message === "string") {
      return {
        code: rec.code,
        message: rec.message,
        hint: typeof rec.hint === "string" ? rec.hint : null,
        hresult: typeof rec.hresult === "string" ? rec.hresult : null,
      };
    }
  }
  if (typeof err === "string") {
    try {
      const parsed = JSON.parse(err) as Partial<StructuredError>;
      if (parsed.code && parsed.message) {
        return {
          code: parsed.code,
          message: parsed.message,
          hint: parsed.hint ?? null,
          hresult: parsed.hresult ?? null,
        };
      }
    } catch {
      // plain string
    }
    return { code: "E_UNKNOWN", message: err, hint: null, hresult: null };
  }
  return {
    code: "E_UNKNOWN",
    message: err instanceof Error ? err.message : String(err),
    hint: null,
    hresult: null,
  };
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let val = bytes / 1024;
  let i = 0;
  while (val >= 1024 && i < units.length - 1) {
    val /= 1024;
    i++;
  }
  return `${val.toFixed(val >= 100 ? 0 : 2)} ${units[i]}`;
}
