# Claude Offline

绿色单文件 **Claude Desktop** Windows 离线安装、官方下载与卸载管理工具（Tauri 2 + Rust + React）。

Portable single-file Windows offline installer, official package downloader, and clean uninstaller for **Claude Desktop**.

> **相关项目**：需要 **ChatGPT Desktop** 同款便携离线安装器？欢迎查看姊妹项目 [**ChatGPT Offline**](https://github.com/laplacesc/chatgpt-offline) —— 同样基于 Tauri 2 + Rust 原生 WinRT/Win32 架构的绿色单文件 ChatGPT 桌面端离线安装、跨盘迁移、官方包下载与安全卸载工具。
>
> **Related**: Looking for the same portable offline installer for **ChatGPT Desktop**? Check out our sister project [**ChatGPT Offline**](https://github.com/laplacesc/chatgpt-offline) — a single-file Windows offline installer, drive migrator, official package downloader, and clean uninstaller built with the same Tauri 2 + Rust native WinRT/Win32 architecture.

---

## 中文说明

### 核心特性

- **绿色单文件便携运行**：单文件 `Claude-Offline.exe`，配置（`config.json`）、日志（`log/`）与安装包（`pkg/`）就地存放；在光盘或只读目录运行时自动回退至 `%TEMP%\Claude-Offline`。
- **双模式入口**：
  - 双击运行进入 **Claude 暖陶土（Terracotta `#D97757`）** 桌面界面（支持拖拽 `.msix` / `.msixbundle`、系统/浅色/深色主题、中英文切换）。
  - 命令行模式支持 `status`、`download`、`install`、`uninstall` 与 `--json` 结构化输出。
- **官方下载与两段式校验**：
  - 显式解析 `https://claude.ai/api/desktop/win32/{x64|arm64}/msix/latest/redirect` 的 `307 Location` 至 `downloads.claude.ai`，对目标 URL 执行 `HEAD` 查询获取 `Content-Length` 与十六进制 MD5 `ETag`。
  - 验证 `AppxManifest.xml`（`Name="Claude"`、`Family="Claude_pzs8sxrjxfjjc"`）与 Windows Authenticode 签名及固定 **Anthropic, PBC** EV 证书主体（通过 X.500 RDN 规范化兼容 `CertNameToStrW` 顺序与逗号格式差异）。
- **原生 WinRT MSIX 部署与 CoworkVMService 管理**：
  - 直接通过 WinRT `PackageManager` 执行安装、跨盘迁移（3 GiB NTFS 可用空间校验）、原地降级（`ForceUpdateFromAnyVersion`）与无外部 License 的全用户预置（`ProvisionPackageForAllUsersAsync`）。
  - 检测到需要管理员权限（如注册 `CoworkVMService` 系统服务）时自动弹出单次 UAC 提权工作进程，通过限制 ACL 的命名管道实时回传进度。
- **彻底卸载与安全边界**：
  - 依次移除 MSIX 包、全用户预置、`CoworkVMService` 服务及孤立注册表项、遗留 Squirrel（`%LOCALAPPDATA%\AnthropicClaude`）安装与 4 个执行别名。
  - 终止自有进程时明确排除 `claude-code-helper`，默认保留 `~/.claude`、应用数据、`ANTHROPIC_*` 环境变量与外部防火墙规则（数据与环境变量均提供可选清理开关）。

### 界面截图

| 安装与更新（浅色） | 安装与更新（深色） |
|---|---|
| ![安装与更新（浅色）](docs/screenshots/install.png) | ![安装与更新（深色）](docs/screenshots/install-dark.png) |

| 官方包下载 | 卸载与清理 |
|---|---|
| ![官方包下载](docs/screenshots/download.png) | ![卸载与清理](docs/screenshots/uninstall.png) |

| 运行日志与诊断 | |
|---|---|
| ![运行日志与诊断](docs/screenshots/logs.png) | |

### 离线包放置规则

将从官方获取的 MSIX 放入程序同级 `pkg/` 目录，按以下优先级自动识别：
1. `pkg/Claude-<arch>.msix`（例如 `pkg/Claude-x64.msix` 或 `pkg/Claude-arm64.msix`）
2. `pkg/Claude.msix`
3. `pkg/` 目录中修改时间最新的 `.msix` 文件

### CLI 用法

```powershell
# 查看系统环境、已安装版本、CoworkVMService、Squirrel 与挂起重启状态
Claude-Offline.exe status [--json]

# 下载官方最新 MSIX 至 pkg/ 目录
Claude-Offline.exe download [--arch x64|arm64] [--force] [--json]

# 离线安装、升级或跨盘迁移
Claude-Offline.exe install [--package pkg\Claude.msix] [--drive D:] [--force] [--skip-provision] [--allow-downgrade] [--json]

# 卸载并按需清理
Claude-Offline.exe uninstall [--force] [--remove-user-data] [--remove-cli-config] [--clean-env-vars] [--json]
```

### 常见问题排查

- **`0x80073D28` / 服务提权失败**：Claude Desktop 清单声明了 `CoworkVMService`（`windows.service`），必须使用管理员权限部署；请确认 UAC 弹窗已允许提权。
- **`0x80073CF6` 或服务状态 `1072`（Marked for Delete）**：旧版 `CoworkVMService` 或 Windows Servicing 处于挂起重启状态；请先重启 Windows 后再重新运行安装。
- **`0x80073CF9` / 系统盘或目标盘空间不足**：非系统盘迁移要求目标固定 NTFS 分区至少保留 `3 GiB`（3,221,225,472 字节）可用空间。
- **只读介质运行**：当 `Claude-Offline.exe` 所在目录不可写时，`pkg/` 仍从可执行文件旁读取，日志与配置自动写入 `%TEMP%\Claude-Offline\`。

---

## English Guide

### Key Features

- **Portable Single Executable**: `Claude-Offline.exe` stores `pkg/`, `log/`, and `config.json` alongside itself, falling back seamlessly to `%TEMP%\Claude-Offline` on read-only media.
- **Dual-Mode Entry**:
  - Launch with no arguments for the Tauri 2 GUI (drag-and-drop `.msix` inspection, live `zh-CN` / `en-US` switcher, `system` / `light` / `dark` themes).
  - Run `status`, `download`, `install`, or `uninstall` in headless CLI mode with optional `--json` output.
- **Official Two-Stage Downloader & EV Trust**:
  - Resolves `claude.ai/api/desktop/win32/{x64|arm64}/msix/latest/redirect` (`307 Location` -> `downloads.claude.ai`), checks `Content-Length` and `ETag` MD5 via `HEAD`, and verifies `AppxManifest.xml` (`Claude_pzs8sxrjxfjjc`) plus pinned **Anthropic, PBC** Authenticode EV RDN attributes (`CN`, `O`, `SERIALNUMBER=4860621`, `C=US`).
- **Native WinRT Deployment & Clean Uninstall**:
  - Uses WinRT `PackageManager` (`AddPackageByUriAsync`, `MovePackageToVolumeAsync`, `ProvisionPackageForAllUsersAsync`), on-demand ACL-restricted named-pipe UAC worker, legacy Squirrel cleanup, `CoworkVMService` SCM verification (`1060` vs `1072`), and safe process ownership filtering (`claude-code-helper` is never terminated).

### Offline Package Placement

Place downloaded packages inside `pkg/` next to `Claude-Offline.exe`:
1. `pkg/Claude-<arch>.msix` (`Claude-x64.msix` or `Claude-arm64.msix`)
2. `pkg/Claude.msix`
3. Newest `.msix` in `pkg/`

### Local Build

```powershell
# 1. Build frontend assets
npm --prefix ui ci
npm --prefix ui run build

# 2. Run workspace tests
cargo test --workspace --locked

# 3. Build portable executable
cargo build --release --locked -p claude-offline
```
