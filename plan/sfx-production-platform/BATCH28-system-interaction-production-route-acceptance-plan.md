# Batch 28 — 系统交互正式生产链验收计划

- 状态：`completed_partial_pass_notification_quality_blocked`；

## 0. 目标与边界

验证当前正式 Rust 生产入口实际输出的 4 个已获资格事件，不测试实验事件，也不重新进行风格搜索。

- 固定风格：`neutral_clear--balanced`；
- 固定事件及顺序：confirm、error、warning、notification；
- 生成方式：`SystemInteractionTemplateService` 正式 Rust 路径；
- 数量：4 条，不生成候选、不开放 seed；
- 模型、Python renderer、CUDA、外部素材：不使用；
- 人工验收：一次、固定 4 条。

## 1. 自动门槛

1. 两次独立渲染逐字节一致；
2. 每条 resolution 均为 `production_ready=true`；
3. 注册表与风格资格 hash 保持既有正式值；
4. 48 kHz、stereo、PCM24；
5. 无削波、无异常 DC、非静音；
6. 时长和预期事件触点窗口全部成立；
7. 任何一项失败时不创建人工页面。

## 2. 人工退出条件

每条均需语义正确、结构正确、舒适度至少 3 且可用于正式系统交互。人工结果只确认当前 4 × 16 已批准能力的代表生产链，没有权限升级任何实验事件。

最终结果：confirm、error、warning 严格通过；notification 语义/结构/可用通过，但舒适度 2，严格失败并从正式入口下架等待单事件修复。
