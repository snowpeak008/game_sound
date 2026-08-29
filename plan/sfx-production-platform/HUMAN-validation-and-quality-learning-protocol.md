# SFX 人工效验与质量学习协议

- 状态：Frozen v1
- 日期：2026-08-16
- 目标：用有限人工判断学习可复用的优质产出标准，而不是让用户长期充当逐条验收器

## 1. 每轮必须回答一个问题

人工效验开始前必须冻结一个可证伪问题，例如：

- 这个 category 的两个代表场景能否跨三个 seed 稳定通过？
- 某种 Prompt compiler 是否比另一种减少语义错位？
- 某个自动分数区间是否仍会误收人耳不可用样本？
- 确定性合成是否比生成模型更适合短促 UI 事件？

禁止以“多生成、多听一些看看”作为实验目标。

## 2. 固定预算

- 单一 category 首轮自动 pilot：两个代表场景 × 三个 seed，固定 6 条。
- 自动 pilot 未达到 6/6：人工效验为 0，直接判定该方案不稳定。
- 自动 pilot 达到 6/6：最多两个代表场景终校准，每场景固定一条，选择规则不得读取分数。
- 自动门禁校准实验：最多 6 组 pair 或 12 条 individual，必须同时含通过、临界冲突和已知失败锚点。
- 达到预算后必须形成结论；不得追加 seed、删除失败项或继续扩写 Prompt 稀释结果。

## 3. 人工标签必须可学习

每次判断至少映射到以下一个维度：

1. `semantic_identity`：是否一听就能识别目标事件/材料；
2. `event_structure`：事件次数、上升/下降、持续/循环、起音和尾音是否正确；
3. `unwanted_content`：语音、音乐、节奏、警报、合成噪声或错误材料；
4. `timbre_comfort`：刺耳、浑浊、过亮、过低频、失真；
5. `production_usability`：是否能无需重做直接进入项目候选链。

自由备注只补充上述标签不能表达的信息。后续自动门禁、Prompt compiler、DSP 参数或 provider 选择必须引用这些标签，而不能只记录“喜欢/不喜欢”。

## 4. 选择与盲法

- 自动全通过后的终校准使用预先冻结的场景和 seed 选择规则，不挑最高分。
- provider/Prompt A/B 比较隐藏 provider、模型、seed、路径和自动分数。
- 自动门禁校准必须保留 false positive、false negative 和 runtime failure 的真实分母。
- 人工决定只能由 `reviewer.kind=human` 的 append-only 记录产生，AI 不代填、不修改。

## 5. 停止与路线切换

- 任一代表场景跨 seed 不稳定：停止该 category 的方案，不再用更多 seed 挽救。
- 自动分数与人耳持续冲突：优先修门禁或标签，不升级 route。
- Prompt profile 全部失败：换 provider 或换 category-specific supply chain。
- 某类可由确定性方法稳定表达：优先确定性方法，把生成模型留给开放纹理和长尾变化。
- 只有自动稳定性、有限人耳终校准、严格证据闭包和独立 review 全部通过，才升级对应 category；不得从一个 category 外推到其它 category。

## 6. 每轮必须产出的资产

1. 冻结 plan 与样本预算；
2. 全分母 generation manifest；
3. 自动评分报告与阈值身份；
4. 有界 human-only review package/response；
5. 自动与人工标签的混淆矩阵；
6. 明确的 `advance`、`do_not_advance` 或 `revise_gate` 结论；
7. 被更新的 renderer/compiler/provider 规则及其回归测试。

