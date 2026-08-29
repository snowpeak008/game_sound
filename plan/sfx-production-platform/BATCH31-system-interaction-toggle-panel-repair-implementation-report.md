# Batch 31 — 系统开关与面板打开材质修复实施报告

- 状态：`completed_three_exact_cells_promoted_no_additional_human_review`；
- 结论：本批三个人工通过的 B 候选已作为精确生产单元接入，不再需要用户重复验收；
- 正式系统互动音效矩阵：由 49 个增至 52 个生产单元。

## 1. 人工结论与 fail-closed 处置

严格采用人工响应 SHA-256 `c17f4e8a8e52688e036c24a538f65c3d76b8efb3c94746059e95a9c284f8007a`：

| 事件 | 正式候选 | 人工结论 | 正式音频 SHA-256 |
| --- | --- | --- | --- |
| `toggle_on` | B | 语义、结构、可用通过；舒适度 4 | `8ee8be902aeadb7ef9cd85741907dbd2f9120f3b3f6a8b674034555b7af10d6e` |
| `toggle_off` | B | 语义、结构、可用通过；舒适度 4 | `1537ae91c5a2295a0cb4f885e70a6e37d247d3081804d5d9673b2e598698c6e4` |
| `panel_open` | B | 语义、结构、可用通过；舒适度 4 | `bdf8dfec326010434d2406d7e73d5ec165d76f5b5d0728c0aa6973a274f95a32` |

`panel_open` 虽选择 `both`，但 A 同时被标记为不可用，因此按细粒度字段 fail-closed：只接入 B，不恢复 A。

## 2. 精确生产 authority

- 新增 `system-interaction-event-style-expansion.v1` 严格注册表；payload SHA-256 为 `5c96937183554b3db1a8fc5d273f66444814531d0e82cf6d77c17a80d0ba4749`；
- 三个单元均绑定事件、`neutral_clear--balanced`、人工响应哈希、候选音频哈希和 `system-interaction-material-dsp-v1` renderer；
- 正式 Rust renderer 走确定性 DSP，不使用模型、Python renderer 或外部素材；
- 两次独立正式渲染逐字节一致，并且逐字节等于人工试听的 B 文件；
- 机器评分不能授予资格，注册表外单元不能获得资格。

## 3. 公开边界

- Desktop、IPC、request/response schema 已公开 `toggle_on`、`toggle_off`、`panel_open`；
- 新增三个事件当前只允许 `neutral`；每个事件其余 15 种风格均继续拒绝；
- `notification` 仍保持相同的 neutral-only 约束；
- 响应携带 expansion payload 哈希，客户端与 Rust authority 可校验同一冻结版本。

## 4. 验证结果

- 正式 promotion verifier：3/3 音频与人工通过候选逐字节一致，双运行稳定，PASS；
- Batch 31 Python：3 passed；
- system-interaction Node/Ajv/Desktop source contract：5 passed；
- Desktop production build：55 modules，PASS；
- Rust workspace：361 passed，1 个需独占 NVIDIA GPU 的真实模型 E2E ignored，0 failed；
- `cargo check --workspace --locked --offline`：PASS；
- `cargo fmt --all -- --check`：PASS；
- `npm run check:workspace`：PASS；
- `git diff --check`：PASS。

## 5. 最终处置

本批验收已经转化为固定生产规则，不需要用户再次试听这三个单元。后续若扩展它们的其他风格，必须作为新的精确事件×风格单元单独验收，不能由本批三个 neutral 单元外推资格。
