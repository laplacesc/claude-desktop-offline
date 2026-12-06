# desktop-ui-and-cli Specification

## Purpose

定义面向 Claude Desktop 的四视图便携桌面界面交互契约与双模式无头命令行接口规范，覆盖 Claude 品牌视觉主题、实时进度反馈、错误码解析、安装文件拖放、中英双语切换与自动化装机参数。

## Requirements

### Requirement: Four-view desktop navigation and live environment header
The desktop GUI SHALL provide a top status bar displaying host OS build, architecture, privilege status, and installed Claude Desktop state alongside a four-view sidebar navigation (`Install / Migrate`, `Download`, `Uninstall / Cleanup`, `Logs / Diagnostics`) styled with Claude's warm terracotta accent (`#D97757`) in both light and dark themes.

#### Scenario: Startup environment inspection in GUI
- **WHEN** the user opens `Claude-Offline.exe` in GUI mode
- **THEN** the top status bar and Install view automatically reflect detected host readiness, any installed `Claude` MSIX or legacy Squirrel state, and any valid `.msix` discovered in `pkg/`

### Requirement: Drag-and-drop MSIX selection and real-time progress streaming
The Install view SHALL allow selecting an `.msix` file via file picker or drag-and-drop, display parsed package identity/version/architecture and Anthropic EV Authenticode signature status before deployment, and render real-time step progress and human-readable Appx error explanations (`0x80073CF3`, `0x80073CF6`, `0x80073CF9`, `0x80073D02`, `0x80073D06`, `0x80073D19`, `0x80073D28`, `0x80070005`, `0x800B0109`).

#### Scenario: Dropping a mismatched or unsigned MSIX onto the Install view
- **WHEN** the user drops an `.msix` file with an invalid signature, non-Anthropic publisher, or wrong CPU architecture onto the Install view
- **THEN** the package card immediately surfaces the verification failure reason and disables the install action until a valid package is chosen

### Requirement: Dedicated Download, Uninstall, and Diagnostics views
The Download view SHALL support architecture selection (`x64`/`arm64`), resolved version display, byte/percentage progress, and cancellation; the Uninstall view SHALL display pre-uninstall inventory (MSIX, `CoworkVMService`, legacy Squirrel) and three default-unchecked opt-in checkboxes (user data, `~/.claude`, `ANTHROPIC_*` environment variables); and the Logs view SHALL browse historical run logs, export diagnostic summaries, and open `pkg/` or `log/`.

#### Scenario: Opt-in cleanup warnings in Uninstall view
- **WHEN** the user navigates to the Uninstall view
- **THEN** the user data, `~/.claude`, and `ANTHROPIC_*` cleanup checkboxes default to unchecked, and a visible notice states that Windows may still remove packaged app data and that firewall rules are never auto-deleted

### Requirement: Live bilingual switching between Simplified Chinese and English
The GUI SHALL provide an immediate language toggle between `简体中文` (`zh-CN`) and `English` (`en-US`) that updates all navigation labels, status badges, step logs, and translated Appx error descriptions without requiring an application restart.

#### Scenario: Toggling language mid-session
- **WHEN** the user switches the language toggle from `zh-CN` to `en-US`
- **THEN** all visible UI text updates immediately to English and persists to `config.json` when writable

### Requirement: Headless CLI subcommands for automated provisioning
The executable SHALL expose `status`, `download`, `install`, and `uninstall` subcommands supporting scripted flags (`--arch`, `--out-dir`, `--package`, `--drive`, `--force`, `--skip-provision`, `--remove-user-data`, `--remove-cli-config`, `--clean-env-vars`, `--clean-firewall`, `--json`, `--lang`) without opening any GUI window.

#### Scenario: Automated batch installation via CLI
- **WHEN** an administrator runs `Claude-Offline.exe install --drive D: --force`
- **THEN** the executable runs headlessly in the console, prints step progress (or JSON events with `--json`), and exits `0` on verified success or non-zero on failure

