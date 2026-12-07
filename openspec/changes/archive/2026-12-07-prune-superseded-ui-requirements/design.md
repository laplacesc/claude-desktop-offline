# Design

## Context

参见 proposal.md - Why。仅为规格整理，不涉及实现。

## Goals / Non-Goals

**Goals:** 每条 GUI 行为只在一处规定。

**Non-Goals:** 不改动任何保留需求的文字。

## Decisions

- 用 REMOVED 删除旧需求而不是 MODIFIED 合并，因为保留的工作台需求已完整覆盖其行为。

## Risks / Trade-offs

- [删除后遗漏某个只在旧需求中出现的细节] → 已逐条对照：Appx HRESULT 列表、拖放、版本、语言切换与持久化均在保留需求中出现。
