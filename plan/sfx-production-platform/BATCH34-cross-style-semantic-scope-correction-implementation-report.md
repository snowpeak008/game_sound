# Batch 34 — 系统互动音效跨风格语义资格范围纠正实施报告

## 1. 结论

用户在 Batch 33 palette 校准中发现的“系统警告没有警告意味”已被确认是资格模型缺陷，不是单个 palette 调参问题。

旧逻辑把事件 pulse 数量、音高方向、技术 QA 与可测风格差异视为跨风格语义成立的充分条件。历史证据复核表明，16 原型人工听审只覆盖 confirm；error/warning × 非 neutral 风格从未经过人工语义听审。Batch 33 的真实反例证明该自动外推无效。

已实施 fail-closed 纠正：

- confirm：保留 16 个 balanced archetype；
- error：只保留 `neutral_clear--balanced`；
- warning：最新人工反馈否定其警告语义，整个事件从正式生产能力中下线；
- 其他 11 个公开事件：继续只保留各自已人工审核的 neutral 单元；
- 正式生产 cell 从 59 收窄为 28；
- 被回收的 31 个 cell（15 个 error 非 neutral + 16 个 warning）不能由机器分数恢复。

## 2. 人工反馈记录与旧包撤销

用户反馈已记录在：

`outputs/sfx-batch33/palette-calibration-review-v1/human-package-rejection.json`

文件 SHA-256：`c75456b0f568e156d9e1bd412a6f967fd529c0b88f2680a41c7d25d655888c07`。

该记录明确：审核在 palette decision 前停止、旧 warning 校准包无效、没有 production qualification。审核服务器已关闭；服务程序检测到同目录存在 rejection 文件时会拒绝重新启动，实际 restart probe 已按预期 fail-closed。

## 3. 新资格 authority

新增 strict authority：

- `schemas/sfx/qualification/system-interaction-cross-style-semantic-scope.v1.json`；
- strict Ajv schema：同名 `.schema.json`；
- authority 文件 SHA-256：`8635168d2545cfddba296cdceb24bfb7b67ffdbdcbc73fd3e3e523c4650e8866`。

authority 绑定：

- Batch 16 confirm × 16 archetype 人工 observation；
- Batch 28 neutral confirm/error/warning/notification 人工 response；
- Batch 33 warning 跨风格校准包人工 rejection。

它冻结 17 个 core cell、28 个总生产 cell、`machine_scores_can_promote=false` 和 `unlisted_core_cells_qualified=false`。Rust 对 authority identity、证据 hashes、顺序、分母、style allowlist 和 reason 全部重验。

## 4. 公开边界同步

- application：production gate 按 exact event/style semantic scope 判定；
- IPC response：新增 `crossStyleSemanticScopePayloadSha256`；
- response schema：冻结新 authority hash；
- request/response schema：warning 不再是公开 event enum；error 非 neutral style fail-closed；
- Desktop：移除 warning 事件入口；error style picker 只返回 neutral；
- custom/AI structured resolver：即使文本解析到 warning 或非 neutral error，也会在 production gate 被拒绝；
- candidate palette runtime 仍隔离，不影响生产 allowlist。

## 5. Batch 33 自动结果的剩余有效范围

双轮 384 矩阵仍证明候选 DSP byte-stable、技术合格且 palette 参数产生可测差异；它不再被解释为 warning/error 的事件语义资格，也不能直接创建旧 warning 人工包。

旧 review builder 已增加硬门禁：后续 palette 校准只能消费 `event_id=confirm` 的 selection。当前不会重新开启试听，直到用户明确愿意继续。

## 6. 验证快照

- Rust workspace：362 passed / 1 GPU-only ignored / 0 failed；
- focused application system-interaction：9 passed；
- focused IPC：1 passed；
- Batch 17/27/33/34 Node/Ajv：8 passed；
- Batch 33 Python：3 passed；
- Desktop build：55 modules；
- `npm run check:workspace`、`cargo check --workspace --locked --offline`、`cargo fmt --all -- --check`、`git diff --check`：全部通过；
- revoked review restart probe：按预期拒绝启动。

未运行会改写 PX-088 evidence 的全量 `npm test`。

## 7. 下一步

用户当前无需继续试听。下一阶段先在开发侧重建两层资格模型：

1. 事件语义 anchor 必须有人类证据；
2. palette 只能在已有语义 anchor 上校准；
3. 恢复 error/warning 跨风格时必须形成独立、有界的语义证据，不能从 confirm 或声学指标自动外推。
