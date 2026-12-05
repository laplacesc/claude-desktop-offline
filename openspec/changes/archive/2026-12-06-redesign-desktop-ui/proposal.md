# Proposal

## Why

当前 `Claude Offline` 桌面界面虽已跑通安装、下载、卸载与日志四大功能，但整体呈现为松散居中的网页表单流：宿主机环境与已安装状态仅隐藏在「安装与更新」首卡中无法全局常驻，拖拽 `.msix` 缺少悬停反馈，磁盘列表缺少容量占比可视化，日志面板未撑满视口且不支持筛选，部署进度条容易将核心按钮顶出 `1080x760` 视口。基于 Stitch 产出的 **Anthropic Warm Paper Craft** 设计系统与桌面工作台方案（项目 `projects/13413390546393005380`，设计系统 `assets/15456266864009288278`），需要一次聚焦前端表现层与交互结构的重设计，使之兼具 Claude 品牌质感与原生 Windows 11 便携桌面工具的操作效率。

## What Changes

- 建立 **Anthropic Warm Paper Craft** 设计令牌体系（浅/深双模式暖石阶梯表面、Claude 暖陶土 `#D97757` / `#E08364` 主强调色、1px 暖灰描边、语义状态色及零外链字体栈，严格满足 Tauri `default-src 'self'` CSP）。
- 重构全局桌面工作台壳层：52px 全局状态顶栏（品牌标识、已安装版本、OS Build/架构、权限状态、旁加载策略及中英/三态主题分段控件）+ 216px 固定左导航 Rail（底部常驻便携目录模式、`pkg/` 识别计数与快捷打开按钮）+ 满高自适应主工作区。
- 统一操作与进度交互模型：为「安装与更新」「下载安装包」「卸载与清理」引入底部常驻 Action Bar，并在安装/卸载视图提供可收起/展开的底部 6 步任务进度抽屉（承载实时步进日志、结果摘要与结构化 `HRESULT` 错误卡）。
- 全面升级 4 个核心视图：
  - **安装与更新**：窗口级拖拽悬停反馈、高可读性包信息与 EV 签名校验卡、带容量占比条与「已安装于此盘」徽章的 NTFS 盘符选择卡、自定义双列复选选项与降级保护确认。
  - **官方包下载**：架构分段切换、官方重定向通道展示、4 格等宽实时遥测卡（已下载、速率、ETA、校验阶段）及完成后「前往安装」快捷跳转。
  - **卸载与清理**：5 项实时资产清单卡、清晰分隔的「强制终止进程（排除 `claude-code-helper`）」与 3 项默认不勾选高风险清理选项（附路径/环境变量等宽标签与 `~/.claude` 高风险标识）、安全边界横幅。
  - **运行日志与诊断**：满高左右分栏工作台，新增日志文件搜索与操作类型标签、日志级别过滤（全部 / `INFO` / `WARN` / `ERROR`）、自动换行切换、行号与级别着色、以及一键复制正文与诊断摘要。
- 同步更新 `ui/src/i18n.ts` 中英双语文案并在验证后刷新 `docs/screenshots/*.png`。
- **非目标**：不改动 Rust / WinRT / Win32 后端逻辑、Tauri IPC 命令签名、事件载荷结构与无头 CLI 子命令契约。

## Capabilities

### New Capabilities

- `desktop-ui-and-cli`: 演进桌面端 GUI 工作台交互规范（全局状态顶栏、固定左侧导航与便携脚标、底部常驻行动栏与可展开任务步进抽屉、窗口级拖拽悬停反馈、NTFS 盘符容量可视化、下载遥测与一键跳转安装、卸载安全分组及全高可筛选诊断日志工作台），同时完整保留既有的中英双语、浅/深主题、EV 校验门禁、默认不勾选清理约束与无头 CLI 契约（对应未归档变更 `build-claude-desktop-offline` 中的同名能力基线）。

### Modified Capabilities

<!-- openspec/specs/ 当前尚无已归档主规范，因此不在 Modified Capabilities 中声明既有主规范路径 -->

## Impact

- **前端代码**：`ui/src/index.css`、`ui/src/App.tsx`、`ui/src/i18n.ts`、`ui/src/components/Icons.tsx`、`ui/src/components/InstallView.tsx`、`ui/src/components/DownloadView.tsx`、`ui/src/components/UninstallView.tsx`、`ui/src/components/LogsView.tsx` 以及新增的可复用壳层/任务抽屉/控件组件。
- **文档与视觉资产**：`docs/screenshots/*.png`（改版验证后更新）与 `README.md`（若截图说明需微调）。
- **无影响范围**：`crates/claude-core`、`crates/claude-win`、`src-tauri/src`、CLI 参数及 `src-tauri/tauri.conf.json` 安全策略（CSP 保持不变）。
