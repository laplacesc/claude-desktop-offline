# Design

## Context

动机与问题背景参见 `proposal.md - Why`。当前前端位于 `ui/`，基于 React 19 + TypeScript + Tailwind CSS v4 + Tauri 2 API（`@tauri-apps/api`、`@tauri-apps/plugin-dialog`、`@tauri-apps/plugin-opener`），窗口规格为 `1080x760`（最小 `920x660`），`src-tauri/tauri.conf.json` 强制执行离线安全策略 `default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self'`。

本次重设计以 Stitch 中确认的 **`Claude Offline`** 项目（`projects/13413390546393005380`）与 **`Anthropic Warm Paper Craft`** 设计系统（`assets/15456266864009288278`）为视觉蓝本，覆盖 5 张基准画面：
- `a61beb2b5cd04a54ace39a2757208a97`（安装与更新 · 浅色）
- `6f21b7ffa0f9469abdead4b1d53039be`（安装与更新 · 深色）
- `abef992440f04e95a7a3f0b168abaef6`（官方包下载 · 浅色）
- `7b2bcf8e978e4260868748e50c8e29e2`（卸载与清理 · 浅色）
- `a5414293fec14a1d9491539bc7517f56`（运行日志与诊断 · 浅色）

同时纳入审图阶段发现的 4 项工程修正：统一使用 `ClaudeSparkIcon`；顶栏管理员权限状态点采用语义绿色/中性色（标准用户用琥珀色）；日志级别过滤按钮添加 `whitespace-nowrap shrink-0` 防止窄宽折行；补齐所有动态态（拖入悬停、待重启横幅、降级勾选、结构化 `HRESULT` 报错、执行中禁用态）。

## Goals / Non-Goals

**Goals:**
- 以纯 CSS 变量语义令牌 + Tailwind v4 构建浅/深对等的 **Anthropic Warm Paper Craft** 视觉系统，不引入任何运行时外链资源或重型 UI 组件库。
- 实现固定 52px 全局状态顶栏 + 216px 左导航 Rail + 满高自适应内容区 + 底部固定 Action Bar 与可展开 6 步任务抽屉的桌面工作台壳层，确保在 `920x660` 最小尺寸下不产生错位与横向溢出。
- 修复现有 `deploy://progress` 事件按当前 `tab` 归属的竞态隐患，按活跃任务类型（`install` / `uninstall`）精确路由进度流。
- 全面升级四个视图的信息密度、状态反馈与可用性，保持 100% 兼容现有 Tauri 命令与数据结构。

**Non-Goals:**
- 不新增或修改任何 Rust/Tauri 后端命令（`get_app_bootstrap`、`inspect_package`、`start_install`、`start_download`、`cancel_download`、`get_uninstall_inventory`、`start_uninstall`、`list_logs`、`read_log`、`update_config`）及 CLI 行为。
- 不放宽 `tauri.conf.json` 的 CSP 配置，不引入 Google Fonts CDN 或外部图标字体。
- 不重构 `crates/` 下的核心部署或签名验证逻辑。

## Decisions

### 1. Anthropic Warm Paper Craft 语义令牌体系（`ui/src/index.css`）
采用一套语义分层 CSS 自定义属性（`:root` 浅色 / `.dark` 深色），替代此前零散的 Tailwind 颜色拼装：
- **表面层级（浅 -> 深）**：
  - Light: `--surface-canvas: #F6F4EE`（画布）、`--surface-panel: #FFFFFF`（主卡片/顶栏/底栏）、`--surface-well: #EFECE3`（内嵌槽/徽章底）、`--surface-subtle: #FAF9F5`（次级栏/日志列表底）、`--border-hairline: #E3DDD1`、`--border-strong: #D4CCC0`
  - Dark: `--surface-canvas: #141311`、`--surface-panel: #1E1D1A`、`--surface-well: #282622`、`--surface-subtle: #191815`、`--border-hairline: #35322C`、`--border-strong: #46423A`
- **文字与品牌色**：
  - Light Ink: `--ink-primary: #1C1B18`、`--ink-secondary: #4A463E`、`--ink-muted: #6B665C`
  - Dark Ink: `--ink-primary: #F4F1EA`、`--ink-secondary: #CFC9BE`、`--ink-muted: #A69F93`
  - Accent: `--accent: #D97757`（hover `#C66546`；dark `#E08364` / `#D97757`；soft tint `rgba(217,119,87,0.12)`）
  - Semantic: `--status-success`（`#1D7A52` / `#34D399`）、`--status-warn`（`#B45309` / `#FBBF24`）、`--status-danger`（`#C23B3B` / `#F87171`）
