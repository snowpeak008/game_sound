# SFX Production Platform Batch 11 — Woosh-DFlow 基础能力人工验收分析

- 状态：Human review complete；部分通过，仅持续声景进入后续稳定性验证
- 日期：2026-08-16
- 分母：固定 12/12，未追加 seed
- 当前资格：`qualification_granted=false`

## 1. 人工证据闭包

- response：`outputs/sfx-batch11/woosh-dflow-basic-acceptance-review-v1/human-response.json`
- response SHA-256：`3df8ca82143bf506dc7f1cc47b6f900f7f9abe1e637e0b26d5d1bc446e15ec2b`
- reviewed at：`2026-08-16T04:46:11.157Z`
- reviewer kind：`human`
- token/order/package/purpose/分母：12/12 严格匹配
- 分析 JSON：`outputs/sfx-batch11/woosh-dflow-basic-acceptance-analysis-v1.json`
- analysis payload SHA-256：`6e815d219ffa271d471afad00fa0af6999606a86d89cedb58ad13d4e2017a64c`

## 2. 总体结果

| 指标 | 结果 |
|---|---:|
| 语义可识别 | 9/12 |
| 结构正确 | 8/12 |
| 无需重做即可作为候选 | 6/12 |
| 平均听感舒适度 | 3.50/5 |
| `wrong_event` | 5 |
| `harshness` | 1 |
| `noise` | 1 |

Woosh-DFlow public 的 runtime 很稳定，但质量不是全类别稳定。在测试矩阵不同、不能作严格同题 A/B 的前提下，本轮仍显示出比当前 MOSS 更明确的真实可用能力；不能据此获得 provider-wide qualification。

## 3. 分组结论

### 魔法 / 科幻 / 特殊技能

- 语义：3/4；结构：2/4；生产可用：2/4；舒适度：3.75/5。
- 可用：能量护盾、传送裂隙。
- 不可用：奥术施法事件错误；蓄力攻击语义与结构均失败。
- 结论：`hold_below_advance_threshold_no_seed_extension`。

这一组说明 Woosh 有能力，但当前 DFlow + frozen Prompt 只有一半可用，未达到 3/4 的稳定性 pilot 入口。当前 round 不补 seed；如继续，只能另立“完整 Woosh-Flow 是否修复 DFlow 蒸馏损失”的冻结 A/B 假设，而不是继续抽样。

### UI / 电子脉冲 / 规则警报

- 语义：2/4；结构：2/4；生产可用：1/4；舒适度：2.25/5。
- 唯一可用：正向 UI 提示。
- 电子扫描脉冲事件错误且刺耳；两类警报均失败，其中危险警报含噪声。
- 结论：`do_not_advance`，继续保持 deterministic DSP route。

该组再次证明短促、精确、重复次数受控的 UI/警报不应依赖当前生成模型。不会用更多 Woosh seed 取代已批准的确定性 UI 合成。

### 燃烧 / 风雨持续声景

- 语义：4/4；结构：4/4；生产可用：3/4；舒适度：4.50/5。
- 可用：稳定降雨、强风、风雨雷暴。
- 木柴燃烧可识别且结构正确，但强度过弱，因此不能直接作为项目候选。
- 结论：`advance_to_stability_pilot`。

这一组达到了预先冻结的 3/4 入口，且没有错误事件、噪声、音乐、人声或刺耳标签。下一步只允许选择两个代表场景 × 三个冻结 seed 做自动稳定性 pilot；自动未达到 6/6 时用户试听为 0，达到 6/6 时最多试听两条固定代表样本。

## 4. Provider 结论

- provider disposition：`partial_advance_sustained_soundscape_only`；
- Woosh-DFlow 不作为全类别通用音效模型；
- 持续自然声景是当前最明确的模型适用区；
- 魔法/科幻保留候选价值，但需要新的、明确可证伪的 Flow vs DFlow 假设；
- UI/规则警报继续使用确定性 DSP；
- MOSS 保持 `do_not_advance`；
- Woosh 权重仍为 CC BY-NC，任何能力通过都不等于商业路线批准。

## 5. 验证

- Batch 11 focused tests：4 passed；
- 人工 response exact shape/token/order/labels/notes/分母严格重验；
- 三组各固定 4 项，失败和“不够强但语义正确”的样本均保留；
- 当前 round `seed_extension_allowed=false`；
- `qualification_granted=false`。
