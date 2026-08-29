# SFX Production Platform Batch 12 — MOSS v2 与 Woosh-DFlow 有界直接比较计划

- 状态：Approved for real execution（用户于 2026-08-16 明确要求使用 MOSS 再测试一轮）
- 问题：在 Batch 11 完全相同的 12 个需求、Prompt、seed、时长和 mastering 下，MOSS v2 是否比 Woosh-DFlow 更适合这些基础音效？
- MOSS revision：`e35df4d82fbe87fcd5d14e5d100e349c0c3c076d`
- MOSS source revision：`58b20a0d5fcc6766658d50967a90a9d890009a46`
- 资格：不会在本轮自动授予

## 冻结生成分母

- 复用 Batch 11 的 12 个 scenario、Prompt、seed、5 秒时长和 mastering profile；
- MOSS 固定 100 steps、CFG 4.0、sigma shift 5.0；
- 12/12 都进入 generation manifest，禁止按结果删样或改 Prompt；
- 这是 same-input provider comparison，不回答 provider-specific Prompt compiler 的极限能力。

## 固定人工预算

生成全部 12 条，但只构建 6 组 provider-blind A/B：每组按 canonical order 固定选择第 1 与第 3 个场景，即 ordinals `1,3,5,7,9,11`。该规则不读取 MOSS 或 Woosh 的分数与声音。

每组记录：

- A/B 各自语义是否正确；
- A/B 各自结构是否正确；
- A/B 各自听感舒适度；
- A/B 各自是否可作为生产候选；
- 总体偏好：A、B、两者都可用或两者都不可用。

A/B 左右位置由冻结 hash rule 决定，不显示 provider、seed、路径或自动分数。完成 6 对后必须形成结论，不追加 pair 或 seed。

## 停止条件

- MOSS runtime 不能 12/12：先记录 runtime failure，不进入不完整盲听；
- 6 对完成后直接统计 MOSS win、Woosh win、both usable、neither usable；
- MOSS 若未在至少两个组别显示一致优势，不重新开放其 production route；
- UI 仍以确定性 DSP 为已批准基线；本轮模型比较不自动替代 DSP；
- Woosh 的 CC BY-NC 商业阻断不因音质比较改变。

