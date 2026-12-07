# Spec Delta

## MODIFIED Requirements

### Requirement: Headless CLI subcommands for automated provisioning
The executable SHALL expose `status`, `download`, `install`, and `uninstall` subcommands supporting scripted flags (`--arch`, `--package`, `--drive`, `--force`, `--skip-provision`, `--allow-downgrade`, `--remove-user-data`, `--remove-cli-config`, `--clean-env-vars`, `--clean-firewall`, `--json`) without opening any GUI window, and SHALL accept command-line arguments containing non-UTF-8 characters without panicking.

#### Scenario: Automated batch installation via CLI
- **WHEN** an administrator runs `Claude-Offline.exe install --drive D: --force`
- **THEN** the executable runs headlessly in the console, prints step progress (or JSON events with `--json`), and exits `0` on verified success or non-zero on failure

#### Scenario: Argument that is not valid UTF-8
- **WHEN** the executable is started with an argument that is not valid UTF-8
- **THEN** it prints a usage error and exits non-zero instead of panicking

### Requirement: Full-height filterable Logs and Diagnostics workbench
The Logs view SHALL fill the available workspace height with a split-pane layout: a searchable left list of historical log files tagged by operation type (install, uninstall, download) and a right viewer providing level filtering (`All`, `INFO`, `WARN`, `ERROR`), a text search over log content, word-wrap toggle, line-numbered level-highlighted monospace output, copy log content, copy structured diagnostic summary, refresh, and quick buttons to open `pkg/` and `log/`.

#### Scenario: Filtering log entries and exporting diagnostic summary
- **WHEN** the user selects a log file, filters by `WARN` or `ERROR`, and clicks Copy Diagnostic Summary
- **THEN** the viewer displays only matching log lines with preserved line context and copies host status, service/Squirrel/servicing diagnostics, and active log tail to the clipboard with confirmation feedback

#### Scenario: Level highlighting matches the written log format
- **WHEN** a log file contains lines written as `[timestamp] [WARN] message`
- **THEN** the viewer renders the `WARN` level with its warning color and the `WARN` filter keeps that line

#### Scenario: Searching log content
- **WHEN** the user types a term in the content search box
- **THEN** only lines containing the term (case-insensitive) remain visible

## ADDED Requirements

### Requirement: Log viewer refresh reloads the selected file
Refresh in the Logs view SHALL reload the content of the currently selected log file, and SHALL select the first remaining log when the selected file no longer exists.

#### Scenario: Selected log was deleted
- **WHEN** the selected log file is deleted and the user clicks Refresh
- **THEN** the viewer selects and shows the first remaining log file

### Requirement: Recoverable application startup failure
If the initial host inspection fails, the GUI SHALL leave the loading state, show a localized error with the failure reason, and offer a retry action that repeats the inspection.

#### Scenario: Bootstrap inspection rejects
- **WHEN** the startup IPC call `get_app_bootstrap` rejects with an error
- **THEN** the GUI shows an error panel with the message and a Retry button, and a successful retry loads the normal workbench

### Requirement: Install readiness reflects the selected drive
The Install view SHALL disable the primary action while the selected target drive is not a fixed NTFS volume with at least `3 GiB` free, and SHALL show the reason next to the action. After a download completes, the install handoff SHALL load the package that was just downloaded regardless of host architecture.

#### Scenario: Default drive becomes ineligible
- **WHEN** the remembered target drive is FAT32 or has less than `3 GiB` free
- **THEN** the primary install action stays disabled until an eligible drive is selected

#### Scenario: Handoff after cross-architecture download
- **WHEN** an `arm64` package is downloaded on an `x64` host and the user chooses Go to Install
- **THEN** the Install view inspects and shows that downloaded `arm64` package

### Requirement: Uninstall cleanup rows show detected locations
The Uninstall view SHALL show the actual user data directories, CLI config directory and detected `ANTHROPIC_*` variables returned by the inventory for each opt-in cleanup row, falling back to the documented default locations only when the inventory has none.

#### Scenario: Inventory returns concrete paths
- **WHEN** the inventory lists user data directories and a CLI config directory
- **THEN** each cleanup row displays those exact paths
