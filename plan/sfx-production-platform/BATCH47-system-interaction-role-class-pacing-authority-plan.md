# Batch 47 — 系统互动音效角色分级节奏 Authority 计划

## 1. 目标

把 Batch 45/46 的人工结论变成可执行的 role-class pacing contract，替代错误的全局 `active ratio >= 55%`。本批首先建立权限和 fail-closed 边界，不要求用户继续试听。

## 2. 已有人工 Authority

- `micro_touch_v1`：hover，180 ms 总时长、单动作、20–120 ms 活动区、55.5% 可听占比；
- `binary_state_change_v1`：toggle on，420 ms 总时长、两动作、20–120/165–300 ms 活动区、55.9% 可听占比；toggle off 仅允许同时间结构的下降方向镜像。

这些规则必须绑定 Batch 46 human response、具体 WAV SHA、A family fingerprint、事件 topology 和 renderer fingerprint；不能外推到其他事件。

## 3. 未解决角色

- `discrete_progress_v1`：blocked，不能把未听的 Batch 46 progress 自动晋级；
- `multi_stage_transition_v1`：blocked，已知 34.0% 太快、59.7% 太慢，但中间合格值未知。

## 4. 后续唯一允许的人审

工程侧先冻结 multi-stage 的单一中间候选，目标占比由已有上下界预先确定，不进行多档 A/B 搜索。该候选和 progress 是否需要直接人审由 authority 实现后的证据闭包决定；最多再开放一个固定小包，失败后停止。
