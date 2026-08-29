# Batch 38 — neutral warning 单候选正式晋级计划

## 1. 固定输入

只晋级 Batch 37 人工通过的 `warning-redesign-a`：

- event：`warning`；
- style：`neutral_clear--balanced`；
- reviewed WAV SHA-256：`ddad4b42a74822622f12bfd96218d40ad175a23d17babe9c7734d247790f3038`；
- human response SHA-256：`36261fb7483b03db8c533ef57f4bdb8ee35cd2bdffa49fe7deea7f56b0960d0e`；
- strict human analysis SHA-256：`6fd2e6cb2d3adca020657ba569ae7d2ebe89c3f3feb2a6f2b59276df28d349c1`。

不修改声音、不生成候选、不创建人工页面。乙、丙不进入任何 authority；warning 的其他 15 个风格继续 blocked。

## 2. 实现边界

- 更新 cross-style semantic scope，只允许 warning × neutral；
- 正式 Rust renderer 必须逐字节复现 reviewed WAV；
- request/response schema、IPC 与 Desktop 公开同一 warning neutral-only 边界；
- 双轮正式渲染必须 byte-stable 且等于 reviewed candidate；
- 机器评分不能扩大资格，未列 warning style 必须 fail closed。

## 3. 退出条件

- production cell 从 28 增至 29；
- 公开标准事件从 13 增至 14；
- warning qualified style count 精确为 1；
- application、IPC、Ajv/Node、Python verifier、Desktop build、workspace check 全部通过；
- 用户不需要再次试听。
