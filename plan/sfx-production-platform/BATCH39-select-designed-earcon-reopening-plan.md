# Batch 39 — select 设计型耳标有界重启计划

- 状态：`human_review_complete_one_exact_candidate_passed`；

## 0. 为什么允许重启

Batch 26 已证明“宽带触点 + 模态实体层”会被听成刷子敲鼓，并明确终止该家族。此次由用户再次授权继续验收，但不恢复旧调参路线：Batch 25/26 的噪声触点、鼓身模态、通用 click 和素材混合骨架全部视为 retired。

## 1. 唯一目标

验证一种不模拟真实按钮材质的、纯设计型系统选择耳标。它必须表达一次轻量选择动作，不得像否定、确认成功、普通通知、乐器或鼓击。

固定三条候选，允许 3/3 全失败；失败后本批结束，不追加第四条、不自动换 seed。

## 2. 三种实质架构

1. `rounded_upward_focus`：单次连续、圆润的窄幅上行聚焦，没有触点噪声和实体共振；
2. `converging_soft_focus`：两个低电平声部从分离频率向中间汇聚，形成一次聚焦动作；
3. `pressed_release_curve`：单声部短下压后轻回位，使用连续相位和软边界，不使用独立 click。

三者不是音高/响度版本：声部数量、音高拓扑、包络拓扑和结束行为均有差异。

## 3. 自动门禁

- 两轮 deterministic 渲染逐字节一致；
- 48 kHz、stereo、PCM24、无削波、无异常 DC、固定三条；
- 三条 architecture signature 互异，实际波形不重复；
- 不等于 Batch 23、25、26 的任何 select 历史 WAV；
- 不使用模型、Python renderer、CUDA 或外部素材；
- 自动检查只能允许进入人工页，不能证明 select 语义或授予生产资格。

## 4. 人工退出

每条独立判断语义、单次结构、舒适度和可用性。只有语义/结构通过、舒适度至少 3 且可用的候选，才允许后续精确单元提升；本页本身仍固定 `qualification_granted=false`。
