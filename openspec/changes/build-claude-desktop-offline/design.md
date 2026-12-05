# Design

## Context

当前仓库为空仓（仅完成 `openspec` 初始化），目标是从零构建单文件便携版 Windows 部署工具 `Claude-Offline.exe`（面向 Windows 10 Build 19041+ 的 `x64` 与 `arm64` 架构）。动机与核心范围见 `proposal.md`。

与参考实现 `laplacesc/chatgpt-offline` 相比，Anthropic 官方分发的 Claude Desktop MSIX 具有四项已实测验证的协议与系统差异：
1. 下载入口 `https://claude.ai/api/desktop/win32/{x64|arm64}/msix/latest/redirect` 对 `HEAD` 返回 `405 (Allow: GET)`，通过 `GET` 返回 `307` 重定向至 `downloads.claude.ai/releases/win32/<arch>/<ver>/Claude-<hash>.msix`，且不分发独立 License XML。
2. 包身份为 `Name = "Claude"`、`Family = "Claude_pzs8sxrjxfjjc"`，由 DigiCert EV 代码签名证书签署，包含完整的 X.500 EV 属性（`CN="Anthropic, PBC"`, `O="Anthropic, PBC"`, `SERIALNUMBER=4860621`, `L=San Francisco`, `S=California`, `C=US`, `OID.2.5.4.15`, `OID.1.3.6.1.4.1.311.60.2.1.2`, `OID.1.3.6.1.4.1.311.60.2.1.3`）。
3. 清单声明了自启动系统服务 `CoworkVMService`（`app\resources\cowork-svc.exe`，`localSystem`）与 4 个应用执行别名（`claude-desktop.exe`、`claude-ssh-askpass.exe`、`claude-ssh-proxy.exe`、`claude-make-data-folder.exe`），并排除了多处非虚拟化用户数据路径（`%APPDATA%\Claude`、`%LOCALAPPDATA%\Claude-Data`、`%LOCALAPPDATA%\Claude-3p`、`%LOCALAPPDATA%\Claude\logs`）。
4. 目标机器上可能并存旧版 Squirrel 安装器（`%LOCALAPPDATA%\AnthropicClaude\Update.exe`）、`Claude Code` CLI 配置（`%USERPROFILE%\.claude`）、`claude-code-helper` 进程与 `ANTHROPIC_*` 环境变量。

## Goals / Non-Goals

**Goals:**
- 构建零脚本依赖的单文件便携可执行程序 `Claude-Offline.exe`，以纯原生 Rust + Win32/WinRT API 驱动安装、原地降级、跨盘迁移、整机预置与卸载。
- 实现可离线复现、跨平台可单测的 `claude-core` 状态机与 Mock 契约测试套件。
- 完整适配 `claude.ai` `307` 重定向下载、Anthropic EV 证书 RDN 归一化校验、`CoworkVMService` 幽灵态处理与 Squirrel 兼容卸载。
- 提供基于 Claude 暖陶土视觉风格（`#D97757`）的 4 视图浅/深双主题桌面 UI（中英实时切换）与自动化无头 CLI。

**Non-Goals:**
- 不在可执行文件内部嵌入 300+ MiB 的 `.msix` 安装包二进制。
- 不支持 Windows 10 19041 以下版本、32 位 `x86`、macOS 或 Linux 上的真实部署。
- 不接管、修改或删除系统 Windows Firewall 规则。
- 默认不主动删除用户 Claude 对话/应用数据、`%USERPROFILE%\.claude` 或 `ANTHROPIC_*` 环境变量（仅在显式启用 Opt-in 选项时执行）。

## Decisions

### 1. Workspace 分层架构
- **选择**：沿用四层划分：`crates/claude-core`（跨平台核心逻辑、状态机、错误模型、Mock 测试）、`crates/claude-win`（Win32/WinRT/SCM/Authenticode/Named Pipe 原生实现）、`src-tauri`（Tauri 2 宿主 + `clap` CLI + `--worker` 分发）、`ui/`（React 19 + TypeScript + Tailwind CSS v4）。
- **理由**：在非 Windows 开发机（macOS/Linux）和 CI 上可通过 `PlatformAdapter` trait 完整验证状态机、ZIP/XML 解析、RDN 比对和下载器契约；Windows 原生 API 细节严格隔离在 `claude-win`。
- **备选**：将 WinRT 调用直接散落在 `src-tauri` commands 中；缺点是无法跨平台单测，且 CLI 与 GUI 容易出现行为分叉。

