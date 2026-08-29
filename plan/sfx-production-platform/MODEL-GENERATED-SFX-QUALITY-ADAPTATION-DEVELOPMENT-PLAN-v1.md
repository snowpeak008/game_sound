# Timbre 模型生成音效质量与领域适配开发计划 v1

> 日期：2026-08-25
> 状态：Independent review complete; P0 = 0, P1 = 0; approved for staged planning execution
> 范围：内部学习型源码开发；质量优先；暂不以商用许可筛掉研究模型
> 目标域：游戏魔法/技能音效、软件 UI/系统交互音效
> 当前硬件基线：Windows、RTX 3060 Ti 8 GiB、约 16 GiB RAM
> 本计划不授权下载、接受 gated 条款、运行新模型、训练权重或生成新试听包。

## 1. 结论先行

本项目不再把“由 Agent 临场改写提示词”当作系统音效质量主线。新的开发方向是：

1. 保留模型无关的 `SfxBriefIntent -> SoundDesignSpec -> ProviderRequest` 边界；
2. 把游戏魔法与 UI 音效拆成两个独立学习域，不要求一个模型同时擅长两者；
3. 先用同一冻结测试集比较裸模型，再对适合本机训练的 base checkpoint 做领域适配；
4. Agent 只负责把已验证的结构化意图确定性编译为 provider 请求，不得临场听完结果后重写 Prompt、换 seed 或挑样；
5. 机器指标只负责技术完整性和异常筛查，声音质量、事件逻辑和重复舒适度只由严格绑定的人耳结论授予；
6. 任何模型只有在目标域内通过固定分母、盲化、跨 seed 的人工验收后，才获得该目标域的源码开发资格；不得从通用 SFX benchmark 外推。

因此，本计划不是“再试几个提示词”，而是建立一条可复现的领域数据、适配训练、盲听评测和本地软件接入链路。

## 2. 已知事实与不得回退的历史结论

### 2.1 当前事实

- Stable Audio 3 Medium 的本地模型和隔离 runtime 仍保留，可作为现有裸模型基线；其整体状态仍是 `available_unapproved`、`qualification=false`。
- Stable Audio 3 Small-SFX 只保留 source-development 兼容槽；是否具备完整、可训练的 exact checkpoint/runtime 必须重新只读盘点，不能凭目录名推断。
- MOSS、Woosh、TangoFlux 的旧 staging 物理资产已在 2026-08-23 清理；历史报告、适配器和人工证据保留。
- 新模型或 runtime-relevant closure 实质变化的新发行版只能进入项目内 `offline-cache/staging/` 或正式外部 ModelPack 根；不得散落到其它工作目录。
- portable 产品模式不能读取仓库 `offline-cache`；所有实验能力初期只能标记为 `sourceDevelopment`。

### 2.2 历史听审必须继续有效

- Stable Audio 3 Medium 的“陶瓷杯放木桌”是 0/2 直接可用；这说明它没有证明细粒度单物体 UI 拟音能力。
- 近期同模型的陶瓷 UI 退出实验虽有局部质量改善，但没有达到可商用质量，并多次被听成敲击、响铃或激光类声音；不能用 Prompt 变体覆盖这些真实失败。
- 旧 MOSS-SoundEffect v2.0 在已有固定任务上保持 `do_not_advance`。相同 runtime-relevant closure（生成权重、config、conditioner、codec 与关键推理实现 SHA）不得以“仓库 revision 变化”或“重新下载”名义重做裸模型资格；只有 closure 实质改变，或明确的领域训练实验，才是新假设。
- Sony Woosh-Flow public v1.0.0（source revision `f6ff658efc6d63dee9959964cd75c63415910a19`、Flow weights SHA-256 `4e2eafa2f9063934859888a2edd25ad4485f82dca4caaa7720f98d832f7ca39b`）已在相同“内部学习、非商业、质量优先”前提下完成 Batch 13，并得到 `do_not_expand_flow_and_move_to_next_model_candidate`。完整 closure 权威是 `BATCH13-woosh-flow-quality-first-implementation-report.md` 及其绑定的 generation manifest，不能只凭这两个字段重建身份。它只能作为冻结历史对照，不得重新 intake、生成新 Round A 样本或复活为魔法/UI challenger。只有 runtime-relevant closure 实质变化的新发行版，或明确训练出的领域 adapter，才构成新假设。
- AudioLDM-S 中的 `S` 是 Small，不是 Sound Effects。`cvssp/audioldm-s-full-v2` 的 16 kHz mono 和 10 秒训练分布使其只适合教学/低成本对照，不是亚秒 UI 的最高质量候选。
- Stable Audio Open 1.0 是 44.1 kHz stereo 的旧高保真基线。SA3 厂商在 BBC 五秒通用 SFX benchmark 中报告其人耳结果低于 SA3 Medium/Woosh；这不是独立 UI/魔法结论。SAO 论文还报告多事件连接词可能漏声，这只是本项目必须实测的目标域风险，不能预判单个任务结果。
- Batch 72 的三风格 deterministic root comparison 目前没有 `human-response.json`，状态是 `unadjudicated`。它不得作为正样本、calibration、训练材料、阈值或“设计增强”证据；Batch 71 继续是第十条 high-confidence reject regression，也不得被挪作 holdout 或正向阈值拟合。
- 机器 technical pass、FAD、CLAP、Audiobox 或频谱代理均不能覆盖人耳 reject。

## 3. 本轮目标与非目标

### 3.1 目标

建立一条可供 Timbre 长期使用的本地模型音效学习路线：

- 选择适合“游戏魔法/技能”和“软件 UI/系统交互”的不同模型底座；
- 构建两个互相隔离、可审计的数据集和 holdout；
- 在本机可承受范围内完成 LoRA/轻量适配实验；
- 在需要更大显存时生成明确的离线训练任务包，而不是静默降模型；
- 用同一盲听合同比较裸模型、适配模型和历史基线；
- 把通过的模型/adapter 作为独立 ModelPack capability 接入 Timbre；
- 让后续质量改进来自数据、训练和明确反馈，而不是 Agent 的主观 Prompt 文字游戏。

### 3.2 非目标

- 本计划不宣称任何现有模型已经通过 UI 或魔法域资格。
- 不自动下载模型、依赖或训练数据。
- 不接受 gated 条款，不替用户完成账号、许可或人工听审动作。
- 不把非商用模型用于发布或正式生产资产；当前只做内部学习与研究。
- 不用托管模型输出、受限成品音效或不明来源素材训练本地模型，除非其条款明确允许该用途。
- 不把透明后处理、响度提升或挑 seed 包装成模型学习成功。
- 不修改当前 production registry，不让实验音频进入 production route。
- 不要求同一个 adapter 同时承担 UI 与魔法两个目标域。

## 4. 总体架构

```text
用户需求
  -> SfxBriefIntent（产品语义）
  -> SoundDesignSpec（可听物理事实源）
  -> DomainPlan
       ├─ ui_system_interaction_v1
       └─ game_magic_skill_v1
  -> ProviderPromptCompiler（版本化、确定性、无临场自由改写）
  -> Verified ModelPack + optional DomainAdapter
  -> Raw model-native audio
  -> Transparent delivery transform
  -> Technical eligibility
  -> Hash-bound blind human review
  -> Domain qualification（仍非 production）
```

