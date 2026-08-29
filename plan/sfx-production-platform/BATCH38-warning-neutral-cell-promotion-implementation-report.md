# Batch 38 — neutral warning 单候选正式晋级实施报告

- 状态：`completed_exact_reviewed_warning_neutral_cell_promoted`；
- 结论：Batch 37 人工通过的甲已逐字节进入正式生产；没有重新合成近似版本，也没有扩大到其他 warning 风格；用户不需要再次试听。

## 1. Authority

Cross-style semantic scope 已新增三重绑定：

- human response：`36261fb7483b03db8c533ef57f4bdb8ee35cd2bdffa49fe7deea7f56b0960d0e`；
- strict human analysis：`6fd2e6cb2d3adca020657ba569ae7d2ebe89c3f3feb2a6f2b59276df28d349c1`；
- reviewed candidate WAV：`ddad4b42a74822622f12bfd96218d40ad175a23d17babe9c7734d247790f3038`。

新 scope payload SHA-256：`3b78529f36dcf0ff20de7f305d20d8d6e81958c870891c8e2dbc622111f49661`。`warning` 的 allowed styles 精确为 `neutral_clear--balanced`；Batch 33 的旧拒绝证据仍保留，用于证明其他历史 warning 路线不能被静默恢复。

## 2. 正式 renderer 与生产证据

正式 Rust renderer 复用甲的 `alternating_dissonant_alarm_pairs` 完整参数，不复用 Batch 36 三脉冲骨架。Run A/Run B index SHA-256 均为 `4b2cdb152fa7df70a2e94a0cc3d5063cc9da7270c8995c67fdd3f080e1e261f0`。

三份音频完全相同：

- Batch 37 人工试听 WAV；
- Batch 38 production Run A；
- Batch 38 production Run B。

SHA-256 均为 `ddad4b42a74822622f12bfd96218d40ad175a23d17babe9c7734d247790f3038`。Production verification SHA-256：`d3db82fef4e8d0e964066112bc1e2b76d76129fc6420ed56031b238c963a16ec`；报告记录 `byte_stable=true`、`reviewed_candidate_exact=true`、`qualified_style_count=1`、`unlisted_warning_styles_qualified=false`。

## 3. 公开边界

- request/response schema 新增 `warning`，并强制 neutral-only；
- Rust application 只允许 `warning × neutral_clear--balanced`；
- IPC DTO/应用验证接受该单元并拒绝 `soft_round`；
- Desktop 标准模板新增“系统警告”，风格选择只显示中性清晰；
- 其余 15 个 warning 风格继续 fail closed；
- production cells 从 28 增至 29，公开标准事件从 13 增至 14。

## 4. 验证

- application：141 passed；
- IPC：15 passed；
- focused Node/Ajv/Desktop contract：6 passed；
- Batch 35–38 Python：12 passed；
- Desktop build：55 modules，PASS；
- `npm run check:workspace`：PASS；
- `cargo check --workspace --locked --offline`：PASS；
- `cargo fmt --all -- --check`、`git diff --check`：PASS。

## 5. 最终状态

neutral warning 已正式完成，不再需要人工重复验收。跨风格 warning 没有获得资格；若以后扩展风格，必须针对具体 `warning × style` 单元建立新的人工证据，不能从 neutral 自动外推。
