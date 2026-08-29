# Batch 80：模型音效 Phase A 事实冻结实施报告

日期：2026-08-25

## 当前结论

`MODEL-GENERATED-SFX-QUALITY-ADAPTATION-DEVELOPMENT-PLAN-v1` 的表中 Batch A 已完成。本批只做：

1. exact 本地模型/runtime inventory；
2. 历史人工结论到 model closure / domain / scenario 的只读矩阵；
3. `same_bytes_do_not_requalify` 清单；
4. UI 与游戏魔法两个 DomainPlan strict schema；
5. 8 个 provider-neutral Round A/B benchmark 设计事实及 strict schema；
6. 下载决策草案。

本批没有下载模型、接受条款、运行模型、生成音频、训练、修改生产注册表或授予任何资格。事实 dossier 中的计数为：

- `downloadCount=0`；
- `modelInvocationCount=0`；
- `generatedAudioCount=0`；
- `trainingRunCount=0`；
- `productionMutationCount=0`。

实际编号采用 Batch 80，而不是文档序列中的 Batch 73，因为 `outputs/sfx-batch73` 至
`outputs/sfx-batch79` 已被近期 SA3 Medium 单次 Prompt 实验占用。逻辑阶段仍为计划表中的 `A`。

## 本地 inventory

### 现有核心权重已核验；完整 runtime 闭包未机械证明

| 资产 | revision | model bytes | 独立复算 model SHA-256 | 状态 |
|---|---|---:|---|---|
| SA3 Medium post-trained | `27b5a21b791b1b033d193a9e1e3ce78493f102f9` | 9,222,116,660 | `48d9c65e290e7bcd5194e0633bfc2424a59ee9683f5c2d58762d997b7d8ce0b5` | D 盘可运行；`core_weights_only` / `closureComplete=false`；`available_unapproved` |
| SA3 Small-SFX post-trained | `ae12755283df9d62ca39a9b050a39a0b607b8c20` | 2,270,384,940 | `ed9cf1b6172f1a8c2921a9560c21109ff3239524563ced9dce6dcdef41e2f515` | D 盘可运行；`core_weights_only` / `closureComplete=false`；legacy source-development only，整体 `do_not_advance` |
| 共用 T5Gemma | — | 1,183,022,944 | `9b05ea5a4f211d023832f706fb2c0e83e4fc721b6da35ab69ceb0b55eb7800d3` | 与两模型的冻结身份一致 |

当前 Codex C 盘 worktree 没有 `offline-cache`。上述资产在 D 主工作区 staging；model/T5 的
bytes 与 SHA 已独立复算，已有生成证据也绑定相同 identity，但现有 receipt/manifest 没有逐件枚举
完整可运行目录，所以 dossier 不再把它们写成完整 runtime closure。MOSS、Woosh Flow/DFlow、
TangoFlux 的历史 manifest 则分别逐件承载 4/6/6/10 个 runtime artifacts；dossier 保存 manifest
raw SHA、JSON Pointer 与逐件 bytes/SHA，可机械复核其历史 closure。

portable
`modelpacks`、`TIMBRE_MODEL_PACK_DIRECTORY` 与批准 manifest 都不存在，因此不能把“磁盘上有权重”写成产品 ModelPack 准入。

### 当前 runtime 与训练阻断

现有 SA3 runtime revision 为 `9ae61a0ae72fb22c80caf00378c61882fff25921`，Python `3.11.15`、
Torch/Torchaudio `2.7.1+cu128`，CUDA 可用。它是已验证的推理环境，不是训练就绪环境：

- `medium-base` 与 `small-sfx-base` 均缺失，没有可绑定的 revision/SHA；
- LoRA extra 所需 `pytorch_lightning`、`dill` 缺失；
- forward/backward/save/load 与短 soak preflight 未运行；
- post-trained checkpoint 只能作为 inference host，不能冒充 training parent。

所以当前训练状态严格为
`blocked_missing_base_checkpoint + blocked_missing_lora_dependencies + preflight_not_run`。
16 GiB RAM、RTX 3060 Ti 8 GiB、pagefile 和磁盘余量只是 2026-08-25 的硬件快照，不授予训练可行性。

### 缺失或已删除