### Requirement: Persistent desktop workbench shell and global environment header
The desktop GUI SHALL render a full-viewport workbench with a fixed top status bar, a fixed left navigation rail covering all four views (`Install`, `Download`, `Uninstall`, `Logs`), and an adaptive main workspace. The top bar SHALL display the brand mark, installed version, Windows build and architecture, privilege and sideloading states, and language (`zh-CN` / `en-US`) and theme (`system` / `light` / `dark`) controls, while the rail footer SHALL show portable mode and `pkg/` status.

#### Scenario: Startup workbench inspection across views
- **WHEN** the user launches `Claude-Offline.exe` in GUI mode and switches between any of the four navigation views
- **THEN** the top status bar continuously displays current host OS build, architecture, privilege status, sideloading state, and installed Claude version, and the left rail footer reflects live portable mode, `pkg/` package status, and a shortcut to open `pkg/`

#### Scenario: Read-only execution media indicator
- **WHEN** the executable is launched from a read-only directory
- **THEN** the portable status card in the left rail clearly indicates read-only mode with an explanation that configuration and logs redirect to temporary storage while `pkg/` continues reading alongside the executable

### Requirement: Drag-and-drop MSIX inspection and EV trust gating
The Install view SHALL accept `.msix` and `.msixbundle` files via file picker or window-wide drag-and-drop with visible drag-hover feedback. Before deployment, it SHALL display package identity, version relation (`fresh`, `upgrade`, `same`, `downgrade`), architecture, file size, `CoworkVMService` elevation requirement, and Anthropic EV Authenticode verification status, blocking installation when trust fails or a downgrade is unconfirmed.

#### Scenario: Dragging an MSIX file over the application window
- **WHEN** the user drags a file over the desktop window
- **THEN** the UI presents a clear drop-target highlight overlay, and dropping a `.msix` or `.msixbundle` file switches to the Install view and inspects the dropped package

#### Scenario: Blocking untrusted or unconfirmed downgrade deployment
- **WHEN** the selected package fails Anthropic EV signature/identity verification, or represents a version downgrade while the explicit downgrade confirmation option remains unchecked
- **THEN** the package card surfaces the failure or downgrade notice and the primary install action in the bottom action bar remains disabled until resolved

### Requirement: NTFS drive capacity cards with installed-drive indicator
Target drive selection in the Install view SHALL render fixed drives with filesystem badges, capacity usage bars, free and total space, and an indicator marking the drive where Claude Desktop is currently installed. Non-NTFS drives and drives with less than `3 GiB` free space SHALL be visibly disabled with their reason.

#### Scenario: Highlighting installed drive and disabling ineligible drives
- **WHEN** the host has an NTFS drive currently holding Claude Desktop alongside an ineligible drive (non-NTFS or under `3 GiB` free)
- **THEN** the installed NTFS drive displays an installed-here badge with its capacity usage bar, and the ineligible drive cannot be selected and shows why it is disabled

### Requirement: Sticky bottom action bar and expandable task progress drawer
The Install, Download, and Uninstall views SHALL anchor a persistent bottom action bar showing a summary and primary CTA within the `920x660` to `1080x760` viewport. When an install or uninstall job runs, completes, or fails, an expandable progress drawer docked above the action bar SHALL display step progression, monospace step logs, verified results, and structured Appx HRESULT explanations.

#### Scenario: Streaming install progress while switching tabs
- **WHEN** an install deployment is actively emitting progress events and the user temporarily views another navigation tab before returning
- **THEN** deployment progress events remain associated with the active install job rather than leaking into the Uninstall view, and the docked stepper drawer preserves the full step log and final outcome

#### Scenario: Displaying structured Appx deployment failure
- **WHEN** an installation fails with a known HRESULT (`0x80073CF3`, `0x80073CF6`, `0x80073CF9`, `0x80073D02`, `0x80073D06`, `0x80073D19`, `0x80073D28`, `0x80070005`, `0x800B0109`)
- **THEN** the docked progress drawer displays the error code, HRESULT value, localized explanation, and actionable hint without requiring the user to scroll past unrelated forms

