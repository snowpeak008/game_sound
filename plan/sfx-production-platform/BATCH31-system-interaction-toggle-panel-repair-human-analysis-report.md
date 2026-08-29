# Batch 31 — 系统开关与面板打开材质修复人工分析

## 0. 结论

三个 B 全部达到冻结的严格门槛，可进入精确事件×中性清晰单元接入：

- `toggle_on`：语义/结构/可用通过，舒适度 4，明确选择 B；
- `toggle_off`：语义/结构/可用通过，舒适度 4，明确选择 B；
- `panel_open`：语义/结构/可用通过，舒适度 4，成对选择 both。

本页本身不直接授予生产资格；其要求的严格单元 authority 与正式路径逐字节验证现已完成，最终处置见 `BATCH31-system-interaction-toggle-panel-repair-implementation-report.md`。

## 1. 旧基线处置

- toggle on/off 的 A 均语义失败、舒适度 2、不可用，保持失败；
- panel open A 的语义和结构通过、舒适度 3，但明确标记不可用；
- panel open 的 `both` 与 A 的 `production_usable=false` 冲突，按细粒度字段 fail-closed，不恢复 A；
- 三个 B 均无字段冲突，全部严格通过。

## 2. 证据

- human response SHA-256：`c17f4e8a8e52688e036c24a538f65c3d76b8efb3c94746059e95a9c284f8007a`；
- toggle on B SHA-256：`8ee8be902aeadb7ef9cd85741907dbd2f9120f3b3f6a8b674034555b7af10d6e`；
- toggle off B SHA-256：`1537ae91c5a2295a0cb4f885e70a6e37d247d3081804d5d9673b2e598698c6e4`；
- panel open B SHA-256：`bdf8dfec326010434d2406d7e73d5ec165d76f5b5d0728c0aa6973a274f95a32`；
- model、Python renderer、外部素材均未使用；
- 本人工分析产物中的 `qualification_granted=false` 是提交时的 fail-closed 状态；后续正式单元接入已经完成，不能反向改写原始人工证据。