### 4.1 Agent 的权限边界

Agent 可以：

- 从结构化字段选择已注册的 DomainPlan；
- 运行冻结版本的 Prompt compiler；
- 解释失败标签并提出下一次训练数据需求；
- 生成尚未执行的实验计划。

Agent 不可以：

- 自由添加“更高级”“更有逻辑”等无法审计的 Prompt 修辞；
- 听完后追加 seed、换模型、删掉失败样本或只展示最好的一条；
- 让模型路径、steps、CFG、sampler、LoRA 强度成为公开用户 Prompt 的一部分；
- 用机器分数代填人工六维、质量档位、置信度或备注；
- 将某一事件通过外推到整个声音主题或全部系统事件。

### 4.2 两个领域必须分开

`ui_system_interaction_v1` 重点学习：

- 100–800 ms 内的清楚起音、单对象连续动作、干净收束；
- select、dismiss、confirm、error 等事件之间的可辨逻辑；
- 高频重复下的舒适度、低疲劳、音量与时间一致性；
- 同一主题的材料、空间、包络与尾音一致性。

`game_magic_skill_v1` 重点学习：

- charge、release、travel、impact、decay 等相位及其顺序；
- tonal、noise、energy、material、creature/element 等层的可组合性；
- 1–5 秒内的能量弧线、冲击强度、距离与空间；
- 同一技能家族的变化性和动作身份保持。

两个域允许共享模型底座与 worker 协议，但不得共享资格结论、训练 split 或人耳阈值。

## 5. 模型角色冻结

| 精确身份 | 计划角色 | UI | 游戏魔法 | 本机 8 GiB 训练定位 |
|---|---|---|---|---|
| SA3 Medium post-trained | 现有推理质量基线 | 与 Small 保持对等，盲测后决定 | 对等候选 | 不把现有听审借给 Medium-base |
| SA3 Medium-base | Medium LoRA 的训练父本 | 训练前不得预定胜者 | 训练前不得预定胜者 | LoRA 必须先过完整本机 preflight |
| SA3 Small-SFX post-trained | SFX-only 推理候选 | 与 Medium 保持对等，盲测后决定 | 与 Medium 保持对等，盲测后决定 | 不把推理质量借给 Small-SFX-base；资源较轻不等于质量较低 |
| SA3 Small-SFX-base | Small LoRA 的训练父本 | 训练前不得预定胜者 | 训练前不得预定胜者 | LoRA 必须先过完整本机 preflight |
| Sony Woosh-Flow public v1.0.0 | 冻结历史 control、`do_not_expand` | 不新生成 | 不新生成 | 不重新 intake；未来新 closure/adapter 另立假设 |
| MOSS-SoundEffect v2 | 历史 `do_not_advance`；双语 full-FT 研究参照 | 不重复同 closure 裸资格 | 只有新 closure 或训练假设才进入 | 全参训练不放在 8 GiB 主线 |
| Stable Audio Open 1.0 | 44.1 kHz stereo 旧架构教育基线 | 技术 probe 只判可运行性；若参与质量淘汰必须走完整固定分母 | 同左 | 只预认 FP16 与 chunked AE；量化/offload 另验 |
| AudioLDM-S-full-v2 | 16 kHz mono 教学基线 | 不预定进入 UI 决赛 | 低成本历史对照 | 8 GiB 仅为待实机 preflight 的推理 probe 候选；全参训练不现实 |
| TangoFlux | 后续偏好学习教材 | 延后 | 延后 | 真实人工 pair 只走 human-pair DPO；CRPO 单列机器研究 |

这张表不是绝对音质排名。不同模型没有覆盖 UI、魔法和 MOSS v2 的统一独立 benchmark；最终顺序只能由本项目同协议盲听决定。

SA3 的 `training_parent_checkpoint` 与 `inference_host_checkpoint` 必须分别冻结。通过第 8.1 节 compatibility preflight 后，Round C 的产品质量比较才使用同一 post-trained host 的 plain 与 `+LoRA`；base plain/base `+LoRA` 只作训练归因诊断。若 adapter 与 post-trained host 不兼容，结果只能绑定 base host，不能声称已改善 post-trained 产品质量。四种身份不得合并为一个“Medium”或“Small”结果。

## 6. 数据计划

### 6.1 数据来源规则

允许进入训练集的音频必须是：

- 用户/项目自录且明确授权训练；
- CC0；
- 或许可文本明确允许当前非商用研究、修改和模型训练。

“暂不考虑商用”只解除商业筛选优先级，不等于任何音频都可用于训练。以下默认只可用于听感参照，不能直接进入训练集：

- 托管生成服务的输出；
- 许可证未说明训练/蒸馏权利的模型输出；
- 商业音效库或程序化设计器的成品输出；
- 来源、作者或变更链不明的音频；
- 当前被人工 reject 的音频作为正向 target。

### 6.2 UI 数据集 v0

先做一个薄切片，不立即覆盖全部 28 槽 Catalog：

- 事件：`select`、`dismiss`、`confirm`、`error`；不得把 `error` 与 `refusal/denied` 合并为一个标签；
- 每事件目标 12–16 个独立录音/设计家族，首轮总计 48–64 个独立家族；衍生文件不能增加独立样本数；
- 时长主体 100–800 ms；
- 每条保存产品语义与可听声学描述两套标签；
- 必须标注 onset 数量、主动作、材料、尾音、空间、可重复频率和禁止误读；
- 同一原录音的裁切、调音、变速、混响或响度衍生物必须落在同一 split。

UI v0 只验证“领域适配是否有学习信号”。达到学习曲线后，再扩为 8–12 个事件；不得一开始用少量样本假装覆盖完整 Catalog。

### 6.3 游戏魔法数据集 v0

先覆盖四个完整多相位 spec cluster，而不是只训练孤立 phase：

- `charge_release_impact`；
- `launch_travel_impact`；
- `activation_sustain_collapse`；
- `summon_materialize_decay`。

每个 cluster 目标 12–24 个独立录音/设计家族，首轮总计 48–96 个独立家族；单独 layer 可以作为辅助训练项，但不能替代完整多相位事件。每条保存：

- phase 起止和顺序；
- energy arc；
- tonal/noise/material 层角色；
- 距离、空间和尾音；
- 是否为完整事件或单独 layer；
- 禁止出现的语音、音乐节拍、第二冲击或不相关环境声。

### 6.4 Split 与 sealed holdout