### 2. 两阶段 `307` 官方包下载协议
- **选择**：构建禁用自动重定向的首跳探测客户端（携带标准桌面浏览器 `User-Agent`）：
  1. 向 `https://claude.ai/api/desktop/win32/{x64|arm64}/msix/latest/redirect` 发送 `GET`，捕获 `307` 响应中的 `Location`（`https://downloads.claude.ai/releases/win32/<arch>/<ver>/Claude-<hash>.msix`），解析版本与目标 URL 后立即停止该连接。
  2. 对重定向后的 CDN URL 发起 `HEAD` 请求获取 `Content-Length` 与 `ETag`（MD5 Hex）；若本地目标已存在且大小匹配、Manifest/签名校验全通过且未传 `--force`，直接复用。
  3. 需下载时写入隔离临时目录（不跨运行断点拼接），流式写入并校验最终字节数、MD5（若 CDN 返回合法 32 位十六进制 `ETag`）、最低体积阈值（100 MiB）、`AppxManifest.xml` 与 Authenticode 签名，全部通过后原子替换目标文件。
- **理由**：入口服务器禁止 `HEAD`（返回 `405`），直接对入口流式拉取则无法在下载前获知版本和精确大小以做本地复用判断；同时移除不适用的 License XML 下载分支。
- **备选**：直接跟随重定向下载全量文件后再校验大小；缺点是无法跳过已存在的最新版缓存，浪费约 300 MiB 带宽。

### 3. Anthropic EV 证书 X.500 RDN 归一化校验
- **选择**：在 `claude-core` 中实现 X.500 Distinguished Name RDN 解析器（支持引号转义、逗号分隔与 `ST`/`S`、`SERIALNUMBER`/`OID.2.5.4.5` 等别名映射），将 `AppxManifest.xml` 的 `Publisher` 与 `CryptQueryObject` + `CertNameToStrW` 提取的签名者主题解析为规范化键值对再比对，并硬性固定 `CN = "Anthropic, PBC"`、`O = "Anthropic, PBC"`、`SERIALNUMBER = "4860621"`、`C = "US"`，同时要求 `WinVerifyTrust` 返回成功。
- **理由**：实测官方 `Claude.msix` 使用 DigiCert EV 证书，Windows `CertNameToStrW(CERT_X500_NAME_STR)` 的输出顺序（叶到根 vs 根到叶）和属性标签（如 `ST=` vs `S=`）常与 Manifest 中的字面字符串不同，简单的大小写忽略全串相等会误杀官方包。
- **备选**：仅匹配 `CN="Anthropic, PBC"` 子串；缺点是无法防备同名伪造或非 EV 签名，安全性不足。

### 4. 部署引擎：`PackageManager` + 无许可证预置 + `Servicing` 预检
- **选择**：
  - 安装、同版跨盘迁移（`FindPackageVolumes` / `AddPackageVolumeAsync` / `MovePackageToVolumeAsync`）及安全原地降级（`ForceUpdateFromAnyVersion`，禁止降级前先行卸载）均通过 WinRT `PackageManager` 执行。
  - 整机预置（仅在系统盘、非降级模式、已提权且未传 `--skip-provision` 时触发）直接调用 `PackageManager::ProvisionPackageForAllUsersAsync(APP_FAMILY_NAME)`，无需依赖 `dismapi.dll` 或外部 License XML；预置失败记为警告不阻断当前用户安装。
  - 前置检查新增 Windows `Servicing` 待重启注册表状态检测，并将 `0x80073CF6`、`0x80073D28` 等关键 HRESULT 映射为中文/英文排障提示。
- **理由**：既保留了 `chatgpt-offline` 跨盘安装/迁移和无损降级的核心优势，又吸收了 `xqnode` 针对 Claude Windows Servicing 锁死的实战经验。
- **备选**：照搬 `xqnode` 先卸载再 `Add-AppxProvisionedPackage`；缺点是不支持选盘安装、不能保留应用状态原地降级，且无实时进度流。

