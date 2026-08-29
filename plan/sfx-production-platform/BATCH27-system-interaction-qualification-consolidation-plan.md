# Batch 27 — 系统交互音效资格收口计划

- 状态：`completed`；

## 0. 目标

把 Batch 21–26 的人工结论固化为产品边界，避免实验事件、机器高分或一次性人工通过被误当成稳定生产能力。本批不生成音频、不要求人工试听。

## 1. 生产与实验分层

- production：confirm、error、warning × 已批准 16 风格；
- production revalidation blocked：notification；
- experimental：hover、select、toggle、panel、progress、delete、denied、achievement 等扩展事件；
- `select` 明确记录为 `human_semantic_unstable`，不得由自动分数升级；
- 自定义文字解析若命中未获资格事件，必须 fail closed 或回退为明确告知的已批准抽象耳标，禁止静默冒充原事件。

## 2. 代码与合同

1. 增加版本化的逐事件 qualification registry，而不是只依赖注册表级 `qualification_granted=false`；
2. Rust authority、Ajv、IPC 与 Desktop 使用同一事件状态；
3. 标准模板继续只显示当前 production 事件，notification 修复前不得显示；
4. 自定义 resolver 只能返回 production 事件；实验入口必须显式标注且与生产导出隔离；
5. 加入 negative tests：select、未知事件、机器评分伪造、错误 casing、实验事件伪装为 production 均拒绝。

## 3. 退出条件

- 无新增音频或人工页面；
- 所有公开路径无法生成或导出未获资格事件；
- 现有 4 × 16 正式模板哈希不变；
- Rust、Ajv、IPC、Desktop 与 Node 合同测试全部通过。
