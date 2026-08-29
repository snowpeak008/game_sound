# Batch 40 — 声音表达 authority 与 select 精确晋级计划

- 状态：`completed_exact_select_cell_promoted_expression_policy_enforced`；

## 1. 固定输入

只晋级 Batch 39 人工严格通过的候选甲：

- event/style：`select × neutral_clear--balanced`；
- renderer：`select-designed-earcon-dsp-v1`；
- reviewed WAV SHA-256：`81d185083ca248848a74e1d7412e5e822a2882ddef9418de721f551a4d635d1f`；
- human response SHA-256：`b4fc746b301aec68b783b3814142d3a180e636e8701cd4aa7a34ba6ca9602007`；
- strict human analysis SHA-256：`58f235a96398bc6dd05420969b89ce644829c72fa9953b66d7c11fdc2f05dfe6`。

乙、丙不接入；select 的其他 15 种风格继续阻断。不生成新候选、不追加人工验收。

## 2. 声音表达协议

- AI 在生产路径只能分类事件与风格，不能自由设计 DSP；
- 正式合成只能命中已认证的精确锚点；
- 新映射固定最多三条候选，失败后禁止在同一假设上继续追加；
- 机器分数不能授予语义资格；
- 精确锚点不能自动外推到其他事件、风格或架构；
- 无已认证组合时必须 fail closed。

## 3. 退出条件

- Rust production 双轮逐字节等于 Batch 39 甲；
- request/response、IPC、Desktop 只开放 select neutral；
- sound-expression authority 通过 Rust/Ajv 严格重验及 mutation tests；
- application、IPC、Node、Python、Desktop、workspace check 全部通过；
- 不需要用户再次试听。
