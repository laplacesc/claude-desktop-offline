# Claude Offline (Portable)

一个基于 **Tauri 2 + Rust + WinRT/Win32 原生 API** 构建的 Windows 便携版 Claude Desktop 离线安装、迁移、官方包下载与安全卸载工具。

无需安装、无需配置 PowerShell 执行策略，解压即可放进 U 盘或内网共享目录直接运行；同时保留完整的命令行（CLI）模式，方便静默部署与自动化运维。

> **相关项目**：需要 **ChatGPT Desktop** 同款便携离线安装器？欢迎查看姊妹项目 [**ChatGPT Offline**](https://github.com/laplacesc/chatgpt-offline) —— 同样基于 Tauri 2 + Rust 原生 WinRT/Win32 架构的绿色单文件 ChatGPT 桌面端离线安装、跨盘迁移、官方包下载与安全卸载工具。

---

## 核心特性

- **真正便携（Portable-First）**：单文件 `Claude-Offline.exe`，安装包、配置、日志默认存储在程序同级目录（`./pkg`、`./config.json`、`./log`）；若所在介质只读（如只读 U 盘或光盘），自动降级到 `%TEMP%\Claude-Offline\` 并在界面提示，不阻塞启动（`./pkg` 仍优先从程序同级目录读取）。
- **零外部脚本依赖**：纯 Rust 调用 Windows 原生 WinRT/Win32 API（`PackageManager`、`WinVerifyTrust`、`OpenSCManagerW` 等），彻底告别 PowerShell 5.1/7 差异、控制台乱码与执行策略限制。
- **严格安全与信任基线**：
  - **EV 发布者签名固定**：强制验证 `AppxManifest.xml`（`Name="Claude"`、`Family="Claude_pzs8sxrjxfjjc"`）与 Windows Authenticode 签名及固定 **Anthropic, PBC** EV 证书主体（通过 X.500 RDN 规范化兼容 `CertNameToStrW` 顺序与逗号格式差异）。
  - **安全 UAC 提权通道**：检测到需要管理员权限（如注册 `CoworkVMService` 系统服务或卸载清理）时自动弹出单次 UAC 提权工作进程，通过限制 ACL 的命名管道实时回传进度。
  - **原地降级不丢数据**：使用 `ForceUpdateFromAnyVersion` 原地部署，绝不在降级失败时卸载用户现有版本。
  - **自定义 NTFS 盘符迁移**：支持在任意剩余空间 `>= 3.00 GiB`（`3,221,225,472` 字节精确判定）的固定 NTFS 盘符上安装或迁移，并支持无外部 License 的全用户预置（`ProvisionPackageForAllUsersAsync`）。
  - **精准进程与服务清理**：卸载依次移除 MSIX 包、全用户预置、`CoworkVMService` 服务及孤立注册表项、遗留 Squirrel（`%LOCALAPPDATA%\AnthropicClaude`）安装与 4 个执行别名；终止自有进程时明确排除 `claude-code-helper`，默认保留 `~/.claude`、应用数据、`ANTHROPIC_*` 环境变量与外部防火墙规则（均提供可选清理开关）。
- **官方包两段式安全下载器**：显式解析 `https://claude.ai/api/desktop/win32/{x64|arm64}/msix/latest/redirect` 的 `307 Location` 至 `downloads.claude.ai`，对目标 URL 执行 `HEAD` 查询获取 `Content-Length` 与十六进制 MD5 `ETag`，下载并完成签名校验后原子落盘至 `./pkg`。
- **现代双语界面**：采用 **Claude 暖陶土（Terracotta `#D97757`）** 桌面界面，支持 `zh-CN` / `en-US` 切换、跟随系统/浅色/深色主题切换以及 `.msix` / `.msixbundle` 拖拽识别。

---

## 便携目录结构

```text
Claude-Offline-portable/
├── Claude-Offline.exe   # 主程序（无参启动 GUI，带子命令运行 CLI）
├── pkg/                 # 离线安装包目录（按 Claude-<arch>.msix → Claude.msix → 最新 .msix 优先级自动识别）
├── log/                 # 每次安装/卸载的带时间戳诊断日志
└── config.json          # 便携偏好设置（语言、主题、默认盘符与架构）
```

---

## 图形界面（GUI）使用

双击运行 `Claude-Offline.exe`：

1. **安装与更新（Install & Update）**：查看系统版本、当前已装版本、旁加载策略与权限状态；拖入或浏览 `.msix`/`.msixbundle` 安装包，选择目标 NTFS 盘符并一键安装、升级、迁移或原地降级。
2. **下载安装包（Download）**：选择 `x64` 或 `arm64` 架构，下载并校验官方 MSIX 到 `./pkg`，完成后可一键转入安装流程。
3. **卸载与清理（Uninstall & Cleanup）**：查看当前安装包、全用户预置包、`CoworkVMService` 与遗留 Squirrel 清单，可选勾选删除用户数据、`~/.claude` 配置或 `ANTHROPIC_*` 环境变量后执行安全卸载。
4. **运行日志（Logs & Diagnostics）**：查看便携上下文路径、搜索/按级别过滤历史日志、复制诊断摘要或打开日志文件夹。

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

---

## 命令行（CLI）模式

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

---

## 常见问题排查

- **`0x80073D28` / 服务提权失败**：Claude Desktop 清单声明了 `CoworkVMService`（`windows.service`），必须使用管理员权限部署；请确认 UAC 弹窗已允许提权。
- **`0x80073CF6` 或服务状态 `1072`（Marked for Delete）**：旧版 `CoworkVMService` 或 Windows Servicing 处于挂起重启状态；请先重启 Windows 后再重新运行安装。
- **`0x80073CF9` / 系统盘或目标盘空间不足**：非系统盘迁移要求目标固定 NTFS 分区至少保留 `3 GiB`（`3,221,225,472` 字节）可用空间。
- **只读介质运行**：当 `Claude-Offline.exe` 所在目录不可写时，`pkg/` 仍从可执行文件旁读取，日志与配置自动写入 `%TEMP%\Claude-Offline\`。

---

## 仓库架构

```text
├── crates/
│   ├── claude-core/    # 纯 Rust 领域逻辑（便携路径、MSIX 解析与 EV 信任策略、下载器、状态机、错误码）
│   └── claude-win/     # Windows 原生 WinRT/Win32 适配层与 ACL 限权命名管道 UAC 提权 Worker
├── src-tauri/          # Tauri 2 桌面宿主、IPC 命令与 clap CLI 入口
├── ui/                 # React + TypeScript + Tailwind v4 前端界面
└── .github/workflows/  # Windows x64 / arm64 自动测试与便携包构建发布流水线
```

---

## 从源码构建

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

---

## 许可证

详见 [LICENSE](LICENSE)。
