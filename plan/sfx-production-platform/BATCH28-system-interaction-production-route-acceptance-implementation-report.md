# Batch 28 — 系统交互正式生产链验收实施报告

## 0. 结论

状态：`completed_partial_pass_notification_quality_blocked`。正式 Rust 入口的 4 个事件均通过自动验证；人工验收 3/4 严格通过，notification 因舒适度 2 被阻断。

## 1. 实际生产路径

- 服务：`SystemInteractionTemplateService`；
- 模式：standard selection；
- 风格：`neutral_clear--balanced`；
- 事件：confirm、error、warning、notification；
- 模型、Python renderer、CUDA、外部素材：均未使用；
- production-ready 与既有注册表/资格 payload 全部绑定；
- 没有 select 或其他实验事件。

## 2. 自动结果

| 事件 | 时长 | 峰值 | 整体 RMS | 触点数 | 削波 |
|---|---:|---:|---:|---:|---:|
| confirm | 900 ms | -8.00 dBFS | -21.06 dBFS | 2 | 0 |
| error | 900 ms | -8.00 dBFS | -21.05 dBFS | 2 | 0 |
| warning | 1100 ms | -8.00 dBFS | -20.41 dBFS | 3 | 0 |
| notification | 800 ms | -8.00 dBFS | -23.53 dBFS | 1 | 0 |

两次独立渲染的 index 与 4 个 WAV 均逐字节一致；PCM24、48 kHz、stereo、DC、时长和事件窗口全部通过。

## 3. 验证

- Batch 28 Python：3 passed；
- Rust production example check：PASS；
- cargo fmt：PASS；
- git diff check：PASS；
- 保存服务的 item-mode 正例及 future-field 负例：PASS。

自动验证只允许打开验收页，不覆盖人的语义、舒适度和生产可用判断。

## 4. 人工结果

- confirm：语义/结构通过，舒适度 4，可用；
- error：语义/结构通过，舒适度 4，可用；
- warning：语义/结构通过，舒适度 3，可用；备注为速度稍慢；
- notification：语义/结构通过，舒适度 2，可用；备注为不够干脆利落。

严格门槛要求每条舒适度至少 3，因此 notification 失败。它已被降为 `production_revalidation_blocked`，不再出现在正式 Desktop/request/response 白名单中；confirm、error 冻结，warning 保留通过并记录非阻断节奏建议。
