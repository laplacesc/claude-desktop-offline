## MODIFIED Requirements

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
