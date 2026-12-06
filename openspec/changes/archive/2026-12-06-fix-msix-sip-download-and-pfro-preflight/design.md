# Design

## Context

在完成 `fix-release-bundle-and-nonadmin-inventory` 后，我们在本地真实 Windows 10/11（Build 26300，x64）上执行端到端「下载官方包 → 安装 → 卸载」实测，立刻暴露出两个被 mock 单测遮蔽的真实宿主机缺陷：

1. **首次下载验签恒报 `0x800B0003`（`TRUST_E_SUBJECT_FORM_UNKNOWN`）**
   - `crates/claude-core/src/downloader.rs:262` 在独占隐藏暂存目录 `.claude-offline-dl-<uuid>/` 内创建了 `{file_name}.part`（即 `Claude-x64.msix.part`），随后在 `downloader.rs:357` 直接对 `.part` 文件调用 `verifier.verify_file(&temp_file_path)`。
   - Windows `WinVerifyTrust` 依赖文件扩展名分派 Subject Interface Package（SIP）；MSIX 签名校验由 `AppxSip.dll` 负责，但 `AppxSip.dll` 只注册了 `.msix`/`.appx`/`.msixbundle`/`.appxbundle` 等扩展名，对 `.part` 文件直接返回 `0x800B0003`。
   - 实测将同一 307.75 MiB 官方包（v`18.35363.2.0`）命名为 `Claude-x64.msix` 后，`WinVerifyTrust`、EV 证书主体提取与本地复用均立刻通过。
   - 既有单测 `downloader_two_stage_307_reuse_and_cancel` 中的 `MockPlatform::verify_file(&self, _path: &Path)` 忽略了传入路径，因此未能发现扩展名问题。

2. **`SessionManager\PendingFileRenameOperations` 误报待重启并硬阻断安装**
   - `crates/claude-win/src/native.rs:264-289` 的 `detect_servicing_status()` 把 `HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\PendingFileRenameOperations` 存在即判为 `pending_reboot: true`，进而触发 `crates/claude-core/src/platform.rs:433` 直接返回 `E_REBOOT_REQUIRED`。
   - 在真实 Windows 工作站上，EdgeUpdate、Office ClickToRun、GamingServices、杀毒软件与常规安装器几乎全天候向 `PendingFileRenameOperations` 写入重启清理项（本机无任何 CBS / WindowsUpdate 待重启锁，却有 144 条常规更新条目），导致绝大多数正常机器完全无法执行安装。

## Goals / Non-Goals

**Goals:**
- 修复 `downloader.rs` 暂存文件路径，使 `WinVerifyTrust` 在真实 Windows 上对首次下载的官方 MSIX 正确调用 `AppxSip.dll` 并通过 Anthropic EV 签名校验，同时保持隔离目录与原子替换语义。
- 修复 `native.rs` 的 `detect_servicing_status()`，仅将真正的 Windows Servicing 重启锁（`Component Based Servicing\RebootPending`、`WindowsUpdate\Auto Update\RebootRequired`）视为 `pending_reboot: true`，不再因 `PendingFileRenameOperations` 误杀正常安装。
- 补强单元测试与本地实机端到端验收（覆盖首次下载、真实安装、状态检查与真实卸载）。

**Non-Goals:**
- 不放松任何 Authenticode / EV 签名校验要求（仍强制 `WinVerifyTrust == 0` 且 X.500 RDN 匹配 Anthropic EV 身份）。
- 不取消对 `CoworkVMService` 1072（Marked for Delete）、孤立服务注册表项及真正 CBS / WindowsUpdate 重启锁的拦截。
- 不改变断点续传策略（仍保持单次完整流式下载至隔离临时目录，不做跨次 Range 续传）。

## Decisions

### 1. 隔离暂存目录内直接保留目标 `.msix` 文件名
- **选择**：将 `crates/claude-core/src/downloader.rs:262` 从：
  ```rust
  let temp_file_path = stage_dir.join(format!("{file_name}.part"));
  ```
  改为：
  ```rust
  let temp_file_path = stage_dir.join(&file_name);
  ```
- **理由**：
  - `stage_dir` 本身已是 `out_dir` 下带随机 UUID 的隐藏子目录（`.claude-offline-dl-<uuid>`），且通过 `TempDirGuard` 在任何退出路径自动删除，不会与 `out_dir` 中的 `Claude-<arch>.msix` 冲突，也不会被 `discover_local_msix()`（仅扫描 `pkg_dir` 顶层目录）误识别为已完成包。
  - 直接保留 `.msix` 扩展名零额外 I/O、零重命名竞态，确保 `WinVerifyTrust` 始终命中 `AppxSip.dll`。