- 数据按“原始素材库、录制者/设计者、原始录音/设计家族”分组后再切分，不按文件随机切分；
- 每个 UI 事件或魔法 spec cluster 的最低独立家族数为：train 6、validation 2、internal-test 2、sealed holdout 2；比例只作结果描述，不能覆盖这个最低家族门槛；
- 上述 48–64/48–96 预算包含 sealed holdout；未达到每组最低家族数时只能判断 feasibility，不得授予任何 scoped qualification；
- sealed 证据拆成两个相连但不同的合同：`datasetFamilyHoldout` 冻结未进入 train/validation/internal-test 的原始家族；`qualificationSpecHoldout` 由独立保管者为每个事件/cluster 的两个 held-out 家族各建立一个 canonical `SoundDesignSpec`；
- 隐藏映射固定为 `holdoutFamilyId -> SoundDesignSpec SHA -> theme/material/profile SHA -> 三个 provider trial seed`。每域为 `4 events/clusters × 2 families × 3 seeds = 24` 个 paired slots；全部槽都必须使用，不得 reveal 后挑家族或 spec；
- 两个 holdout 合同由独立人工或外部保管者持有。训练前只提交加密归档 SHA、family-manifest commitment SHA、qualification-spec-set commitment SHA 和完整映射 commitment SHA；开发 Agent 不得获得路径、文件名、caption、音频或隐藏 spec；
- 只有在模型、checkpoint、全部训练 run、Prompt compiler、变换、人工 schema、唯一通过谓词、阈值和 gate version 全部冻结后，才允许一次 reveal；
- reveal 后该集合立即失去 holdout 身份。任何 Prompt、checkpoint、训练或阈值修订必须升 gate version，并使用新的 sealed holdout；
- 所有 split manifest、文件 SHA-256、来源、变更链和权利说明 append-only；
- 任一 holdout 泄漏、衍生音频跨 split 或来源不闭合，整次训练结果作废。

样本数量只是启动门槛，不是质量保证。20–50 条可作为 LoRA feasibility 起点，但不能预先写成足以达到高质量。

## 7. 评测设计

### 7.1 冻结基准任务

Round A/B 使用 8 个公开但已冻结的开发 benchmark 任务：

- UI：select、dismiss/exit、confirm、error；
- 魔法：`charge_release_impact`、`launch_travel_impact`、`activation_sustain_collapse`、`summon_materialize_decay`。

每个任务必须先冻结：

- `SfxBriefIntent`；
- `SoundDesignSpec`；
- 期望主题/材料、声源对象、phase 关系和明确禁止误读，使 `themeIdentityClear` 有可判断对象；
- provider-neutral success criteria；
- 目标时长区间；
- 明确的 forbidden content；
- 人工问题和停止规则。

Prompt 是 compiler 输出，不是评测事实源。Provider 不支持某字段时必须记录 ignored/rejected，不能伪装为已控制。

Round C 不复用这 8 个公开 spec 作为资格分母，而是使用第 6.4 节 commitment 中的 8 个隐藏 family-specific spec/域。任务标签可以相同，但 canonical spec、家族、主题/材料组合和 SHA 必须不同，并在 reveal 后全量进入 24 个 paired slots。

### 7.2 三阶段分母

#### Round A：裸模型能力定位

- 首轮最多四个可执行模型；
- A1 在 UI 与魔法两个 scope 内分别计算：每 scope 4 个任务 × 每模型 1 个预先登记 trial seed，只能按机械谓词停止该模型的该 scope，不做跨域淘汰或质量排名。停止条件为 `unresolvedRuntimeOrNoSignalSlots >= 3/4`，或 `systematicWrongClassSlots >= 3/4`；后者只计“完整人审、`decisionConfidence=high`、`qualityTier=reject`、`eventClarity=false` 且 `themeIdentityClear=false`”的槽。缺项不计为错类，但按 unresolved 规则另计；
- A2 对每个 A1 幸存的 `(model, scope)` 对称追加第二个预登记 trial seed；不能因模型在另一个 scope 失败而停止本 scope，也不能只给落后模型补 seed；
- 同一个数字 seed 不代表不同模型获得相同随机样本。manifest 必须把共享 `trialIndex` 映射为各 provider 的预登记有效 seed，公平性来自同预算、全分母和盲化；
- 所有输出均保留并进入匿名包，不做最好样本筛选；
- A2 只按预登记的唯一人工高质量谓词计数；“跨 seed 冲突”机械定义为同一 task 的两个 trial seeds 在 `humanHighQualityPass` 上一真一假。平分或存在这种冲突的模型不能被 Agent 解释淘汰，直接进入 Round B；
- 目的只是排除明显不适配目标域的模型，不授予资格。

#### Round B：目标域稳定性

- 每个 scoped task set 按该 scope 的完整 Round A 分母（4 tasks × A1/A2 两个 seeds = 8 slots）中 `humanHighQualityPass` 总数排序，不是只看 A2。对幸存分数按降序、保留重复值排序，令 `k=min(2, survivor_count)`、`cutoff=sorted_scores[k-1]`；入围集合是“跨 seed 冲突自动入围者”与“score >= cutoff 者”的并集，若无幸存者则进入下面的零分支。实际模型数冻结为 `N_scope`，范围 0–4；平分不由 Agent 裁决；
- 固定分母为 `4 个任务 × 3 个预先冻结 seed × N_scope`，Phase 1 按最坏 `N_scope=4` 冻结预算与 pack schema；`N_scope=0` 时直接形成 `do_not_advance_no_survivor`，Round B 不创建试听包、不补入新模型；
- seed 集在生成前写入 manifest；
- 任一任务 0/3 满足唯一人工高质量谓词，模型在该 scoped task set 停止推进；
- 不允许生成第 4 个 seed 挽救。

`advance_to_adapter` 与训练父本/host 选择不得由 Agent 主观决定：

1. provisional adapter candidate 必须在该 scope 的四个任务中各至少 2/3 `humanHighQualityPass`，总计至少 8/12，并且存在 exact、同家族的 registered `(training_parent_checkpoint, inference_host_checkpoint)` 映射；
2. Phase 6 的 codec 8/8 gate 通过后才成为 trainable candidate；
3. 对任意两个 trainable candidates，A 只有在四个逐任务 pass count 均不低于 B，且 12-slot 总 pass 至少高 3 时才机械地 `dominates(B)`；这个 `+3` 是预登记的 pilot 选择差值，不宣称统计显著性；
4. 只有一个候选 dominates 所有其它候选时，才单独选择它。否则保留全部 nondominated candidates；质量优先时必须为全部并列者申请对称训练预算，预算未获授权就停在 `awaiting_tied_candidate_budget`，不得按显存、速度、模型大小或 Agent 偏好选一个；
5. 无候选满足第 1–2 项时形成 `do_not_advance_no_training_parent`。推理-only challenger 可保留自己的结果，但不能伪装成可训练 parent。

#### Round C：适配前后比较

- 必须分开比较 `base plain/base + adapter`（训练归因）与 `post-trained host plain/post-trained host + adapter`（产品质量）；现有 post-trained 人工证据不能转借给 base；
- 比较包同时隐藏模型、adapter、prompt、seed、路径和机器分数；
- 所有训练 run 预先登记，不能看完 holdout 后挑 checkpoint；
- qualification unit 是 `(scope, config_id, inference_host_id)`。一个配置先运行 training seed A；只有可访问 validation 达到预登记 feasibility 条件时，才以完全相同配置运行 training seed B；该配置的两个 training-seed adapter 全部进入评测，不挑最好者；
- 最多允许两个预登记配置（原配置和一个 amendment 配置），每个配置均遵守双 training-seed 分母；sealed holdout 只在所有配置和 checkpoint 冻结后 reveal 一次，不能用于决定 amendment。多个 config 同时通过时全部作为独立 scoped 结果保留；一过一败时只有通过 config 获得资格，但失败 config 的 adapter、全部 24-slot 结果和负证据仍 append-only 完整保留，不以失败 config 稀释或抬高通过结论，也不得在 reveal 后另选“最佳”config；
- Phase 1 必须冻结 paired win/tie/loss 公式、逐任务 non-regression、aggregate minimum effect 和缺项处理；三 seed 只表示有界 pilot，不得表述为统计稳定率证明。