- MOSS v2 的可运行权重已删除，但 C 盘 Hugging Face cache 仍留有一个 40-byte revision ref，因此精确状态为 `incomplete_ref_only`，不是 `removed`；Woosh Flow/DFlow、TangoFlux 的模型/runtime 已删除。四者历史 closure 与人耳证据均保留。
- Stable Audio Open 1.0、`cvssp/audioldm-s-full-v2` 没有本地完整权重、closure、生成包或人耳响应。
- SA3 两个 base checkpoint 都没有本地资产。

## 历史资格矩阵

完整逐场景行在
`outputs/sfx-batch80/model-generated-sfx-phase-a-v1/phase-a-dossier.json`。关键结论如下：

| closure / 批次 | 人工事实 | 当前解释 |
|---|---|---|
| Small-SFX post-trained / Batch 6B | 报告记载 6/48 可用；UI、impact、foley、ambience 全部 `do_not_advance` | 当前 worktree 缺实际 response bytes，只能记 `human_reject_report_attested`，不能声称重新严格解码 |
| Small-SFX / Batch 6C | 180 条自动搜索、0 人工 | `technical_only`，不能授予任何类别资格 |
| Medium post-trained / Batch 20 | 陶瓷杯 0/2；电弧 1/2；松林风 2/2；铝罐 2/2 | 全部是旧 schema 的精确场景事实；整模型仍 `available_unapproved`，不得转给 Medium-base |
| MOSS v2 / Batch 12 | magic/UI/ambience 共 6 个场景 0/6 可用 | 裸 closure `do_not_advance` |
| Woosh DFlow / Batch 11/12/13 | Batch 11 为 magic 2/4、UI 1/4、声景 3/4；Batch 12/13 对复用子集为 1/2、0/2、2/2 | 三个包复用了相同 6 条 WAV；逐 WAV 复算确认其中 5 条至少一个共同人工字段冲突，只有 warning 四字段稳定；冲突字节禁止进入 calibration、preference pair 或训练标签 |
| Woosh Flow / Batch 13 | Flow 2/6，未优于 DFlow 3/6 | public v1.0.0 冻结为历史 control，`do_not_expand` |
| TangoFlux / Batch 18 | 严格拟音旧合同原始 usable 为 1/6，但该条经报告解释为 off-target source layer，归一化 direct usable 为 0/6；category probe 已拆为脚步、木柴燃烧、奥术三行，三组 direct usable 均为 0/2 | 不是稳定 finished-effect generator；真实人工 pair 未来只能另立训练假设 |
| Batch 71 deterministic root | 六维 `F/T/F/F/F/F`、tier `reject`、confidence `high` | 永久负向回归，不是模型正样本 |
| Batch 72 deterministic comparison | 三条 machine pass，但 `human-response.json` 缺失 | `unadjudicated`，不得作 calibration、训练标签或人耳通过 |
| Batch 73–79 Medium Prompt 实验 | Phase A 观察时七个目录均无 `human-response.json`；request/result/mastering、raw/mastered WAV 及当时存在的试听页/manifest/PCM16 均逐文件绑定 raw SHA | 用户对话反馈是真实背景，但没有严格响应；Agent 不补填六维或 tier，旧 bytes 保持 `unadjudicated` |

所有实际存在的 Batch 11/12/13/18/20/71 response 都以相对路径和 raw SHA 绑定并在测试中重新读取；缺失 response 不再用一个孤立 hash 冒充可复核证据。每行同时保存原始 `usableCount`、其 `usableCountBasis` 与归一化 `normalizedDirectUsableCount`：归一化为 0 / 部分 / 全部时，人工状态分别机械对应 reject / `human_legacy_mixed` / `human_legacy_pass`；technical 与 unadjudicated 保持 null。所有旧 pass/mixed 行的 `currentHighQualityPass` 都保持 false：旧合同没有同时保存本计划要求的六维、tier、confidence、专项字段和重复播放证据。

## same-bytes 规则

本批冻结了八组不可静默重测/改写的证据：Small-SFX、Medium 精确旧场景、MOSS、Woosh DFlow、
Woosh Flow、TangoFlux、Batch 71 exact reject、Batch 72 exact unadjudicated pack。

