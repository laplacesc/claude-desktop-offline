## ADDED Requirements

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