### 7.3 人工字段

每条至少记录现有六维：

1. `eventClarity`；
2. `causalCoherence`；
3. `themeIdentityClear`；
4. `comfort`；
5. `repetitionSuitable`；
6. `productionUsable`；

并记录：

- `qualityTier = reject | marginal | solid | exceptional`；
- `decisionConfidence = low | medium | high`；
- 原始 notes，不 trim、不改写；
- UI 专项布尔字段：`uiEventLogicClear`、`singleContinuousObject`、`endingBoundaryClear`、`repeatProtocolSuitable`；
- 魔法专项布尔字段：`phaseOrderClear`、`energyArcClear`、`skillIdentityClear`、`terminalTransitionCoherent`。最后一项的问题文本由冻结的 `phaseTopology` 派生：有 impact 时判断 impact/tail，有 sustain/collapse 时判断 collapse/tail，有 summon/materialize 时判断 materialization/decay；不得要求不存在的 impact。

唯一人工高质量谓词必须由 schema 中的原始字段机械派生，Agent 没有解释权：

```text
humanHighQualityPass =
  eventClarity
  && causalCoherence
  && themeIdentityClear
  && comfort
  && repetitionSuitable
  && productionUsable
  && qualityTier in {solid, exceptional}
  && decisionConfidence == high
  && serverDerivedAllRequiredDomainFields == true
```

四个 UI 或四个 task-conditional 魔法字段均为必填 boolean。服务端从这些原始字段和冻结 topology 派生 `serverDerivedAllRequiredDomainFields`；客户端不得提交或覆盖该汇总字段。缺字段、`uncertain`、不可播放或未提交一律不是 pass。`marginal` 即使 `productionUsable=true` 也不能通过。

Round C 每个 training-seed adapter 都使用 `4 tasks × 2 sealed family-specific specs × 3 generation seeds` 的 24 个 paired slots，并必须同时满足：

- 每个 hidden family-specific spec 至少 2/3 `humanHighQualityPass`，即总计至少 16/24；
- 每个 hidden family-specific spec 的 pass 数不低于同一 inference host plain；
- 浏览器中的人工 pair decision 只允许 `blind_left | blind_right | tie | both_reject`，且只依据第 9.2 节的 hash-bound level-matched pair；提交前绝不出现 adapter/plain 身份。`postReviewRevealReceipt` 按 sealed balance map 派生 adapter/plain wins；adapter wins 至少比 plain wins 多 5，`both_reject` 不得算 tie；
- runtime/unplayable unresolved slot 计为 adapter non-pass；若 plain 可播放则同时计为 plain win。`unresolved_level_mismatch` 也计为 adapter non-pass，但不给 adapter 或 plain 分配 pair win；它只影响所在 slot，并通过 2/3、16/24 与 win-margin 公式决定该 qualification unit 是否最终失败；
- 同一 `(scope, config_id, inference_host_id)` 的两个独立 training-seed adapter 都满足以上条件，才称为 replicated learning signal。

这些数字是 Timbre 的有界内部接受政策，不是统计置信度声明。

### 7.4 通过条件

adapter 只能在以下条件同时满足时标记为 scoped `qualified_source_development`：

- 固定分母无运行时失败或未解释缺项；
- 每个隐藏 family-specific spec 至少 2/3 满足唯一 `humanHighQualityPass`；
- UI 的 `repetitionSuitable` 和 `comfort` 不得靠平均值掩盖单任务失败；
- 魔法的 phase/energy 专项不得出现 0/3；
- 同一 qualification unit 的两个 training-seed adapter 都满足上面的机械 paired improvement 公式，且不存在靠响度、峰值或尾音延长造成的假提升；
- sealed holdout 未参与 Prompt、checkpoint 或阈值选择；
- 独立复核确认 package/WAV/model/adapter/dataset/training-run 哈希闭包。

资格不是只绑定事件名。qualification receipt 必须绑定精确 `supported_event_ids/spec_clusters`、实际听过的 benchmark/holdout spec-set SHA、theme/material/profile envelope SHA、Prompt compiler SHA、delivery-transform profile SHA、`gateVersion`、人工 response schema SHA，以及唯一通过谓词/evaluator source SHA；任何未测 spec、主题、材料、profile、compiler、schema 或 evaluator 组合均 fail closed。例如 `ui_core4_v1` 只是可读标签，不能代替这些 hash scope。完整 `ui_system_interaction` 与 `game_magic_skill` 继续保持 unqualified，直到扩展矩阵另行通过。这仍只是源码开发 scoped 资格，不自动进入 production registry。

## 8. 训练与适配路线

### 8.1 第一主线：SA3 base + LoRA

Medium 与 Small 在 UI/魔法上先保持对等候选。Round A/B 和 codec 上限检查完成后，严格按第 7.2 节 dominance 规则得到一个或多个训练父本/host pairs；不能用 Small 资源便宜或 Medium 的通用 benchmark 预定胜者。并列预算未授权时不得开始任何一方训练。

训练前必须先执行 hash-bound `raw -> frozen autoencoder reconstruction` 盲听。若 codec round-trip 已不能保留目标瞬态、材料、phase 或尾音，该 checkpoint 在对应 scope 停止训练；LoRA 不能修复 codec 已丢失的信息。

codec gate 的分母和选择也必须在 Phase 1 冻结：每个 scope 从可访问 validation split 的 4 个任务中各取 2 个独立家族，共 8 个 source/reconstruction pair；selection algorithm 与 manifest SHA 在播放前提交，不能听后换样。人工只填写 `sourceIdentityPreserved`、`temporalEnvelopePreserved`、`materialOrPhasePreserved`、`noNewArtifact`、`comfort`、tier、confidence；前五项全为 true、tier 为 solid/exceptional、confidence 为 high 才是 codec pass。8/8 均通过才允许该 checkpoint/scope 进入 LoRA；这是 codec 上限门，不是 adapter 资格，也不得使用 sealed holdout。

每个实验必须明确区分：

- `training_parent_checkpoint`：`medium-base` 或 `small-sfx-base`；
- `inference_host_checkpoint`：对应 base 或 post-trained checkpoint；
- `adapter_checkpoint`；
- `plain_host` 与 `host_plus_adapter`。

base 上训练的 adapter 在进入 post-trained host 比较前必须通过独立 compatibility preflight：冻结 base/host 的 exact target-module names、parameter/tensor shapes、dtype、adapter scale 与 load recipe；state-dict 映射不得有未声明的 missing/unexpected trainable keys；base 与 post-trained host 分别完成 load 和固定 smoke inference。任一检查失败时，不得强制构造 `post-trained + adapter`，该 qualification unit 只能停在明确标注的 base host，或另立“在 post-trained parent 上训练”的新假设；两者证据不得合并。

