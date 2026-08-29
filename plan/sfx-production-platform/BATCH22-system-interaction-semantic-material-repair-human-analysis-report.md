# Batch 22 — 系统交互语义材质修复终局人工分析报告

## 0. 结论

- 人工响应：完整 8/8；
- 自动矩阵：PASS；
- 终局人工门槛：FAIL；
- `event_grammar_expansion_granted=false`；
- `system_interaction_stable_quality_granted=false`；
- `qualification_granted=false`；
- Batch 22 内追加人工包：禁止。

本结论使用开发前冻结的 8 条分母和门槛。没有排除失败条目、改变阈值、追加候选或用自动指标替代人的语义判断。

## 1. 证据绑定

- package：`sfx-batch22-system-interaction-v2-final-review-v1`；
- purpose：`single_terminal_eight_item_system_interaction_v2_review`；
- reviewed at：`2026-08-21T15:23:28.469Z`；
- automatic analysis SHA-256：`b02c35aa63f3b300c66c3226f04000e2823078b3b2e5e82c2cf075d9dac48ecd`；
- review manifest SHA-256：`8498501c0f5754f0a9c6134089cfa22bb51c43c28ddda11a20cd8b4e6f9f4b0b`；
- human response SHA-256：`e1d73c6622ddd300cb2679eaab3f09e404b731d88ddf639d16c00cb714001a17`；
- human analysis SHA-256：`daef3045c4c4f376749cc0ffa008c8716c3258a8ab201be92311e0113e360076`。

## 2. 冻结门槛与实际结果

| 门槛 | 要求 | 实际 | 结论 |
|---|---:|---:|---|
| semantic identity | 8/8 | 5/8 | FAIL |
| event structure | 8/8 | 8/8 | PASS |
| production usable | 8/8 | 6/8 | FAIL |
| 单条 comfort >= 3 | 8/8 | 5/8 | FAIL |
| 平均 comfort | >= 3.5 | 3.125 | FAIL |

即使事件结构全部正确，语义、舒适度和生产可用性仍未闭合，因此不能授予稳定质量或 14 事件扩展资格。

## 3. 逐项分析

| 事件 | 语义 | 结构 | 舒适度 | 可用 | 处理 |
|---|---|---|---:|---|---|
| hover | FAIL | PASS | 2 | 否 | blocked |
| select | FAIL | PASS | 3 | 是 | blocked：语义不匹配 |
| progress_tick | FAIL | PASS | 3 | 否 | blocked |
| delete_commit | PASS | PASS | 5 | 是 | 可保留为内部质量锚点 |
| toggle_on | PASS | PASS | 2 | 是 | blocked：舒适度不足 |
| panel_close | PASS | PASS | 4 | 是 | 可保留为内部质量锚点 |
| notification × luxury_glass | PASS | PASS | 2 | 是 | blocked：舒适度不足 |
| achievement × cyber_glitch | PASS | PASS | 4 | 是 | 可保留为内部质量锚点 |

### 3.1 指针与按压

用户认为 hover 与此前相同、含义仍错误；hover 与 select 都不够中性、音调偏高。说明自动化虽然确认二者波形可分离，却不能证明其听觉角色成立。`AirEdgeTouch` / `TactilePress` 仍被偏高的 tonal carrier 主导，材质层没有取得感知主导权。

### 3.2 进度步进

用户认为声音过短、过于轻快，不符合进度步进。事件结构检查只证明一次 onset 和方向符合注册表，但注册表本身对进度语义的时长与重量假设错误；这是规格问题，不是随机生成波动。

### 3.3 舒适度

toggle_on、notification 即使语义与结构通过，舒适度仍为 2。说明 v2 的 anti-alias 和技术峰值修复不足以自动带来主观质感，偏高 carrier、瞬态与泛音分配仍需重新设计。

## 4. 能确认与不能确认的能力

可以确认：

- renderer v2 是确定性、byte-stable 的；
- 224 条均满足当前技术合同；
- 事件结构层比 Batch 21 更完整；
- delete_commit、panel_close、achievement 三条达到本次全部单项人工条件，可作为以后架构研究的固定锚点。

不能确认：

- 14 事件系统音效可稳定生产；
- 16 风格在所有事件上都达到舒适质量；
- 仅靠当前 oscillator + semantic material 合成架构能覆盖 hover/select/progress 等细粒度系统交互语义。

## 5. 处置

按 Batch 22 预先规则：

1. 不创建 v2 qualification overlay；
2. 不把 14 事件提升到公开 Rust enum、IPC 或 Desktop 标准模板；
3. 公开产品继续使用现有 v1 四事件；
4. 不生成第三个人工验收包；
5. v2 代码、224 矩阵与三条人工质量锚点保留为研究证据，不冒充生产资格；
6. 若继续开发，必须另立新计划并改变问题设定，例如缩减公开事件集，或引入不同的系统音效合成/素材架构；不能在 Batch 22 内继续调参后要求用户反复试听。

## 6. 自动分析器验证

- Batch 22 automatic + final-review Python tests：4 passed；
- analyzer disposition：`terminal_fail_no_third_human_package`；
- `additional_human_review_allowed_under_batch22=false`。
