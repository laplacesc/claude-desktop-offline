# native-desktop-deployment Specification

## Purpose

定义纯原生 Windows 部署引擎的环境前提与重启状态检查、按需提权与账户边界校验、MSIX 安装/原地降级/跨盘迁移/无许可证整机预置流程，以及涵盖旧版 Squirrel、`CoworkVMService` 与 3 项 Opt-in 数据保护的安全卸载契约。

## Requirements

### Requirement: Host prerequisite, servicing reboot, and target volume validation
The deployment engine SHALL verify Windows 10 Build 19041 or higher, 64-bit (`x64` or `arm64`) CPU architecture, absence of blocking pending Windows Servicing reboot locks (`Component Based Servicing\RebootPending` or `WindowsUpdate\Auto Update\RebootRequired`) and `CoworkVMService` pending-deletion/ghost states, and at least 3 GiB of free space (without rounding up fractional values below 3 GiB) on the target drive, and SHALL validate that any custom install drive is an existing online local fixed NTFS volume. Routine application file-rename entries under `SessionManager\PendingFileRenameOperations` SHALL NOT be treated as a blocking Windows Servicing reboot state.

#### Scenario: Sub-threshold disk space precision
- **WHEN** the target drive has 2.96 GiB of free space
- **THEN** the pre-flight check rejects installation for insufficient disk space

#### Scenario: Invalid or non-NTFS install drive
- **WHEN** the user specifies a network share, FAT32 drive, or arbitrary folder path as the install drive
- **THEN** validation fails with a drive-format error before any deployment starts

#### Scenario: Pending servicing or ghost service blocks installation
- **WHEN** pre-flight inspection detects `CoworkVMService` marked for deletion (`1072`), an orphan `CoworkVMService` registry entry, or a blocking Windows Servicing reboot lock (`Component Based Servicing\RebootPending` or `WindowsUpdate\Auto Update\RebootRequired`)
- **THEN** deployment surfaces a clear reboot-required diagnostic before or instead of failing with an opaque error

#### Scenario: Routine PendingFileRenameOperations entries do not block installation
- **WHEN** `Component Based Servicing\RebootPending` and `WindowsUpdate\Auto Update\RebootRequired` are absent while `HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\PendingFileRenameOperations` contains routine application updater entries (e.g., EdgeUpdate or Office ClickToRun)
- **THEN** `detect_servicing_status()` reports `pending_reboot: false` and installation proceeds without returning `E_REBOOT_REQUIRED`

### Requirement: On-demand UAC elevation with originating account enforcement
Privileged deployment and cleanup actions triggered from a non-elevated GUI SHALL launch an elevated worker process that verifies the elevated token SID equals the originating user SID before mutating system state, and SHALL report failure if the worker terminates without returning a verified result record.

#### Scenario: Different administrator credentials entered in UAC prompt
- **WHEN** an elevated worker detects that its current user SID differs from the originating user SID passed by the launcher
- **THEN** the worker aborts before modifying packages, volumes, services, or user data and returns an account-mismatch error

#### Scenario: Worker process killed externally before completion
- **WHEN** the elevated worker exits or is terminated without transmitting a valid completion payload over the IPC channel
- **THEN** the launcher reports an unconfirmed task failure rather than assuming success

### Requirement: Safe version transition and in-place downgrade protection
The installer SHALL skip identical-version reinstallation unless forced (while still migrating to a requested target drive), require confirmation before downgrading unless forced, perform downgrades strictly via in-place force-update without pre-uninstalling, and refuse downgrade if the host deployment API does not support in-place downgrade.

#### Scenario: Downgrade attempted without in-place capability
- **WHEN** an older verified MSIX is deployed over a newer installed version and the host deployment API lacks force-update-from-any-version support
- **THEN** installation aborts with an explicit error and leaves the existing installation intact

#### Scenario: Same version installed with a different target drive
- **WHEN** the target version is already installed on `C:` and the user runs install targeting `D:` without `--force`
- **THEN** the engine initializes or locates the `D:` app volume and migrates the existing package to `D:`

