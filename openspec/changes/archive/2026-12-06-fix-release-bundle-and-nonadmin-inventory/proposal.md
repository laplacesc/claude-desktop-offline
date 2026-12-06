# Proposal

## Why

本地实测暴露出两处阻断日常使用的真实缺陷：第一，按 `README.md` 与 `.github/workflows/ci-release.yml` 命令构建出的 release 便携单文件 `Claude-Offline.exe` 未启用 Tauri v2 的 `custom-protocol` 特性，导致脱离前端开发服务器后双击启动 GUI 会直接请求 `http://localhost:1420/` 并报 `ERR_CONNECTION_REFUSED`；第二，`crates/claude-win/src/native.rs` 在查询已安装 MSIX 包时直接调用仅管理员可用的 `PackageManager::FindPackages()`，在普通标准用户下触发 `E_ACCESSDENIED`（`0x80070005`），导致宿主机状态检测静默误报「未安装」，且「卸载与清理」页顶部 5 项资产清单永久停留在占位符 `— …`。这两个问题必须立即修复，才能保证离线单文件分发与非管理员启动体验达到可用基线。

## What Changes

- 为 `src-tauri/Cargo.toml` 增加 `custom-protocol = ["tauri/custom-protocol"]` 并默认启用（`default = ["custom-protocol"]`），确保任何直接通过 `cargo build --release` 产出的便携可执行文件均内嵌 `ui/dist` 静态资源、可完全离线启动；同时保留 `--no-default-features` 供本地 Vite 热更新开发使用，并同步更新 `.github/workflows/ci-release.yml` 与 `README.md` 构建说明。
- 将 `crates/claude-win/src/native.rs` 中的 `find_installed_packages()` 改为使用当前用户作用域的 WinRT API `PackageManager::FindPackagesByUserSecurityId(&HSTRING::new())`，消除非管理员权限下 `FindPackages()` 报 `E_ACCESSDENIED` 的问题，确保 `status`、GUI 顶栏及卸载前资产清单在标准用户与管理员权限下均可准确识别当前用户已安装的 `Claude` MSIX 包。
- 为前端 `ui/src/App.tsx` 与 `ui/src/components/UninstallView.tsx` 补充 `get_uninstall_inventory` 加载态与失败错误展示（含中英双语文案与重试入口），避免资产检测异常时界面静默停留在 `— …` 占位状态。
- 增加覆盖 `custom-protocol` 特性配置与非管理员包查询/卸载资产清单失败兜底的自动化验证与本地端到端实测验收项。

## Capabilities

### New Capabilities

<!-- 本次变更仅修正既有能力的真实运行缺陷，不引入全新独立能力 -->

### Modified Capabilities

- `portable-runtime`: 明确发布态便携单文件 `Claude-Offline.exe` 必须在无开发服务器、完全离线环境下通过内嵌前端资源直接启动 GUI，不得依赖 `http://localhost:1420`。
- `native-desktop-deployment`: 明确宿主机状态检查与卸载前资产清单采集必须在非管理员标准用户权限下准确枚举当前用户已安装的 `Claude` MSIX 包，不得因调用仅管理员可用的 WinRT 全机枚举 API 触发 `E_ACCESSDENIED` 而误报或中断。
- `desktop-ui-and-cli`: 明确「卸载与清理」视图在非管理员模式下进入或刷新时应立即展示真实 5 项资产清单，且当资产探测返回错误时应呈现可读双语错误提示并允许重试，而非永久卡在占位符状态。

## Impact

- **Tauri 宿主与构建流水线**：`src-tauri/Cargo.toml`、`.github/workflows/ci-release.yml`、`README.md`。
- **Windows 原生适配层**：`crates/claude-win/src/native.rs`（`find_installed_packages` 及相关 WinRT 调用），并保留现有 `PlatformAdapter` trait 签名不变。
- **前端界面与双语文案**：`ui/src/App.tsx`、`ui/src/components/UninstallView.tsx`、`ui/src/i18n.ts`。
- **无影响范围**：不改动 MSIX EV 证书校验策略、官方下载器协议、UAC 提权管道协议、卸载 3 项 Opt-in 安全边界及 CLI 参数契约。
