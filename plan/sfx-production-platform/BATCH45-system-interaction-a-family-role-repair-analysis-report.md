# Batch 45 — A 家族事件角色层定点修复人工分析报告

状态：`semantic_and_family_pass__shared_pacing_gap`。

人工响应 SHA-256：`de71f68f4855f9dc575a8236a547cb97dd0946df751d4c2eb47c2f30e6fb7417`。

## 人工结果

- 用途表达：5/5 通过；
- 动作结构：5/5 通过；
- 单条正式可用：5/5；
- A 家族一致：5/5；
- 舒适度：toggle on/off 为 4，hover/progress/workflow 为 3，平均 3.4/5；
- 五条文字反馈完全一致：`音效太快了，可能会出现遗漏`。

## 原因

Batch 45 为纠正 Batch 44 的结构门禁错误，把新候选硬限制在 Batch 42 的活动区。这个约束成功保留了起音数量、动作顺序和方向，却把“历史活动区”错误地当成了“充分的可感知时长”。实际有效发声占总时长仅为：toggle 29.8%、hover 16.7%、progress 30.6%、workflow 34.0%。大量尾部静音没有提升可感知性，而单个发声单元仍只有 30–155 ms。

## 结论

语义、结构和 A 家族不再重做；问题不是换风格、调音高或整体 time-stretch，而是共享时间语言缺少最低可感知占比。下一批只重新合成包络和动作持续时间：保持总响应时长、起音数量、顺序与方向，目标有效发声占比不低于 55%。

为避免再次让用户逐条重复验证，人工校准只覆盖三个代表锚点：binary toggle、micro hover、multi-stage workflow。toggle off 作为 toggle on 的镜像时间规则，progress 作为同一离散推进规则，由自动门禁覆盖，不增加人工分母。
