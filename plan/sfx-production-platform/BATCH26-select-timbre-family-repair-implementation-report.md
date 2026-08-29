# Batch 26 — select 音色家族局部修复实施报告

## 0. 结论

- 状态：`completed_failed_no_extension`；
- 本批只修复 `select`，没有重新生成或要求复听已经合格的 `hover`、`progress_increment`、`workflow_step_advanced`；
- 生成器为本地确定性 Rust DSP，不使用音效模型、Python renderer、CUDA 或外部素材；
- 自动预筛已通过，但 `qualification_granted=false`，最终听感仍只由一次、1 组、2 条的人审决定。

## 1. 冻结与实现

- A 为 Batch 25 低舒适度基线，SHA-256：`452f708cb913d94a55871056e9a2303bc406762746cf822d316f1348573a4a9e`；
- B 为 `select-family-matched-dsp-v1`，SHA-256：`31d62f60386f0122a6cb0c21b7cd67482e99d5226d0bd3c97c826b3657b21e58`；
- B 复用已通过 hover 的柔和触点音色家族，只加入短时、低电平的按压实体层；
- B 时长 240 ms，峰值 -10.50 dBFS，有效 RMS -20.59 dBFS，削波样本 0；
- 两次独立生成的索引与 WAV 哈希完全一致。

## 2. 自动预筛

- 结构门槛：A/B 均通过；
- CLAP select 语义分数：A `0.087374`，B `0.111182`；
- AudioBox PQ：A `7.5424`，B `7.57593`；
- AudioBox CU：A `7.26645`，B `7.18249`，下降 `0.08395`，在固定容差 `0.25` 内；
- 因此 B 可以进入唯一一次人工盲听，但机器评分不授予质量资格。

## 3. 验证

- Batch 26 Python 合同测试：2 passed；
- `cargo check -p timbre-application --example system_interaction_select_timbre_repair --locked --offline`：PASS；
- `cargo test -p timbre-application --locked --offline`：158 passed（139 unit + 19 integration），0 failed；
- `cargo fmt --all -- --check`：PASS；
- `git diff --check`：PASS。

## 4. 人工退出条件

B 必须保持 select 语义、单触点结构和可用性，舒适度至少 3，并且明确优于 A。若失败，本批直接结束，不追加 seed、不生成第二页，也不牵动另外三个事件。

## 5. 人工结果

- A：语义失败、结构通过、舒适度 1；
- B：语义失败、结构通过、舒适度 2；
- 成对偏好：`neither`；
- 用户描述 B 为清晰、有质感但不柔和，近似“刷子快速落在鼓面/鼓身”的瞬态，不是合格的系统选择音；
- 表单中的 `production_usable=true` 与 `semantic_identity=fail`、`preference=neither` 存在冲突，因此按更严格字段判定不可进入候选库；
- `qualification_granted=false`，B 不替换 A，Batch 26 结束。

同一 A 哈希在 Batch 25 曾被判语义通过，本批却被判语义失败。这证明它不是稳定语义锚点；后续禁止再依据一次评分对同一 DSP 架构做连续微调。
