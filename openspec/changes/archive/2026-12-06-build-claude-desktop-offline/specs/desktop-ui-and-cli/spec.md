# desktop-ui-and-cli Specification

## Purpose

定义面向 Claude Desktop 的四视图便携桌面界面交互契约与双模式无头命令行接口规范，覆盖 Claude 品牌视觉主题、实时进度反馈、错误码解析、安装文件拖放、中英双语切换与自动化装机参数。

## ADDED Requirements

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