其中 DFlow 还保存了跨 Batch 11/12/13 的逐 WAV `sameBytesLabelConflicts`。每条冲突记录分别绑定
三份 review manifest、response、JSON Pointer locator 和 `semanticIdentity / eventStructure / comfort /
productionUsable` 精确值；测试从原文件的 6 条 WAV 交集独立派生出 5 条冲突，而不是相信 dossier
中的布尔声明。冲突不是投票结果，也不允许 Agent 任选一份答案；disposition 固定排除 calibration、
preference pair 和训练标签。

这不是禁止提出新假设。允许的新假设必须是以下之一：

- runtime-relevant model/config/conditioner/codec closure 真实改变；
- 明确训练得到的 domain adapter；
- 新授权、固定分母、严格绑定的不同 benchmark。

重新下载同一权重、改仓库说明、换 Prompt 或追加 seed 都不能把旧失败变成新模型。

## 8 个 benchmark 设计事实

### UI scope

UI 共用一个可判断的主题 envelope：`damped_porcelain_ui` /
`ui_damped_porcelain_microinteraction_v1`，声源为一个小型内阻尼釉面瓷质机构，近场、居中、干燥、无房间尾。

| order | benchmark | Catalog | target / bounds | ordered phases |
|---:|---|---|---|---|
| 1 | `ui_select_porcelain_v1` | `select` | 220 / 140–320 ms | `light_contact -> immediate_damped_settle` |
| 2 | `ui_dismiss_porcelain_v1` | `dismiss` | 480 / 320–650 ms | `release_and_recede -> soft_boundary_settle` |
| 3 | `ui_confirm_light_porcelain_v1` | `confirm_light` | 320 / 220–450 ms | `acknowledgement_contact -> firm_damped_settle` |
| 4 | `ui_error_porcelain_v1` | null / `pure_error_slot_absent` | 520 / 350–750 ms | `misaligned_contact -> short_unstable_damped_decay` |

这里修正了计划草稿中的两处语义混合：

1. `dismiss/exit` 被收窄为 `dismiss`，只表示临时 UI 层关闭/滑走，明确不是 app exit、logout 或 `session_end`；若以后测试会话退出，必须另建 benchmark。
2. 当前 Catalog 的 `error_blocked` 是 refusal/blocked 语义，不能冒充纯 error。纯 error 以显式 gap 保存，不能绑定 `error_blocked`。

`confirm` 只绑定轻量接受 `confirm_light`，不绑定 `action_commit`。每项都冻结 outcome、trigger、单对象 motion、phase 时窗、成功条件、材料/主题身份和禁止误读；尤其禁止 bell/chime、laser cannon、旋律、第二对象、长混响和只靠文字解释的“退出逻辑”。

### 游戏魔法 scope

| order | benchmark | target / bounds | ordered phases |
|---:|---|---|---|
| 5 | `magic_arcane_crystal_charge_release_impact_v1` | 2400 / 1900–3000 ms | `charge -> release -> impact -> decay` |
| 6 | `magic_firebolt_launch_travel_impact_v1` | 2200 / 1700–2800 ms | `launch -> travel -> impact -> decay` |
| 7 | `magic_glass_energy_shield_activation_sustain_collapse_v1` | 2600 / 2000–3300 ms | `activation -> sustain -> collapse -> decay` |
| 8 | `magic_stone_rune_summon_materialize_decay_v1` | 3000 / 2300–3800 ms | `summon -> materialize -> decay` |

四项分别冻结常见声源、材料和动作顺序，不用文学化“神秘、史诗”等词替代声音事实。它们全部
`catalogBinding=null`、`gapCode=non_system_skill_domain`，因为游戏技能不是 system-interaction Catalog 事件。

### 当前 authority 边界

- 两个 DomainPlan 和 suite 均为 `design_facts_frozen_generation_not_authorized`；
- Prompt/compiler 仍是 `not_implemented`；
- suite 不包含 Prompt、negative Prompt、model/provider identity、seed、audio path 或输出路径；
- A1/A2/Round B 只冻结 trial index `1 / 2 / 3,4,5`；provider-specific seed mapping 必须等待 Batch B 的 exact closure/attempt 合同，当前 `mappingAuthority=false`；
- 旧 `SfxBriefIntent.generation_hints` 和旧 `SoundDesignSpec.transient/body/tail` 明确非 authoritative，不能把旧 min 3 layers 或 min 2 variants 偷换成可听 phase 或候选分母。