### Requirement: Sideloading policy, package deployment, and license-less machine-wide provisioning
When elevated, the installer SHALL ensure trusted sideloading policy is enabled, install the MSIX package for the current user (migrating or targeting the custom NTFS volume when specified), and provision the package machine-wide without requiring an external license XML unless skipped by `--skip-provision`, downgrade mode, custom install drive, or lack of administrator privileges.

#### Scenario: Package requires system service without administrator rights
- **WHEN** a non-elevated caller attempts to deploy a package whose manifest declares a `windows.service` extension (`CoworkVMService`)
- **THEN** deployment stops before calling the Appx API and reports error `0x80073D28`

#### Scenario: Machine-wide provisioning failure does not fail user install
- **WHEN** current-user installation succeeds and verifies, while machine-wide provisioning fails
- **THEN** the engine logs a warning about provisioning failure and reports current-user installation as succeeded

### Requirement: Strict uninstall sequencing and service absence verification
During uninstall, the engine SHALL terminate only processes inside verified official `Claude` install roots—gracefully stopping `CoworkVMService` via SCM (`SERVICE_CONTROL_STOP`) without deleting the service when a matched process PID belongs to `CoworkVMService`—remove machine-wide provisioning and MSIX packages, confirm zero remaining packages before deleting `CoworkVMService` and execution aliases, and MUST verify service absence via SCM query (`ERROR_SERVICE_DOES_NOT_EXIST` / 1060) and ghost registry checks.

#### Scenario: External process outside official install root is preserved
- **WHEN** a running process such as `claude-code-helper` has an executable path outside verified official `Claude` install roots or an unreadable path
- **THEN** the uninstaller leaves that process running

#### Scenario: Running LocalSystem CoworkVMService process is stopped via SCM before package removal
- **WHEN** `CoworkVMService` (`cowork-svc.exe`, `LocalSystem`) is running inside the verified official `Claude` install root during uninstall
- **THEN** the uninstaller stops `CoworkVMService` via SCM `SERVICE_CONTROL_STOP` and waits for `SERVICE_STOPPED` rather than failing on `OpenProcess(PROCESS_TERMINATE)` with `0x80070005`, while deferring service deletion and `1060` verification until after zero remaining MSIX packages are confirmed

#### Scenario: Package removal fails during uninstall
- **WHEN** at least one official `Claude` MSIX package remains installed after package removal attempts
- **THEN** the uninstaller stops before deleting `CoworkVMService`, execution aliases, or user data and exits with failure

#### Scenario: Service marked for deletion or query fails
- **WHEN** service deletion leaves `CoworkVMService` pending deletion (`ERROR_SERVICE_MARKED_FOR_DELETE` / 1072) or SCM status cannot be verified as 1060
- **THEN** the uninstaller reports failure so the caller knows a reboot or handle release is required

### Requirement: Legacy Squirrel installer detection and removal
When a legacy Squirrel installation (`%LOCALAPPDATA%\\AnthropicClaude\\Update.exe`) is present, the uninstaller SHALL invoke its quiet uninstall with a bounded timeout and clean residual Squirrel binaries and shortcuts without blocking MSIX cleanup.

#### Scenario: Legacy Squirrel installation detected during uninstall
- **WHEN** `%LOCALAPPDATA%\\AnthropicClaude\\Update.exe` exists alongside or without an MSIX installation
- **THEN** the uninstaller invokes Squirrel uninstallation with a bounded timeout, logs its result, and removes residual Squirrel installation files without blocking MSIX cleanup

### Requirement: Three opt-in cleanup boundaries and unmanaged firewall preservation
The uninstaller SHALL preserve Claude user data directories, `%USERPROFILE%\\.claude`, and `ANTHROPIC_*` environment variables unless explicitly requested via opt-in flags, SHALL warn that Windows may remove packaged app data during Appx uninstall, and SHALL preserve all Windows Firewall rules while printing a compatibility notice if `--clean-firewall` is passed.

#### Scenario: Default uninstall preserves user data, CLI config, and environment variables
- **WHEN** the user runs uninstall without `--remove-user-data`, `--remove-cli-config`, or `--clean-env-vars`
- **THEN** the uninstaller removes the Claude Desktop application and service while preserving unvirtualized user data directories, `%USERPROFILE%\\.claude`, and `ANTHROPIC_*` environment variables

