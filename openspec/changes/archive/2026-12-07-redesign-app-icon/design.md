# Design

## Context

- 动机见 proposal.md - Why；行为契约见 `specs/app-icon/spec.md`。
- Windows 构建中，`tauri_build::build()` 取 `bundle.icon` 里第一个 `.ico`（缺省时取 `icons/icon.ico`）嵌入 exe 资源。窗口和任务栏图标由 `default_window_icon_from_app_icon_resource()` 从同一个资源读取，因此 `icon.ico` 是 Windows 上唯一生效的图标来源。
- 非 Windows 目标的窗口图标取 `bundle.icon` 里的第一个 `.png`，缺省时取 `icons/icon.png`。
- `bundle.active=false`，没有安装包，所以不涉及 MSI/NSIS 或 Store 的 Logo 资产。
- 设计稿：Stitch 项目 `9915987151027802556` 第 7 轮画板（screen `e9e23cca6e874354a198dec064d6a5f2`）。画板里的 `<symbol>` 已给出精确几何，本设计按它定稿。
- 姊妹项目 `chatgpt-offline` 的同名变更 `redesign-app-icon` 使用完全相同的家族参数和生成脚本，两边必须同步修改。

## Goals / Non-Goals

**Goals:**
- 用两份 SVG 源文件（大尺寸版、小尺寸版）确定性地生成全部 PNG 和 ICO。
- 生成命令零系统依赖，在 Windows 开发机和 CI 上都能跑。

**Non-Goals:**
- 不改 UI 内的 `ClaudeSparkIcon`；网页内品牌标记的统一另开变更。
- 不生成 macOS `.icns`、iOS、Android 或 Store Logo 资产。
- CI 不重新生成图标，只构建已提交的产物。

## Decisions

### D1 家族几何（100×100 viewBox，与 chatgpt-offline 完全一致）

| 元素 | 参数 |
|---|---|
| 底块 | `rect 0,0,100,100 rx=22`，竖向线性渐变 `#D97757` → `#C66546` |
| 内高光 | `rect 0.5,0.5,99,99 rx=21.5`，描边 1，渐变白 0.32 → 白 0.06（30%）→ 黑 0.08 |
| 角标（仅大尺寸版） | `translate(70,70)`；`rect 24×24 rx=6`，填 `#FFFFFF`，描边 `#C66546` 宽 2；内部下载到托盘标记，描边 `#C66546` 宽 2.6，圆头圆角 |
| 字形色 | `#FAF9F5` |

### D2 Claude 星芒字形

大尺寸版（128 和 256 使用），8 条圆头线段，无中心点：

| 方向 | 线段 (x1,y1 → x2,y2) | 线宽 |
|---|---|---|
| 上 | 44.7,28.0 → 43.6,12.1 | 10 |
| 右上 | 60.9,32.6 → 68.3,25.9 | 9 |
| 右 | 64.0,46.9 → 79.0,47.7 | 10 |
| 右下 | 61.3,58.9 → 65.9,62.7 | 9 |
| 下 | 46.6,64.0 → 47.1,78.0 | 10 |
| 左下 | 32.6,60.9 → 25.9,68.3 | 9 |
| 左 | 28.1,44.4 → 13.1,43.1 | 10 |
| 左上 | 32.6,31.1 → 26.6,24.4 | 9 |

- 长短交替，并偏离坐标轴 2 到 5 度，避开"机械星号"和"加载转圈"两种观感。
- 右下射线最短，与角标保持 ≥ 6 单位间隙。这些数值已用几何计算校验过：相邻射线内端间隙 ≥ 2.7，所有射线距底块边缘 ≥ 7。
- 小尺寸版（64 及以下）：同一组角度，中心移到 (50,50)。长射线半径 20 到 37、线宽 12，短射线半径 23 到 32、线宽 11。
  - Stitch 原稿 `icon-claude-offline-sm` 用的是长射线 16 到 40、线宽 13。按实际像素检查时，48px 下射线贴边，根部也挤成一团，因此改为现值。
  - 改后几何校验：相邻射线根部间隙 ≥ 2.5，距底块边缘 ≥ 7。
