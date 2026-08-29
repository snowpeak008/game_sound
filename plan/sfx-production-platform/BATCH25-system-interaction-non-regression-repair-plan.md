# Batch 25 — 系统交互非退化修复计划

## 0. 目标与边界

- 状态：`completed_partial_pass_select_quality_blocked`；
- 生成方式：本地 Rust 确定性 DSP；
- 模型生成：禁止；
- 外部素材：禁止；
- 固定人工上限：一次、4 组、8 条；
- 当前 `qualification_granted=false`。

本批修复 Batch 24 中 hover、select、progress_increment、workflow_step_advanced 的退化，同时把跨版本“不得把实验冒充优化”变成机器可校验合同。正式 v1 的 confirm/error/warning/notification × 16 balanced styles 保持原哈希和生产资格，不进入本轮修改。

## 1. 非退化协议

1. `generation_backend=deterministic_rust_dsp`，不得静默调用 provider、Python renderer、CUDA 或素材文件；
2. 每个候选绑定上一轮固定基线 SHA，不允许只播放新方案；
3. renderer version、事件时序、active-window loudness 范围和候选数量在生成前冻结；
4. 相同输入必须 byte-identical；
5. 机器门禁必须区分技术、结构、审美模型和语义模型，任何 PASS 都不得写作人工质量通过；
6. candidate technical/active-loudness/structure/Audiobox 必须全部通过；CLAP 对 hover/select/workflow 这类细粒度交互没有已校准资格，只记录相对混淆风险，不允许伪报 PASS。因用户本轮明确要求继续测试，可生成一次 A/B 页面，但报告必须显式显示 `semantic_prefilter_inconclusive=true`；
7. 人工失败后本批结束，不调参、不追加第二页；
8. 只有 B 在每个事件上同时满足 semantic、structure、usable、comfort>=3 且不劣于 A，才允许称为非退化修复。

## 2. 固定事件设计

### hover

- 180 ms；
- 一次极轻、无音高方向的空气边缘触点；
- 禁止确认旋律、否定下降、金属弹片和长尾。

### select

- 280 ms；
- 一次短促的按压接触 + 阻尼实体落位；
- 禁止鼓腔、乐器音高、否定下降和第二次动作。

### progress_increment

- 360 ms；
- 一次可重复的低强度前进一步，包含短移动和单次落位；
- 禁止完成奖励、持续加载和孤立无含义点击。

### workflow_step_advanced

- 720 ms；
- 一次明确的移动阶段、短间隔、一次阻尼落位；
- 禁止连续滚动、错乱多击、奖励尾音和循环结构。

## 3. 固定 A/B

- A：Batch 24 对应事件固定基线；
- B：`system-interaction-non-regression-dsp-v3` 唯一输出；v1/v2 首轮候选因 active loudness 或 hover/workflow 混淆风险而内部淘汰，从未进入人工页；
- 页面隐藏架构身份；
- 4 组全部必须提交；
- 页面和服务器只能保存人工响应，不能授予资格。

## 4. 退出条件

- 若 B 4/4 全部非退化通过，才允许另立正式 v3 promotion 计划；
- 任一事件失败，本批为 FAIL，正式 v1 四事件继续不变，四个扩展事件继续 blocked；
- 不把单次成功外推为所有系统交互事件或所有风格稳定。