每个训练 run 必须冻结：

- training parent、inference host、model/config/codec/text-encoder revision 与 SHA-256；
- dataset manifest SHA、split SHA、caption compiler SHA；
- trainer 源码 revision、dirty patch SHA、完整 argv 与 canonical config SHA；
- Python lock/SBOM、Torch/CUDA/driver/cuDNN/Flash-Attention/Triton identity；
- hardware/preflight receipt SHA：Windows build、Python executable identity、GPU exact identity、物理 RAM、Windows commit/limit、pagefile、各卷余量、后台 GPU 进程和影响训练的环境变量 allowlist/snapshot；
- LoRA method、rank、alpha、dropout、target modules；
- optimizer、learning rate、scheduler、batch/accumulation、precision；
- 全部 RNG、dataloader order、worker 数、确定性开关与已知非确定性；
- 解码、重采样、声道、crop/window/duration、padding、augmentation 与 caption dropout policy；
- 预编码实现/config 与每个 latent SHA；
- step/epoch budget、validation cadence、early-stop rule；
- checkpoint step 与只能读取 validation 的选择规则；
- resume 时 optimizer、scheduler、RNG 与 sampler position 语义；若只恢复 adapter 权重，必须记为新 run，而不是精确续训；
- adapter bytes/SHA-256、完整 trainer state、训练日志和 failure receipt。

8 GiB VRAM/约 16 GiB RAM 只表示可做 preflight 的目标，不等于训练一定可运行。每条路线在训练前必须依次通过：

1. 记录物理内存、Windows commit/limit、pagefile、各卷磁盘余量、空闲显存和后台 GPU 进程；
2. 构造模型并注入 adapter；
3. 完成一次 forward/backward/optimizer step；
4. checkpoint save/load；
5. 20–50 step short soak；
6. 单独测试 validation/demo 路径的峰值资源；
7. 在 Windows 默认从 `num_workers=0/1` 起步，使用该 scope 的短训练窗口，不继承上游 380 秒默认；
8. 优先预编码 latent，并验证 latent cache hash closure。

官方显存数字只作估算。当前上游没有经本项目验证的 gradient-checkpoint/offload LoRA CLI；不得把它写成现成降级项。若显存、RAM commit 或磁盘不足，必须阻断且不自动改 pagefile。后续只允许在新实验 ID 下选择：已经实测支持的 batch/precision/window/worker/预编码组合，或生成离线大显存训练任务包。

Phase 0 还必须为每条路线冻结空间和时间预算：

```text
base pack + isolated runtime + raw corpus + latent cache + adapter bases
+ all checkpoints/logs/demos + atomic-write duplicate space
+ evaluation outputs + pagefile reserve + 20% free-space margin
```

同时冻结配置数、training seeds、最大 steps、checkpoint 数、单 run wall-time 和总 GPU-hours；分别检查模型卷、输出卷与系统/pagefile 卷。

不得静默换成低质量模型后仍沿用同一实验名称。

### 8.2 第二主线：推理 challenger

- Woosh-Flow public v1.0.0 只作为冻结历史 control，不重新 intake、不新生成；未来 runtime-relevant closure 实质变化或领域 adapter 才另立 challenger。
- Stable Audio Open 1.0 和 AudioLDM-S-full-v2 可以各做一次固定技术 probe，只判断依赖、内存、格式和非静音，不产生质量 disposition。若任何一个模型要凭人耳结果淘汰、晋级或与主线比较，就必须和其它候选一样进入完整 A1/A2/Round B 固定分母，不能用单事件/单 seed probe 作质量结论。
- SAO 1.0 只预认 FP16 与 chunked autoencoder 路线；量化、整体 offload 或 8 GiB 可用性都属于待实机验证实验，失败即可跳过教育基线。
- MOSS v2 只有在 runtime-relevant closure 实质改变或“领域 full fine-tune”被单独授权时进入；不重复历史裸模型听审。

### 8.3 后续主线：真实偏好学习

只有在积累足够的、hash-bound、同任务 chosen/rejected 人工 pair 后，才研究 human-pair DPO 或自建 reranker。TangoFlux 的 CRPO 使用机器排序合成偏好，只能作为独立机器研究支线，不能授予人耳质量资格。禁止：

- 用机器分数伪造 chosen/rejected；
- 把不同 Prompt、不同事件或不同响度的样本当同一偏好 pair；
- 用开发 Agent 的判断替代用户标签；
- 为满足训练数量复制或改写人工结论。

## 9. 软件接入设计

### 9.1 ModelPack 与 capability

每个底模和 adapter 独立登记。adapter 必须是不可变的 AdapterPack/ModelPack，继承现有 pack manifest、signature/trust/catalog pin、declared file set、SBOM、许可和 compatibility 检查，并完整绑定 exact base pack、inference host、runtime protocol 与全部文件 bytes/SHA；不能是路径旁边一个未登记的 LoRA 文件：

- `pack_id`、version、engine、model revision；
- runtime binding 和 worker protocol；
- model/config/text encoder bytes/SHA-256；
- adapter ID/bytes/SHA-256；
- dataset/training-run provenance refs；
- scoped capability claim：精确 `supported_event_ids/spec_clusters`、spec-set/theme/material/profile/compiler/transform SHA；
- `productionReachable=false` 与 `productionReady=false` 在本计划所有 schema 中均为 `const false`，且不提供晋级 command。

ModelPack/AdapterPack 只能声明 capability claim，绝不能自报 `qualified_source_development`。权威 status 由外部不可变 qualification receipt 派生；应用必须实读并重哈希 receipt、human-response、reveal receipt 和全部 scope SHA 后，才显示具体状态、支持项和失败原因。同一 base 的两个 adapter 不得共享模糊的 `soundEffectsReady=true`。admission 与 worker 每 Job 同时重验 base、adapter 和 qualification receipt；portable 永不读取仓库 cache，任何缺失都不得 silent fallback。

未来 production 晋级必须另立授权批次，审查 checked-in exact production registry revision、model/adapter/runtime/artifact SHA、许可与 trust pin；一次人工提交不能翻转 production 布尔值。非商用或权利未闭合的 pack 即使人耳喜欢也不能晋级。

模型库存、绝对路径、dataset、训练状态和 qualification 只存在 runtime/evidence registry，不进入 ProjectDocument。只有全六维和 scoped 字段人工通过后，ProjectDocument 才可接收 asset SHA 与不可变 detached model-generated lineage；managed ProjectAsset 与 lineage 必须复用 Batch 57 的同一 CAS revision 原子提交。每次加载都重验 asset/media/review/lineage SHA，失败时保留上一有效 snapshot，不产生半写入状态。该 reviewed asset 仍固定 `productionReady=false`。必须增加 restart/tamper/split-brain 负例。

### 9.2 Worker 请求与输出身份

请求必须绑定：