#### Scenario: Explicit opt-in environment variable cleanup
- **WHEN** the user runs uninstall with `--clean-env-vars`
- **THEN** the uninstaller removes `ANTHROPIC_*` environment variables (such as `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_BASE_URL`, `ANTHROPIC_MODEL`, and default model overrides) and records each removed variable in the run log

#### Scenario: Legacy clean-firewall flag passed
- **WHEN** the user invokes uninstall with `--clean-firewall`
- **THEN** no firewall rules are deleted and the output states that existing rules were preserved because the tool manages no firewall inventory

### Requirement: Non-elevated current-user package enumeration
The Windows platform adapter SHALL enumerate installed `Claude` MSIX packages using the current-user WinRT API (`PackageManager::FindPackagesByUserSecurityId("")`) rather than the administrator-only all-users `PackageManager::FindPackages()`, ensuring both host status inspection and pre-uninstall inventory succeed accurately under standard (non-elevated) user tokens as well as elevated tokens without failing with `E_ACCESSDENIED` (`0x80070005`).

#### Scenario: Standard user inspects host status with Claude installed
- **WHEN** a non-elevated standard user runs `Claude-Offline.exe status --json` or opens the GUI on a host where `Claude` MSIX is installed for the current user
- **THEN** `find_installed_packages()` succeeds via `FindPackagesByUserSecurityId("")` and reports the installed `Claude` package version, architecture, and install location rather than failing with `E_ACCESSDENIED` or silently returning an empty list

#### Scenario: Standard user builds pre-uninstall inventory
- **WHEN** a non-elevated standard user opens or refreshes the Uninstall view (`get_uninstall_inventory`)
- **THEN** `build_uninstall_inventory()` completes without `E_ACCESSDENIED`, returning real values for installed MSIX packages, provisioning presence, `CoworkVMService` state, legacy Squirrel status, running owned PIDs, and detected `ANTHROPIC_*` environment variables

#### Scenario: Official publisher filtering remains intact under current-user enumeration
- **WHEN** current-user package enumeration returns packages matching `Name = Claude` or `Family = Claude_pzs8sxrjxfjjc`
- **THEN** the engine preserves exact `is_official_installed_package` publisher filtering so non-Anthropic packages are never treated as official Claude Desktop installations

### Requirement: Target drive package volume registration
Before deploying to a custom install drive, the deployment engine SHALL use the existing package volume for that drive or register a new one, and SHALL only fail with a drive error when registration itself fails.

#### Scenario: Drive without a registered package volume
- **WHEN** the user installs to an eligible NTFS drive that has no package volume yet
- **THEN** the engine registers a package volume on that drive and the deployment continues

### Requirement: Bounded legacy Squirrel uninstall
Running the legacy Squirrel `Update.exe --uninstall` during uninstall SHALL be bounded by a timeout; on timeout the process SHALL be terminated, a warning logged, and the rest of the uninstall SHALL continue.

#### Scenario: Squirrel uninstaller hangs
- **WHEN** `Update.exe --uninstall` does not exit within the timeout
- **THEN** it is terminated, a warning is recorded, and package removal continues

### Requirement: Real deployment progress and service-absence confirmation
Package deployment SHALL report the progress percentage emitted by the Windows deployment operation, and after deleting `CoworkVMService` the engine SHALL poll until the service is confirmed absent or a short deadline passes.

#### Scenario: Deployment progress streaming
- **WHEN** the deployment operation reports intermediate progress
- **THEN** the progress events carry those percentages instead of fixed 25 and 100 values

#### Scenario: Service deletion is delayed
- **WHEN** the service query still reports pending deletion immediately after `DeleteService`
- **THEN** the engine keeps polling and reports success if the service disappears before the deadline

### Requirement: Read-only fallback for provisioned package detection
When the process is not elevated and the provisioning API is unavailable, the engine SHALL detect machine-wide provisioning from the read-only `AppxAllUserStore` registry data instead of reporting none.

#### Scenario: Non-elevated inventory with provisioned package
- **WHEN** a standard user opens the Uninstall view on a host where Claude is provisioned for all users
- **THEN** the inventory reports provisioning as present
