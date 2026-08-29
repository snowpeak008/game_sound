# SFX Production Platform Batch 9 — 大模型质量标尺与有界人工校准计划

- 状态：Approved for calibration development
- 日期：2026-08-16
- 数据来源：Batch 7 已冻结的 MOSS v2 24-trial pilot
- 目的：学习优质产出的可复用标准；不重新评定或挽救 MOSS route

## 1. 唯一问题

冻结自动门禁的 CLAP semantic margin、Audiobox、signal 与 structural 指标，分别在哪些声音质量维度与人耳一致或冲突？

本轮不改 Prompt、不生成新音频、不追加 seed、不授予 qualification。MOSS 的 `do_not_advance` 结论保持不变。

## 2. 固定样本预算

- 复用 8 个既有 frozen scenario；
- 每个 scenario 固定选共享有序 seed 集的中间 seed `130363`；
- 总计 8 条，一次性完成；
- 选择规则不读取自动分数，因此不会 cherry-pick；
- 页面隐藏 provider、模型、路径、seed 与自动分数。

## 3. 人工标签

每条必须记录：

1. `semantic_identity`：目标事件/材料是否可识别；
2. `event_structure`：次数、时序、上升/下降、持续/循环是否正确；
3. `unwanted_content`：speech、music、noise、wrong_material、repetition、harshness 或 none；
4. `timbre_comfort`：1–5；
5. `production_usable`：是否无需重做即可作为项目候选。

备注可选，不允许用自由备注替代必填结构标签。

## 4. 完成后产物

- 8 条 append-only human response；
- 各自动 gate 对 `production_usable` 的 TP/FP/TN/FN；
- 各类别主要失败标签分布；
- 下一 provider/renderer 必须满足的质量规则；
- 自动门禁需要保留、收紧或新增的判定；
- 明确停止：本轮分析结束后不在同一假设下继续追加试听。

