## 1. Release 便携单文件内嵌前端修复

- [x] 1.1 在 `src-tauri/Cargo.toml` 新增 `[features]` 段落，声明 `default = ["custom-protocol"]` 与 `custom-protocol = ["tauri/custom-protocol"]`，确保 `cargo build --release -p claude-offline` 默认启用 `custom-protocol` 内嵌 `../ui/dist`
- [x] 1.2 核对 `.github/workflows/ci-release.yml` 构建顺序（先 `npm ci && npm run build`，再 `cargo test --workspace --locked` 与 x64/arm64 release 构建），并在 `README.md` 补充连接本地 Vite 热更新开发需使用 `--no-default-features` 的说明

## 2. 非管理员 WinRT 当前用户包枚举修复

- [x] 2.1 在 `crates/claude-win/src/native.rs` 的 `find_installed_packages()` 中将 `pm.FindPackages()` 替换为 `pm.FindPackagesByUserSecurityId(&HSTRING::new())`，保留 `APP_PACKAGE_NAME` / `APP_FAMILY_NAME` 过滤与 `InstalledPackage` 字段解析逻辑
- [x] 2.2 在 `crates/claude-win/tests/` 中新增 Windows 平台集成测试，验证非管理员进程调用 `create_platform_adapter().find_installed_packages()` 与 `build_uninstall_inventory()` 不会返回 `E_ACCESSDENIED`

## 3. 前端卸载资产清单加载态与失败兜底

- [x] 3.1 在 `ui/src/i18n.ts` 补充中英双语（`zh-CN` / `en-US`）的资产清单检测中与检测失败提示文案
- [x] 3.2 在 `ui/src/App.tsx` 为 `refreshInventory` 增加 `inventoryLoading` 与 `inventoryError` 状态及 `try / catch / finally` 错误捕获，并将这两个属性传入 `UninstallView`
- [x] 3.3 在 `ui/src/components/UninstallView.tsx` 接入 `inventoryLoading` 与 `inventoryError`：加载中禁用刷新按钮并展示状态，失败时在 5 项资产卡上方展示双语非阻塞错误横幅并保留重试入口

## 4. 全链路编译、单元测试与离线 GUI 实测验证

- [x] 4.1 依次执行 `npm --prefix ui run build`、`cargo test --workspace --locked` 与 `cargo build --release --locked --target x86_64-pc-windows-msvc -p claude-offline` 并确认全部通过
- [x] 4.2 将 release 版 `Claude-Offline.exe` 复制到隔离临时目录，在**不启动任何 Vite / localhost 服务**的前提下直接运行，确认 WebView2 通过 Tauri custom-protocol 完整加载 GUI（不再请求 `http://localhost:1420`）
- [x] 4.3 在非管理员标准用户下点击进入「卸载与清理」视图并点击「刷新检测」，验证顶部 5 项资产清单均显示真实检测数值而非 `— …`，同时复核 CLI `status --json` 输出正常
