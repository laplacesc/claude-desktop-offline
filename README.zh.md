# Claude Offline _(claude-desktop-offline)_

<p align="center">
  <img src="src-tauri/icons/source/app-icon.svg" width="128" height="128" alt="Claude Offline">
</p>

[![standard-readme compliant](https://img.shields.io/badge/readme%20style-standard-brightgreen.svg)](https://github.com/RichardLitt/standard-readme)

Claude Desktop 的 Windows 便携版离线安装与管理工具

[English](README.md) | 简体中文

一个基于 **Tauri 2 + Rust + WinRT/Win32 原生 API** 构建的 Windows 便携版 Claude Desktop 离线安装、迁移、官方包下载与安全卸载工具。Rust 包名为 `claude-offline`，而非 `claude-desktop-offline`。

无需安装、无需配置 PowerShell 执行策略，解压即可放进 U 盘或内网共享目录直接运行；同时保留完整的命令行（CLI）模式，方便静默部署与自动化运维。

> **相关项目**：需要 **ChatGPT Desktop** 同款便携离线安装器？欢迎查看姊妹项目 [**ChatGPT Offline**](https://github.com/laplacesc/chatgpt-offline) —— 同样基于 Tauri 2 + Rust 原生 WinRT/Win32 架构的绿色单文件 ChatGPT 桌面端离线安装、跨盘迁移、官方包下载与安全卸载工具。

## 目录

- [背景](#背景)
- [安装](#安装)
- [使用](#使用)
- [便携目录结构](#便携目录结构)
- [常见问题排查](#常见问题排查)
- [仓库架构](#仓库架构)
- [维护者](#维护者)
- [贡献](#贡献)
- [许可证](#许可证)

## 背景

### 核心特性

- **真正便携（Portable-First）**：单文件 `Claude-Offline.exe`，安装包、配置、日志默认存储在程序同级目录（`./pkg`、`./config.json`、`./log`）；若所在介质只读（如只读 U 盘或光盘），自动降级到 `%TEMP%\Claude-Offline\` 并在界面提示，不阻塞启动（`./pkg` 仍优先从程序同级目录读取）。
- **零外部脚本依赖**：纯 Rust 调用 Windows 原生 WinRT/Win32 API（`PackageManager`、`WinVerifyTrust`、`OpenSCManagerW` 等），彻底告别 PowerShell 5.1/7 差异、控制台乱码与执行策略限制。
- **严格安全与信任基线**：
  - **EV 发布者签名固定**：强制验证 `AppxManifest.xml`（`Name="Claude"`、`Family="Claude_pzs8sxrjxfjjc"`）与 Windows Authenticode 签名及固定 **Anthropic, PBC** EV 证书主体（通过 X.500 RDN 规范化兼容 `CertNameToStrW` 顺序与逗号格式差异）。
  - **安全 UAC 提权通道**：检测到需要管理员权限（如注册 `CoworkVMService` 系统服务或卸载清理）时自动弹出单次 UAC 提权工作进程，通过限制 ACL 的命名管道实时回传进度。
  - **原地降级不丢数据**：使用 `ForceUpdateFromAnyVersion` 原地部署，绝不在降级失败时卸载用户现有版本。
  - **自定义 NTFS 盘符迁移**：支持在任意剩余空间 `>= 3.00 GiB`（`3,221,225,472` 字节精确判定）的固定 NTFS 盘符上安装或迁移（若目标盘尚未注册包卷将自动调用 `AddPackageVolumeAsync` 创建），并支持无外部 License 的全用户预置（`ProvisionPackageForAllUsersAsync`）。
  - **精准进程与服务清理**：卸载依次移除 MSIX 包、全用户预置、`CoworkVMService` 服务（删除后轮询 SCM 确认返回 `1060` 不存在）及孤立注册表项、遗留 Squirrel（`%LOCALAPPDATA%\AnthropicClaude`，带超时保护防挂死）安装与 4 个执行别名；终止自有进程时明确排除 `claude-code-helper`，默认保留 `~/.claude`、应用数据、`ANTHROPIC_*` 环境变量与外部防火墙规则（均提供可选清理开关）。
- **官方包两段式安全下载器**：显式解析 `https://claude.ai/api/desktop/win32/{x64|arm64}/msix/latest/redirect` 的 `307 Location` 至 `downloads.claude.ai`，对目标 URL 执行 `HEAD` 查询获取 `Content-Length` 与十六进制 MD5 `ETag`，下载并完成签名校验后原子落盘至 `./pkg`。
- **桌面工作台双语界面与统一图标家族**：采用 **Anthropic Warm Paper Craft（暖陶土 `#D97757` / `#E08364`）** 桌面工作台布局——全局顶栏实时展示宿主机状态、左侧导航栏常驻便携模式卡片、窗口级 `.msix` / `.msixbundle` 拖放遮罩识别、底部固定操作栏与可展开 6 步任务抽屉；支持实时 `zh-CN` / `en-US` 与跟随系统/浅色/深色三态主题切换，零外部 CDN 字体依赖。应用图标与姊妹项目 `ChatGPT Offline` 共享圆角方块与离线包角标家族语法，内嵌 16–256px 7 层 RGBA ICO 并由 SVG 源文件确定性生成。

## 安装

从 [GitHub Releases](https://github.com/laplacesc/claude-desktop-offline/releases) 下载对应架构的便携包（`claude-desktop-offline_<version>_windows_amd64.zip` 或 `claude-desktop-offline_<version>_windows_arm64.zip`），用 `claude-desktop-offline_<version>_checksums.txt` 校验后解压。以下为使用 GitHub CLI 获取 x64 版本：

```powershell
gh release download --repo laplacesc/claude-desktop-offline --pattern 'claude-desktop-offline_*_windows_amd64.zip' --pattern 'claude-desktop-offline_*_checksums.txt'
Get-FileHash .\claude-desktop-offline_*_windows_amd64.zip -Algorithm SHA256
Expand-Archive (Get-Item .\claude-desktop-offline_*_windows_amd64.zip) -DestinationPath .\Claude-Offline
```

### 从源码构建

环境要求：Windows 10 (19041+) / Windows 11、Rust 1.85+（MSVC 工具链）、Node.js 22+。

```powershell
# 1. 构建前端静态资源
cd ui
npm ci
npm run build
cd ..

# 2. 运行 Rust 单元测试与契约测试
cargo test --workspace --locked

# 3. 构建单文件便携版可执行文件（x64）
cargo build --release --locked --target x86_64-pc-windows-msvc -p claude-offline
# 产物位于: target\x86_64-pc-windows-msvc\release\Claude-Offline.exe
```

> 说明：`src-tauri/Cargo.toml` 默认启用 `custom-protocol` 特性以将 `ui/dist` 静态资源内嵌进单文件便携版（因此需先执行 `npm --prefix ui run build`）。若在本地调试前端热更新，可先启动 `npm --prefix ui run dev`，再用 `cargo run -p claude-offline --no-default-features` 连接 `http://localhost:1420`。
>
> 图标：修改 `src-tauri/icons/source/*.svg` 后，执行 `npm --prefix ui run icons` 重新生成 `src-tauri/icons/*`（PNG 与 ICO），再重新构建。

## 使用

### 图形界面（GUI）使用

双击运行 `Claude-Offline.exe`，顶部状态栏全局展示已安装版本、Windows 版本与架构、管理员权限、旁加载状态及语言/主题切换，左侧导航栏底部常驻便携模式与 `./pkg` 快捷入口：

1. **安装与更新（Install & Update）**：支持窗口任意区域拖入或浏览 `.msix`/`.msixbundle` 安装包，自动校验 Anthropic EV 签名、版本关系（全新安装/升级/重装/降级）与 `CoworkVMService` 提权需求；在带容量进度条与「已安装于此盘」标识的 NTFS 盘符卡中选择目标盘符，并通过底部可展开的 6 步任务抽屉实时查看进度与 `HRESULT` 错误说明。
2. **下载安装包（Download）**：选择 `x64` 或 `arm64` 架构（自动标注本机推荐架构），展示官方重定向通道与 4 项实时遥测（已下载、速率、预计剩余、校验阶段），完成校验后可一键「前往安装」。
3. **卸载与清理（Uninstall & Cleanup）**：顶部 5 项实时资产清单展示 MSIX 应用包、全用户预置、`CoworkVMService`、遗留 Squirrel 与自有运行进程；默认仅安全终止关联进程（排除 `claude-code-helper`），并分区展示 3 项默认不勾选的高风险清理项（应用数据、`~/.claude` 标注高风险、已探测的 `ANTHROPIC_*` 环境变量）与安全边界说明。
4. **运行日志（Logs & Diagnostics）**：满高左右分栏诊断工作台，左侧支持文件名检索与操作类型标签（安装/卸载/下载），右侧提供 `全部`/`INFO`/`WARN`/`ERROR` 级别过滤、日志正文关键词搜索、自动换行、行号与级别着色、一键复制日志正文与完整诊断摘要，刷新自动重载当前打开日志，以及快捷打开 `pkg/` 与 `log/` 目录。

#### 界面截图

| 安装与更新（浅色） | 安装与更新（深色） |
|---|---|
| ![安装与更新（浅色）](docs/screenshots/install.png) | ![安装与更新（深色）](docs/screenshots/install-dark.png) |

| 官方包下载 | 卸载与清理 |
|---|---|
| ![官方包下载](docs/screenshots/download.png) | ![卸载与清理](docs/screenshots/uninstall.png) |

**运行日志与诊断**

![运行日志与诊断](docs/screenshots/logs.png)

### CLI

在 PowerShell / CMD 中直接调用同一个 `Claude-Offline.exe`（自动附加父控制台，支持 `--json` 输出）：

```powershell
# 查看系统环境、已安装版本、CoworkVMService、Squirrel 与挂起重启状态
.\Claude-Offline.exe status --json

# 下载官方最新 MSIX 至便携 ./pkg 目录
.\Claude-Offline.exe download --arch x64

# 安装或迁移到指定 NTFS 盘符（例如 D:）
.\Claude-Offline.exe install --package .\pkg\Claude.msix --drive D:

# 原地降级或强制重装
.\Claude-Offline.exe install --package .\pkg\Claude.msix --allow-downgrade

# 安全卸载（默认保留用户数据、CLI 配置与防火墙规则）
.\Claude-Offline.exe uninstall --force

# 彻底卸载并移除用户数据、CLI 配置与环境变量
.\Claude-Offline.exe uninstall --force --remove-user-data --remove-cli-config --clean-env-vars
```

## 便携目录结构

```text
Claude-Offline-portable/
├── Claude-Offline.exe   # 主程序（无参启动 GUI，带子命令运行 CLI）
├── pkg/                 # 离线安装包目录（按 Claude-<arch>.msix → Claude.msix → 最新 .msix 优先级自动识别）
├── log/                 # 每次安装/卸载的带时间戳诊断日志
└── config.json          # 便携偏好设置（语言、主题、上次选择的安装盘符）
```

## 常见问题排查

- **`0x80073D28` / 服务提权失败**：Claude Desktop 清单声明了 `CoworkVMService`（`windows.service`），必须使用管理员权限部署；请确认 UAC 弹窗已允许提权。
- **`0x80073CF6` 或服务状态 `1072`（Marked for Delete）**：旧版 `CoworkVMService` 或 Windows Servicing 处于挂起重启状态；请先重启 Windows 后再重新运行安装。
- **`0x80073CF9` / 系统盘或目标盘空间不足**：非系统盘迁移要求目标固定 NTFS 分区至少保留 `3 GiB`（`3,221,225,472` 字节）可用空间。
- **只读介质运行**：当 `Claude-Offline.exe` 所在目录不可写时，`pkg/` 仍从可执行文件旁读取，日志与配置自动写入 `%TEMP%\Claude-Offline\`。

## 仓库架构

```text
├── crates/
│   ├── claude-core/    # 纯 Rust 领域逻辑（便携路径、MSIX 解析与 EV 信任策略、下载器、状态机、错误码）
│   └── claude-win/     # Windows 原生 WinRT/Win32 适配层与 ACL 限权命名管道 UAC 提权 Worker
├── src-tauri/          # Tauri 2 桌面宿主、IPC 命令与 clap CLI 入口
├── ui/                 # React 19 + TypeScript + Tailwind v4 桌面工作台前端
└── .github/workflows/  # Windows x64 / arm64 自动测试与便携包构建发布流水线
```

## 维护者

[@laplacesc](https://github.com/laplacesc)

## 贡献

有问题请在 [GitHub issues](https://github.com/laplacesc/claude-desktop-offline/issues) 提出。欢迎提交 Pull Request；CI 会构建前端，运行 `cargo test --workspace --locked` 与 `cargo clippy --workspace --all-targets --locked -- -D warnings`，并构建 x64 与 arm64 可执行文件。

## 许可证

[MIT](LICENSE) © laplacesc
