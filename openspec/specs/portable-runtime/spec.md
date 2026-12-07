# portable-runtime Specification

## Purpose

定义 `Claude-Offline.exe` 单文件便携应用的运行目录解析、本地状态持久化、只读介质安全回退、系统运行时缺失引导以及双语与主题首选项管理行为，确保程序在离线与受限环境中免安装稳定运行。

## Requirements

### Requirement: Portable directory resolution and read-only fallback
The application SHALL store and resolve its package directory (`pkg/`), log directory (`log/`), and configuration file (`config.json`) adjacent to the executable path by default, and SHALL fall back to a writable temporary directory for logs and runtime cache without crashing when the executable directory is read-only.

#### Scenario: Writable executable directory
- **WHEN** the application starts from a writable local folder or USB drive
- **THEN** it resolves `pkg/`, `log/`, and `config.json` in the same directory as the executable

#### Scenario: Read-only launch media
- **WHEN** the application starts from a read-only folder or write-protected media
- **THEN** it keeps reading `pkg/` from the executable directory, redirects `log/` and temporary runtime files to a writable temporary directory, and displays a non-blocking warning

### Requirement: Dual-mode entry dispatch
The single executable SHALL launch the desktop GUI when invoked with no operational arguments, execute headless command-line workflows when invoked with CLI subcommands, and execute elevated privileged operations when invoked with the internal worker mode flag.

#### Scenario: Double-click or empty argument launch
- **WHEN** the user launches `Claude-Offline.exe` with no arguments
- **THEN** the application starts the desktop graphical user interface

#### Scenario: Headless CLI invocation
- **WHEN** the user invokes `Claude-Offline.exe` with a CLI subcommand such as `status`, `download`, `install`, or `uninstall`
- **THEN** the application executes without opening a GUI window and exits with a deterministic status code

### Requirement: Missing WebView2 runtime handling
When launched in GUI mode on a system lacking a usable WebView2 Runtime, the application SHALL display a native system dialog guiding offline WebView2 installation and informing the user that CLI mode remains available without WebView2.

#### Scenario: GUI launch without WebView2 Runtime
- **WHEN** the user launches the GUI on a Windows 10 host where WebView2 Runtime is missing
- **THEN** the application presents a native error dialog with offline WebView2 guidance and CLI usage instructions instead of crashing silently

#### Scenario: CLI launch without WebView2 Runtime
- **WHEN** the user invokes any CLI subcommand on a host lacking WebView2 Runtime
- **THEN** the application executes the requested CLI command normally without requiring WebView2

### Requirement: Structured log creation integrity
The application SHALL create a timestamped UTF-8 log file per operation in the resolved log directory and MUST NOT report a log file path if directory or file creation fails.

#### Scenario: Log directory is blocked by a regular file
- **WHEN** log initialization runs while the target `log` path is occupied by an existing file or unwritable
- **THEN** the application records a warning, continues the operation if possible, and leaves the log path unset rather than returning a nonexistent path

### Requirement: Portable bilingual and theme preference persistence
The application SHALL persist the user's interface language preference (`zh-CN` or `en-US`) and theme mode (`system`, `light`, or `dark`) in the portable `config.json` when writable, defaulting to `zh-CN` and `system` when no valid preference exists.

#### Scenario: Switching and reloading language and theme preferences
- **WHEN** the user switches the interface language to English and selects dark theme in a writable portable directory, then restarts the application
- **THEN** the application loads `en-US` and dark theme from `config.json` and renders accordingly on startup

### Requirement: Self-contained embedded frontend in portable release builds
The portable `Claude-Offline.exe` binary compiled via the workspace release build (`cargo build --release -p claude-offline`) SHALL compile with Tauri's `custom-protocol` feature enabled by default so that the built `ui/dist` assets are embedded into the single executable and served offline without connecting to any local development server (`http://localhost:1420`). Local live-reload development against `devUrl` MAY opt out explicitly via `--no-default-features`.

#### Scenario: Standalone release launch without a dev server
- **WHEN** a user copies the release-built `Claude-Offline.exe` into an isolated offline directory with no Vite or localhost server running and launches it with no arguments
- **THEN** the WebView2 window loads the embedded frontend assets via Tauri's custom protocol and renders the interactive desktop workbench rather than `ERR_CONNECTION_REFUSED` against `http://localhost:1420`

#### Scenario: Live-reload development opt-out
- **WHEN** a developer runs the application with `--no-default-features` alongside the Vite dev server on `http://localhost:1420`
- **THEN** the debug/dev build connects to `devUrl` for hot-reload development while release builds remain self-contained by default

### Requirement: Log reading confined to the log directory
The GUI log reader SHALL accept only a bare log file name, SHALL reject names containing path separators or `..`, and SHALL resolve the file inside the resolved log directory.

#### Scenario: Path traversal attempt
- **WHEN** the frontend requests a log named `..\..\Windows\win.ini`
- **THEN** the request is rejected with an error and no file outside the log directory is read

### Requirement: WebView2 usability by version string
The application SHALL treat the WebView2 Runtime as missing when its registered version (`pv`) is absent, empty or `0.0.0.0`, and SHALL show the missing-runtime dialog in the active UI language. An already configured `WEBVIEW2_USER_DATA_FOLDER` SHALL be preserved.

#### Scenario: Runtime registered with an empty version
- **WHEN** the GUI starts and the WebView2 `pv` value is `0.0.0.0`
- **THEN** the localized missing-runtime dialog is shown instead of a blank window
