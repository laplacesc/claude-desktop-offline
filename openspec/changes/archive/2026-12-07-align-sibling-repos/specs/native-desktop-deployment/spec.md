# Spec Delta

## ADDED Requirements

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
