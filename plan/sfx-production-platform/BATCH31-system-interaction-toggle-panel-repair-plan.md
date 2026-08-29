# Batch 31 — 系统开关与面板打开材质修复验收计划

- 状态：`completed_three_exact_cells_promoted_no_additional_human_review`；

## 0. 固定边界

本批只处理既往语义/结构成立但舒适度为 2 的三个事件：

1. `toggle_on`；
2. `toggle_off`；
3. `panel_open`。

不重听已经通过的 hover、progress increment、workflow step advanced、delete commit、panel close、denied、achievement；不重新测试现有 49 个正式生产单元；不重新开启已冻结失败的 select。

## 1. 单一修复假设

旧版过度依赖离散音高，虽然方向和次数正确，但像低质量提示音。本批 B 改为材质优先：

- toggle：短机械触点、状态移动、落位；on/off 使用相反运动方向；
- panel open：起始触点、连续轻量展开运动、末端落位；
- tonal carrier 只作低电平状态方向线索，不承担主体；
- 峰值不高于 -9 dBFS，无削波、无模型、无外部素材。

## 2. 固定人工分母

- 3 组 A/B，共 6 条；
- A 为既往舒适度 2 的冻结原文件；
- B 每事件只有一个确定性 Rust DSP 候选；
- 必须两次独立渲染逐字节一致；
- 页面不能授予 production qualification；
- 本批禁止追加第四组、第二个 B 或随机 seed。

## 3. 人工通过条件

每个 B 必须同时满足：

- 语义通过；
- 事件结构通过；
- 舒适度至少 3；
- 当前需求可用；
- 相对 A 选择 B 或两者，但若 A 的细粒度字段失败，不得用 `both` 恢复 A。

通过的事件只允许进入精确事件×中性清晰单元 promotion 计划；失败事件继续 blocked，不牵动其他事件。
