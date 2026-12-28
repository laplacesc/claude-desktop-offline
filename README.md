# Claude Offline _(claude-desktop-offline)_

<p align="center">
  <img src="src-tauri/icons/source/app-icon.svg" width="128" height="128" alt="Claude Offline">
</p>

[![standard-readme compliant](https://img.shields.io/badge/readme%20style-standard-brightgreen.svg)](https://github.com/RichardLitt/standard-readme)

Portable Windows offline installer and manager for Claude Desktop

English | [简体中文](README.zh.md)

A portable offline installer, migration, official package downloader and safe uninstall tool for Claude Desktop on Windows, built with **Tauri 2 + Rust + native WinRT/Win32 APIs**. The Rust package is named `claude-offline`, not `claude-desktop-offline`.

No installation and no PowerShell execution policy setup: extract it to a USB drive or an intranet share and run it. A full command-line (CLI) mode is also included for silent deployment and automated operations.

> **Related project**: Looking for the same kind of portable offline installer for **ChatGPT Desktop**? See the sister project [**ChatGPT Offline**](https://github.com/laplacesc/chatgpt-offline): a portable single-file tool with the same Tauri 2 + Rust native WinRT/Win32 architecture for offline installation, cross-drive migration, official package download and safe uninstall of the ChatGPT desktop app.

## Table of Contents

- [Background](#background)
- [Install](#install)
- [Usage](#usage)
- [Portable directory layout](#portable-directory-layout)
- [Troubleshooting](#troubleshooting)
- [Repository layout](#repository-layout)
- [Maintainers](#maintainers)
- [Contributing](#contributing)
- [License](#license)

## Background

### Core features

- **Truly portable (Portable-First)**: a single `Claude-Offline.exe`. Packages, config and logs are stored next to the program by default (`./pkg`, `./config.json`, `./log`). If the media is read-only (such as a read-only USB drive or optical disc), it automatically falls back to `%TEMP%\Claude-Offline\` with a notice in the UI, without blocking startup (`./pkg` is still read from next to the program first).
- **Zero external script dependencies**: pure Rust calling native Windows WinRT/Win32 APIs (`PackageManager`, `WinVerifyTrust`, `OpenSCManagerW` and others), with no more PowerShell 5.1/7 differences, console mojibake or execution policy restrictions.
- **Strict security and trust baseline**:
  - **Pinned EV publisher signature**: enforces verification of `AppxManifest.xml` (`Name="Claude"`, `Family="Claude_pzs8sxrjxfjjc"`), the Windows Authenticode signature and the pinned **Anthropic, PBC** EV certificate subject (X.500 RDN normalization handles the order and comma format differences of `CertNameToStrW`).
  - **Secure UAC elevation channel**: when administrator rights are needed (such as registering the `CoworkVMService` system service or uninstall cleanup), a single UAC-elevated worker process is launched automatically and streams progress back over an ACL-restricted named pipe.
  - **In-place downgrade without data loss**: deploys in place with `ForceUpdateFromAnyVersion` and never uninstalls the user's existing version when a downgrade fails.
  - **Migration to a custom NTFS drive**: install or migrate to any fixed NTFS drive with `>= 3.00 GiB` free (checked exactly against `3,221,225,472` bytes; if the target drive has no registered package volume yet, `AddPackageVolumeAsync` is called to create one), with all-user provisioning without an external license (`ProvisionPackageForAllUsersAsync`).
  - **Precise process and service cleanup**: uninstall removes, in order, the MSIX package, all-user provisioning, the `CoworkVMService` service (SCM is polled after deletion to confirm it returns `1060`, not found) and orphaned registry entries, the legacy Squirrel install (`%LOCALAPPDATA%\AnthropicClaude`, with timeout protection against hangs) and 4 execution aliases. `claude-code-helper` is explicitly excluded when terminating owned processes, and `~/.claude`, app data, `ANTHROPIC_*` environment variables and external firewall rules are kept by default (each has an optional cleanup switch).
- **Secure two-stage official package downloader**: explicitly resolves the `307 Location` of `https://claude.ai/api/desktop/win32/{x64|arm64}/msix/latest/redirect` to `downloads.claude.ai`, sends a `HEAD` request to the target URL for `Content-Length` and the hexadecimal MD5 `ETag`, then downloads, verifies the signature and atomically writes to `./pkg`.
- **Bilingual desktop workbench UI and unified icon family**: uses the **Anthropic Warm Paper Craft (warm terracotta `#D97757` / `#E08364`)** desktop workbench layout: a global top bar with live host status, a portable mode card pinned in the left sidebar, a window-wide `.msix` / `.msixbundle` drag-and-drop overlay, a fixed bottom action bar and an expandable 6-step task drawer. Supports live `zh-CN` / `en-US` switching and System/Light/Dark themes, with no external CDN font dependencies. The app icon shares the rounded-square and offline package badge family syntax with the sister project `ChatGPT Offline`, embeds a 7-layer 16–256px RGBA ICO and is generated deterministically from SVG source files.

## Install

Download the portable package for your architecture (`claude-desktop-offline_<version>_windows_amd64.zip` or `claude-desktop-offline_<version>_windows_arm64.zip`) from [GitHub Releases](https://github.com/laplacesc/claude-desktop-offline/releases), check it against `claude-desktop-offline_<version>_checksums.txt` and extract it. Using the GitHub CLI for x64:

```powershell
gh release download --repo laplacesc/claude-desktop-offline --pattern 'claude-desktop-offline_*_windows_amd64.zip' --pattern 'claude-desktop-offline_*_checksums.txt'
Get-FileHash .\claude-desktop-offline_*_windows_amd64.zip -Algorithm SHA256
Expand-Archive (Get-Item .\claude-desktop-offline_*_windows_amd64.zip) -DestinationPath .\Claude-Offline
```

### Build from source

Requirements: Windows 10 (19041+) / Windows 11, Rust 1.85+ (MSVC toolchain), Node.js 22+.

```powershell
# 1. Build the frontend static assets
cd ui
npm ci
npm run build
cd ..

# 2. Run the Rust unit and contract tests
cargo test --workspace --locked

# 3. Build the single-file portable executable (x64)
cargo build --release --locked --target x86_64-pc-windows-msvc -p claude-offline
# Output: target\x86_64-pc-windows-msvc\release\Claude-Offline.exe
```

> Note: `src-tauri/Cargo.toml` enables the `custom-protocol` feature by default to embed the `ui/dist` static assets into the single-file portable build (so run `npm --prefix ui run build` first). To debug with frontend hot reload locally, start `npm --prefix ui run dev`, then use `cargo run -p claude-offline --no-default-features` to connect to `http://localhost:1420`.
>
> Icons: after editing `src-tauri/icons/source/*.svg`, run `npm --prefix ui run icons` to regenerate `src-tauri/icons/*` (PNG and ICO), then rebuild.

## Usage

### Graphical interface (GUI)

Double-click `Claude-Offline.exe`. The top status bar shows the installed version, Windows version and architecture, administrator rights, sideloading status and the language/theme switches; the bottom of the left sidebar keeps the portable mode card and the `./pkg` shortcut:

1. **Install & Update**: drag a `.msix`/`.msixbundle` package anywhere onto the window or browse for one; the Anthropic EV signature, version relationship (fresh install/upgrade/reinstall/downgrade) and `CoworkVMService` elevation requirement are checked automatically. Pick the target drive from the NTFS drive cards, which have capacity bars and an "Installed Here" mark, and follow live progress and `HRESULT` error explanations in the expandable 6-step task drawer at the bottom.
2. **Download MSIX**: choose the `x64` or `arm64` architecture (the recommended one for this machine is marked). Shows the official redirect channel and 4 live telemetry items (downloaded, speed, estimated time remaining, verification phase); after verification, one click on "Go to Install".
3. **Uninstall & Cleanup**: a 5-item live inventory at the top shows the MSIX package, all-user provisioning, `CoworkVMService`, legacy Squirrel and owned running processes. By default only related processes are safely terminated (excluding `claude-code-helper`); separate sections show 3 high-risk cleanup items that are unchecked by default (app data, `~/.claude` marked as high risk, detected `ANTHROPIC_*` environment variables) and the safety boundary notes.
4. **Logs & Diagnostics**: a full-height two-pane diagnostic workbench. The left pane has file name search and operation type tags (Install/Uninstall/Download); the right pane has `All`/`INFO`/`WARN`/`ERROR` level filters, keyword search in the log body, word wrap, line numbers and level coloring, one-click copy of the log body and the full diagnostic summary, automatic reload of the open log on refresh, and shortcuts to open `pkg/` and `log/`.

#### Screenshots

| Install & Update (Light) | Install & Update (Dark) |
|---|---|
| ![Install & Update (Light)](docs/screenshots/install.png) | ![Install & Update (Dark)](docs/screenshots/install-dark.png) |

| Download | Uninstall & Cleanup |
|---|---|
| ![Download](docs/screenshots/download.png) | ![Uninstall & Cleanup](docs/screenshots/uninstall.png) |

**Run Logs & Diagnostics**

![Run Logs & Diagnostics](docs/screenshots/logs.png)

### CLI

Call the same `Claude-Offline.exe` from PowerShell / CMD (it attaches to the parent console automatically and supports `--json` output):

```powershell
# Show the system environment, installed version, CoworkVMService, Squirrel and pending reboot status
.\Claude-Offline.exe status --json

# Download the latest official MSIX to the portable ./pkg directory
.\Claude-Offline.exe download --arch x64

# Install or migrate to a specific NTFS drive (e.g. D:)
.\Claude-Offline.exe install --package .\pkg\Claude.msix --drive D:

# In-place downgrade or forced reinstall
.\Claude-Offline.exe install --package .\pkg\Claude.msix --allow-downgrade

# Safe uninstall (keeps user data, CLI config and firewall rules by default)
.\Claude-Offline.exe uninstall --force

# Full uninstall, also removing user data, CLI config and environment variables
.\Claude-Offline.exe uninstall --force --remove-user-data --remove-cli-config --clean-env-vars
```

## Portable directory layout

```text
Claude-Offline-portable/
├── Claude-Offline.exe   # Main program (no arguments starts the GUI, a subcommand runs the CLI)
├── pkg/                 # Offline package directory (auto-detected by priority: Claude-<arch>.msix → Claude.msix → newest .msix)
├── log/                 # Timestamped diagnostic log for each install/uninstall
└── config.json          # Portable preferences (language, theme, last selected install drive)
```

## Troubleshooting

- **`0x80073D28` / service elevation failed**: the Claude Desktop manifest declares `CoworkVMService` (`windows.service`), which must be deployed with administrator rights; make sure you allowed elevation in the UAC prompt.
- **`0x80073CF6` or service status `1072` (Marked for Delete)**: the old `CoworkVMService` or Windows Servicing is waiting for a reboot; reboot Windows first, then run the installation again.
- **`0x80073CF9` / not enough space on the system or target drive**: migration to a non-system drive requires at least `3 GiB` (`3,221,225,472` bytes) free on the target fixed NTFS partition.
- **Running from read-only media**: when the directory containing `Claude-Offline.exe` is not writable, `pkg/` is still read from next to the executable, and logs and config are written to `%TEMP%\Claude-Offline\` automatically.

## Repository layout

```text
├── crates/
│   ├── claude-core/    # Pure Rust domain logic (portable paths, MSIX parsing and EV trust policy, downloader, state machine, error codes)
│   └── claude-win/     # Native Windows WinRT/Win32 adapter layer and ACL-restricted named pipe UAC elevation worker
├── src-tauri/          # Tauri 2 desktop host, IPC commands and clap CLI entry point
├── ui/                 # React 19 + TypeScript + Tailwind v4 desktop workbench frontend
└── .github/workflows/  # Windows x64 / arm64 automated test and portable package build/release pipeline
```

## Maintainers

[@laplacesc](https://github.com/laplacesc)

## Contributing

Ask questions in [GitHub issues](https://github.com/laplacesc/claude-desktop-offline/issues). Pull requests are accepted; CI builds the frontend, runs `cargo test --workspace --locked` and `cargo clippy --workspace --all-targets --locked -- -D warnings`, and builds the x64 and arm64 executables.

## License

[MIT](LICENSE) © laplacesc
