# Batch 34 — 系统互动音效跨风格语义资格范围纠正计划

## 1. 触发原因

Batch 33 的七组 palette 风险样本全部落在 warning。用户在未提交 palette 决策前停止审核，指出这些声音没有警告意味。

历史证据复核确认：

- Batch 16 的 16 原型人工校准只使用 confirm；
- Batch 16C 的 error/warning 跨 16 风格扩展只有自动矩阵；
- Batch 28 的事件语义人工验收只使用 `neutral_clear--balanced`；
- Batch 33 的最新人工反馈否定了 warning 事件语义本身，因此既不能保留其跨风格单元，也不能把历史 neutral 单元继续视为当前合格 anchor；
- error 的另外 15 个非 neutral 单元同样没有人工语义证据。

原先用“脉冲数、方向与技术指标保持”推导“跨风格事件语义保持”的规则已被真实人工反例推翻。

## 2. 立即 fail-closed

1. confirm 保留 16 个 balanced archetype，因为同一 confirm 事件上的 16 原型已完成人工校准；
2. error 暂时收窄到 `neutral_clear--balanced`；
3. warning 整个事件暂时退出正式生产能力，直到重新建立清晰、可重复的警告语义 anchor；
4. 其余当前生产事件继续保持各自已审核的 neutral-only 单元；
5. 正式生产单元从 59 收窄为 28；
6. 公开 request/response schema、Rust authority、IPC 和 Desktop 必须一致拒绝 warning，并拒绝 error 的非 neutral 风格；
7. 机器指标不能恢复被回收的 31 个单元。

## 3. Palette 校准纠正

Batch 33 双轮自动矩阵仍可作为 DSP 差异与技术稳定性证据，但旧 7 组 warning 人工包作废，不得用于 palette promotion。

后续 palette 校准只允许使用已有 16-archetype 人工语义证据的 confirm。每个 palette 最多一个最难风险 A/B；在用户明确愿意继续前不重新开启页面。

## 4. 后续恢复规则

warning 必须先重新建立事件语义 anchor；在此之前不得进入 palette 校准。error 的跨风格恢复必须按“事件 × archetype/palette”语义证据单独进行。可以采用有界代表性抽样建立新规则，但不得再用纯声学指标或单个 neutral 事件验收自动外推到所有风格。