- **替代方案评估**：
  - *下载时用 `.part`，验签前重命名为 `.msix`*：多一次文件系统 rename，并无额外安全收益，因为隔离由 `stage_dir` 目录边界与最终 `atomic_replace_file` 保证。
  - *在 `native.rs` 中把非 `.msix` 文件复制为临时 `.msix` 再验签*：308 MiB 安装包额外复制一次会浪费大量磁盘 I/O 与空间，且掩盖了调用方的命名缺陷。

### 2. `detect_servicing_status()` 仅依据 CBS 与 WindowsUpdate 重启锁判定 `pending_reboot`
- **选择**：在 `crates/claude-win/src/native.rs:264-289` 中移除对 `SYSTEM\CurrentControlSet\Control\Session Manager\PendingFileRenameOperations` 的检测（同时清理若因此不再使用的 `reg_value_exists` 辅助函数，避免编译告警），保留：
  - `SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending`
  - `SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired`
- **理由**：
  - Windows Servicing / MSIX 服务注册真正受阻塞的是 CBS 与 Windows Update 挂起重启锁，以及 `CoworkVMService` 本身处于 SCM 1072 / 孤立注册表项状态（后两者由 `platform.rs:419-432` 独立拦截）。
  - `PendingFileRenameOperations` 是任意用户态/系统态程序清理旧 DLL 或临时文件的通用队列，将其作为硬阻断错误会导致极高误报率。
- **替代方案评估**：
  - *保留 `PendingFileRenameOperations` 但降级为非阻塞 warning*：仍会在几乎所有正常 Windows 桌面上常驻顶部黄色待重启警告横幅，造成用户焦虑与“狼来了”疲劳；直接移除误报源更准确。

### 3. `terminate_process(pid)` 针对 `CoworkVMService` 进程改走 SCM 优雅停止
- **选择**：
  在 `crates/claude-win/src/native.rs` 的 `terminate_process(pid)` 开头，先通过 SCM（`SC_MANAGER_CONNECT` + `SERVICE_QUERY_STATUS | SERVICE_STOP`）查询 `CoworkVMService` 当前 `dwProcessId`：
  - 若 `dwProcessId == pid`，发送 `ControlService(h, SERVICE_CONTROL_STOP)` 并轮询等待 `SERVICE_STOPPED`（最多 10 秒）后返回 `Ok(())`，**不调用 `DeleteService`**；
  - 对普通用户态进程继续调用 `OpenProcess(PROCESS_TERMINATE)` + `TerminateProcess`，且当 `OpenProcess` 因进程已自行退出返回 `ERROR_INVALID_PARAMETER` 时按已结束处理。
- **理由**：
  - 官方 MSIX 清单将 `CoworkVMService`（`app\resources\cowork-svc.exe`）声明为 `StartupType="auto"`、`StartAccount="localSystem"`，安装后即自动以 `SYSTEM` 运行；普通管理员提权进程未启用 `SeDebugPrivilege` 时直接 `OpenProcess(PROCESS_TERMINATE)` 必然报 `0x80070005`。
  - 通过 SCM 仅执行 `SERVICE_CONTROL_STOP` 既能释放 `WindowsApps` 目录文件句柄，又严格遵守「确认零残留 MSIX 后才在 Step 5 删除服务并验证 1060」的安全不变量。

## Risks / Trade-offs

- **[风险] 极少数第三方软件锁死旧 `CoworkVMService` 二进制并仅写在 `PendingFileRenameOperations` 中** → **缓解措施**：`platform.rs:419-432` 依然显式拦截 `CoworkVMService` 的 `query_code == 1072` 与孤立注册表项；即使 WinRT 部署期遇到文件锁，也会返回结构化 `0x80073CF6` / `0x80073D02` 错误码与重启指引，不破坏安全性。
- **[风险] 单测 mock 若继续忽略 `verify_file` 的路径扩展名，未来可能回归** → **缓解措施**：在 `crates/claude-core/tests/core_tests.rs` 的 `MockPlatform::verify_file` 中断言校验路径扩展名为 `.msix`（模拟 `AppxSip.dll` 约束，非 `.msix` 直接返回 `0x800B0003`）。