### Requirement: Official Download workbench with live telemetry and install handoff
The Download view SHALL provide architecture selection (`x64` / `arm64`) with host-recommended indication, official redirect channel summary, force re-download toggle, real-time progress telemetry (resolved version, percentage bar, downloaded/total bytes, transfer speed, ETA, verification phase), cancellation while busy, and a direct handoff action to switch to the Install view once verified.

#### Scenario: Completing or reusing a verified official package
- **WHEN** a download completes verification or reuses an already verified local official package
- **THEN** the Download view shows the verified version, architecture, size, and local path alongside an action button that navigates directly to the Install view with the newly ready package loaded

### Requirement: Uninstall inventory, separated opt-in cleanup, and safety boundaries
The Uninstall view SHALL display a five-item pre-uninstall inventory (MSIX packages, all-user provisioning, `CoworkVMService`, legacy Squirrel, running owned processes) with manual refresh, a default-checked safe process kill option excluding `claude-code-helper`, and a visually separated opt-in section with three default-unchecked items (app data, high-risk `~/.claude`, `ANTHROPIC_*` env vars) plus a safety boundary notice. Entering or refreshing the Uninstall view as a standard (non-elevated) user SHALL populate real inventory values instead of stalling on placeholder dashes (`—`), and if inventory detection fails, the view SHALL surface a localized non-blocking error banner with retry capability rather than silently remaining in an indefinite loading state.

#### Scenario: Default safe state on entering Uninstall view
- **WHEN** the user opens the Uninstall view
- **THEN** the three opt-in cleanup checkboxes default to unchecked with monospace path or detected `ANTHROPIC_*` variable tags, `~/.claude` is marked high-risk, and the safety boundary notice states Windows may remove packaged app data while external firewall rules are never auto-deleted

#### Scenario: Non-elevated user loads live pre-uninstall inventory
- **WHEN** a non-elevated standard user navigates to the Uninstall view or clicks Refresh
- **THEN** all five inventory cards populate with actual detected host counts and states (e.g., `0`, absent/running service status, `0` processes) without requiring UAC elevation

#### Scenario: Surfacing inventory detection failure with retry
- **WHEN** the `get_uninstall_inventory` IPC call rejects with an error
- **THEN** the Uninstall view exits the loading placeholder state, displays a localized error banner describing the failure, and keeps the Refresh button enabled so the user can retry detection

### Requirement: Full-height filterable Logs and Diagnostics workbench
The Logs view SHALL fill the available workspace height with a split-pane layout: a searchable left list of historical log files tagged by operation type (install, uninstall, download) and a right viewer providing level filtering (`All`, `INFO`, `WARN`, `ERROR`), word-wrap toggle, line-numbered level-highlighted monospace output, copy log content, copy structured diagnostic summary, refresh, and quick buttons to open `pkg/` and `log/`.

#### Scenario: Filtering log entries and exporting diagnostic summary
- **WHEN** the user selects a log file, filters by `WARN` or `ERROR`, and clicks Copy Diagnostic Summary
- **THEN** the viewer displays only matching log lines with preserved line context and copies host status, service/Squirrel/servicing diagnostics, and active log tail to the clipboard with confirmation feedback

### Requirement: Offline-safe dual-theme visual system, bilingual switching, and CLI parity
The GUI SHALL implement light, dark, and system-following themes styled with Claude's warm terracotta accent (`#D97757` light / `#E08364` dark) and warm paper/obsidian surfaces using only locally bundled assets and system font stacks compatible with strict `default-src 'self'` CSP, support live `zh-CN` / `en-US` switching persisted to writable `config.json` without restart, and preserve all headless CLI subcommands (`status`, `download`, `install`, `uninstall`) and flags unchanged.

#### Scenario: Toggling language and theme at runtime under offline CSP
- **WHEN** the user switches language between `zh-CN` and `en-US` or switches theme across `system`, `light`, and `dark` with no network access
- **THEN** all labels, status pills, stepper items, filters, and error hints update immediately with zero blocked external asset requests and persist to `config.json` when writable
