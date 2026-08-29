# Batch 30 — 普通通知增益均衡与单元资格恢复实施报告

## 0. 结论

状态：`completed_cell_promoted_no_additional_human_review`。

只恢复了 `notification × neutral_clear--balanced`。正式稳定矩阵从 48 个单元扩展为 49 个单元；另外 15 个 notification 风格仍严格阻断。没有把事件级 `production_revalidation_blocked` 整体改成通过，也没有用机器评分自动授予资格。

## 1. 人工结果与增益策略

- 人审锚点：Batch 29 B，SHA-256 `7d9fb7cab0038c4bd246636adea028393e5c1c2ed90fc6d417ff5d6869250d4b`；
- 人工响应：SHA-256 `7fcb6a5f658dcab89b3a5eaf4db948979e6e11cb104f443bce48de082ea74e95`；
- 用户确认 B 语义、结构、可用性合格且“干脆利落”，剩余问题仅为音量偏小；
- 固定补偿：`+1.5 dB`，峰值从约 `-9.5 dBFS` 提升到 `-8.0 dBFS`；
- 不再追加人工试听。

## 2. 资格闭包

新增严格事件×风格 override authority：

- payload SHA-256：`d7ef910bfa296f237fd92b1abca9f703cc07f548044494a60d1fb92aec2ffa2a`；
- 只含一个固定记录：notification、neutral clear、renderer `notification-crisp-dsp-v1.1`；
- 同时绑定人审候选与人工响应哈希；
- `machine_scores_can_promote=false`；
- `qualification_granted_for_unlisted_cells=false`。

Rust 在 event 与 style 同时匹配后才放行；Ajv request/response 对 notification 强制 neutral clear；Desktop 选择 notification 时只显示 neutral clear。公开 resolution 同时返回基础事件资格与单元 override 的 payload hash，避免 `productionReady=true` 缺少可审计依据。

## 3. 生产输出验证

验证报告：`outputs/sfx-batch30/automatic-verification.json`。

| 指标 | 结果 |
|---|---:|
| 时长 | 280 ms |
| 起音 | 14.25 ms |
| 95% 能量结束 | 61.1875 ms |
| 触点数 | 1 |
| 峰值 | -8.0 dBFS |
| 有效 RMS | -19.665685 dBFS |
| 削波样本 | 0 |
| 相对人审 B 波形相关性 | 0.9999999999997117 |
| +1.5 dB PCM24 最大映射误差 | 1.08677 LSB |
| 两次生产渲染 | 逐字节一致 |

正式 notification 文件 SHA-256：`d04e09108279f3571695a101280b879c13f38f954a46b7259cff7b1214df343b`。

Batch 28 的 confirm、error、warning 三个正式文件 SHA-256 全部保持不变。

## 4. 回归

- Rust workspace：361 passed，1 个 GPU E2E ignored；
- focused application system interaction：8 passed；
- focused IPC：1 passed；
- Batch 17/27/30 Node：5 passed；
- Batch 29/30 Python：2 passed；
- Desktop production build：55 modules；
- workspace check、cargo check、cargo fmt check、git diff check：PASS。

## 5. 当前产品边界

- 可直接生产：confirm/error/warning 的 16 风格，以及 notification 的 neutral clear，共 49 个单元；
- 不可直接生产：notification 的其余 15 风格和其他未获资格事件；
- 本批不改变大模型音效、持续声景、拟音或技能音效路线。
