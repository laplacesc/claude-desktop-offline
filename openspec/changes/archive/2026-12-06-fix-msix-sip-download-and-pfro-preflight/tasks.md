## 1. 修复官方下载器暂存文件 `.msix` 扩展名与单测回归防护

- [x] 1.1 在 `crates/claude-core/src/downloader.rs` 中将隔离临时目录 `.claude-offline-dl-<uuid>` 内的 `temp_file_path` 由 `stage_dir.join(format!("{file_name}.part"))` 修改为 `stage_dir.join(&file_name)`，保证 `verifier.verify_file(&temp_file_path)` 传入 `.msix` 路径以正确触发 Windows `AppxSip.dll`
- [x] 1.2 在 `crates/claude-core/tests/core_tests.rs` 的 `MockPlatform::verify_file` 中校对传入路径扩展名（非 `.msix`/`.msixbundle` 时模拟 `AppxSip.dll` 返回 `0x800B0003` 无效签名），防止后续回归

## 2. 移除 `PendingFileRenameOperations` 误报待重启阻断

- [x] 2.1 在 `crates/claude-win/src/native.rs` 的 `detect_servicing_status()` 中仅检测 `Component Based Servicing\RebootPending` 与 `WindowsUpdate\Auto Update\RebootRequired`，移除 `SessionManager\PendingFileRenameOperations` 检测并清理未使用的 `reg_value_exists` 辅助函数（若无其他调用方）
- [x] 2.2 在 `crates/claude-win/tests/win_protocol.rs` 中补充 Windows 集成断言，验证 `host_status()` 返回的 `servicing_status.reasons` 不包含 `SessionManager\PendingFileRenameOperations`
- [x] 2.3 在 `crates/claude-win/src/native.rs` 的 `terminate_process(pid)` 中检测 `CoworkVMService` 活动 PID 并通过 SCM `SERVICE_CONTROL_STOP` 优雅停止（不提前删除服务），同时兼容已自行退出的 PID（`ERROR_INVALID_PARAMETER`）

## 3. 全链路构建、单测与真实下载/安装/卸载闭环验证

- [x] 3.1 运行 `cargo test --workspace --locked` 与 `cargo build --release --locked --target x86_64-pc-windows-msvc -p claude-offline` 确认全部通过且无新告警
- [x] 3.2 使用新编 release `Claude-Offline.exe` 在空 `pkg/` 隔离目录实测首次 `download --arch x64 --json`，确认不再出现 `0x800B0003` 且完整落盘校验通过，再复测二次复用（`reused: true`）
- [x] 3.3 实测真实安装与卸载全流程（确认不再被 `PendingFileRenameOperations` 拦截 `E_REBOOT_REQUIRED`；在获得管理员 UAC 授权后验证 `install` → `status --json` / GUI 已安装状态 → `uninstall` → 恢复干净宿主机状态）