- normalized SoundDesignSpec SHA；
- DomainPlan/compiler/profile SHA；
- model/adapter/runtime identity；
- seed、duration、sampler 和完整隐藏默认值；
- request fingerprint、attempt ID 和固定分母位置。

输出分别保存：

- 模型原生采样率/声道的 raw；
- 确定性重采样后的 48 kHz delivery input；
- 透明后处理后的 final；
- 每一阶段的 bytes/SHA-256、帧数、格式与变换审计。

不能把 48 kHz delivery 文件称为模型原生输出，也不能用母带制造事件结构。

主质量听审的唯一对象固定为 `auditionArtifactStage=delivery_final`，并在 public envelope 绑定 `servedWavSha256`、transform manifest/version/SHA。主比较的 base/adapter 必须使用完全相同的冻结变换，仅允许确定性重采样、固定声道映射、DC/边界安全处理和 attenuation-only peak cap；禁止增益放大、响度归一化、自适应 EQ、压缩、瞬态塑形、重新定位/裁选起音、延长或合成尾音。若要评 raw，必须建立独立诊断包与独立人工响应，不能与 final 的结论混用。

个体 `humanHighQualityPass` 评价未经 level matching 的 `delivery_final`，保留模型真实电平。为了避免 paired win 被“更响”暗中决定，pair decision 另使用 hash-bound `levelMatchedPair`：Phase 1 冻结适合短事件的 full-event gated RMS/peak 算法与版本，只衰减较响成员，使能量差进入 ±0.5 dB 容限，不放大较弱成员；每条实际 attenuation dB、前后指标和 WAV SHA 写入 transform receipt。若所需衰减超过 6 dB、任一成员低于冻结可听下限或仍超容限，该 pair 记为 `unresolved_level_mismatch`，adapter 不得取得 win。level-matched 文件只决定 pair preference，不能替代个体质量结论或进入产品资产。

### 9.3 候选与重试

- 每次实验在生成前写 attempt ledger；
- ledger 是 write-ahead 状态机：worker 发起首次 inference 调用前，服务端必须先原子持久化并 `fsync` `inference_started`；崩溃后状态未知一律按已开始处理，不能重试；
- 输出目录必须 write-once，已存在即 fail；
- retry 创建新 attempt，不覆盖旧目录；
- runtime failure 与质量失败分开统计；
- 不可播放的 runtime failure 在 control ledger 中保留原固定槽并计为 non-pass，不能出现在 listener envelope，也不能被新 seed/候选替换；
- 只有白名单内、发生在首次模型 inference 调用之前的基础设施失败，且 request/runtime closure 完全不变，才允许以新 attempt ID 重跑同一预登记 seed；全部失败 receipt 仍保留；
- 一旦 inference 已开始、产生任何音频 bytes，或修复改变 driver/runtime/config 等 runtime-relevant closure，该槽永久 non-pass，不得用同 seed 重采样。若确需改变 closure，必须创建新 benchmark/run ID，并对所有模型按完整对称分母重启；
- 产品请求的候选预算由已验证 domain profile 决定，Agent/用户 Prompt 不直接传 seed 数量；
- provider 不合格时 fail closed，不静默换 provider。

### 9.4 人工听审链

评审合同使用无环、只向后的证据 DAG：

1. 先生成 `reviewSessionId` 与 `benchmarkManifestSha256`；
2. `publicListenerEnvelope` 绑定 session、benchmark、blind ID、冻结任务/目标材料与 success criteria、播放协议、`auditionArtifactStage` 和精确 `servedWavSha256`；
3. `sealedPreReviewControl` 只绑定同一 session/benchmark、model/base/adapter/runtime/dataset/training run、Prompt、seed、机器 receipt、raw/final WAV、固定顺序和分母；它不绑定 outer package，也绝不包含尚不存在的人工字段；
4. 分别计算 public/control canonical SHA 后，`outerReviewPackage` 单向绑定 session、benchmark、public SHA 和 sealed-control commitment SHA，再计算 outer package SHA；浏览器永远拿不到 control 内容；
5. `humanResponse` 绑定 outer package SHA、public SHA、sealed-control commitment、每条 served WAV SHA；每个 pair 还绑定 blind pair ID、`blind_left|blind_right|tie|both_reject` 选择和 level-match transform receipt SHA；同时保存 reviewer/time/review ID、原始六维与 scoped 字段、tier、confidence 和原始 notes；
6. 提交成功后才生成 `postReviewRevealReceipt`，绑定 outer package SHA、human-response bytes/SHA、揭示后的 control bytes/SHA，并验证它等于预提交 commitment。任一旧层都不可重写。

文件名、URL、JSON、网络响应和页面源码都不得泄露 provider/model/adapter/seed；顺序使用预提交、确定性的 balance/randomization plan，不共享固定模型顺序；人工提交完成后才揭盲。

`reviewer.kind=human` 只是 schema 字段，不单独充当人类证明。提交能力不得暴露给 MCP、worker 或 Agent API；本地人工页面由服务端签发一次性 review-session nonce，不提供默认答案或 JSON 导入，要求显式 human attestation，并记录提交入口。流程明确禁止 Agent 操作该页面或代提交。保存链必须 strict UTF-8、拒绝重复键、write-once、原子落盘；服务启动和提交前重验 artifacts，试听只服务已缓存且验过 hash 的音频。

播放协议也是证据：UI 先单次播放，再按 `max(audioDuration + 200 ms, 700 ms)` 的 onset 间隔播放 8 次；魔法先单次播放，再按 `max(audioDuration + 500 ms, 2500 ms)` 的 onset 间隔播放 3 次。资格所需的是恰好一轮必需重复序列；额外最多两轮只作诊断，不改变已提交槽。页面用 AudioContext 记录每次实际 onset 时间，并按 Phase 1 冻结的容差由服务端验证，而不是只存 UI boolean。页面使用固定数字增益和静音间隔；未完成单次模式和一轮必需重复模式时不能提交 `repetitionSuitable=true`。

## 10. 分阶段实施

### Phase 0：事实冻结与资格矩阵

产物：

- exact 本地模型/runtime inventory；
- 历史人工结论到模型/domain/scenario 的状态矩阵；
- 新候选下载清单、预估 bytes、runtime、硬件和许可证脚注；
- `same_bytes_do_not_requalify` 清单。
- 本机 physical RAM/commit/pagefile/GPU/三类磁盘卷的训练 preflight 与每条路线的 bytes、wall-time、GPU-hours 预算；
- Woosh-Flow v1.0.0、MOSS 旧 closure、Batch 71/72 的冻结状态映射。

出口条件：不运行模型也能回答“为什么测这个模型、解决哪个新问题、哪些历史失败仍有效”。

### Phase 1：模型无关基准与合同

产物：

