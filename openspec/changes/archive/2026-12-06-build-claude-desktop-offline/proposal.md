# Proposal

## Why

现有的 Claude Desktop 离线部署方案（参考 `xqnode/claude-code-desktop-offline`）依赖多份 PowerShell 5.1 与 `.bat` 脚本协同运行，存在跨盘迁移与原地无损降级缺失、脚本编码与终端环境脆弱、缺少图形界面与结构化诊断日志、以及无统一官方 EV 签名与下载完整性校验等痛点。本仓库（`claude-desktop-offline`）将借鉴 `laplacesc/chatgpt-offline` 已验证的 Tauri 2 + 原生 Rust Windows 引擎架构，从零构建单文件便携版 `Claude-Offline.exe`，同时针对 Anthropic 官方 MSIX 分发协议、DigiCert EV 身份证书、`CoworkVMService` 系统服务与旧版 Squirrel 安装器等 Claude 特有行为完成深度适配。

## What Changes

- **新建便携单可执行架构**：采用 Rust Workspace（`crates/claude-core`、`crates/claude-win`、`src-tauri`）与 React 19 + TypeScript + Tailwind CSS v4 前端，编译为单文件便携可执行程序 `Claude-Offline.exe`（同时提供 `x64` 与 `arm64` 产物）。
- **双阶段官方包下载器**：适配 `https://claude.ai/api/desktop/win32/{x64|arm64}/msix/latest/redirect` 对 `HEAD` 返回 `405` 的机制，先通过不自动跟随的 `GET` 获取 `307` 重定向中的版本号与 `downloads.claude.ai` 目标地址，再对 CDN 执行 `HEAD` 体积预检、隔离临时目录流式下载及 MD5/大小/验签原子替换（无独立 License XML）。
- **Anthropic EV 签名与 RDN 信任校验**：解析 `AppxManifest.xml` 并调用 `WinVerifyTrust` + `CryptQueryObject`，结合 X.500 RDN 字段比对（`CN="Anthropic, PBC"`、`O="Anthropic, PBC"`、`SERIALNUMBER=4860621`、`C=US`）与 `Name = Claude`、`Family = Claude_pzs8sxrjxfjjc` 身份固定校验；本地发现优先匹配 `pkg/Claude-<arch>.msix` 并向后兼容 `pkg/Claude.msix`。
- **原生 Windows 部署、迁移与增强卸载引擎**：通过 WinRT `PackageManager` 实现原地安装、强制同版修复、`ForceUpdateFromAnyVersion` 安全原地降级、自定义 NTFS 固定盘符迁移及 `ProvisionPackageForAllUsersAsync` 无许可证整机预置；结合按需 UAC 命名管道提权（校验 `OriginatingUserSid`）、Windows `Servicing` 待重启预检、`CoworkVMService` 幽灵态（`1072` / 残留注册表）与 SCM `1060` 确认、已验证安装根路径进程终止（避免误杀 `claude-code-helper`）、旧版 Squirrel 自动检测卸载，以及默认不勾选的 3 项 Opt-in 清理（应用数据目录、`~/.claude`、`ANTHROPIC_*` 环境变量）。
- **4 视图桌面 UI 与无头 CLI**：提供支持浅/深主题、中英实时切换、`.msix` 拖放验包与实时步骤时间线的 4 视图桌面界面（Claude 暖陶土色系 `#D97757`），以及面向自动化的 `status`、`download`、`install`、`uninstall` 无头子命令。

## Capabilities

### New Capabilities
- `portable-runtime`: 单文件便携目录解析（`pkg/`、`log/`、`config.json`）、只读介质安全回退、GUI/CLI/UAC Worker 三模式入口分发、WebView2 缺失本地引导及双语/主题首选项持久化。
- `msix-package-trust`: `pkg/` 自动发现（含 `Claude-<arch>.msix` 与 `Claude.msix` 兼容）、安装包最小体积与 `AppxManifest.xml` 解析，以及基于 Authenticode 与 X.500 RDN 的 Anthropic EV 发布者身份固定校验。
- `official-package-downloader`: Anthropic `307` 重定向官方下载端点解析、CDN `HEAD` 体积/ETag 预检、隔离临时目录无断点续传流式下载、本地已验证包复用、原子替换与用户取消清理。
- `native-desktop-deployment`: 原生 Windows 前提检查（含 `Servicing` 重启预检）、按需 UAC 管道提权与来源账户 SID 校验、WinRT 安装/原地降级/跨盘迁移/无许可证整机预置、旧版 Squirrel 卸载、`CoworkVMService` SCM 状态确认与 3 项 Opt-in 清理契约。
- `desktop-ui-and-cli`: 基于 Claude 视觉风格的 4 视图 Tauri 桌面界面（安装与迁移、下载、卸载与清理、日志与诊断）、拖放验包、实时 `zh-CN`/`en-US` 切换与自动化无头 CLI 子命令规范。

### Modified Capabilities
- （无，本仓库为全新构建，当前尚无既有 capability spec。）

## Impact

- **仓库结构**：从零建立 Cargo Workspace（`Cargo.toml`、`crates/claude-core`、`crates/claude-win`、`src-tauri`）、前端目录（`ui/`）、CI 发布流水线（`.github/workflows/ci-release.yml`）与项目文档（`README.md`）。
- **外部依赖与运行前提**：构建端依赖 Rust 工具链（`x86_64-pc-windows-msvc` / `aarch64-pc-windows-msvc`）、Node.js 与 Tauri 2；目标 Windows 端需 Windows 10 Build 19041+（64 位 `x64` 或 `arm64`），GUI 模式依赖 WebView2 Runtime（缺失时由原生对话框引导且 CLI 模式仍可用）。
- **用户数据安全**：默认卸载与更新流程不主动删除用户对话/应用数据、`%USERPROFILE%\.claude`、`ANTHROPIC_*` 环境变量或系统防火墙规则，降低误删风险。
