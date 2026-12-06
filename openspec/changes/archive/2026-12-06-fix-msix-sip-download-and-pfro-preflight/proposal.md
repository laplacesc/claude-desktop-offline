# Proposal

## Why

本地真实端到端运行 `download → install → uninstall` 流程暴露出两处被 mock 单测掩盖的实机阻断缺陷：第一，`crates/claude-core/src/downloader.rs` 将下载暂存文件命名为 `<file_name>.part` 后直接传给 `WinVerifyTrust`，导致 Windows MSIX Subject Interface Package（`AppxSip.dll`）因无法识别 `.part` 扩展名而恒报 `0x800B0003`（`TRUST_E_SUBJECT_FORM_UNKNOWN`），首次官方下载必败；第二，`crates/claude-win/src/native.rs` 将 `SessionManager\PendingFileRenameOperations`（日常由 EdgeUpdate、Office ClickToRun 等写入的非阻塞键值）视为硬阻断级 Windows Servicing 待重启状态，导致绝大多数正常运行中的 Windows 机器无法通过安装前预检。必须修复这两处缺陷，才能打通真实的官方下载、安装与卸载闭环。

## What Changes

- 修改 `crates/claude-core/src/downloader.rs` 中隔离临时目录内的暂存文件名，由 `format!("{file_name}.part")` 改为保留 `.msix` 扩展名的 `file_name`（位于独占隐藏目录 `.claude-offline-dl-<uuid>` 内），确保 `WinVerifyTrust` 能够正确加载 MSIX SIP 完成 Authenticode 签名校验，且在校验通过前仍不污染目标 `pkg/` 目录。
- 修改 `crates/claude-win/src/native.rs` 的 `detect_servicing_status()`，仅将真正的 Windows Servicing 重启锁（`Component Based Servicing\RebootPending` 与 `WindowsUpdate\Auto Update\RebootRequired`）判定为 `pending_reboot: true`，移除对 `SessionManager\PendingFileRenameOperations` 的硬阻断检查。
- 修改 `crates/claude-win/src/native.rs` 的 `terminate_process(pid)`：当目标 PID 为运行中的 `CoworkVMService`（`LocalSystem` 进程 `cowork-svc.exe`）时，通过 SCM `ControlService(SERVICE_CONTROL_STOP)` 优雅停止服务并等待 `SERVICE_STOPPED`（不提前删除服务，仍由卸载 Step 5 删除并核验 `1060`），同时忽略在快照与终止间隙已自行退出的进程（`ERROR_INVALID_PARAMETER`），消除卸载 Step 2 对 `LocalSystem` 服务调用 `OpenProcess(PROCESS_TERMINATE)` 报 `0x80070005` 的问题。
- 更新 `crates/claude-core/tests/core_tests.rs` 与 `crates/claude-win/tests/win_protocol.rs`，补齐对下载校验文件路径扩展名为 `.msix` 以及系统级待重启判定边界的自动化测试覆盖。

## Capabilities

### New Capabilities

<!-- 本次变更仅修复既有能力在真实 Windows 宿主机上的运行缺陷，不引入新能力 -->

### Modified Capabilities

- `official-package-downloader`: 明确下载暂存文件在调用 Authenticode / WinVerifyTrust 校验时必须位于隔离临时目录并保留 `.msix` 扩展名，避免 Windows MSIX SIP 因扩展名不匹配返回 `0x800B0003`。
- `native-desktop-deployment`: 明确安装前 Windows Servicing 待重启拦截仅针对系统更新/CBS 挂起重启锁，不得因常规应用留下的 `SessionManager\PendingFileRenameOperations` 误报阻断安装（同时保留 `CoworkVMService` 1072/孤立注册表项的待重启拦截）。
- `native-desktop-deployment`（卸载进程终止）：明确卸载阶段终止官方安装目录内进程时，若进程属于 `CoworkVMService` 系统服务，须通过 SCM `SERVICE_CONTROL_STOP` 优雅停止而非直接调用 `OpenProcess(PROCESS_TERMINATE)` 触发 `0x80070005`，且不得提前删除服务注册。

## Impact

- **核心下载器**：`crates/claude-core/src/downloader.rs`、`crates/claude-core/tests/core_tests.rs`。
- **Windows 原生适配层**：`crates/claude-win/src/native.rs`、`crates/claude-win/tests/win_protocol.rs`。
- **无影响范围**：不改动 UI 布局、Tauri IPC 命令、UAC 提权管道协议、EV 证书校验策略及卸载安全边界。
