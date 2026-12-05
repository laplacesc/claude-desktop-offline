# Tasks

## 1. Workspace & Portable Foundation

- [x] 1.1 Initialize Cargo workspace (`Cargo.toml`, `crates/claude-core`, `crates/claude-win`, `src-tauri`), `.gitignore`, `LICENSE`, and frontend workspace (`ui/` with React 19, Vite, TypeScript, Tailwind CSS v4)
- [x] 1.2 Implement portable path resolution in `claude-core` (`pkg/`, `log/`, `config.json` adjacent to executable with read-only media fallback to temp directory and non-blocking warning)
- [x] 1.3 Implement portable `config.json` persistence (`zh-CN` / `en-US` language preference and `system` / `light` / `dark` theme mode) and structured per-run UTF-8 logger (returning `None` rather than a fictitious path on log creation failure)
- [x] 1.4 Implement shared bilingual (`zh-CN` / `en-US`) message catalog and Appx HRESULT error code explainer (`0x80073CF3`, `0x80073CF6`, `0x80073CF9`, `0x80073D02`, `0x80073D06`, `0x80073D19`, `0x80073D28`, `0x80070005`, `0x800B0109`) in `claude-core`

## 2. MSIX Package Trust & Two-Stage Downloader (`claude-core`)

- [x] 2.1 Implement MSIX ZIP reader and `AppxManifest.xml` parser (`zip` + `quick-xml`) extracting identity name (`Claude`), family/publisher, version, processor architecture, display name, execution aliases, and `windows.service` (`CoworkVMService`) requirement
- [x] 2.2 Implement `pkg/` package discovery (`Claude-<arch>.msix` priority, fallback to `Claude.msix`, then newest `.msix`), minimum 100 MiB size check, X.500 RDN normalizer, and strict Anthropic EV identity pinning (`CN="Anthropic, PBC"`, `O="Anthropic, PBC"`, `SERIALNUMBER=4860621`, `C=US`)
- [x] 2.3 Implement two-stage redirect resolver (`GET` without auto-follow on `claude.ai/api/desktop/win32/<arch>/msix/latest/redirect` capturing `307 Location` and version) and CDN `HEAD` metadata query (`Content-Length`, hex MD5 `ETag`)
- [x] 2.4 Implement isolated temp-directory streaming downloader (system TLS/proxy support, cancellation token, no cross-run byte-range resume), size/MD5/manifest/signature verification, verified local reuse, and atomic swap preserving existing valid files on failure

## 3. Core Deployment & Uninstall State Machines (`claude-core`)

- [x] 3.1 Define `PlatformAdapter` trait abstracting OS build/arch, servicing pending-reboot status, disk space/NTFS checks, Authenticode signature verification, Appx `PackageManager` & `ProvisionPackageForAllUsersAsync`, Registry sideloading, process enumeration/termination, SCM service queries, legacy Squirrel uninstall, and `ANTHROPIC_*` environment variable cleanup
- [x] 3.2 Implement install/upgrade/downgrade/migrate state machine (3 GiB unrounded threshold check, NTFS fixed-drive validation, servicing/ghost-service precheck, identical-version drive migration, `ForceUpdateFromAnyVersion` in-place downgrade without pre-uninstall fallback, `0x80073D28` service privilege guard, non-fatal license-less provisioning fallback)
- [x] 3.3 Implement uninstall & cleanup state machine (verified official install-root process ownership filter preserving external processes like `claude-code-helper`, package removal verification before service/alias cleanup, bounded-timeout legacy Squirrel removal, SCM `1060` absence & `1072`/registry ghost checks for `CoworkVMService`, 4 execution aliases cleanup, 3 opt-in cleanups for user data/`~/.claude`/`ANTHROPIC_*`, unmanaged firewall preservation notice)
- [x] 3.4 Write `claude-core` unit and mock-adapter integration tests covering RDN normalization, `pkg/` discovery priority, `307` two-stage download/reuse/cancel, 2.96 GiB precision, servicing/ghost checks, in-place downgrade guard, and uninstall sequencing (`cargo test`)

## 4. Native Windows Engine & On-Demand UAC Worker (`claude-win`)

