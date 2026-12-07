# Proposal

## Why

`claude-desktop-offline` 与姊妹项目 `chatgpt-offline` 架构相同，但两边各自修过的缺陷没有互相同步。交叉审查发现，本仓库仍有以下问题：

- 安装到没有包卷的新盘符会失败。
- 非 UTF-8 启动参数会直接 panic。
- WebView2 检测会误判 `pv=0.0.0.0`。
- 日志视图的级别高亮从未生效。
- 启动失败时界面永远停在加载中。
- 未提权时卸载清单漏报全用户预置。

此外还有一批无调用者的常量、函数、i18n 词条和 CSS 变量，以及与代码不符的 CLI 规格。

## What Changes

- 从 `chatgpt-offline` 移植已验证的修复：
  - 目标盘没有包卷时自动注册 `PackageVolume`。
  - 改用 `args_os` 加 `try_parse_from` 解析参数。
  - WebView2 `pv` 为空或 `0.0.0.0` 时视为未安装，提示对话框按界面语言本地化。
  - 删除服务后轮询，直到确认服务已不存在。
  - 未提权时通过 `AppxAllUserStore` 注册表只读回退检测全用户预置。
  - 部署过程上报真实进度。
  - 已设置 `WEBVIEW2_USER_DATA_FOLDER` 时保留用户的值。
- 修复本仓库独有的缺陷：
  - `extract_hresult` 按字节切片，遇到多字节字符会 panic。
  - Squirrel 卸载没有超时。
  - 提权管道 SID 回退为空字符串时会生成非法 SDDL。
  - `handleInstall` 重新抛出已处理的错误，造成未处理的 Promise 拒绝。
- GUI 修复：
  - 日志级别高亮的正则与实际日志格式不匹配。
  - 启动失败时停在加载中，没有错误提示和重试入口。
  - 日志刷新不重新读取当前选中的文件。
  - 安装按钮没有校验所选盘符是否满足条件。
  - 下载完成后点"去安装"，没有直接载入刚下载的包。
  - 卸载清理项显示写死的路径，而不是实际检测到的路径。
  - 日志视图不支持按内容搜索。
- 删除无用内容：
  - Rust：未使用的常量、函数、`MsgKey`、`RunLogger::error`，`commands.rs` 中与 core 重复的包检查逻辑，以及未使用的依赖 `thiserror`（win crate）和 `uuid`（src-tauri）。
  - 前端：未用 i18n 词条、`InfoIcon`、旧 CSS 变量别名、`.tabular-nums`，以及 types 里前端从不读取的字段。
  - 配置：未使用的 capability 权限、Vite 和 tsconfig 中的无效配置。
- 工程对齐：
  - CI 加 `Swatinem/rust-cache` 和 `$ErrorActionPreference='Stop'`；release zip 里放空的 `pkg/` 目录，而不是 `.gitkeep`。
  - `.gitignore` 补充下载暂存目录。
  - 为 `cli.rs` 补充参数解析测试。
- 规格校正：
  - CLI 规格删除不存在的 `--out-dir` 和 `--lang`。
  - 删除已被新工作台需求取代的 4 条旧 GUI 需求。

## Capabilities

### New Capabilities

### Modified Capabilities
- `desktop-ui-and-cli`：
  - 校正 CLI 参数清单。
  - 删除 4 条被工作台需求取代的旧需求。
  - 日志工作台增加按内容搜索。
  - 新增"启动失败可重试"需求。
- `native-desktop-deployment`：
  - 新增"目标盘包卷自动注册"需求。
  - 新增"旧版 Squirrel 卸载有界等待"需求。
- `portable-runtime`：
  - 新增"日志读取限定在日志目录内"需求。
  - WebView2 可用性判定补充 `pv` 版本规则。

## Impact

- 代码：`crates/claude-core`、`crates/claude-win`、`src-tauri/src`、`ui/src`。
- 配置：`ui/vite.config.ts`、`ui/tsconfig.json`、`src-tauri/capabilities/default.json`、`.gitignore`、`.github/workflows/ci-release.yml`。
- 依赖：删除 `thiserror`（claude-win）和 `uuid`（src-tauri）；`windows` crate 去掉未使用的 feature。
- IPC：Tauri 命令名和参数不变；前端类型只删除未读取的字段。
- 与 `chatgpt-offline` 的同名变更 `align-sibling-repos` 配对实施。