## 产物与哈希

### 实例

- UI DomainPlan：`5ed84e7a029f9829488041e432f17d158351738012a01a5578649feda69fbaf3`
- Magic DomainPlan：`feb22a787dad9b20f570fb3f59f58cd7307f0d2fdd49cfc678f391c72e9c5a5f`
- Round A/B suite：`101432e070854ed4e9c39f0df37662b5f5576b5564bde8abc00bab4def7e509d`
- Phase A dossier：`f9b8b2df00424fb0db9b5fa20b81b97e31ac1db4091808deaae1502ec3af36c9`

### Schema 与校验器

- UI DomainPlan schema：`18e01958729c85850991b39ec050d194c50077b8a1c66342c35f7134ab013031`
- Magic DomainPlan schema：`a5ccc71584bac4c776f981c58503ee29a5f52bd48f4bbeda6d4fe1bc59ebbae5`
- benchmark suite schema：`0dc8d8aded2e0d585bb37e97dfddb8c437a976f6f277f04075722ae8f0aacb54`
- Phase A dossier schema：`8727d5ffad28438994b37ebb2cc23ce3f659d6f49615dacd1859327102144a1b`
- semantic/hash contract：`963e07e8dc29907e5d0472410499dcc0d7bd0f49275a474604b975e3d0c790c8`

根 workspace 现显式声明 `ajv@8.20.0` 为开发依赖；校验器不再依赖临时 loader 或偶然的 workspace hoist。

suite 逐项保存 canonical `intentSha256` 与 `soundDesignSpecSha256`，校验器另持有不可由 suite 自行改写的 8 项 commitment map，因此篡改内容再自签名仍会失败。dossier 绑定批准计划、三个 benchmark 实例、模型 closure manifest、实际 response、Batch 73–79 生成/试听文件与所有历史 evidence 的 raw SHA。

## 验证

- Node focused：标准无 loader 命令 6/6 通过，CLI `--verify` 通过；
- Python Draft 2020-12 meta-schema / strict decoder / evidence closure：19/19 通过；
- 实例严格 JSON、UTF-8、无 BOM、unknown field fail-closed；
- exact 8 项、4+4、顺序、唯一 ID、intent/spec canonical SHA、连续 phase、target span、Catalog mapping、全部 authority=false 已验证；
- 负测已覆盖 `dismiss -> session_end`、`confirm -> action_commit`、`error -> error_blocked`、magic -> system slot、domain-plan 调包、magic source/material/profile 漂移后的重新签名、hash 漂移、phase gap、隐藏 seed、未知顶层/嵌套字段与错误 Catalog ID/version；`--rehash` 必须先通过 Draft 2020-12 schema，再通过 semantic commitment，失败时不改写原文件；
- model inventory、下载决策、runtime artifact bytes、response paths、Batch 73–79 实际输出与 TangoFlux 三领域拆分均有机械断言；DFlow 冲突则由三份原始 review manifest/response 逐 WAV 机械派生并核对 dossier locators/labels；
- 历史矩阵固定为 38 条、38 个唯一 observation ID 和 exact ID set；删除、重复或静默替换任一行都会失败；
- Batch 73–79 在 Phase A 观察时均无 strict response；测试冻结 dossier 快照而不是永久断言目录未来不得新增合法 response。

## 下一步与授权点

Batch A 已到诚实终态。下一表项 Batch B 是 attempt/result/training/adapter/review 合同与测试，不下载、不生成、不训练；但本轮用户授权边界只到 Batch A，因此没有自动续做。

首次需要用户新授权的外部状态变更仍是：

1. 精确模型/revision 与条款；
2. 总 bytes 与目标目录；
3. 若进入训练，base checkpoint、LoRA dependencies、pagefile/RAM/disk/GPU-hours 和完整 preflight；
4. 若进入生成，固定分母 GPU 运行与后续人工盲听。

在这些授权之前，任何“模型可训练”“模型质量提升”“UI/魔法资格通过”或“可生产”结论都为 false。
