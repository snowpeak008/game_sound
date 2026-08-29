# Batch 32 — 系统互动已评审锚点单元提升实施报告

- 状态：`completed_seven_exact_cells_promoted_no_additional_human_review`；
- 结论：7 个过去已通过人审的 neutral 单元已经进入正式生产，用户不需要重复试听；
- 正式矩阵：由 52 个增至 59 个生产单元，公开事件由 7 个增至 14 个。

## 1. 精确提升结果

| 事件 | 人工证据批次 | 正式 WAV SHA-256 |
| --- | --- | --- |
| `hover` | Batch 25 B，舒适度 4 | `7fa68ef164a8d74bb4c323824a43c06b2075ea6d4a28f77186d13d8035223080` |
| `progress_increment` | Batch 25 B，舒适度 4 | `778cefb3d4efb6e95b254bda9b5c9d8ebced3afa49fe6bffea73b32868ad9d88` |
| `workflow_step_advanced` | Batch 25 B，舒适度 3 | `72e3a374202c662660051b36dcd0c036d4a9df6a10ec4a1fbce4a2165a35fddb` |
| `delete_commit` | Batch 22 B，舒适度 5 | `4c9db776954138a893d9d3a7dbc13c8f75641bb5dd516f9d2541b43dd950fcae` |
| `panel_close` | Batch 22 B，舒适度 4 | `61132a5f03a0264a4fa57ca8e76c906e4ea4b5273cdb55cb0c01cf3043fed1eb` |
| `denied` | Batch 21 B，舒适度 3 | `1378ad230182849112b264dabf3a98eff9c530efd41843f908fcb242e4719c20` |
| `achievement` | Batch 21 A，舒适度 4 | `448f1e3334ee2c6ca837b633ee93d418e089c6f197e89ca97fb7d59fef43b047` |

三个来源 renderer 均按原配方进入 Rust 正式路径：Batch 25 non-regression DSP、Batch 22 v2 renderer 和 Batch 21 event-grammar renderer。没有用统一近似音频替代，也没有使用模型或机器评分放行。

## 2. Authority 与公开边界

- 新增严格 `system-interaction-reviewed-anchor-expansion-v1` authority；payload SHA-256 为 `addef019a02a524c28d8f44ba74328ca1301bc583e87c50f2afb88a28567b804`；
- 每条记录绑定 event、neutral style、renderer、评审 WAV 和人工响应哈希；
- authority 固定 7 条顺序，机器评分不能提升，未列单元不能取得资格；
- Desktop、IPC、Rust、request/response schema 已公开同一组 14 个正式事件；
- notification、Batch 31 三事件及本批七事件共 11 个事件只允许 `neutral_clear--balanced`；其余 165 个非 neutral 组合继续 fail closed；
- `select` 与旧 `progress_tick` 没有进入公开事件枚举，继续阻断。

## 3. 生产一致性

- 正式 production route 独立运行两次；
- 7/7 两次输出逐字节一致；
- 7/7 正式 WAV 逐字节等于过去人工实际试听的 WAV；
- production verifier 报告 `byte_stable=true`、`reviewed_candidate_exact=true`、`unlisted_cells_qualified=false`。

## 4. 验证

- Rust workspace：361 passed、0 failed、1 个需独占 NVIDIA GPU 的 Stable Audio 真实模型 E2E ignored；
- application：159 passed；
- focused IPC：1 passed；
- system-interaction Node/Ajv/Desktop source contract：5 passed；
- Batch 31/32 promotion Python：2 passed；
- Desktop production build：55 modules，PASS；
- `cargo check --workspace --locked --offline`：PASS；
- `cargo fmt --all -- --check`：PASS；
- `npm run check:workspace`：PASS；
- `git diff --check`：PASS。

## 5. 最终产品状态

系统互动第一阶段现在具有 14 个公开事件、59 个严格生产单元。当前 59 个单元不再需要用户验收。后续工作属于独立扩展：`select` 只有在出现新的事件专用声音锚点时才可重启；112 个非 balanced palette 也不能从已通过的 balanced 风格自动获得资格。
