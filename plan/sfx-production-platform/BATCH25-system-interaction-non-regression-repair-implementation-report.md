# Batch 25 — 系统交互非退化修复实施报告

## 0. 当前状态

- 状态：`completed_partial_pass_select_quality_blocked`；
- 固定人工包：4 组 / 8 条；
- 生成后端：`deterministic_rust_dsp`；
- 模型生成：未使用；
- Python/CUDA 声音生成：未使用；
- 外部素材：未使用；
- `qualification_granted=false`。

## 1. 非退化闭包

- 正式 v1 confirm/error/warning/notification × 16 balanced styles 未修改；
- A 侧逐条绑定 Batch 24 固定基线 SHA；
- B 侧每个事件只有一个冻结候选；
- renderer v1/v2 内部候选因 active loudness 或 hover/workflow 混淆风险淘汰，未生成用户页面；
- 最终 renderer：`system-interaction-non-regression-dsp-v3`；
- run-e/run-f 8/8 byte-identical；
- baseline binding 4/4；
- candidate active-window loudness 4/4；
- candidate structural 4/4；
- candidate Audiobox PQ/CU >= 6.0：4/4；
- CLAP 旧校准阈值：1/4；其余三项如实记录为未校准、结论不确定，不宣称语义通过。

本次试听由用户在知道机器语义预筛不具批准能力的前提下明确要求继续；页面仍只保存人工响应，不授予资格。

## 2. 验证

- Batch 25 Python：3 passed；
- application Rust：158 passed（139 unit + 19 integration）；
- example cargo check：PASS；
- cargo fmt：PASS；
- git diff check：PASS；
- 本地试听：`http://127.0.0.1:8774/`；
- 页面：4 组、8 个 audio、固定提交分母；
- human response：4/4 组完整提交；
- B semantic/structure/usable：4/4；
- B comfort>=3：3/4；
- A 平均舒适度 2.00，B 为 3.25；
- progress_increment、workflow_step_advanced 从 A 的全面失败提升为 B 的全面通过；
- select B 语义/结构/可用通过，但舒适度仍为 2，严格质量门槛未通过；
- `formal_v3_promotion_allowed=false`。

## 3. 人工退出条件

- B 只有在单项 semantic/structure/usable/comfort>=3 且不劣于 A 时才算非退化；
- 4/4 全部达到，才允许另立正式 promotion 计划；
- 任一失败，本批结束，不追加第二个试听页。
