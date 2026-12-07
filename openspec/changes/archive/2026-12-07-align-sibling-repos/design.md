# Design

## Context

- 动机见 proposal.md - Why；行为契约见本变更的 specs。
- 两个仓库同源，核心的 WinRT 部署代码已分叉。本变更以"哪边更稳健就移植哪边"为准：Rust 部署细节从 `chatgpt-offline` 移植，信任校验和错误结构保持本仓库现状，GUI 缺陷在本仓库内修复。
- 审查依据：对两仓库逐模块比对（Rust 与前端各一份）。每条"无用"结论都经过全仓库引用搜索。

## Goals / Non-Goals

**Goals:**
- 移植已在姊妹仓库验证的部署修复，不改变 IPC 命令名和参数。
- 删除确认无调用者的代码、词条、依赖和配置。

**Non-Goals:**
- 不重命名跨仓库的字段名和错误码，那会造成 IPC 不兼容，收益只是对称。
- 不新增 GUI 下载目录选择器。
- 不改 `windows` crate 的 feature，除非能在 `cargo check` 下证明未使用。

## Decisions

- **包卷注册**：`find_volume_for_drive` 先按挂载点或存储路径查找，没找到再调用 `AddPackageVolumeAsync`。选这个而不是预先要求用户手动创建，是因为全新盘符是最常见的迁移目标。
- **参数解析**：`main.rs` 用 `args_os()` 加 `try_parse_from`，解析错误打印用法并以非零退出。
- **WebView2 判定**：`pv` 去空白后为空或 `0.0.0.0` 即视为缺失，对话框文本走 `MsgKey`，不再硬编码英文。
- **服务删除**：`DeleteService` 后轮询 `QueryServiceStatus` 直到 1060（服务不存在）或 6 秒截止，超时才报 `ServiceCleanupIncomplete`。
- **Squirrel**：`spawn` 加有界等待，超时 `kill`，使用现有但未被调用的 `SQUIRREL_UNINSTALL_TIMEOUT_SECS`，从而消除一个无用常量。
- **提权管道 SID**：函数内部查询当前身份，空 SID 视为错误，不再拼出非法 SDDL。
- **`extract_hresult`**：对字节切片比较，避免在多字节字符上 panic。
- **预置检测回退**：未提权且 `FindProvisionedPackages` 失败时，读取 `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Appx\AppxAllUserStore\Applications` 下匹配包族名的子键。
- **`handleInstall`**：不再重新抛出，错误已写入状态并在抽屉显示。
- **日志高亮**：正则改为 `^(\[[^\]]+\]\s+)\[(INFO|WARN|WARNING|ERROR|ERR|FATAL)\](\s+.*)$`，与 `RunLogger` 实际输出一致。
- **启动失败**：`get_app_bootstrap` 的拒绝被捕获，渲染错误面板和重试按钮；保持语言偏好默认 `zh-CN`。
- **类型裁剪**：只删除前端从不读取的字段，`list_logs`、`read_log` 等命令保持不变。
- **重复代码**：`commands.rs` 中与 `claude-core` 重复的 `VersionRelation` 和包检查实现删除，改用 core 版本。

## Risks / Trade-offs

- [`AddPackageVolumeAsync` 在非提权下可能失败] → 失败时返回带原因的 `InvalidDrive`，行为不比现在更差。
- [删除"无调用者"项可能漏掉仅由测试使用的符号] → 先跑 `cargo clippy` 和 `cargo test --workspace`，测试里引用的符号保留。
- [前端类型裁剪误删后端仍会发送的字段] → serde/JSON 多余字段无影响，TypeScript 不会报错。

## Migration Plan

- 单仓库内的原子改动，回滚即 revert。发布版本升到 `1.2.0`（含图标和 GUI 修复）。
