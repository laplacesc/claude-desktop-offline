# Tasks

## 1. Design Tokens & Shared Primitives

- [x] 1.1 在 `ui/src/index.css` 建立 Anthropic Warm Paper Craft 浅/深双色语义令牌（`--surface-canvas`、`--surface-panel`、`--surface-well`、`--surface-subtle`、`--border-hairline`、`--border-strong`、`--ink-*`、`--accent`、`--status-*`）、本地系统 Sans/Mono 字体栈、`tabular-nums` 工具类与精细暖色滚动条
- [x] 1.2 在 `ui/src/components/Icons.tsx` 补齐并统一工作台所需线性 SVG 图标（保留统一 `ClaudeSparkIcon`，补充硬盘、盾牌校验、搜索、换行、复制、展开/收起、外链/跳转、火箭/执行等图标）
- [x] 1.3 在 `ui/src/i18n.ts` 补全浅/深工作台、拖拽提示、盘符「已安装于此盘」、下载遥测阶段与「前往安装」、卸载高风险标签及日志筛选所需的中英双语词条
- [x] 1.4 新增可复用的自定义复选框卡片、底部常驻行动栏（`ActionBar`）与可收起/展开的 6 步任务进度抽屉组件（支持横向步骤指示、等宽步进日志、结果摘要与结构化 `HRESULT` 报错卡）

## 2. Desktop Workbench Shell & Event Routing

- [x] 2.1 重构 `ui/src/App.tsx` 为 `h-screen overflow-hidden` 满高桌面工作台壳层：52px 全局状态顶栏（统一 `ClaudeSparkIcon`、已装版本、OS Build/架构、语义化权限与旁加载胶囊、中英分段切换、三态主题图标切换）与 216px 固定左导航 Rail（4 视图导航 + 底部便携模式与 `pkg/` 状态卡）
- [x] 2.2 扩展 `App.tsx` 中 `getCurrentWebview().onDragDropEvent` 监听，支持 `enter`/`over`/`leave`/`drop` 全窗拖拽悬停高亮遮罩，并在放置 `.msix`/`.msixbundle` 时自动切至安装视图并触发 `inspect_package`
- [x] 2.3 修复 `App.tsx` 中 `deploy://progress` 事件路由，改为按当前活跃部署作业类型（`install` / `uninstall`）分发进度流而非依赖当前激活 Tab

## 3. Core Views Redesign

- [x] 3.1 重写 `ui/src/components/InstallView.tsx`：保留待重启警告横幅，升级安装包拖放校验卡（版本关系徽章、EV 签名徽章、3 格等宽元数据、`trust_error` 提示）、带已用/可用容量条与「已安装于此盘」标识的 NTFS 盘符选择卡、自定义双列部署选项与降级确认开关，并接入底部常驻行动栏和可展开 6 步部署抽屉
- [x] 3.2 重写 `ui/src/components/DownloadView.tsx`：升级架构分段选择器与官方重定向通道槽、自定义强制重下选项、8px 暖陶土进度条 + 4 格等宽实时遥测卡（已下载/总计、速率、ETA、校验阶段）、完成后绿色校验结果卡与「前往安装 ->」一键跳转，并接入底部行动栏（下载/取消）
- [x] 3.3 重写 `ui/src/components/UninstallView.tsx`：升级 5 项实时资产清单卡、清晰分隔的「强制终止进程（排除 `claude-code-helper`）」与 3 项默认不勾选高风险清理选项（附右侧路径/`ANTHROPIC_*` 变量名等宽标签与 `~/.claude` 高风险标识）、安全边界提示卡，并接入深红主 CTA 底部行动栏与可展开卸载进度抽屉
- [x] 3.4 重写 `ui/src/components/LogsView.tsx`：重构为满高左右分栏工作台，左侧支持文件名搜索与操作类型标签（安装/卸载/下载），右侧提供截断文件名、不折行级别过滤胶囊（全部 / `INFO` / `WARN` / `ERROR`）、自动换行开关、复制日志正文与复制诊断摘要、带行号和级别着色的等宽日志查看器

## 4. Verification & Visual Refresh

- [x] 4.1 运行 `npm --prefix ui run build` 验证 TypeScript 类型检查与 Vite 生产构建零错误，并确认构建产物无外链字体/资产请求（符合 `tauri.conf.json` CSP）
- [x] 4.2 在浏览器中以 `1080x760` 与 `920x660` 视口实测 4 个视图在浅色/深色主题与中/英双语下的布局、滚动、拖拽遮罩、日志筛选与底部进度抽屉状态，确认无溢出与文字折行瑕疵
- [x] 4.3 刷新 `docs/screenshots/{install,install-dark,download,uninstall,logs}.png` 截图（如需同步调整 `README.md` 截图说明则一并更新）