- 两个 DomainPlan strict schema；
- 8 个冻结 benchmark SoundDesignSpec；
- provider capability/Prompt compiler projection；
- attempt ledger、result、training-run、adapter manifest schema；
- 唯一 `humanHighQualityPass`、A1 每 scope 的 `3/4` 机械停止谓词、Round B 的动态 `N_scope`、`advance_to_adapter` 的 2/3/8-of-12 与 `dominates(+3)`/并列预算规则、Round C 的 24-slot paired formula和 runtime-failure 分母规则；
- codec gate 的 8-pair selection algorithm、人工谓词和 manifest；
- `datasetFamilyHoldout`、`qualificationSpecHoldout`、family→spec→seed 全量映射、commitment/reveal/retire 合同；
- 无环的 public/pre-review-control/outer-package/human-response/post-review-reveal DAG；
- delivery-final 与 paired level-match 算法、容限、receipt、播放协议和 blind package builder。

出口条件：所有生成尚未执行时，公开与 sealed 分母、顺序、provider-specific seed mapping、唯一通过谓词、停止规则、codec gate、level-match、sealing 生命周期、证据 DAG 和人工问题已闭合。

### Phase 2：现有资产裸模型基线

只使用已存在且验证通过的本地资产：

- 只读重用 SA3 Medium 的适用历史产物与人耳结论，不重跑、不复写、不外推到新 checkpoint；
- 只读确认 Small-SFX 是否具备可执行、可训练的 exact base/post-trained 资产；
- 为后续 native raw 与 48 kHz delivery 双身份链生成合同与缺口报告，不在本阶段生成新声音。

出口条件：现有模型的真实能力和缺口可复现；没有新下载、隐藏 retry 或 production promotion。

### Phase 3：新模型 intake（需用户单独授权）

按 Round A 所需最小集合逐个 intake，不一次下载全部候选：

1. 先补经 Phase 2 证明会进入 codec/LoRA preflight 的 SA3 base 或 post-trained 资产；
2. Woosh-Flow public v1.0.0 不在 intake 清单；
3. SAO 1.0 与 AudioLDM-S 仅在技术教育基线确实会改变工程决策时 intake；技术 probe 不产生质量结论，若要参与质量筛选则预算和执行完整 A1/A2/Round B；
4. MOSS 同 runtime-relevant closure 不重下；实质新 closure/full-FT 假设另立计划。

每个 intake 先完成 revision、bytes、SHA-256、SBOM、runtime 和离线 smoke，再允许生成 benchmark。

### Phase 4：Round A/B 裸模型盲测

按第 7 节固定分母执行。每个域结束后必须形成：

- `provisional_adapter_candidate`；
- `inference_challenger_only`；
- `educational_baseline`；
- 或 `do_not_advance`。

不得因某模型通用 benchmark 高而跳过本项目盲听。

### Phase 5：领域数据 v0

- 建立来源、权利、caption、phase、split 与 sealed holdout 工具；
- 先完成 UI 48–64 个、魔法 48–96 个独立家族的 feasibility corpus，并满足每任务各 split 最低家族数；
- 做重复/近重复、衍生家族跨 split 和 caption 泄漏检查；
- 由人工抽查标签，不由 Agent 独自批准整个数据集。

出口条件：训练/验证/holdout 身份闭合，且不含来源不清或禁止训练素材。

### Phase 6：LoRA pilot 与 Round C

- 先按 8-pair 固定分母完成人工 autoencoder reconstruction 上限盲听；
- 通过 RAM/commit/pagefile/GPU/磁盘、单 step、save/load 和 short-soak 训练 preflight；
- 对每个按 dominance 规则获授权的 parent/host family，每个 scoped task set 最多两个预登记配置；每个 `(scope, parent_host_family, config_id)` 先 seed A feasibility、再 seed B replication；并列 family 必须使用对称配置/seed/预算，不足则不训练；
- codec gate 与 dominance/budget 结算后，才从 provisional 状态派生 `advance_to_adapter | awaiting_tied_candidate_budget | do_not_advance_no_training_parent`；
- 通过 exact module/shape/state-dict/load compatibility 后，分开做 base plain/base+adapter 归因与 post-trained host plain/host+adapter 质量盲测；
- 所有 config/checkpoint 冻结后一次 reveal qualification spec set；每个 training-seed adapter 全量执行 `4 × 2 × 3 = 24` 个 sealed paired slots；
- 失败时结论必须落在数据、模型容量、训练配置或目标定义之一，不能归因为“Prompt 还不够漂亮”。

出口条件：同一 `(scope, config_id, inference_host_id)` 的两个 training-seed adapter 都达到第 7.4 节，外部 qualification receipt 才允许派生 scoped `qualified_source_development`；否则冻结 adapter 和完整失败分母。

### Phase 7：Timbre source-development 接入

- verified ModelPack + adapter capability；
- Rust application admission、worker 每 Job 重验 pack、adapter 与外部 qualification receipt；
- IPC/MCP/desktop 只暴露模型无关声音设计字段；
- scoped readiness、`supported_event_ids/spec_clusters` 和 unqualified 原因可见；
- 输出、ledger、qualification/reveal receipt、盲听记录闭合；managed ProjectAsset 与 detached lineage 在同一 CAS revision 原子提交；
- `productionReachable=false`、`productionReady=false` 均为不可翻转常量，且没有 promotion command。

### Phase 8：扩数据与偏好学习（后续）

只有 Phase 6 证明 adapter 有学习信号后才扩充事件、主题和 preference learning。否则停止扩数据，重新评估底模或任务定义。

## 11. 测试与验收

每一实现批次至少覆盖：

- strict schema/Ajv/Rust/Python round-trip；
- unknown field、重复键、非有限值、非法 UTF-8、时间戳、token；
- ModelPack 路径逃逸、symlink/junction、hash 漂移和 TOCTOU；
- dataset duplicate/source-family split leakage；
- adapter/model/request/output rebinding；
- training parent/inference host/adapter 2×2 identity rebinding；
- base/post-trained exact target-module、shape、state-dict、scale/load recipe compatibility 负例；
- output-exists、并发提交、write-once、磁盘失败和原子提交；
- 固定分母完整性、seed 顺序、无隐藏 retry；
- A1 每 scope `3/4` 机械停止、跨 scope 不连坐、A1/A2 对称 seed 追加、跨-seed conflict 真/假定义、Round B `N_scope=0..4` 与零幸存停止、runtime failure 固定槽和 no-replacement；
- adapter provisional 2/3/8-of-12、codec 8/8、dominance `+3`、nondominated 全保留与预算不足 fail-closed；
- inference 已开始/已有音频后拒绝 retry，runtime closure 变化强制新 benchmark 全量重启；
- write-ahead `inference_started` 原子落盘、fsync、调用前/调用后 crash-window 与 unknown-state non-retryable；
- raw/native、resampled、mastered 的格式/帧数/SHA 闭包；
- autoencoder reconstruction 的 source/reconstruction 精确绑定；
- codec 8-pair selection、人工 predicate、8/8 gate 与禁止使用 sealed holdout；
- public envelope 不含 model/adapter/prompt/seed/path/机器分数，文件名/URL/HTTP/page source 不泄密；
- dataset/qualification 两类 holdout commitment、family→spec→seed 映射、24-slot 全量使用、一次 reveal、retire 与新 gate version；
- review DAG 无哈希环、pre-review control 无人工字段、post-review reveal receipt 不可重写旧层；
- blind pair 只提交 left/right，adapter/plain 映射只能在揭盲 receipt 中派生；
- `reviewer.kind=human`、一次 nonce、human attestation、无默认/导入、Agent/worker/MCP 无提交能力；
- UI/魔法单次与恰好一轮必需重复协议、AudioContext onset 记录与服务端容差验证；
- delivery-final 个体结论、level-matched pair、±0.5 dB/6 dB 规则和实际 attenuation receipt；
- `productionReachable=false`/`productionReady=false` 为 const 且不存在 promotion command；
- ProjectDocument 不含模型库存、绝对路径、dataset 或 qualification；managed asset/lineage 同一 CAS revision，加载时全链重验且失败保留上一 snapshot；
- ModelPack 不能自报 qualification，未实读/重哈希外部 receipt 时 capability claim 不生效；
- qualification receipt 对未听过的 spec/theme/material/profile/compiler/transform 组合 fail closed；
- machine pass 不会自动写 human pass 或 production qualification；
- 旧人工 reject 仍能阻断同 bytes/scenario 的静默重资格；
- 无模型启动、music/SFX 能力隔离和 portable 不读 repository cache。

