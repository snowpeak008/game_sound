# SFX Production Platform Batch 12 — MOSS v2 与 Woosh-DFlow 匿名直接比较分析

- 状态：人工验收完成，分析完成
- 日期：2026-08-16
- 人工响应 SHA-256：`9fa39db2856a0447efe5646880dd95815ed4d89bb656af3da4ccc9f438baedbb`
- 结果：MOSS v2 `do_not_advance`
- 资格：`qualification_granted=false`

## 结论

在完全相同的需求、英文 Prompt、seed、5 秒时长和 mastering profile 下，本轮 MOSS v2 明显劣于 Woosh-DFlow：

| 指标 | MOSS v2 | Woosh-DFlow |
|---|---:|---:|
| 语义正确 | 0/6 | 3/6 |
| 结构正确 | 0/6 | 4/6 |
| 生产可用 | 0/6 | 3/6 |
| 平均舒适度 | 1.000/5 | 3.167/5 |
| 总体偏好胜出 | 0/6 | 3/6 |

其余三组均为“两者都不可用”，没有任何一组选择 MOSS，也没有“两者都可用”。因此 MOSS 不替换 Woosh，不进入新的 Prompt 调优、seed 扩展或 production route 开发。

## 分组结果

### 魔法 / 科幻 / 特殊技能

- MOSS：0/2 语义、0/2 结构、0/2 可用，舒适度 1.0；
- Woosh：1/2 语义、2/2 结构、1/2 可用，舒适度 4.5；
- 传送裂隙由 Woosh 获胜且可用；奥术施法两者都不可用，但 Woosh 的结构和听感仍明显更好。

结论：MOSS `do_not_advance`；Woosh 仍未达到该组稳定生产门槛。

### UI / 电子脉冲 / 规则警报

- MOSS：0/2 可用；
- Woosh：0/2 可用；
- 两组均为 neither。

结论：两种生成模型都不适合作为当前 UI 主路线；继续保留 deterministic DSP，停止用模型反复验证同类确定性提示音。

### 持续声景

- MOSS：0/2 语义、0/2 结构、0/2 可用，舒适度 1.0；
- Woosh：2/2 语义、2/2 结构、2/2 可用，舒适度 4.0；
- 木柴燃烧与强风均由 Woosh 获胜。

结论：MOSS `do_not_advance`；Woosh 保持“持续声景稳定性 pilot”资格，但尚未获得 production qualification。

## 自动门禁与人耳差异

被抽中的 6 条 MOSS 中，5 条通过技术 QA，但这 5 条全部被人工判为语义错误、结构错误、舒适度 1、不可用；另 1 条技术失败同样不可用。说明现有波形/频谱技术 QA 只能阻止部分坏音频，不能证明事件语义和项目可用性。

Woosh 的 6 条都通过技术 QA，但也只有 3 条人工可用。这再次确认“技术通过”不能直接等价为“生产可用”，后续必须以已学得的类别策略和有限稳定性验证为准，而不是无限人工抽听。

## 适用边界

本轮回答的是 same-input provider comparison：当前冻结 Prompt 与集成方式下，MOSS 是否值得替换 Woosh。结果不证明任何可能的 MOSS 专用 Prompt 都必然失败，但结合 Batch 7、9、10 的既有实测与本轮 0/6，本项目没有继续投入 MOSS 专用调优的证据基础。

Woosh 的公开权重仍受 CC BY-NC 约束；即使声景稳定性 pilot 后续通过，也不能自动获得商业 production route 资格。

## 持久证据

- 人工响应：`outputs/sfx-batch12/provider-blind-direct-comparison-review-v1/human-response.json`
- 私有映射：`outputs/sfx-batch12/moss-v2-vs-woosh-private-mapping-v1.json`
- 机器可读分析：`outputs/sfx-batch12/moss-v2-vs-woosh-direct-comparison-analysis-v1.json`
- MOSS generation：`outputs/sfx-batch12/moss-v2-direct-comparison-v1-retry1/generation-manifest.json`
- Batch 12 focused tests：7 passed

最终路线：

- MOSS v2：`do_not_advance`
- Woosh-DFlow：仅持续声景进入固定稳定性 pilot
- UI / 电子 / 规则警报：保留 deterministic DSP
- production qualification：仍为 `false`
