# Proposal

## Why

`align-sibling-repos` 的提案承诺删除 4 条已被工作台需求取代的旧 GUI 需求，但其增量规格里漏写了 REMOVED 条目，归档后这 4 条仍留在 `desktop-ui-and-cli` 主规格中，与工作台需求重复描述同一行为。

## What Changes

- 从 `desktop-ui-and-cli` 删除 4 条旧需求：
  - `Four-view desktop navigation and live environment header`
  - `Drag-and-drop MSIX selection and real-time progress streaming`
  - `Dedicated Download, Uninstall, and Diagnostics views`
  - `Live bilingual switching between Simplified Chinese and English`
- 不改变任何行为；每条行为都由现有的工作台需求承载。

## Capabilities

### New Capabilities

### Modified Capabilities
- `desktop-ui-and-cli`：删除 4 条被取代的重复需求。

## Impact

- 仅修改规格文件，不涉及代码。