- **字体栈**：UI Sans 走 `"Inter", "Segoe UI", "Microsoft YaHei UI", "PingFang SC", sans-serif`，技术数据（版本号、HRESULT、磁盘容量、速度、日志行号）统一使用 `"JetBrains Mono", "Cascadia Mono", "Consolas", monospace` + `font-variant-numeric: tabular-nums`。
- **备选方案与理由**：未引入外部设计库（如 Radix/MUI/Lucide 整包），因为本应用仅 4 个视图、强调单文件便携包体积极小与零外部依赖，手写高质感语义组件 + 轻量内联 SVG 图标集可控性更高且打包体积最小。

### 2. 满高桌面工作台壳层（`AppShell` / `TopStatusBar` / `SidebarRail`）
- 将根容器改为 `h-screen overflow-hidden flex flex-col`，彻底替代原有 `min-h-full` 居中网页流：
  - **顶部栏（`h-[52px] shrink-0`）**：左侧品牌图标（`ClaudeSparkIcon`）+ 标题与副标题；中右放 4 枚紧凑宿主机状态胶囊（已装版本/未安装、OS Build & 架构、权限状态、旁加载策略；窄屏 `920px` 下自动紧凑间距并截断长 OS 名称）；最右放分段式语言切换（`中文 | EN`）与三态图标主题切换（系统 / 浅色 / 深色）。
  - **主体区（`flex-1 min-h-0 flex`）**：左侧固定 `w-[216px] shrink-0` 导航 Rail，包含 4 个主导航项（激活态左侧 3px 暖陶土指示条 + 白色/浮层底卡片）及底部固定「便携模式」状态卡（展示可写/只读状态、`pkg/` 检测状态、`打开 pkg 目录` 按钮）；右侧 `flex-1 min-w-0 flex flex-col` 承载当前视图内容区与底部固定 Action Bar。
- **备选方案与理由**：放弃将环境信息保留在安装页首卡的做法，因为用户切换到下载、卸载或日志页时仍需要确认当前架构、管理员权限与已装版本。

### 3. 底部常驻行动栏与可展开任务步进抽屉（`TaskActionBar` + `TaskProgressDrawer`）
- **交互布局**：Install、Download、Uninstall 底部统一渲染 `h-[56px] shrink-0` 的 `ActionBar`（左侧预检/目标摘要，右侧主 CTA 与必要的次级按钮）。
- **任务进度抽屉**：Install（6 步）与 Uninstall 在 `steps.length > 0 || result || error` 时于 `ActionBar` 正上方自动展开（支持用户点击“收起/展开”折叠为单行摘要，执行中默认展开）：
  - 顶部渲染横向 6 步步进指示条（从 `DeploymentStepEvent.step / total_steps` 驱动，已完成绿色、进行中暖陶土高亮、未开始中性灰）；
  - 中部为可滚动等宽步进日志区（带步骤序号胶囊与消息）；
  - 底部内嵌成功结果卡（含安装路径与警告）或结构化错误卡（`[code] message`、`HRESULT`、`hint`）。
- **事件路由修复**：在 `App.tsx` 中用 `activeDeployOpRef`（`"install" | "uninstall" | null`）记录当前正在执行的部署作业类型，`deploy://progress` 回调根据 `activeDeployOpRef.current` 分发到 `installSteps` 或 `uninstallSteps`，消除旧代码按当前 `tab` 判断导致切 Tab 后进度串流的问题。

### 4. 四个核心视图改造细节
- **InstallView**：
  - 保留顶部 `servicing_status.pending_reboot` 琥珀色告警横幅。
  - **窗口级拖拽反馈**：`App.tsx` 监听 `getCurrentWebview().onDragDropEvent` 的 `enter`/`over`/`leave`/`drop` 状态，拖入窗口时展示全窗暖陶土虚线遮罩层（提示松开以校验 `.msix / .msixbundle`），`drop` 时自动切至 Install 并触发 `inspect_package`。
  - **安装包卡**：清晰展示包名、版本关系徽章（`全新安装` / `版本升级 18.x -> 18.y` / `同版本重装` / `版本降级`）、EV 签名态绿/红徽章、等宽路径与大小、3 格元数据（包版本、已安装版本、`CoworkVMService` 提权提示）及 `trust_error` 告警框。
  - **目标盘符卡**：展示固定磁盘卡片网格，每张卡含卷标、`NTFS` 徽章、已用/可用容量进度条（`1 - free_bytes / total_bytes`）、从 `host.installed_packages` 的 `install_location` 盘符前缀匹配得出的「已安装于此盘」徽章，以及低空间（`< 3 GiB`）或非 NTFS 的禁用原因。
  - **部署选项**：使用统一自定义 checkbox 卡片（双列布局）替换浏览器原生复选框；若 `relation === "downgrade"`，高亮呈现降级确认开关。
