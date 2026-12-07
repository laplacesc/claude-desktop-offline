# Tasks

## 1. Rust 核心与部署

- [x] 1.1 删除 `claude-core` 中无调用者的常量、`VersionRelation`/`InspectedPackage`/`inspect_msix_with_host` 之外的重复实现、`expected_family_name`、`default_min_msix_size`、`msix.rs` 残留的 `is_empty`、`Language::parse/code`、`RunLogger::error`；`cargo clippy -p claude-core --all-targets` 无 dead_code 警告
- [x] 1.2 `extract_hresult` 改为字节比较，并在 `core_tests.rs` 增加含多字节字符的消息用例；`cargo test -p claude-core` 通过
- [x] 1.3 把 `native.rs` 的硬编码英文只读提示改用 `MsgKey::ReadOnlyFallbackWarning`；用 `cargo test -p claude-core` 验证词条存在于两种语言
- [x] 1.4 `claude-win`：包卷自动注册、`FindPackagesByUserSecurityIdPackageFamilyName`、`AppxAllUserStore` 预置回退、真实部署进度、服务删除轮询、Squirrel 有界等待、管道 SID 校验、移除 `thiserror` 和无用 `let _ = APP_SERVICE_NAME`；`cargo test -p claude-win` 与 `cargo clippy --workspace --all-targets` 通过
- [x] 1.5 `src-tauri`：`args_os` + `try_parse_from`、WebView2 `pv` 判定与本地化对话框、保留已有 `WEBVIEW2_USER_DATA_FOLDER`、`commands.rs` 改用 core 的包检查、移除 `uuid`，并为 `cli.rs` 增加参数解析测试（含 Unicode 路径、`--allow-downgrade`、`--clean-env-vars`）；`cargo test --workspace --locked` 通过

## 2. 前端

- [x] 2.1 日志高亮正则、内容搜索、刷新时重读选中日志；`npm --prefix ui run build` 通过，并在 GUI 中用含 `[WARN]` 行的日志验证着色和过滤
- [x] 2.2 启动失败错误面板与重试；用临时让 `get_app_bootstrap` 失败的方式在 GUI 中验证
- [x] 2.3 安装按钮校验所选盘符、下载后直接载入刚下载的包、`handleInstall` 不再重新抛出；GUI 中验证非 NTFS 盘不可安装
- [x] 2.4 卸载清理行使用清单里的实际路径；GUI 中验证
- [x] 2.5 删除未用 i18n 词条、`InfoIcon`、`--claude-*` 别名、`.tabular-nums`，裁剪 types 中从不读取的字段，删除 `vite.config.ts` 的 `watch.ignored` 和 `tsconfig.json` 的 `resolveJsonModule`；`npm --prefix ui run build` 通过

## 3. 配置、CI 与文档

- [x] 3.1 `capabilities/default.json` 移除 `opener:allow-reveal-item-in-dir`；`.gitignore` 增加 `pkg/.claude-offline-dl-*/`、`pkg/*.appx`、`desktop.ini`；删除 `openspec/specs/.gitkeep`；应用启动验证打开目录按钮仍可用
- [x] 3.2 CI 增加 `Swatinem/rust-cache@v2`、`$ErrorActionPreference='Stop'`，release zip 内放空的 `pkg/` 目录；用 `actionlint` 或 PR 上的 CI 运行验证
- [x] 3.3 README 补充 `cargo test --workspace --locked` 之外的图标重新生成说明已在 redesign-app-icon 中完成，此处只核对 README 命令可原样运行

## 4. 整体验证

- [x] 4.1 `cargo test --workspace --locked`、`cargo clippy --workspace --all-targets`、`npm --prefix ui run build` 全部通过
- [x] 4.2 `cargo build --release --locked -p claude-offline` 后本地启动 GUI，逐个切换四个视图、切换主题和语言、触发拖放检查，截图确认无回归

## Workflow follow-up

- 与 `redesign-app-icon` 一并验证后归档；版本升到 `1.2.0`。
