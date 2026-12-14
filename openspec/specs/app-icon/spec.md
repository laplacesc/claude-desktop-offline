# app-icon Specification

## Purpose

定义 Claude Offline 可执行文件、窗口与任务栏图标的视觉身份契约：多分辨率位图集合、小尺寸可读性、与姊妹项目 `chatgpt-offline` 共享的图标家族语法，以及以矢量源文件为唯一来源的再生成方式。

## Requirements

### Requirement: Multi-resolution executable icon
`Claude-Offline.exe` SHALL embed one icon resource containing dedicated 32-bit RGBA images at 16, 24, 32, 48, 64, 128 and 256 pixels, so that Windows shell surfaces (Explorer, taskbar, Alt+Tab, Start, desktop shortcuts) select a native image instead of rescaling a neighbouring size.

#### Scenario: Inspecting the embedded icon sizes
- **WHEN** the icon resource of a release build of `Claude-Offline.exe` is extracted
- **THEN** it contains exactly one image for each of 16, 24, 32, 48, 64, 128 and 256 pixels, each with an alpha channel

#### Scenario: Window and taskbar icon match the executable icon
- **WHEN** the user launches `Claude-Offline.exe` in GUI mode on Windows
- **THEN** the window title bar and taskbar button show the same Claude Offline icon as the executable file in Explorer

### Requirement: Shared icon family grammar
The icon SHALL use the family grammar shared with `chatgpt-offline`: a full-bleed rounded-square tile with 22% corner radius, a subtle vertical tile gradient, a hairline edge, and a single bold glyph centered on the tile. Claude Offline SHALL follow the official Claude app icon look in a warmer, layered rendering: a `#E2865F` to `#C8664A` tile lit from the top left, a top-light/bottom-dark hairline edge, and a cream `#FFFBF4` to `#F0E3D1` glyph with a warm drop shadow.

#### Scenario: Side-by-side family check
- **WHEN** the Claude Offline and ChatGPT Offline icons are rendered next to each other at the same size on light and dark backgrounds
- **THEN** both show identical tile shape, corner radius, highlight treatment, glyph stroke weight class and badge placement, differing only in tile color and glyph

### Requirement: Offline package badge on large sizes only
Icon images at 128 pixels and above SHALL carry the shared offline-package badge: a solid circular chip with a down-arrow-onto-baseline mark, separated from the tile by a cream ring and docked inside the lower-right corner of the tile. Images at 64 pixels and below SHALL NOT carry the badge.

#### Scenario: Badge presence by size
- **WHEN** the 256 and 128 pixel images are compared with the 64, 48, 32, 24 and 16 pixel images
- **THEN** only the 256 and 128 pixel images show the badge, and the glyph never overlaps or touches it

### Requirement: Small-size legibility
Icon images at 64 pixels and below SHALL use a simplified glyph variant that is centered on the tile, enlarged, and drawn with heavier strokes than the large variant, so that the glyph remains distinguishable from the tile at 16 pixels.

#### Scenario: Taskbar at 100% scaling
- **WHEN** the 16 and 24 pixel images are viewed at actual pixel size on a Windows 11 dark taskbar background
- **THEN** the individual spark rays are separately discernible and the glyph is not reduced to a single blurred blob

### Requirement: Official-style spark glyph
The Claude Offline glyph SHALL follow the visual language of the official Claude app icon: a solid hub with twelve tapered rays that end in rounded tips, with slightly irregular lengths and angles so the mark reads as hand-drawn. It SHALL be drawn from repository geometry rather than traced from the Anthropic logo artwork.

#### Scenario: Glyph review
- **WHEN** the 16 and 256 pixel images are inspected
- **THEN** the spark reads as one radial mark at 16 pixels and shows twelve distinct tapered rays at 256 pixels

### Requirement: Vector source of truth
All committed raster icon files SHALL be generated from committed SVG source files by one documented repository command, without manual pixel editing, so that any future change edits only the SVG sources.

#### Scenario: Regenerating icon assets
- **WHEN** a developer runs the documented icon generation command on a clean checkout
- **THEN** every PNG and ICO file under `src-tauri/icons/` is rewritten from the SVG sources and the working tree shows no differences
