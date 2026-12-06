## MODIFIED Requirements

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
