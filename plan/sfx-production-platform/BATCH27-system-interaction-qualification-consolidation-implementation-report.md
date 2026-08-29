# Batch 27 — 系统交互音效资格收口实施报告

## 0. 结论

状态：`completed`。本批没有生成音频，也没有创建人工试听页。Batch 26 的失败被转化为逐事件、跨语言、fail-closed 的生产资格边界。

## 1. 已实施内容

- 新增版本化逐事件资格注册表及严格 Ajv schema；
- production 当前固定为 confirm、error、warning；
- notification 因 Batch 28 人工舒适度 2 被降为 `production_revalidation_blocked`；
- 其余 10 个扩展事件均为 `experimental_unqualified`；
- select 原因固定为 `human_semantic_unstable`；
- `machine_scores_can_promote=false`，自动评分不能授予事件资格；
- Rust 每次正式模板解析前加载并严格重验完整注册表、顺序、状态和原因；
- Rust authority 绑定固定事件资格 hash；
- IPC、Desktop 和 request/response schemas 继续只允许同一组 4 个正式事件，既有 V1 wire 不增加必填字段。

事件资格 payload SHA-256：`9a585c4194808f7d75ee6c216c459d1f84b7f569d00a2bed0933d0f6ba2c59b0`。

## 2. 负向闭包

Rust 与 Ajv 测试覆盖：

- 把 select 伪造为 production；
- 打开 machine-score promotion；
- 重排或复制事件；
- 添加未来字段；
- public request/response 使用 select、错误大小写或其他实验事件。

上述路径全部 fail closed。

## 3. 验证

- Rust workspace：361 passed，1 个 GPU E2E ignored，0 failed；
- system-interaction Node：5 passed；
- Batch 26 Python 合同：2 passed；
- Desktop production build：55 modules；
- workspace JavaScript manifest check：PASS；
- cargo fmt、git diff check：PASS。

## 4. 产品状态

系统交互音效当前稳定生产能力为 3 个正式事件 × 16 个已批准风格。notification 只允许进入单事件修复，其他扩展事件可以继续作为研发素材存在，但不能从标准模板、自定义 resolver、IPC 或 Desktop 正式入口生成和导出。用户不需要继续验收 select。
