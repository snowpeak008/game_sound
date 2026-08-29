# Batch 23 — 系统交互 material-first 有限诊断计划

## 0. 目标与边界

- 状态：`ready_for_implementation`；
- 目的：判断 material-first 是否比 Batch 22 的 tone-first 架构更接近正确系统交互语义；
- 性质：架构诊断，不是资格验收；
- 固定分母：5 组、10 条；
- 人工轮数：仅本诊断包一次；
- `qualification_granted=false`。

## 1. 固定对照

每组 A 都是 Batch 22 已审计的原始输出，B 是 material-first 新架构；不允许换基线或追加候选。

1. hover：A tone-first 基线；B 低音调占比的空气边缘 + 软触点；
2. select：A tone-first 基线；B 接触瞬态 + 低位实体共振 + 轻微回弹；
3. progress_tick：A 95 ms 高音 tick；B 较长的机构移动 + 单次落位；
4. toggle_on：A 双音上行；B 触点 + 移动摩擦 + 锁止；
5. notification：A luxury glass 基线；B 阻尼较强、较低音区的双段通知共振。

## 2. 自动门槛

- Rust 生成全部 10 条，48 kHz、stereo、PCM24；
- 基线 A 的 SHA 必须与 Batch 22 manifest 完全相同；
- B 必须 deterministic、无削波、无 DC 异常、非静音；
- A/B 不得重复；
- review manifest、音频 SHA、顺序和 5 组分母严格绑定；
- 页面和服务器不得授予资格。

## 3. 人工问题

每条仍记录语义、结构、舒适度和可用性；每组额外回答 A/B 哪个更接近目标。诊断成功条件不是 10/10 生产可用，而是：

- 至少 4/5 组选择 B；
- hover、select、progress 三个语义失败项中至少 2 个 B 语义通过；
- B 平均舒适度高于 A；
- 没有任何 B 出现新的明显动作顺序错误。

若成功，后续才另立 v3 生产开发计划；若失败，停止纯合成 material-first 路线并评估许可素材/混合声源架构。无论结果如何，本批不追加第二诊断包。
