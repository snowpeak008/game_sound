# Batch 67：系统音效动作本体边界纠正计划

日期：2026-08-23  
状态：`ontology_gate_implemented_research_only_no_audio_review_authorized`  
生产授权：否  
人工试听：当前不需要

## 1. 已证伪假设

Batch 65 的直接裁切失败。Batch 66 虽改为独立 Rust 函数重新合成，但仍复制旧锚点的相位身份、
主要参数与因果顺序，也被用户听成“旧音效切开”。因此以下判断永久作废：

- 不读取源 WAV = 新动作；
- 独立 renderer/score/hash = 听觉内容独立；
- 给旧相位补足时长或物理模型 = 独立动作；
- 波形不相同 = 语义不相同。

## 2. 立即退回的四个名称

| 名称 | 当前归属 | 动作库资格 |
|---|---|---|
| `data_register` | `data_sync_completed` 内部登记相位 | 无 |
| `checksum_settle` | `data_sync_completed` 内部收束相位 | 无 |
| `muted_contact` | `item_docked` 内部接触相位 | 无 |
| `latch_commit` | `item_docked` 内部卡扣相位 | 无 |

它们可以继续作为完整事件 score 的内部实现词汇，但不得再以独立动作候选送审。

## 3. 新动作的先验合同

任何新动作在写 renderer 前必须先提交一份无音频的 action-ontology record，至少包含：

1. 用户可观察触发；
2. 触发前状态；
3. 单一因果变化；
4. 触发后完成状态；
5. 单独播放时的完整含义；
6. 可独立调度的真实产品用例；
7. 与两个 A 级锚点及其内部相位的区别理由；
8. 允许复用到哪些事件、禁止复用到哪些事件；
9. onset/body/closure 的听觉职责；
10. 参考或材料证据需求。

若其中任一项必须用“它是某完整事件的前半段/后半段”才能解释，则该记录直接失败，不进入渲染。

## 4. 实施顺序

1. 为 action-ontology record 落 strict JSON Schema、Rust/Ajv validator 与负向夹具；
2. 把“旧事件相位重命名、重渲染、近参数复刻”写成永久机器回归；
3. clean-digital 先研究独立产品动作及参考，不以 `data_sync_completed` 拆解命名；
4. dry-tactile 先完成已授权或自录接触素材准入，再研究独立产品动作；
5. 只有 ontology gate 通过，才允许写 event score 和 renderer；
6. 只有 Rust candidate gate 通过，才生成一次有界试听包。

## 5. 停止条件

- 不再调整 Batch 66 的音高、响度、时长、包络、EQ 或换一个随机种子；
- 不再让用户试听同一内部相位的变体；
- 新 ontology 无法给出独立产品用例时，该方向停在研究状态；
- dry-tactile 没有可信材料激励时，不允许纯合成撞击继续冒充物理触感。

## 6. 当前真实状态

- A 级 native anchor：2；
- 完整主题：0；
- validated action：0；
- 当前需要用户试听：否；
- Batch 65/66：永久负向回归证据；
- 下一步：先研究独立产品动作与参考语料并写 ontology record，不生成音频。

## 7. 实施完成情况

Batch 67 已完成本计划的合同与门禁部分：

- strict action-ontology record Schema；
- strict ontology policy Schema 与四个内部相位的冻结禁用身份；
- Rust/Ajv 语义校验；
- ontology → score 准入：即使改 action/phase/renderer 名，只要近似重建禁用父相位的材料动作与时长仍会阻断；
- 当前 Rust candidate pipeline 对四个旧内部相位身份直接返回
  `action_ontology_forbidden_internal_phase`，不能构造 review candidate；
- validated action library 与 atomic review 必须绑定 exact ontology record SHA-256；
- unknown/status 自我声明、父事件依赖、复制参数、复用范围冲突、证据缺口与 hash rebinding 回归。

本轮没有生成 WAV、renderer 或试听页。下一阶段仍是产品动作与参考研究，不是音频微调。