- **DownloadView**：
  - 架构分段切换器标记本机推荐架构（`defaultArch`），右侧内嵌槽展示官方重定向通道摘要；
  - 实时进度卡采用 8px 暖陶土进度条 + 4 格等宽 `tabular-nums` 遥测卡片（已下载/总计、速率、ETA、校验阶段）；
  - 下载成功/复用卡片右侧提供「前往安装 ->」按钮（通过 `onGoToInstall` 回调切换 `tab` 至 `"install"`，因为下载成功后已自动 `loadBootstrap()` 刷新了 `selectedPkg`）。
- **UninstallView**：
  - 顶部 5 列实时资产清单卡（MSIX 数量与版本号、全用户预置、CoworkVMService 状态、遗留 Squirrel、自有运行进程数）；
  - 分区卡片：上方为默认勾选的「强制终止关联进程（排除 `claude-code-helper`）」，下方以分割线清晰隔出「可选敏感数据清理（默认全部不勾选）」，3 行选项右侧用等宽胶囊标注具体路径与检测到的 `ANTHROPIC_*` 变量名，`~/.claude` 行附带琥珀色「高风险」标识；
  - 下方保留安全边界横幅（说明 Windows 包数据行为与防火墙规则永不自动删除）；底部 Action Bar 左侧实时汇总本次将删除/保留的范围，右侧深红 `#C23B3B` 按钮执行卸载。
- **LogsView**：
  - 采用 `flex-1 min-h-0 flex flex-col` 撑满整个工作区，彻底移除硬编码的 `max-h-[420px]`；
  - 左侧 `w-[264px]` 面板支持按文件名实时过滤，并根据文件名前缀（`install` / `uninstall` / `download`）渲染紧凑操作类型标签；
  - 右侧顶部工具栏展示截断后的当前文件名、`whitespace-nowrap shrink-0` 级别过滤胶囊（全部 / `INFO` / `WARN` / `ERROR`）、自动换行开关、复制正文按钮；
  - 日志正文区按行解析日志级别（匹配 `INFO` / `WARN` / `ERROR`），展示等宽行号沟槽与语义着色，且所有过滤均在前端内存纯计算，不改动后端 `read_log` 接口。

### 5. 视觉验证与截图更新策略
- 使用 Vite dev server（或 mock bootstrap 预览模式 / Tauri 构建）配合浏览器视觉检查，在 `1080x760` 与 `920x660` 两个视口下逐一验收 4 个视图 × 浅/深色 × 中/英双语。
- 所有 `ui` 类型检查与生产构建（`npm --prefix ui run build`）通过后，同步刷新 `docs/screenshots/{install,install-dark,download,uninstall,logs}.png`。

## Risks / Trade-offs

- **`920x660` 最小窗口高度压缩风险** -> 通过紧凑卡片内边距、去除冗余标题间距、让主工作区内部启用 `overflow-y-auto` 且底部 `ActionBar` 固定可见，保证即便在 `660px` 高度下操作按钮也不会被遮挡。
- **顶栏状态胶囊在英文长文案下可能拥挤** -> 为 OS Caption 胶囊设置 `max-w-[200px] truncate` + `title` 悬停完整文案，在窄宽下适当缩减胶囊内边距，确保顶栏永不换行撑破 `52px` 高度。
- **日志纯文本格式差异导致级别过滤遗漏** -> 若某行日志不含显式 `INFO`/`WARN`/`ERROR` 标记，归类为普通上下文行（`All` 始终可见；按级别筛选时兼容大小写及 `[WARN]`/`ERROR:` 等常见格式）。
- **非 Windows 开发机（macOS）运行 Tauri 桌面预览受限** -> 开发验证时可通过浏览器打开 Vite 开发页并注入轻量的开发态预览数据（仅在无 `__TAURI_INTERNALS__` 时通过 URL 参数触发或纯独立验证脚本，不把假数据逻辑混入生产 Tauri 路径），确保真机 Tauri 运行时完全调用真实 Rust IPC。