实现结束时按变更范围执行 focused tests，并最终运行：

```powershell
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test --workspace --locked --offline
npm.cmd run check:workspace
npm.cmd test
python -m compileall -q tools workers
git diff --check
```

真实 GPU、长时间训练和人工听审必须单独记录，不能由普通单元测试结果代替。

## 12. 停止规则

- Round A A1 只能在各 scope 内因 `unresolvedRuntimeOrNoSignalSlots >= 3/4` 或 `systematicWrongClassSlots >= 3/4` 停止该 scope，且后者严格使用第 7.2 节字段；一个 scope 的失败不得淘汰另一个 scope，单 seed 其它听感不能负责排名淘汰。
- Round B 任一任务 0/3 `humanHighQualityPass`：该模型该 scoped task set 停止，不追加 seed。
- adapter 没有在全部 24 个 sealed holdout slots 上满足第 7.3 节 paired improvement 公式：不接入产品，即使训练 loss 更低。
- 提升只来自响度、尾音延长或后处理：判为无学习增益。单个 `unresolved_level_mismatch` 按第 7.3 节只影响所在 slot；只有它使 2/3、16/24 或 win-margin 机械门槛失败时，才阻断整个 qualification unit。
- UI 事件逻辑仍靠人工解释而非直接可听：不授予对应 spec-set/theme/material/profile hash scope 的资格。
- 同一训练假设的两个预登记配置均失败：回到数据/模型选择，不开启第三个配置。
- sealed holdout reveal 后不得再修 Prompt、checkpoint、训练配置或阈值；任何修订必须新 gate version + 新 holdout。
- 发现训练权利、split 泄漏、hash 漂移或分母缺失：整次 run 作废。
- 用户 high-confidence reject 永远优先于机器通过，并进入回归集。

## 13. 批次建议与依赖

| 批次 | 内容 | 写模型/音频 | 需要用户授权 |
|---|---|---:|---:|
| A | 本地 inventory、历史资格矩阵、benchmark/schema 草案 | 否 | 否 |
| B | attempt/result/adapter/training/review 合同与测试 | 否 | 否 |
| C | 现有 SA3 Medium/Small 只读资格和 Round A 准备 | 否 | 否 |
| D | 新模型 intake | 是 | 是：下载/条款/目标路径 |
| E | Round A/B 真实生成与盲听 | 是 | 是：GPU 运行和人工提交 |
| F | UI/魔法数据 v0 intake | 是 | 是：数据来源/训练用途 |
| G | 获 dominance/并列规则保留的 LoRA pilot(s) | 是 | 是：对称训练预算/可能的大显存环境 |
| H | Round C 与 source-development 集成 | 是 | 是：人工结论；集成另行开发授权 |

批次 A–C 只能准备和验证，不得借机下载、训练或生成新候选。

## 14. 当前推荐的第一步

先实施批次 A，而不是立刻下载 AudioLDM-S 或 SAO 1.0：

1. 盘点 SA3 Medium、Small-SFX/base 的 exact 本地资产和可训练性；
2. 把历史 MOSS/Woosh/SA3 人工结论映射到“模型 × 目标域 × 场景 × checkpoint SHA”；
3. 固定 8 个 benchmark SoundDesignSpec、主题/材料目标、A1/A2/Round B 分母和 provider-specific seed mapping；
4. 生成最小下载决策：只补会进入 Round A 或 LoRA 主线的缺失资产；
5. 再请用户一次性授权具体模型、bytes 预算、下载位置和训练范围。

这样可以避免再次花数十 GiB 下载一个“理论上不错、但目标域已知不适合或根本不会进入训练”的模型。

## 15. 完成定义

本计划允许两个诚实终态：

- `completed_with_scoped_qualification`：至少一个 scoped adapter 达到全部门槛；
- `completed_negative_result`：所有预登记假设均被证伪，完整分母和根因已冻结，没有降低质量线。

无论哪种终态，都必须满足：

- UI 与游戏魔法各有一个 exact、hash-bound 的 scoped adapter 结论或明确的 `do_not_advance`；
- 所有裸模型和 adapter 的固定分母均完整保留；
- 只有 `completed_with_scoped_qualification` 才要求同一 qualification unit 的两个 training-seed adapter 在一次性 sealed 24-slot holdout 上满足唯一谓词和 paired improvement；
- ModelPack、runtime、dataset、training run、adapter、request、raw/final WAV、外部 qualification receipt 与无环人工 review DAG 全链可重建；
- 软件只暴露模型无关意图，不再依赖 Agent 临场 Prompt 设计；
- production registry 没有被自动修改，最终生产晋级仍需独立人工授权。

没有任何 adapter 达标时只能使用 `completed_negative_result`；不得用降低质量门槛制造成功。

## 16. 独立审查记录

本计划由三个独立子 agent 分别按“事实证据”“训练可执行性”“评测与软件集成”审查，主 Agent 不把初稿视为默认正确：

- 第一轮：三条审查均判定“方向基本正确但需修订”，拦截了重复复活相同 Woosh 权重、单 seed 排名、SA3 base/post-trained 混同、过宽 domain qualification、训练资源与复现字段不足，以及 sealed holdout/production 边界不闭合等问题；
- 第二轮：继续发现 Round B 分母冲突、review package 哈希环、pre-review control 绑定未来人工字段、holdout 未进入 Round C、base→post-trained adapter 缺少 compatibility gate、qualification 自报和 retry 重采样窗口等执行阻断；
- 第三轮：在动态 `N_scope`、每 scope A1、24-slot sealed Round C、无环 review DAG、外部 qualification receipt、write-ahead retry、level-matched blind pair、parent/host dominance 与并列预算 fail-closed 全部写入后，三条审查均给出 `P0=0、P1=0` 和“可执行”；
- 终审后唯一剩余的非阻断命名建议也已处理：Phase 4 只产生 `provisional_adapter_candidate`，Phase 6 完成 codec/dominance/budget 结算后才派生正式推进状态。

该审查结论只批准计划结构和批次 A–C 的准备性开发，不授权下载模型、接受 gated 条款、生成音频、训练权重、提交人工评审或修改 production registry。
