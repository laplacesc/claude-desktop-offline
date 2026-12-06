# Design

## Context

在本地 Windows 10/11（Build 26300，x64，非管理员标准用户）对 `claude-desktop-offline` 进行全量编译与 GUI 端到端实测时，发现两个阻断性缺陷：

1. **Release 便携单文件无法离线打开 GUI（P0）**
   - `src-tauri/Cargo.toml` 当前声明 `tauri = { version = "2", features = [] }`，未定义或启用 `custom-protocol` 特性。
   - Tauri v2 的 `tauri-macros`（`context.rs`）通过 `dev: cfg!(not(feature = "custom-protocol"))` 判断当前是否开发模式；`tauri-build` 也通过 `DEP_TAURI_DEV` 控制资源内嵌。
   - 本项目未使用 `@tauri-apps/cli` 的 `tauri build`，而是按 `README.md` 与 `.github/workflows/ci-release.yml` 直接运行 `cargo build --release --locked --target <triple> -p claude-offline`。结果产出的 `Claude-Offline.exe` 始终处于 `dev` 模式，未内嵌 `../ui/dist`，双击启动后 WebView2 访问 `http://localhost:1420/` 并报 `ERR_CONNECTION_REFUSED`。

2. **非管理员标准用户下包查询报 `E_ACCESSDENIED` 导致状态误报与卸载资产清单卡死（P1）**
   - `crates/claude-win/src/native.rs:705` 调用 `pm.FindPackages()`。在 Windows WinRT 中，无参 `PackageManager::FindPackages()` 用于枚举全机所有用户的包，**强制要求管理员权限**；非管理员进程调用会直接返回 `E_ACCESSDENIED`（`0x80070005` / 拒绝访问）。
   - `host_status()`（`native.rs:629`）对 `self.find_installed_packages()` 使用 `.unwrap_or_default()` 吞错，导致非管理员下即使已安装 Claude Desktop 也会误报未安装。
   - `build_uninstall_inventory()`（`crates/claude-core/src/platform.rs:671`）使用 `?` 向上返回错误；而前端 `ui/src/App.tsx:102-105` 的 `refreshInventory` 没有 `try/catch` 与错误态，导致 `inventory` 永远保持 `null`，卸载页 5 张资产卡永久卡在 `— …`。

## Goals / Non-Goals

**Goals:**
- 让所有通过 `cargo build --release -p claude-offline`（含 CI x64/arm64 流水线）生成的便携单文件可执行程序默认启用 `tauri/custom-protocol`，稳定内嵌 `../ui/dist` 并离线加载。
- 保留开发者使用 Vite 热更新服务器（`http://localhost:1420`）的能力（通过 `--no-default-features`）。
- 修复 `crates/claude-win/src/native.rs` 中已安装 MSIX 包的 WinRT 枚举方式，使其在非管理员和管理员权限下均可准确枚举当前用户的 `Claude` 包，不触发 `E_ACCESSDENIED`。
- 在前端卸载页完善资产清单加载态与失败态展示，避免 IPC 异常被静默吞掉。

**Non-Goals:**
- 不引入 `@tauri-apps/cli` 作为 CI 必需依赖，继续保持纯 `npm run build` + `cargo build --release` 的轻量便携单文件构建链路。
- 不修改 `PlatformAdapter` trait 签名、UAC 提权管道协议、EV 证书校验或卸载 3 项 Opt-in 边界。
- 不修改 release 模式的 `windows_subsystem = "windows"` 声明（避免双击便携版弹出黑色控制台窗口）。

## Decisions

### 1. 在 `src-tauri/Cargo.toml` 中将 `custom-protocol` 设为默认特性
- **选择**：
  ```toml
  [features]
  default = ["custom-protocol"]
  custom-protocol = ["tauri/custom-protocol"]
  ```
  并在 `.github/workflows/ci-release.yml` 与 `README.md` 的 release 构建命令中保持 `cargo build --release --locked --target ... -p claude-offline`（同时在 `README.md` 说明如需连接本地 Vite 开发服务器可使用 `cargo run -p claude-offline --no-default-features`）。
- **理由**：
  - 本项目的核心交付物是直接由 `cargo build --release` 产出的单文件便携版；将 `custom-protocol` 设为 `default` 从根源上杜绝“忘记传 `--features custom-protocol` 导致发布坏包”的人为失误。
  - 实测与 CI 流程中均已先执行 `npm --prefix ui run build` 生成 `ui/dist`，随后运行 `cargo test --workspace --locked` 和 `cargo build --release`。
