export type Language = "zh-CN" | "en-US";
export type ThemeMode = "system" | "light" | "dark";
export type NavTab = "install" | "download" | "uninstall" | "logs";

export interface PortablePaths {
  exe_dir: string;
  pkg_dir: string;
  log_dir: string;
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
  full_name: string;
  version: string;
  install_location: string | null;
}

export interface ServiceStatus {
  exists: boolean;
  state: string;
  query_code: number;
  orphan_registry_present: boolean;
}

export interface SquirrelStatus {
  installed: boolean;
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
  sideloading_enabled: boolean;
  drives: DriveInfo[];
  installed_packages: InstalledPackage[];
  provisioned_present: boolean;
  service_status: ServiceStatus;
  squirrel_status: SquirrelStatus;
  servicing_status: ServicingStatus;
  portable_paths: PortablePaths;
}

export interface MsixManifestInfo {
  name: string;
  version: string;
  architecture: string;
  display_name: string;
  requires_service_elevation: boolean;
}

export type VersionRelation = "fresh" | "upgrade" | "same" | "downgrade";

export interface InspectedPackage {
  path: string;
  size_bytes: number;
  manifest: MsixManifestInfo;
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
  install_location: string | null;
  warning: string | null;
}

export interface DeploymentStepEvent {
  step: number;
  total_steps: number;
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
  appx_data_warning: string;
}

export interface LogFileEntry {
  file_name: string;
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
