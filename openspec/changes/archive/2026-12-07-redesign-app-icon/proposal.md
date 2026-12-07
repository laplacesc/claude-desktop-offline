# Proposal

## Why

当前应用图标是临时占位，和姊妹项目 `chatgpt-offline` 的图标没有统一的视觉语言。`icon.ico` 也只有 32 和 128 两个尺寸，资源管理器、任务栏、Alt+Tab 在 16、24、48 和 256 等尺寸下只能靠系统缩放，导致边缘发糊。这两个项目在 README 中互相引用，需要一套能一眼认出是"同一家族"的图标。

## What Changes

- 按与 `chatgpt-offline` 共享的图标家族语法重做应用图标：
  - 22% 圆角方块，带竖向渐变。
  - 粗笔画白色字形，四周留出统一安全边距。
  - 右下角放"离线安装包"角标，仅在 128px 及以上显示。
- Claude Offline 专属部分：赤陶色底（`#D97757` → `#C66546`），配原创的 8 射线"长短交替"星芒字形 `#FAF9F5`。不复刻 Anthropic 官方标志。
- 48px 及以下使用简化版本：去掉角标，字形放大并加粗，保证 16px 下仍能辨认。
- 重新生成 `src-tauri/icons/` 下的全部 PNG。`icon.ico` 补齐 16、24、32、48、64、128、256 多尺寸位图。
- 新增可编辑的矢量源文件（SVG），作为后续重新导出的唯一来源。
- 不包含：UI 内的品牌图标组件 `ClaudeSparkIcon`、主题配色和任何运行时行为。

## Capabilities

### New Capabilities
- `app-icon`：可执行文件与窗口图标的视觉身份契约，涵盖内嵌 ICO 必须包含的尺寸集合、小尺寸可读性规则、与 `chatgpt-offline` 共享的家族语法，以及矢量源文件作为唯一来源。

### Modified Capabilities

## Impact

- 资源文件：`src-tauri/icons/*.png`、`src-tauri/icons/icon.ico`，以及新增的 SVG 源文件。
- 配置：`src-tauri/tauri.conf.json` 的 `bundle.icon` 列表可能需要随尺寸集合调整。
- 构建：`tauri_build::build()` 会把 `icon.ico` 嵌入 exe 资源；不新增运行时依赖，`ui/` 新增一个仅用于生成图标的 devDependency。
- 设计来源：Stitch 项目 `9915987151027802556`（"Offline Installers - App Icon Family"）第 7 轮画板，非对称星芒已定稿。
- 风险：星芒与 Anthropic 标志相近，存在商标观感风险，需要在 design 中明确差异化约束。
