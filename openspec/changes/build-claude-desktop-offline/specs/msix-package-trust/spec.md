# msix-package-trust Specification

## Purpose

定义官方 Claude Desktop MSIX 安装包的本地自动发现、内部清单解析、数字签名验证与基于 X.500 RDN 归一化的 Anthropic EV 发布者身份固定校验规则，保证仅受信任且与本机兼容的官方安装包可以通过检查。

## ADDED Requirements

### Requirement: Automatic local MSIX package discovery with legacy filename compatibility
When no explicit package path is supplied, the system SHALL search `pkg/` by preferring `Claude-<arch>.msix` matching the host CPU architecture, then falling back to `Claude.msix`, and otherwise selecting the most recently modified `.msix` file.

#### Scenario: Architecture-matched file exists in pkg directory
- **WHEN** `pkg/` contains `Claude-x64.msix` alongside `Claude.msix` and another `.msix` file on an `x64` host
- **THEN** package resolution selects `Claude-x64.msix`

#### Scenario: Only legacy single-name Claude.msix exists
- **WHEN** `pkg/` contains `Claude.msix` and no `Claude-<arch>.msix` matching the host architecture
- **THEN** package resolution selects `Claude.msix`

#### Scenario: Only custom-named MSIX files exist in pkg directory
- **WHEN** `pkg/` contains custom-named `.msix` files without `Claude-<arch>.msix` or `Claude.msix`
- **THEN** package resolution selects the most recently modified `.msix` file

### Requirement: Package size and manifest validation
The system SHALL reject packages smaller than 100 MiB as incomplete and SHALL parse `AppxManifest.xml` inside the MSIX archive to extract identity name, version, processor architecture, publisher, display name, and whether a `windows.service` extension requires administrator privileges.

#### Scenario: Truncated or undersized package file
- **WHEN** the selected MSIX file size is below 100 MiB
- **THEN** validation fails with an incomplete-package error before deployment begins

#### Scenario: Host architecture mismatch
- **WHEN** the manifest `ProcessorArchitecture` does not match the expected architecture (`x64` or `arm64`)
- **THEN** validation fails with an explicit architecture mismatch error

### Requirement: Strict Anthropic EV identity and Authenticode signature pinning
The system SHALL verify both a valid Authenticode digital signature and exact official Anthropic identity (`Name = Claude`, manifest publisher matching Anthropic's official EV X.500 identity, and signer certificate subject matching normalized EV RDN attributes including `CN="Anthropic, PBC"`, `O="Anthropic, PBC"`, `SERIALNUMBER=4860621`, and `C=US`), and MUST NOT allow any force option to bypass identity, signature, or architecture checks.

#### Scenario: Valid signature with reordered RDN representation on Windows
- **WHEN** an official Anthropic `Claude.msix` carries a valid EV signature whose formatted certificate subject orders RDNs differently or formats state as `ST=California` instead of `S=California`
- **THEN** RDN-normalized trust verification recognizes the signer as matching the manifest publisher and accepts the package

#### Scenario: Valid signature from a non-Anthropic publisher
- **WHEN** an MSIX archive carries a valid Authenticode signature whose normalized signer subject or manifest publisher differs from Anthropic's pinned EV identity
- **THEN** trust verification rejects the package even when the force flag is enabled

#### Scenario: Unsigned or tampered MSIX package
- **WHEN** the package signature is missing, invalid, or broken by file modification
- **THEN** trust verification fails with a signature error and halts installation
