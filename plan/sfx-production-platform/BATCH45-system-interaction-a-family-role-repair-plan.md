# Batch 45 — A 家族事件角色层定点修复计划

## 1. 固定范围

只修复套装 A 的五条失败/不可用事件：toggle_on、toggle_off、hover、progress_increment、workflow_step_advanced。panel_open、panel_close、delete_commit、denied、achievement 五条人工已通过，候选 WAV 必须逐字节冻结为 A 家族参考，不再试听、不再重做。

## 2. 修复假设

保留 A 的清晰谐波产品底色，但停止让所有事件共享同一个完整 carrier/envelope。新增受限 role layer：

- toggle：状态切换角色，必须有接触、方向移动、落位；
- hover：微控件角色，单触点、低刺激、无提交感；
- progress：轻量离散推进角色，可重复且无完成感；
- workflow：阶段迁移角色，明确离开旧位置并在新位置落位。

家族层继续统一声源底色、瞬态表面、空间深度与尾音语言；角色层只控制动作数量、动作时间、音高方向、持续时间和强度层级。

## 3. 纠正后的结构门禁

每个候选必须绑定对应 Batch 42 production WAV SHA 和人工动作描述。自动检查候选与 production 的活动区数量、主要起音顺序、方向与终止位置；任何结构变更都必须先被规则显式允许，不能再用 A/B 自身一致替代历史对照。

## 4. 固定分母与停止规则

- 5 个事件 × 1 个修复候选；
- 不生成 B，不生成第三家族；
- 不改五条已通过 A 音频；
- 自动结构门禁未通过时不进入人审；
- 人工只判断五条修复是否恢复语义、舒适度和可用性，并确认仍属于 A 的产品风格；
- 任一失败就保留该事件原 production 单元并记录为 A family gap，不自动追加第二候选。