- [x] 4.1 Implement Windows host inspection (`RtlGetVersion` / registry build, `GetNativeSystemInfo`, `GetDriveTypeW`, `GetVolumeInformationW`, `GetDiskFreeSpaceExW`, Windows Servicing pending-reboot keys) and Authenticode verification (`WinVerifyTrust` + `CryptQueryObject` + `CertNameToStrW`)
- [x] 4.2 Implement WinRT `PackageManager` integration (query packages, install with `ForceApplicationShutdown` / `ForceUpdateFromAnyVersion` and async progress callbacks, `FindPackageVolumes`, `AddPackageVolumeAsync`, `MovePackageToVolumeAsync`, `ProvisionPackageForAllUsersAsync`, `DeprovisionPackageForAllUsersAsync`, `RemovePackageAsync`)
- [x] 4.3 Implement Registry `AllowAllTrustedApps` sideloading unlock, `TlHelp32` + `QueryFullProcessImageNameW` path-scoped process termination, and native SCM service stop/delete/query (`ERROR_SERVICE_DOES_NOT_EXIST` 1060 vs `ERROR_SERVICE_MARKED_FOR_DELETE` 1072 + orphan registry check)
- [x] 4.4 Implement legacy Squirrel detection & bounded-timeout uninstaller (`%LOCALAPPDATA%\AnthropicClaude\Update.exe`), execution alias cleanup (`claude-desktop.exe` etc.), opt-in directory cleanup, and `ANTHROPIC_*` environment variable removal
- [x] 4.5 Implement ACL-restricted Named Pipe IPC server/client and `ShellExecuteW("runas")` `--worker` elevation with `OriginatingUserSid` verification, NDJSON progress streaming, and child exit-code reconciliation
- [x] 4.6 Implement WebView2 Runtime presence check and native Win32 fallback dialog (`TaskDialogIndirect` / `MessageBoxW`) with offline WebView2 link and CLI usage hint, plus `claude-win` protocol tests

## 5. Claude Brand UI & Tauri Integration (`ui/` & `src-tauri`)

- [x] 5.1 Design Claude Desktop Offline visual tokens (`#D97757` warm terracotta accent, warm light/dark surfaces, custom icon assets) and build shared shell: top environment status header, 4-view navigation (`Install & Migrate`, `Download`, `Uninstall & Cleanup`, `Logs & Diagnostics`), live `zh-CN` / `en-US` switcher, and theme toggle
- [x] 5.2 Wire `Install & Migrate` view to Tauri commands/events: file picker & drag-and-drop `.msix` inspection, EV signature/identity badge, NTFS drive selector, license-less provisioning toggle, downgrade confirmation modal, real-time step timeline, and Appx error guidance
- [x] 5.3 Wire `Download`, `Uninstall & Cleanup`, and `Logs & Diagnostics` views: architecture selector (`x64`/`arm64`) + resolved version + speed/cancel controls, pre-uninstall inventory (MSIX/`CoworkVMService`/Squirrel) + 3 default-unchecked opt-in checkboxes + safety notices, and log viewer + diagnostic summary copy + open `pkg/`/`log/`

## 6. Dual-Mode Entry, CI & Documentation

- [x] 6.1 Implement `src-tauri` single-binary entry dispatching: no-arg Tauri 2 GUI (with WebView2 precheck and portable UDF path), `--worker` elevated pipe worker, and `clap` headless CLI (`status`, `download`, `install`, `uninstall` with `AttachConsole` and `--json` output)
- [x] 6.2 Configure Tauri 2 release profile (`lto`, `strip`, embedded dist) to emit standalone portable `Claude-Offline.exe` for `x64` and `arm64`
- [x] 6.3 Add `.github/workflows/ci-release.yml` for frontend build, `cargo test --workspace --locked`, Windows `x64`/`arm64` portable executable builds, and release ZIP + `SHA256SUMS.txt` packaging
- [x] 6.4 Write bilingual `README.md` covering GUI usage, headless CLI flags, offline package placement (`pkg/Claude-<arch>.msix` / `pkg/Claude.msix`), and troubleshooting
