# Batch 26 — select 音色家族局部修复计划

## 0. 状态与边界

- 状态：`completed_failed_no_extension`；
- 唯一目标：`select` 音色舒适度从 2 提升到至少 3；
- 生成方式：本地 Rust 确定性 DSP；
- 模型、Python renderer、CUDA、外部素材：禁止；
- 人工上限：一次、1 组、2 条；
- hover/progress_increment/workflow_step_advanced：哈希冻结，禁止重新生成或复听；
- `qualification_granted=false`。

## 1. 根因与修复

Batch 25 select B 已经语义、结构、可用，但低频实体层持续较长、占比过高，听感仍偏廉价。Batch 25 hover B 使用柔和、压缩过的单触点材质，人工舒适度为 4。

本批固定采用 `family_matched_soft_press_v1`：

1. 以 hover 已通过的柔和触点频谱、crest compression 和短包络为家族锚点；
2. 只增加低电平、短时按压实体层；
3. 禁止第二次触点、下降否定手势、持续低频、乐器泛音和长尾；
4. 240 ms、target peak -10.5 dBFS、active RMS -24..-17 dBFS；
5. 唯一候选，不开放 seed，不按结果追加版本。

## 2. 固定 A/B

- A：Batch 25 select B，SHA-256 `452f708cb913d94a55871056e9a2303bc406762746cf822d316f1348573a4a9e`；
- B：`select-family-matched-dsp-v1`；
- B 必须保持 semantic/structure/usable，通过 comfort>=3，并且 comfort>A；
- 若失败，Batch 26 结束，不重新测试其他事件，不追加第二页。

## 3. 退出

只有 B 完整通过且优于 A，才把 B 替换为 select 内部锚点；即使通过，也只允许进入正式 v3 promotion 计划，不直接修改公开生产入口。

最终结果：A/B 均被人工判定为语义失败，偏好为 `neither`；B 舒适度 2，未达到 3，故本批按冻结规则结束，不追加版本。