- **替代方案评估**：
  - *仅定义 `custom-protocol = ["tauri/custom-protocol"]` 不放进 `default`，改在 CI 传 `--features custom-protocol`*：风险在于任何本地执行 `cargo build --release` 的贡献者或脚本若漏传 flag，仍会默默编出连接 `localhost:1420` 的坏包。
  - *改用 `npx tauri build`*：会增加 Node 侧 `@tauri-apps/cli` 依赖及打包器配置复杂度，与本项目禁用 bundle（`bundle.active = false`）、仅产出单文件 `.exe` 的极简发布链路不符。

### 2. `find_installed_packages()` 改用 `PackageManager::FindPackagesByUserSecurityId(&HSTRING::new())`
- **选择**：
  在 `crates/claude-win/src/native.rs` 的 `find_installed_packages()` 中，将 `pm.FindPackages()` 替换为：
  ```rust
  let pkgs = pm
      .FindPackagesByUserSecurityId(&HSTRING::new())
      .map_err(|e| AppError::Other(format!("FindPackagesByUserSecurityId failed: {e}")))?;
  ```
- **理由**：
  - 根据 WinRT `PackageManager::FindPackagesForUser(userSecurityId)` 文档及本机实测，传入空字符串 `""` 表示查询**当前用户**已安装的包，无需管理员权限（本机标准用户实测返回 `OK (count=126)`，而 `FindPackages()` 返回 `E_ACCESSDENIED`）。
  - 在管理员/提权 Worker 场景下，本项目已通过 SID 一致性校验保证提权进程与发起用户同属同一用户账户，且 MSIX 部署/卸载均以当前用户包 + 全机预置（`FindProvisionedPackages`）为目标；使用当前用户作用域还能避免误将本机其他 Windows 用户的包混淆进当前用户的状态与卸载流程。
  - 保留既有循环过滤条件（`name == "Claude" || family == "Claude_pzs8sxrjxfjjc"`），确保后续 `is_official_installed_package` 过滤逻辑完全不变。
- **替代方案评估**：
  - *先调 `FindPackages()`，遇到 `E_ACCESSDENIED` 再回退 `FindPackagesByUserSecurityId("")`*：在管理员模式下 `FindPackages()` 会返回全机所有用户的包，可能出现跨用户重复记录且语义与当前用户部署不一致；直接使用当前用户作用域语义更清晰一致。
  - *使用 `FindPackagesByUserSecurityIdPackageFamilyName("", APP_FAMILY_NAME)`*：虽更窄，但会漏掉同名非官方发布者（`Name == "Claude"` 但 Family 不同的测试/异常包）的探测能力；全量遍历当前用户百余个包耗时仅数毫秒且保持既有筛选行为等价。

### 3. 前端 `UninstallView` 补齐资产清单加载态与失败反馈
- **选择**：
  - 在 `ui/src/App.tsx` 新增 `inventoryLoading: boolean` 与 `inventoryError: StructuredError | null` 状态；在 `refreshInventory` 中用 `try / catch / finally` 包裹 `invoke("get_uninstall_inventory", { lang })`，成功时清空错误并更新 `inventory`，失败时记录 `parseStructuredError(err)`。
  - 在 `ui/src/components/UninstallView.tsx` 接收 `inventoryLoading` 与 `inventoryError`：
    - 刷新按钮在 `busy || inventoryLoading` 时禁用并显示加载反馈；
    - 当 `inventoryError` 非空时，在 5 项资产清单上方显示醒目的非阻塞错误提示条（展示错误消息与建议，可点击右上角「刷新检测」重试）。
  - 在 `ui/src/i18n.ts` 补充中英双语的清单加载/失败文案。

## Risks / Trade-offs

- **[风险] 开发机在未先构建 `ui/dist` 时直接执行 `cargo test --workspace` 会因 `custom-protocol` 默认启用而报找不到 `../ui/dist`** → **缓解措施**：在 `README.md` 与 CI 中保持先 `npm --prefix ui run build` 再 `cargo test` 的顺序；同时在 `README.md` 注明仅跑纯 Rust 核心测试可直接 `cargo test -p claude-core -p claude-win` 或 `cargo test --workspace --no-default-features`。
- **[风险] 极少数受限策略环境下 `FindProvisionedPackages()` 在非管理员下可能报权限错误** → **缓解措施**：`native.rs:763-766` 已对 `pm.FindProvisionedPackages()` 做 `Err(_) => return Ok(Vec::new())` 降级处理，无需改动；本次验证将覆盖非管理员下 `get_uninstall_inventory` 端到端返回真实 5 项数据。
- **[风险] 若本机存在多用户场景，非当前用户的遗留包不会被 `FindPackagesByUserSecurityId("")` 枚举** → **缓解措施**：本工具定位为当前用户便携安装/卸载器（UAC 提权阶段亦强制校对发起用户 SID），符合既有 `native-desktop-deployment` 规范。