### 5. 增强卸载状态机与安全边界
- **选择**：
  1. **进程清理**：先定位已确认官方 `Claude` 安装根路径（及 `WindowsApps\Claude_pzs8sxrjxfjjc`），仅终止路径归属于官方安装目录树内的进程，天然隔离外部同名或关联进程（如 `claude-code-helper`）。
  2. **包与旧版安装器清理**：移除整机预置与 Appx 包，确认残留官方包数量为 `0` 后再进入服务与别名清理；若检测到旧版 Squirrel `%LOCALAPPDATA%\AnthropicClaude\Update.exe`，带超时执行 `--uninstall --silent` 并清理对应目录与快捷方式。
  3. **服务状态核验**：停止并删除 `CoworkVMService`，通过 SCM 查询确认状态为 `1060 (ERROR_SERVICE_DOES_NOT_EXIST)`；若处于 `1072 (ERROR_SERVICE_MARKED_FOR_DELETE)` 或存在孤立服务注册表键导致未归零，明确阻断并提示需重启释放句柄。
  4. **别名与 Opt-in 数据清理**：清理 `claude-desktop.exe`、`claude-ssh-askpass.exe`、`claude-ssh-proxy.exe`、`claude-make-data-folder.exe` 四个执行别名；仅在显式传入对应开关时清理应用数据目录（`%APPDATA%\Claude`、`%LOCALAPPDATA%\Claude-Data`、`%LOCALAPPDATA%\Claude-3p`、`%LOCALAPPDATA%\Claude`、`%LOCALAPPDATA%\AnthropicClaude`、`%LOCALAPPDATA%\Packages\Claude_*`、`%LOCALAPPDATA%\Packages\AnthropicPBC.Claude_*`）、`%USERPROFILE%\.claude`、以及用户/系统环境变量中的 `ANTHROPIC_*` 键。
- **理由**：防止卸载中途失败留下“半残服务/半残包”状态，同时严格保护用户的 Claude Code CLI 配置、API Key 环境变量与对话数据。
- **备选**：无条件清空所有 Claude 与 `.claude` 目录；误伤风险过高。

### 6. 按需 UAC 提权管道与 `pkg/` 包发现兼容
- **选择**：非提权 GUI 触发提权任务时创建带当前用户 SID 访问控制的匿名随机命名管道，使用 `ShellExecuteW("runas")` 启动带 `--worker` 的自身进程，Worker 验证 `TokenUser` 与传入 `OriginatingUserSid` 一致（不一致返回退出码 `5`）后执行操作并回传 NDJSON 事件；`pkg/` 自动发现按 `Claude-<arch>.msix` -> `Claude.msix` -> 最新 `.msix` 顺序匹配。
- **理由**：兼顾日常浏览与下载无需管理员权限的体验、提权安全边界，以及从 `xqnode` 迁移用户的现有 `pkg/Claude.msix` 文件习惯。

### 7. 前端视觉体系与交互约定
- **选择**：保持 4 视图布局（安装与迁移、官方包下载、卸载与清理、日志与诊断）、顶部环境状态条、`.msix` 拖放区、实时 `zh-CN`/`en-US` 切换与浅/深双主题；视觉主色采用 Claude 暖陶土色系（`#D97757` 主强调、暖中性灰底板），在卸载页清晰展示 3 项 Opt-in 复选框（默认全不勾选）及 Windows Appx 卸载与防火墙保留提示。

## Risks / Trade-offs

- **[Cloudflare 或 CDN 规则变化导致 `307` 探测失败]** → 探测阶段使用可配置的浏览器 UA 与完整 HTTP 状态错误信息输出，并在失败提示中明确告知用户可手动下载后将 `.msix` 拖入界面或放入 `pkg/Claude.msix`。
- **[Anthropic 未来更换 EV 证书导致 `SERIALNUMBER` 变更]** → 将证书固定常量集中于 `claude-core/src/constants.rs` 并配以单元测试，明确记录不提供 `--force` 绕过签名校验的设计原则，若证书主体变更需通过发版更新。
- **[`CoworkVMService` 被第三方安全软件或系统服务管理器锁定触发 `1072`]** → 在卸载前中止或提示重启，不在未确认 `1060` 的情况下假报卸载成功。
- **[旧版 Squirrel `Update.exe --uninstall` 静默挂起]** → 为外部 Squirrel 卸载器设置明确超时（如 30s），超时后终止子进程、记录警告并继续完成残余目录清理。
- **[跨平台开发机无 Windows 环境]** → 在 macOS/Linux 上保障 `claude-core` 状态机、RDN 解析、ZIP/XML 与下载器 Mock 测试全绿；Windows API 实机编译与原生行为通过 `ci-release.yml` 在 `windows-latest` Runner（`x64` + `arm64`）及目标机实测验证。