- 备选：等长 8 射线（第 5 轮）像加载转圈；4 长 4 短严格对称（第 6 轮）仍像通用星号。两版均已否决。

### D3 尺寸到源文件的映射

| 输出 | 源文件 |
|---|---|
| ICO 16/24/32/48/64 层 | `app-icon-small.svg` |
| ICO 128/256 层，`128x128.png`，`128x128@2x.png`(256)，`icon.png`(256) | `app-icon.svg` |
| `32x32.png` | `app-icon-small.svg` |

- 角标分界取"128 及以上"，不是 48，原因是第 2 和第 3 轮发现 48px 时角标会糊成一个色点。
- ICO 层顺序：32 放第一层（遵循 Tauri 文档对开发态显示的建议），其余按 16、24、48、64、128、256 排列。
- 每层都以 PNG 格式内嵌、32 位 RGBA。Windows Vista 及以后均支持 PNG 格式的 ICO 层。

### D4 生成工具：`ui/scripts/gen-icons.mjs` + `@resvg/resvg-js`

- 源文件放在 `src-tauri/icons/source/app-icon.svg` 和 `app-icon-small.svg`。
- 新增 npm script `icons`，执行方式为 `npm --prefix ui run icons`。脚本依次完成：
  1. 用 resvg 按目标像素直接栅格化 SVG。不从大图缩小，小尺寸边缘因此保持清晰。
  2. 写出各个 PNG。
  3. 手写约 30 行代码完成 ICO 封装：6 字节 ICONDIR，每层 16 字节 ICONDIRENTRY，后接各层 PNG 数据。宽高为 256 时写 0。
- `@resvg/resvg-js` 只作为 devDependency，不进入运行时包。它的预编译二进制覆盖 win32-x64 和 arm64，不需要 Cairo 或 ImageMagick。
- 备选：
  - `tauri icon <svg>`：只接受单一输入，无法给小尺寸换用简化版字形。
  - ImageMagick 或 Inkscape：增加系统依赖，且各版本之间的抗锯齿结果不稳定。
  - 手工导出：违反 spec 中"Vector source of truth"一条。
- 确定性：固定 resvg 版本，并由 lockfile 锁定；字形不依赖字体。

### D5 配置

- `tauri.conf.json` 中 `bundle.icon` 改为 `["icons/32x32.png", "icons/128x128.png", "icons/128x128@2x.png", "icons/icon.png", "icons/icon.ico"]`。
- 保留现有的显式 `.ico` 声明，并补上 `icon.png`，供非 Windows 开发态使用。

## Risks / Trade-offs

- [两个仓库各持一份家族参数，容易漂移] → 两份 design 的 D1 表格保持一致；`gen-icons.mjs` 与源 SVG 的结构在两仓库间逐字一致，只有颜色和字形不同。修改任一方时需在另一仓库开同名变更。
- [星芒在观感上仍可能被联想为 Anthropic 标志] → 射线数量、长短和偏角都与官方标志不同，spec 里有对照审查场景。如果仍不放心，可以换用不同符号，但那属于新的设计变更。
- [Explorer 图标缓存导致新图标不生效] → 验证时改名复制 exe，或执行 `ie4uinit.exe -show` 刷新缓存后再看。
- [resvg 预编译包在离线环境装不上] → 只有重新生成图标时才需要它；常规 `npm ci` 会安装 devDependency，在 CI 环境下没有影响。
- [小尺寸射线在 16px 下仍可能粘连] → 已按实际像素检查 16 到 48px（见 tasks 4.1）；若后续调整，只改 `app-icon-small.svg` 并重新生成。

## Migration Plan

- 直接替换 `src-tauri/icons/` 下的文件，不涉及数据迁移。回滚就是 git revert 本次提交。
