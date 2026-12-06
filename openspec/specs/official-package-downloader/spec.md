# official-package-downloader Specification

## Purpose

定义从 Anthropic 官方重定向源获取 Claude Desktop MSIX 安装包的两阶段下载协议、完整性校验、本地安全复用、原子替换机制及用户取消清理语义，防止断线拼接或损坏包污染本地包库。

## Requirements

### Requirement: Official redirect resolution and target architecture selection
The downloader SHALL resolve the target package URL from `https://claude.ai/api/desktop/win32/<arch>/msix/latest/redirect` using a `GET` redirect probe (without sending `HEAD` to the redirect endpoint), extract the release version and `downloads.claude.ai` target URL, and support both automatic host-architecture detection and explicit `x64`/`arm64` selection for offline transfer.

#### Scenario: Two-stage redirect resolution for x64 or arm64
- **WHEN** the user initiates a download for `x64` or `arm64`
- **THEN** the downloader probes the redirect endpoint via `GET` without auto-following, captures the `307` target URL and release version, and queries the resolved CDN URL via `HEAD` for exact size and `ETag` metadata

#### Scenario: Cross-architecture offline download
- **WHEN** a user on an `x64` machine requests downloading the `arm64` package
- **THEN** the downloader fetches the `arm64` release, writes it as `Claude-arm64.msix`, and validates it against the `arm64` architecture expectation

#### Scenario: Unsupported 32-bit host in automatic mode
- **WHEN** automatic architecture detection resolves to `x86`
- **THEN** the downloader aborts immediately with an unsupported architecture error

### Requirement: Atomic temp-directory download without cross-run resume
The downloader SHALL stream incoming bytes to an isolated temporary directory without cross-run byte-range resumption, retain the `.msix` file extension on the staged file inside the isolated temporary directory so Windows Authenticode (`WinVerifyTrust` / `AppxSip.dll`) recognizes the MSIX subject interface package, verify expected `Content-Length` (when available from CDN `HEAD`), MD5 digest (when CDN `ETag` provides a 32-character hex digest), manifest identity, target architecture, and Authenticode signature before atomically replacing the destination file, and preserve any existing valid local file on failure.

#### Scenario: Interrupted transfer or failed validation leaves existing package intact
- **WHEN** an existing valid `Claude-x64.msix` is present and a forced re-download fails mid-stream or fails size, digest, or signature verification
- **THEN** the temporary download directory is cleaned up, the operation returns an error, and the original local `Claude-x64.msix` remains untouched

#### Scenario: Content-Length or digest mismatch after download
- **WHEN** the resolved CDN reports a positive `Content-Length` or hex MD5 `ETag` that differs from the downloaded temporary file
- **THEN** the downloader rejects the file before replacing the destination and deletes the temporary artifact

#### Scenario: Authenticode verification on staged MSIX file
- **WHEN** a fresh official MSIX download finishes streaming into the isolated temporary directory and invokes `AuthenticodeVerifier::verify_file`
- **THEN** the file path passed to verification retains a `.msix` extension inside the hidden staging directory so Windows `WinVerifyTrust` invokes `AppxSip.dll` instead of failing with `0x800B0003` (`TRUST_E_SUBJECT_FORM_UNKNOWN`)

### Requirement: Verified local package reuse
When the destination MSIX already exists and force re-download is not requested, the downloader SHALL reuse the local file only if its size matches the resolved remote `Content-Length` (when known), its MD5 matches the remote hex `ETag` (when present), and it passes full manifest, architecture, and signature verification.

#### Scenario: Corrupted local file of identical size
- **WHEN** a local `Claude-x64.msix` has the exact same byte length as the remote file but fails digest, manifest, or signature verification
- **THEN** the downloader refuses to reuse it and performs a fresh full download

#### Scenario: Valid local file matching remote metadata
- **WHEN** a local `Claude-x64.msix` matches the remote byte length and digest (when present) and passes full trust verification without `--force`
- **THEN** the downloader reuses the local file and skips re-downloading the MSIX payload

### Requirement: Prompt cancellation with full temporary cleanup
The downloader SHALL support user-initiated cancellation from both GUI and CLI, promptly aborting the active network stream and removing all temporary download artifacts without leaving partial `.msix` files in the output directory.

#### Scenario: User cancels an in-progress download
- **WHEN** the user cancels an active MSIX download from the GUI or interrupts the CLI
- **THEN** the HTTP stream aborts promptly, temporary files are removed, and no partial `.msix` appears in the output directory
