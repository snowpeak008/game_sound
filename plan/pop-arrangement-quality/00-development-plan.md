# 流行歌曲编曲密度与结构发展防复发开发计划

> 状态：用户已于 2026-08-10 授权按本计划实施；仍不授权运行新一轮模型生成或改写既有音频，除非后续单独确认。
>
> 适用阶段：Timbre 1.1 源码开发阶段；不包含安装包、RAR、发布签名或 `BBBBILD_SOUND` 投放。
>
> 计划基线日期：2026-08-10。

## 0. 当前执行进度（2026-08-10）

| 工作包 | 当前状态 | 门槛/说明 |
|---|---|---|
| Batch 0 合同冻结 | 独立验收 PASS | P0/P1/P2 均为 0；vocal/advanced amendment 与聚合投影已闭合 |
| Batch 1 应用层编译器 | 独立验收 PASS | 第四审P0/P1/P2均为0；跨实例/进程CAS、dispatcher恢复、source90、v1 JCS与schema合同闭合 |
| Batch 2 入口统一 | 独立验收 PASS | 第二审P0/P1/P2均为0；vocal执行闭包、resolved provider durable provenance、object-only typed error与v2入口闭合 |
| Batch 4A intake framework | 独立验收 PASS | 三轮返修后 P0/P1/P2 均为 0；registry 仍 18 sources、0 enabled/acquired/ready/pins |
| Batch 4A 获取 Wave 01A | 独立验收 PASS | 第三审P0/P1/P2均为0；六份blocked proposal的证据链与安全边界闭合，但素材准入仍为0，不能据此标记ready |
| Batch 4A 检查 Wave 01B | 第四次独立复验中 | Repair-03 已完成：logical preprocessor/CR状态与exact README必存已返修，同一审查者重放；六项仍blocked、准入0，不进入Wave01C/pin/promotion |
| Batch 3 路线/参考准入 | 第三次独立复验中 | Repair-02 已完成：Desktop合法non-null nested camelCase与MCP test-only LM capability oracle隔离已返修；同一审查者重放，production public route仍全blocked |
| Batch 4B/5/6/7 | 未开始 | 按依赖顺序推进，不以计划或素材名称冒充执行/质量证据 |

## 1. 结论先行

### 1.1 当前状态下会不会复发

**会。** 当前系统仍允许简单模式、专家模式和 MCP/总控在没有本地权威编曲计划的情况下直接提交 ACE-Step 单混音任务；`instrumentLayer` 默认关闭或为 `None`，而普通任务的 `succeeded` 只表示渲染、交付和技术格式成功。系统尚不能阻止“人声加少量节奏、缺少和声/器乐动机/段落发展”的候选被界面或控制端误解为完整成品。

即使优化 caption，ACE-Step 仍可能随机生成偏薄候选；即使启用 1.7B LM Thinking，也不能证明指定器乐角色真实出现。因此本计划承诺关闭的是以下产品风险，而不是承诺生成模型永远不产生坏候选：

1. 不再把“克制演唱”自动翻译成“稀疏编曲”。
2. 不再让未经编曲计划、能力准入和质量处置的音频成为“最终成功”。
3. 不合格或无法自动判断的候选必须进入待听审/待整改状态，而不是绿色完成状态。
4. 简单模式和高级模式固定以 guarded 策略直接生成全曲；当前执行路线若不能兑现必要能力，提交前即 fail-closed。专家模式额外提供 full-song/section/layer 候选预览，但预览不是最终质量。

### 1.2 关闭复发风险的最小门槛

仅“优化提示词”不构成关闭风险。最小可上线门槛必须同时满足：

1. 所有音乐入口都由后端生成同一份、版本化的 `ArrangementIntent v1` 和 `SectionArrangementPlan v1`，且每段明确 rhythm、bass、harmony、motif/countermelody、texture/space、transition/fill 的在场、进入、延续和退出。
2. “演唱表现轴”和“编曲密度轴”独立；`restrained/breathy/intimate` 只能影响演唱，不得降低编曲角色下限。
3. 每次提交都做路线级能力准入；不支持段落编曲合同的 ACE 单混音只能用于专家模式 `candidate_only` 预览，不能服务简单/高级的 `arrangement_guarded + full_song`。
4. 候选渲染后必须生成机器代理报告；代理失败进入整改，代理通过或无法判断都仍需人工最终听审。
5. 桌面端和 MCP 都不能只凭 `JobStatus::Succeeded` 显示或传播“成品成功”；必须同时读取音乐质量处置状态。
6. 作为全局声学参考的候选必须通过与其使用范围匹配的质量审核；未通过编曲/结构听审的候选不得作为 `arrangement` 或 `full_acoustic` 全局参考。
7. guarded/candidate-only 是质量策略，full-song/section/layer 是渲染范围；两者分别持久化，不用“preview”一词同时表达质量与长度。

在以上六项全部落地前，本风险保持“未关闭”。

## 2. 已复核事实与证据基线

本计划以 `AI_README.md`、`knowledge/ai_memory/INDEX.md`、最新会话记忆、`.claude/plans/music-quality-optimization-v1.md` 和当前源码为准。旧计划中“LM 缺失”的描述已过期，不得继续照抄。

| 事实 | 当前证据 | 计划判断 |
|---|---|---|
| 《双声道》完整版的技术 QA 通过，但人工听感判定编曲密度和结构发展不合格 | `outputs/double-channel/full-length/manifest.json`、用户听审结论 | 技术通过不能等同成品通过 |
| caption 同时叠加 restrained、tight/dry、muted、sparse、subtle | `outputs/double-channel/full-length/generation-plan.json` | 演唱克制与编曲稀疏发生了错误语义耦合 |
| 60 秒候选 C 被作为全局声学参考继续扩写 | 同上 | 未验证参考候选的编曲倾向，造成低密度继承风险 |
| 实际路线是 ACE-Step 单混音，无 instrument layer | `render-seed-2026080903/acestep-metrics.json` 中 profile/engine 参数 | 无可观测的分角色执行证据 |
| 本机已实际加载 `acestep-5Hz-lm-1.7B` 与 `acestep-v15-turbo` | metrics/events/manifest | 1.7B LM 本机可用是事实，但不得硬编码为所有用户都可用 |
| base 权重仍缺失 | 最新本地事实与用户确认 | extract/lego/complete/stem 类路线继续精确阻断 |
| 简单模式默认不启用支撑层 | `SimpleMusicPanel.tsx` 的 `DEFAULT_SELECTION.instrumentLayerEnabled=false` | 默认路径会继续进入单混音 |
| 应用参数默认没有支撑层 | `MusicGenerationParams::default().instrument_layer=None` | GUI/MCP 都可绕过分层执行 |
| Prompt Writer 只返回 prompt/lyrics，caption 要求仅覆盖短乐器/节奏/情绪/声线/混音描述 | `translation_prompt.rs` | 保持其联网文本边界，不把远端服务升级为参数控制器 |
| 只有 `instrument_layer.is_some()` 才运行 `run_layered_music` | `generation_engine.rs` | 当前路线选择只看一个可选 preset，不看段落编曲合同 |
| 现有 5 套层是场景支撑层，不是现代流行编曲器 | `workers/instrument-layer/README.md`、`worker.py` | 不能简单默认全开并宣称已解决 |
| 现有质量工具已有 section、motif、layer、RMS/相关性代理和人工边界 | `music-design-plan.v1`、`music-plan-quality-report.v1` 及工具 | 应增量复用，不建立第二套互相冲突的质量事实 |
| 现有人工整改分类已包含 `arrangement_density`、`structure_progression` | review/remediation schemas | 新状态和整改必须沿用该分类 |

### 2.1 证据保护

- `outputs/double-channel/**` 全部只读，不覆盖、不重采样、不移动、不重命名。
- 自动化测试优先使用新建的小型合成夹具；《双声道》仅作为哈希固定的人工校准负例读取。
- 后续若形成新的听审记录，必须写入新的证据目录并引用原音频 SHA-256，不能回写原 manifest 冒充原生成结论。

## 3. 问题定义、非目标与成功标准

### 3.1 问题定义

当前链路把三类不同事实压缩进一段 caption：

1. 人声怎样唱；
2. 编曲中有哪些角色、何时进入退出；
3. 模型和执行路线实际上能否实现这些角色。

结果是文字上写了“完整流行结构”，执行侧却只有不可观测的单混音；机器 QA 又只能证明 WAV 技术健康，最终将“渲染完成”误当成“音乐完成”。

### 3.2 非目标

- 不承诺机器能够自动判断“好听”“感人”“和声高级”或乐器身份。
- 不让远端 Prompt Writer 输出 BPM、seed、模型、路径、层、段落执行参数或质量结论。
- 不把现有 5 个 instrument-layer preset 默认全开。
- 不在本计划内下载 base、新 LM 或任何新模型权重；但本轮包含七类流行风格所缺乐器素材的盘点、合法来源确认、intake、catalog/rights/hash 闭合和接入。软件或 AI 不自动接受许可条款。
- 不在本计划内重新生成或修复《双声道》音频。
- 不把响度差、RMS 差或“更响的副歌”当作结构发展充分的证明。
- 不在源码阶段做打包、RAR、签名或发布工作。
- 不改变“只有专家模式 Prompt Writer 可联网且只写文本”的产品边界。

### 3.3 成功标准

1. 相同用户意图经简单、专家、高级和 MCP 服务端进入后，得到同一后端编译器生成的规范化编曲 profile、段落角色合同和计划哈希；模式差异只来自已冻结的质量策略/渲染范围权限。
2. `restrained vocal + balanced` 的回归夹具仍满足对应风格角色下限；`intentional_minimal` 只允许专家模式由用户显式选择并填写/选择理由，简单和高级在 UI 与后端都拒绝。
3. 任一段落若只有人声/主旋律加单一节奏支撑、相邻段落只改变响度、重复副歌没有至少两项非响度变化，计划在提交前被拒绝。
4. 现有 ACE 单混音、当前支撑层、目标现代流行层、未来 base/stem 路线均在能力矩阵中给出确定的 ready/limited/blocked，不得靠目录存在或 LM Thinking 冒充能力。
5. 渲染任务可技术成功，但音乐产品状态必须是 `pending_proxy`、`needs_remediation`、`pending_human_review` 或 `human_accepted_for_project` 之一；没有人工确认不得显示“最终成品”。
6. 机器代理报告失败时 fail-closed 为待审/待整改，不回落到无质量状态的成功。
7. 第一版同一计划覆盖摇滚、R&B、民谣、说唱、EDM、主流流行和流行抒情七个风格族；每个风格独立完成素材、角色模板和听审验收，不能用一个通用 preset 冒充全部覆盖。
8. 普通项目允许同一创作者完整听一遍后选择“使用这个版本”，或选择“再生成一个”继续抽卡；每次重生成创建新 attempt，不覆盖上一候选。`source_quality_90_candidate` 继续遵守既有两名独立人工复核。
9. ProjectDocument 仍是可编辑状态唯一事实源；所有时间均以 48 kHz 整数 sample frame 持久化。

## 4. 总体架构决策

```mermaid
flowchart LR
  S["简单模式：guarded + full_song"] --> N["后端规范化 MusicGenerationIntent v2"]
  A["高级模式：guarded + full_song"] --> N
  E["专家模式：候选预览或 guarded 全曲"] --> PW["Prompt Writer：仅 prompt/lyrics"]
  PW --> N
  M["MCP v2 服务端：未来总控接入"] --> N
  N --> AI["ArrangementIntent v1"]
  AI --> CP["本地确定性编曲计划编译器"]
  CP --> SP["SectionArrangementPlan v1"]
  SP --> CA["路线级能力与参考素材准入"]
  CA -->|"不支持 guarded"| B["阻断；不静默降级"]
  CA -->|"专家 candidate_only"| R
  CA -->|"通过"| R["本地渲染"]
  R --> Q["机器代理报告"]
  Q --> C["候选池：代理结论与警告"]
  C -->|"使用这个版本"| F["human_accepted_for_project"]
  C -->|"再生成一个"| N
```

### 4.1 单一后端用例

新增应用层用例（建议名）`PrepareAndSubmitMusicGeneration`。桌面三种模式和破坏性更新后的 MCP v2 服务端都必须调用它，不允许继续各自直接拼装可最终成功的 `MusicGenerationParams`。未来总控客户端不在本轮开发范围。

该用例按固定顺序执行：

1. 本地输入格式校验；
2. ModelPack 基础准入（专家模式必须在任何联网前完成，保留现有顺序）；
3. 专家模式仅调用 Prompt Writer 取得 prompt/lyrics；
4. 后端规范化 `ArrangementIntent`；
5. 本地编译 `SectionArrangementPlan`；
6. 计划与参考素材准入；
7. 路线级能力选择；
8. 原子写入 ProjectDocument 计划状态并排队；
9. 渲染后执行技术 QA 和编曲/结构代理 QA；
10. 将可播放候选放入候选池，用户选择“使用这个版本”或“再生成一个”；技术损坏的输出不得进入候选池。

## 5. 本地权威合同

### 5.1 合同层级与兼容策略

不原地扩写 `music-design-plan.v1.schema.json`。新增：

- `arrangement-intent.v1.schema.json`：用户/产品真正要求什么；
- `section-arrangement-plan.v1.schema.json`：本地编译后的可执行段落角色计划；
- `music-quality-disposition.v1.schema.json`：渲染后的机器与人工状态；
- `music-generation-request.v2.schema.json`：简单、专家、高级和 MCP v2 服务端共同使用的外部/应用 DTO；
- `music-design-plan.v2.schema.json`：组合现有设计信息与上述合同，v1 保持只读兼容。

所有 schema `additionalProperties:false`，Rust 使用 `deny_unknown_fields`；跨语言值必须做 schema 与 Rust 双向一致性测试。

### 5.2 `ArrangementIntent v1`

建议最小字段：

```json
{
  "schema_version": "1.0.0",
  "profile_id": "mainstream-pop-balanced-v1",
  "quality_policy": "arrangement_guarded",
  "render_scope": "full_song",
  "vocal_performance": {
    "presence": "lead_duet",
    "delivery": "restrained",
    "foreground_priority": "high"
  },
  "arrangement": {
    "density_policy": "balanced_arc",
    "intentionally_sparse": false,
    "sparse_reason": null,
    "required_structural_contrast": "sectional",
    "final_chorus_lift": "required"
  },
  "reference_use": {
    "asset_id": null,
    "scope": "none"
  }
}
```

工程规则：

- `vocal_performance.delivery=restrained` 与 `arrangement.density_policy` 无推导关系。
- `intentionally_sparse=true` 只能来自专家模式的用户显式选择，不能由 mood、歌词、Prompt Writer 文本或高级模式原始 prompt 推断。
- `quality_policy` 仅允许 `candidate_only`、`arrangement_guarded`；`render_scope` 仅允许 `full_song`、`section`、`layer`。
- 简单模式和高级模式固定为 `arrangement_guarded + full_song`，不得降级或绕过；专家模式可用 `candidate_only + full_song/section/layer`，并可在确认后提交 `arrangement_guarded + full_song`。
- 简单/高级 prompt 与 balanced 合同冲突时返回 `ARRANGEMENT_INTENT_CONFLICT` 并引导进入专家模式，不静默删除或改写用户文本。
- 外部调用者只能传 profile、质量策略、渲染范围、ProjectDocument asset ID 和受限枚举；不能传模型路径、worker、命令、SFZ、任意 instrument ID 或输出路径。
- canonical JSON 哈希必须进入 MCP v2 幂等 fingerprint；改变 profile、质量策略、渲染范围、参考范围或计划编译器版本必须构成不同请求。

### 5.3 `SectionArrangementPlan v1`

每个 section 使用 48 kHz 整数 frame，至少包含：

- `sectionId`、`function`、`startFrame`、`endFrame`；
- `densityBand`：`minimal/low/medium/high/peak`，表示功能角色密度而非响度；
- `activeRoleFloor`、`activeRoleCeiling`；
- `contrastFromPrevious`：非响度变化枚举；
- 六类角色合同：
  - `rhythm`；
  - `bass`；
  - `harmony`；
  - `motifCountermelody`；
  - `textureSpace`；
  - `transitionFill`；
- 每类角色包含 `presence`（`absent/enter/continue/thin/exit`）、`activity`、`register`、`foregroundRole` 和受限的 `entry/exit` 方式；
- `vocalSpaceBudget`：主唱在场时的中频占用、中心声像保留和最大并发前景角色数；
- `transitionWindows`：以 frame 记录 fill、drop、pickup、tail 的窗口；
- `motifRefs`：动机首次出现、复现、变奏或回答关系；
- `expectedObservableEvidence`：本路线实际能证明哪些角色，不能证明时写 `unknown`，禁止伪造。

计划级不变量：

1. sections 连续、无重叠、总 frame 与目标时长一致。
2. 七个 balanced 风格 profile 分别使用自己的段落角色下限；适用 verse/pre-chorus/chorus/final chorus 的风格不能仅靠 voice+rhythm 达标。
3. 相邻核心段落必须至少有一项非响度变化；第一次副歌到最终副歌至少有两项非响度变化，例如角色进入/退出、节奏细分、和声展开、动机变奏、空间收窄/打开、transition/fill。
4. `intentional-minimal-v1` 可降低并发角色下限，但仍必须有动机、节奏、和声、配器或空间中的真实结构变化；“全曲同一铺底，只改变音量”仍拒绝。
5. 每个角色必须有退出或稀释策略，禁止全曲把所有层堆满。
6. 计划校验只能证明合同合理，不能证明模型真的执行了合同。

### 5.4 与现有 `MusicDesignPlan` 的关系

- `MusicDesignPlan v2` 是聚合计划，不另建并行事实系统。
- 现有 `sections.intensity/tension/lead_motifs/required_layers` 迁移为兼容投影；权威角色细节来自 `SectionArrangementPlan`。
- 现有 `music-plan-quality-report` 的 section/motif/layer/RMS 检查增量升级，不丢弃既有人工边界。
- v1 文档只读加载时生成 `v1_unverified` 投影，不自动宣称满足 v2。

### 5.5 参考音频使用合同

新增 `ReferenceUsePolicy`：

| scope | 可继承内容 | 准入要求 |
|---|---|---|
| `none` | 不使用参考 | 无 |
| `timbre_only` | 音色/空间倾向 | 来源、许可、hash 合法；执行路线能隔离该范围，否则阻断 |
| `vocal_character` | 非身份化的声线特征 | 人工确认、无真人模仿/克隆风险；执行能力可控 |
| `groove` | 节奏口袋 | 节奏听审通过 |
| `arrangement` | 密度、配器、段落发展 | `arrangement_density` 与 `structure_progression` 人工通过 |
| `full_acoustic` | 全局声学参考 | 上述所有相关维度通过，且用户明确同意 |

ACE 当前 `reference_audio` 是全局影响，不能可靠地只继承 timbre。因此候选 C 这类未通过编曲/结构审核的素材不得继续用于 guarded 路线的全局参考；降低 cover strength 不能替代准入。

## 6. 四类入口的一致行为

| 入口 | 采集内容 | 本地权威行为 | 禁止行为 |
|---|---|---|---|
| 简单模式 | 风格、情绪、时长、演唱 | 固定 `arrangement_guarded + full_song`；后端按所选风格生成 balanced intent/section plan | candidate-only、section/layer preview、intentional minimal、由“克制声线”降低密度 |
| 高级模式 | ACE 参数和受限的高级音乐控制 | 固定 `arrangement_guarded + full_song`；高级参数不能改变质量策略或绕过计划 | intentional minimal、preview、任意路径/worker/instrument ID、用 raw prompt 绕过 balanced 合同 |
| 专家模式 | 自然语言、时长、Prompt provider、风格/profile、预览范围 | 先本地 ModelPack 准入，再联网取得 prompt/lyrics；允许 candidate-only 的 full-song/section/layer 预览、intentional minimal，以及最终 guarded 全曲 | Prompt Writer 返回或决定 BPM、seed、模型、层、路径、质量结论 |
| MCP v2 服务端 | request/workflow ID、模式权限、profile、quality policy、render scope、受限 override、交付位置 | 与桌面调用同一 application use case；直接采用新合同，供未来总控接入 | 保留旧音乐合同的兼容分支、传命令/模型路径/任意路径、绕过模式权限或质量门禁 |

### 6.1 破坏性 MCP v2 合同

- 现有音乐生成 MCP 输入/输出允许破坏性替换，不提供 `legacy-preview-v1` 或双合同兼容层。
- 总控客户端尚未开发，本轮只实现正确的 Timbre 应用层和 MCP 服务端合同，不开发控制多个软件的总控产品。
- 新合同显式要求 `qualityPolicy`、`renderScope`、风格/profile 和 arrangement contract version；未知或旧格式直接返回版本错误。
- `get_capabilities` 返回 contract version、七个风格族、各模式允许的策略/范围、路线级 readiness 和质量状态。
- `get_job`/`list_jobs` 的音乐结果返回 `qualityDisposition`、candidate lineage 和代理警告；未来总控不能只等 `status=succeeded`。
- payload fingerprint 必须包含 profile、quality policy、render scope、参考 asset、编译器版本和候选父代，避免同 requestId 下语义变化仍命中旧任务。

## 7. “克制演唱”与“稀疏编曲”解耦

建立两套独立词汇表和编译目标：

1. `VocalPerformanceIntent`：register、delivery、diction、breath、emotional restraint、chorus lift；只进入 vocal caption/lyrics 表现规则。
2. `ArrangementIntent`：active role floor、density arc、section contrast、motif recurrence、space budget；只进入本地计划和路线选择。

回归组合至少包括：

- 克制女声 + 丰满现代流行编曲；
- 克制男声 + 副歌高密度、bridge 主动减法；
- 强力演唱 + 显式极简编曲；
- 无人声 + 低密度但有动机/空间/节奏发展；
- 相同 mood 下切换 balanced/minimal，只允许 arrangement 轴变化；
- 相同 arrangement profile 下切换 restrained/belting，只允许 vocal 轴变化。

禁止在编译器中使用 `restrained`、`breathy`、`intimate`、`fragile` 触发 sparse/muted/subtle 组合。若用户确实要稀疏，只能进入专家模式选择 `intentional-minimal-v1`；简单和高级请求出现冲突词时返回结构化错误。

## 8. 分层执行策略

### 8.1 现有 5 套 preset 的定位

`warm-underscore`、`epic-orchestral`、`atmospheric-shimmer`、`organic-rhythm`、`sacred-choral` 继续标记为 `support_layer_v1`：

- 它们能证明自身 MIDI/SFZ 支撑事件、许可、frame 对齐和混合清单；
- 它们不能证明 ACE underlay 中真实存在 bass、完整现代鼓组、流行和声、countermelody 或人声遮蔽控制；
- 当前 worker 只按 `structure` 等分网格，缺少命名段落和每角色进入退出合同；
- 固定和弦表叠加到不可观测的 ACE 单混音上可能产生和声冲突。

因此不得通过“简单模式默认打开某一 preset”关闭本风险。

### 8.2 首批七个风格族

第一版不限制为单一“现代流行”preset，而使用同一安全角色合同下的七个独立风格 profile：

| 风格族 | 最低角色目标 | 关键结构要求 |
|---|---|---|
| 摇滚 | drum kit、electric bass、rhythm guitar/keys、lead motif、fills | verse/chorus 吉他或节奏密度变化，bridge 减法，final chorus 回归 |
| R&B | pocket drums、sub/electric bass、Rhodes/keys、guitar/pad、counterline | groove 稳定但段落和声/纹理/回答动机发展，保留主唱空间 |
| 民谣 | acoustic guitar/piano、bass、light drums/percussion、support texture、motif | 可以低密度，但必须通过配器替换、动机或空间变化推进 |
| 说唱 | beat、bass、harmonic loop、hook motif、fills/transition | 主歌给人声留空间，hook/副歌和过渡产生明确变化，不只重复 loop |
| EDM | kick、bass、percussion、chord/synth、lead motif、riser/fill | buildup/drop/breakdown 能量与角色进退闭合，禁止全曲满载 |
| 主流流行 | drums、bass、harmony、hook motif、texture、transition | verse/pre/chorus/bridge/final chorus 具有可听的非响度发展 |
| 流行抒情 | piano/guitar、bass、restrained drums、strings/pad、melodic response | 演唱可克制，但副歌与最终副歌必须通过角色/和声/空间展开 |

架构必须允许以后增加更多风格，但每个新风格都需要独立素材、角色模板、机器夹具和人工听审证据，不能只添加一个名称。

### 8.3 目标：`popular-music-arranger-v1`

先做能力盘点，再在同一开发范围内补齐缺少的合法素材并实现受限 worker。通过条件：

1. 输入为 `SectionArrangementPlan` 的安全内部投影，不接受任意 instrument/path/command。
2. 至少支持 rhythm、bass、harmony、motif/countermelody、texture/space、transition/fill 的段落级进入退出清单。
3. 所有素材有 catalog、license inventory、rights record、hash closure；缺任一项提交前阻断。
4. 不把所有层全曲持续播放；profile 定义 occupancy budget、角色替换和 bridge/breakdown 减法。
5. 避免和声冲突：
   - 无可信 chord map/和声遵循证据时，只允许无音高 rhythm/transition 或低风险 texture；
   - pitched bass/harmony/motif 必须依赖本地 chord map，并通过 chord-adherence probe；置信不足 fail-closed；
   - 不能假设只写 key 就足以与 ACE underlay 和声一致。
6. 避免遮蔽人声：
   - 单混音无 vocal stem 时只能使用保守的频谱拥挤代理和静态空间预算，状态保持需人工听审；
   - 只有将来存在经准入的 vocal/stem 路线时，才允许宣称基于真实 vocal stem 的 ducking/sidechain；
   - 中心声像、1–5 kHz 前景预算、最大并发前景角色必须在计划中受限。
7. 每个生成层写出实际事件/role manifest；计划角色与已渲染事件逐项闭合，未渲染角色不能标记为已满足。

若现有已许可音色不足，必须在本轮建立缺口清单并继续完成合法素材的来源确认、intake、catalog、rights record、SHA-256、依赖锁定和接入；不得用 CP80+marimba+snare 包装成七类风格均已完成。付费、登录、禁止再分发或需要人工同意条款的来源仍需用户单独确认，软件和 AI 不代签。

## 9. 路线能力矩阵与 fail-closed

| 路线 | 当前本机事实 | 角色可观测性 | guarded 流行编曲 | 行为 |
|---|---|---|---|---|
| ACE Turbo 单混音 | turbo 已实际运行 | 无分角色证据 | 不满足 | 仅供专家 `candidate_only` 预览；简单/高级提交前阻断 |
| ACE Turbo + 1.7B LM Thinking | 本机已实际成功加载 1.7B | LM 可改善文本/歌词准备，不能证明器乐角色 | 不满足 | 仅提升准备能力，不提升质量状态 |
| ACE + support layer v1 | 5 preset 已实现 | 只能证明新增支撑层事件；underlay 不透明 | 对七类 guarded 风格均不能单独满足 | 仅匹配的场景支撑用途，仍待人工 |
| `popular-music-arranger-v1` | 未实现 | 目标为七风格段落角色 manifest | 每个风格分别通过素材、许可和验收后才可满足 | 未通过的风格返回 `ARRANGEMENT_ROUTE_UNAVAILABLE` |
| Turbo 分段/装配/repaint | 源码工具已有部分合同，产品链路需独立接入验证 | 可观察 section 边界，不等于 stem | 条件满足 | 逐能力 probe；不得用计划枚举冒充 ready |
| base extract/lego/complete | base 缺失 | 未来可能提供更强分层 | 当前不满足 | `MODELPACK_NOT_INSTALLED`/精确 route blocker |
| 未来 stem/vocal 分离 | 未实现/未准入 | 可增强遮蔽与和声分析 | 未知 | 独立 ModelPack、许可、安全和资源准入 |

路线 readiness 必须由运行时按用户机器实时验证；不得把本机 1.7B 成功写成所有安装的静态能力。

建议稳定错误码：

- `ARRANGEMENT_PLAN_INVALID`
- `ARRANGEMENT_PROFILE_UNSUPPORTED`
- `ARRANGEMENT_ROUTE_UNAVAILABLE`
- `ARRANGEMENT_REFERENCE_NOT_ADMITTED`
- `ARRANGEMENT_HARMONY_UNVERIFIED`
- `ARRANGEMENT_PALETTE_NOT_LICENSED`
- `MUSIC_QUALITY_ANALYSIS_FAILED`
- `MUSIC_QUALITY_REVIEW_REQUIRED`

错误结构沿用现有 typed error 思路，附带 `profileId`、`route`、`qualityPolicy`、`renderScope`、`guidance`，不能靠解析 message 取字段。

## 10. 生成后质量门禁

### 10.1 机器可以检查什么

分为三层，所有指标都必须标记为 proxy：

1. 计划闭合代理：section 数、角色下限、角色进退、相邻段落 delta、motif 复现、final chorus 非响度变化、transition window。
2. 混音音频代理：
   - 现有 48 kHz/stereo/PCM24、时长、peak、clipping、near-silence、RMS；
   - section onset-density 与变化；
   - low-band energy ratio 与变化（仅 bass 活动代理，不证明贝斯乐器）；
   - chroma/tonal activity 与段落变化（仅和声活动代理）；
   - spectral flux/centroid/bandwidth、stereo side energy/width；
   - boundary novelty、section self-similarity、重复副歌差异；
   - loudness-only change detector：若主要差异仅是整体增益，结构代理失败。
3. 可观测执行证据：section-aware worker 的实际 role/event manifest、计划与实际事件闭合、资产许可和 frame 对齐。

阈值不能凭开发者主观一次写死。必须以人工标注的薄编曲、合格流行编曲、显式极简但有发展的三组样本校准，并版本化算法/阈值。

### 10.2 机器不能判断什么

- 乐器身份是否真的符合听感；
- 和弦是否音乐上高级、是否与主唱旋律审美协调；
- countermelody 是否有意义而非噪声；
- 人声是否被掩蔽、情绪是否成立；
- 编曲是否“好听”、是否达到 90 分；
- 单混音中某角色是否真实存在。

没有 stems 时，频谱拥挤不能包装成“人声遮蔽已通过”；chroma 不能包装成“和声正确”。机器只能给出 `proxy_reject`、`proxy_pass_candidate` 或 `proxy_inconclusive`。

### 10.3 产品状态

保留通用 `JobStatus` 表示运输/渲染生命周期，同时新增独立 `MusicQualityDisposition`：

- `planned`
- `rendered_pending_proxy`
- `proxy_rejected_needs_remediation`
- `proxy_inconclusive_pending_human_review`
- `proxy_passed_pending_human_review`
- `user_skipped_candidate`
- `human_accepted_for_project`
- `human_accepted_with_proxy_warning`
- `source_quality_90_candidate`（仅既有双人独立复核流程可产生）

`JobStatus::Succeeded` 只能解释为“WAV 渲染/交付完成”，不得解释为最终音乐通过。

机器代理只负责提示和阻止自动 final：技术损坏、格式错误、空音频等硬失败不得进入候选池；编曲/结构 proxy 告警不能冒充主观裁决。同一创作者完整听审后可以接受普通项目候选，即使存在 proxy 告警，但必须进入 `human_accepted_with_proxy_warning`，且不能升级为 source-quality-90。

### 10.4 UI 表达

- 简单/高级点击生成后直接执行 guarded 全曲；专家可以先选择全曲、section 或 layer 候选预览，也可以提交 guarded 全曲。
- 渲染完成：黄色/中性状态“候选已渲染，等待试听决定”。
- 代理失败：橙色“候选已生成，但编曲密度/结构发展未过机器筛查”，显示 section 和代理证据。
- 代理无法判断：明确“机器无法判断，必须人工试听”，不能绿色通过。
- 人工确认前，“下载/交付候选”可以存在，但按钮和 MCP 元数据必须写明 candidate。
- 每个可播放候选提供“使用这个版本”和“再生成一个”；用户不喜欢可持续抽卡，不需要填写专业评分。
- “再生成一个”使用新 seed/attempt，保留可比较的候选谱系，不覆盖旧 WAV；磁盘不足时生成前提示清理，软件不自动删除用户候选。
- 只有真实用户完整听审并选择“使用这个版本”后显示“已接受用于当前项目”；这不等同发布、provider green 或 source-quality-90。

### 10.5 整改路径

沿用 `arrangement_density`、`structure_progression`：

1. `adjust_design_plan`：提高/重排角色、明确退出、强化非响度 delta；
2. `regenerate_after_human_selection`：用户点击“再生成一个”，在相同 intent/plan 或调整后计划上创建新 seed、新 attempt；
3. `change_reference_scope`：取消不合格的全局参考，改为 none 或经能力验证的有限 scope；
4. `change_execution_route`：从专家 candidate-only 单混音切换到已准入的 section-aware guarded route；
5. `repaint_if_admitted`：仅在 repaint 能力真实通过时开放；
6. 未来 stem 路线通过准入后，允许局部层替换。

每次整改或抽卡创建新 attempt、保留父 hash、用户跳过/接受和 superseded 关系，绝不覆盖旧音频。

## 11. ProjectDocument、48 kHz 与证据合同

### 11.1 SSOT

新增 ProjectDocument extension（建议 key：`timbre.music-arrangement`），存储：

- intent/plan schema 版本和 canonical hash；
- job/request/workflow 关联；
- route capability snapshot；
- reference asset ID/scope/admission；
- audio asset ID/SHA-256；
- analyzer version、proxy disposition；
- 人工 review 引用和当前质量状态；
- attempt/superseded 关系。

ProjectDocument 是可编辑状态唯一事实源。外部 JSON、worker manifest 和 `.project-evidence` 是不可变证据/投影，必须 hash-link 回 ProjectDocument，不能反过来成为第二事实源。

### 11.2 frame 规则

- 所有 persisted section、transition、review timestamp 使用 48,000 Hz 整数 frame。
- 秒仅允许出现在 UI/CLI 输入和显示层；进入 domain 前使用显式舍入规则转换。
- frame 不得超过现有安全上限；section 必须连续、有序、无重叠、`endFrame > startFrame`。
- analyzer 和 worker 必须以实际 WAV frame count 校验计划；不允许用浮点秒静默拉伸。

### 11.3 安全、离线、许可

- 只有 Expert Prompt Writer 可联网，且响应仍严格只有 prompt/lyrics。
- 计划编译、路线准入、worker、分析、听审状态全部本地离线。
- 不自动下载模型、样本、IR 或依赖，不接受条款，不回传遥测；本轮素材补齐只能在来源和许可经人工确认后由受控 intake 执行。
- 每个执行路线分别校验 ModelPack manifest/hash/role/runtime compatibility；LM、Turbo、base、未来 stem 不互借准入。
- external controller 只引用 ProjectDocument asset ID 和允许的 delivery root；禁止任意绝对路径、URL、命令分隔符和目录穿越。
- 支撑层素材继续要求 catalog + license inventory + rights record；未知/重复/缺失许可均阻断。
- 持久化/schema 采用项目既有 `snake_case`；IPC/MCP wire 保持 `camelCase` 并做显式映射，禁止同一事实混用两套键名。

## 12. 分阶段实施计划

### Batch 0：合同冻结与 ADR

目标：在不触发模型的情况下冻结语义、状态和迁移规则。

工作项：

1. 新增 ADR，记录“渲染成功不等于质量通过”“Prompt Writer 文本边界”“intentional sparse 显式化”。
2. 新增四个 v1 schema 与 `MusicDesignPlan v2`，保持现有 v1 不变。
3. 定义摇滚、R&B、民谣、说唱、EDM、主流流行、流行抒情七个 balanced profile，以及仅专家可用的 `intentional-minimal-v1`。
4. 冻结 `quality_policy` 与 `render_scope` 两个正交维度、四类入口权限矩阵、六类角色、presence/activity/contrast 枚举、frame 规则、错误码和质量状态。
5. 定义 ProjectDocument extension 和 v1→v2 一次性迁移；新接口不提供 legacy 音乐请求兼容。

建议修改范围：`docs/adr/**`、`schemas/music/**`、schema tests；不动 worker/audio。

退出标准：JSON Schema strict 测试、Rust/TS DTO 对照样例和 unknown-field/边界测试全部通过；第 17 节已确认决策均由 schema/测试锁定。

### Batch 1：应用层权威编译器

目标：简单、专家、高级和 MCP v2 服务端共享同一后端计划编译和校验。

工作项：

1. 新增 typed `ArrangementIntent`、`SectionArrangementPlan`、`MusicQualityDisposition`。
2. 实现版本化、确定性的 profile compiler，不依赖远端 AI。
3. 将 `MusicGenerationParams` 降为引擎内部 DTO；新增破坏性的 `MusicGenerationRequestV2`，删除外部旧音乐合同的兼容语义。
4. ProjectDocument 原子写入 intent/plan/初始 quality state。
5. 幂等 fingerprint 纳入 canonical plan/compiler version。
6. 在应用层强制模式权限：简单/高级只能 guarded 全曲；intentional minimal 和 candidate preview 只能由专家 use case 创建。

建议修改范围：`crates/domain`、`crates/application`、ProjectDocument schema/store tests。

退出标准：相同 intent 重放 hash 稳定；四类入口的等价请求生成相同核心 plan，权限差异确定；任一持久化失败不排队；重启恢复状态一致。

### Batch 2：桌面与 MCP 入口一致化

目标：所有用户入口不再绕过 arrangement contract。

工作项：

1. 简单模式提供七个风格族的安全选项，固定 guarded 全曲；不要只切换 instrument layer checkbox。
2. 专家模式新增风格/profile、intentional minimal 和 full-song/section/layer 候选预览；保持 ModelPack admission 在联网前，Prompt Writer 返回字段不变。
3. 高级模式允许编辑受限 ACE/音乐参数，但固定 guarded 全曲；与 sparse/minimal 冲突时明确报错并引导专家模式。
4. 以破坏性方式替换 MCP 音乐 submit/generate 合同，接入同一 application use case；不开发总控客户端，不保留旧音乐 schema。
5. 增加候选池、“使用这个版本”“再生成一个”、代理警告和 typed guidance；表单与上一候选保留。

建议修改范围：`apps/desktop/src/**`、`crates/ipc`、`crates/mcp-server`、对应 JS/Rust tests。

退出标准：simple/expert/advanced/MCP v2 均无法绕过 plan或模式权限；专家缺 ModelPack 时网络调用计数为 0；旧 MCP 音乐 payload 确定性拒绝。

### Batch 3：路线级能力、参考准入与 engine 契约

目标：从“music ready”升级为“具体 route 是否能兑现具体计划”。

工作项：

1. 扩展 runtime overview，返回 route readiness/limitation/blocker。
2. 实现 `ArrangementRouteResolver`，每个 job 启动前重新验证，防止排队后模型目录变化。
3. 实现 `ReferenceUsePolicy`，只接受已在 ProjectDocument 登记且 rights/hash/质量 scope 通过的 asset。
4. single mix/LM/support layer/base/stem 分别评估，不相互借用 capability。
5. guarded 不可满足时在 dispatcher/worker 前阻断；只有专家 candidate-only 可以使用明确标记限制的单混音预览。

建议修改范围：`crates/application`、`crates/infrastructure`、runtime/modelpack、IPC/MCP capability tests。

退出标准：unsupported route 不启动 worker、不创建伪成功 job；参考 scope 不合格时不读取音频；本机 1.7B 成功不导致 base route ready。

### Batch 4A：七风格素材缺口补齐与 intake

目标：把素材不足纳入本轮开发，而不是只输出 blocker 后结束。

工作项：

1. 按七个风格逐项盘点 drum/percussion、bass、harmony、motif/countermelody、texture、transition/fill 的已许可覆盖和音质。
2. 形成缺口清单与候选来源；优先选择允许商业使用并允许独立 ModelPack 再分发的素材。
3. 对登录、付费、禁止再分发或需要人工接受条款的来源暂停并请求用户确认；AI/软件不代签。
4. 对获准素材执行 virus/path/schema 检查、license receipt、rights record、SHA-256、catalog、SBOM/依赖锁定和来源快照。
5. 没有合适可分发素材时，评估并开发程序化鼓组/合成层，或设计“用户单独安装素材 ModelPack”的 fail-closed 合同。
6. 每个风格只有角色素材闭合后才可进入 arranger 实现，不允许用同一套场景铺底冒充七类覆盖。

建议修改范围：`workers/instrument-render` 的授权 catalog/intake、licenses/rights/schema/tests，以及经批准的新独立素材目录；不得覆写既有素材或音频。

退出标准：七个风格都有逐角色 ready/blocked 事实、完整许可/hash 证据；所有 ready 素材可离线重验，任何未知许可保持阻断。

### Batch 4B：七风格 section-aware arranger

目标：在已闭合素材和混音边界内实现 `popular-music-arranger-v1`。

工作项：

1. 实现 plan→内部安全事件投影、角色占用预算、进入退出和 transition/fill。
2. 为七个风格分别实现 profile 和段落模板，不共享一个只改名称的 preset。
3. 先实现无音高 rhythm/transition 的安全层，再为通过和声准入的素材实现 pitched roles。
4. pitched roles 必须有 chord map/adherence probe，无法闭合时阻断。
5. 写 role/event/license/frame manifest；增加取消、超时、清理和原子提升。
6. 为每个风格做 masking、和声冲突、全曲堆满和段落发展人工测试，不让机器分数替代听审。

建议修改范围：`workers/instrument-layer` 或新受限 worker、engine adapter、worker schema/tests；不得修改既有 5 preset 的历史语义。

退出标准：七个风格分别给出通过或精确 blocker。未通过的单一风格保持 guarded 阻断，但不影响已通过风格；不得回退到旧 preset 冒充完成。

### Batch 5：产品级编曲/结构代理分析

目标：把现有 source tool 升级为产品可调用、版本化、fail-closed 的分析端口。

工作项：

1. 新增 `MusicQualityAnalyzerPort`，复用现有 plan/technical QA 合同。
2. 增加 onset/low-band/chroma/spectral/stereo/boundary/self-similarity/loudness-only proxies。
3. 输出三态代理结果和逐 section 证据；不写人工分数。
4. analyzer 失败写 `proxy_inconclusive_pending_human_review` 或稳定错误，不能成功放行。
5. 校准集由人工标注；阈值与算法版本入 hash。

建议修改范围：`tools/music` 的可复用模块、应用/infrastructure adapter、schemas、fixtures/tests；如引入依赖，先做离线许可/SBOM/lock 审查。

退出标准：《双声道》只读负例不会进入 final；合成“只改变音量”夹具被拒绝；显式极简但有结构变化的夹具不会因“层少”被无条件判坏；任何机器 pass 仍为 pending human。

### Batch 6：人工听审、整改闭环与产品状态

目标：普通生成链路具备真实的最终听审状态，而不是旁路工具。

工作项：

1. 桌面端增加候选池、段落标记、代理提示以及“使用这个版本 / 再生成一个”；普通抽卡不要求填写专业评分。
2. 人工记录必须声明 reviewer kind=human；软件不自动填分。
3. MCP v2 增加只读质量查询、候选谱系和明确的人工作出处置合同；未来总控不能伪造 human。
4. `arrangement_density`、`structure_progression` 生成结构化整改建议；每次抽卡使用新 seed/attempt，保留旧候选。
5. 同一创作者完整听审后可接受普通项目候选；带 proxy 告警的接受单独标记。普通项目接受与 source-quality-90 双人审核分离。

退出标准：未听审不能变 final；“再生成一个”不覆盖旧 WAV；带告警接受可追溯且不能升级 90 分；所有 attempt 可比较和追溯。

### Batch 7：分阶段启用与回归

目标：安全上线，不靠一次大迁移切断现有开发链路。

1. 先以 feature gate 在 sourceDevelopment 开启 v2 计划和质量状态，不保留旧音乐外部合同。
2. 简单/高级始终固定 guarded 全曲；未 ready 的风格显示精确 blocker，不静默切单混音。
3. 专家开放 candidate-only 的全曲/section/layer 预览和 intentional minimal；最终全曲仍走 guarded。
4. 各风格独立达到第 16 节验收后逐项开放，不要求未完成风格拖住已完成风格，也不虚报全覆盖。
5. 不做安装/发布/RAR；portable 行为只做源码测试夹具。

## 13. 测试矩阵

| 层级 | 必测场景 |
|---|---|
| Schema | 缺字段、unknown field、非法枚举、超长文本、frame 溢出/重叠、空 section、非法 transition、意外路径/URL/命令 |
| 语义解耦 | restrained+balanced、restrained+minimal、belting+minimal、instrumental+evolving；只允许相应轴变化 |
| 计划不变量 | voice+rhythm-only 拒绝、响度-only delta 拒绝、final chorus 无变化拒绝、全层全曲常开拒绝、显式 minimal 有真实发展允许 |
| 模式权限 | simple/advanced 只能 guarded+full-song；expert 才能 candidate-only、section/layer 和 intentional minimal；UI、IPC、application、MCP 四层都不能绕过 |
| 七风格 | 摇滚、R&B、民谣、说唱、EDM、主流流行、流行抒情分别具有素材闭合、角色模板、段落发展和人工听审夹具 |
| Expert 网络 | 本地输入错/ModelPack 缺失/route blocked 均在 Prompt Writer 前失败；`test_prompt_writer` 保持仅测试 provider 的既有例外 |
| MCP v2 | 旧音乐 payload 确定性拒绝；profile/qualityPolicy/renderScope/reference/compiler version 参与 fingerprint；冲突返回稳定错误；delivery 不越界 |
| 素材 intake | 许可未知、禁止再分发、hash 不符、catalog/rights 缺失均阻断；获准素材可离线重验，不自动接受条款 |
| Runtime | turbo ready 不代表 LM/base ready；排队后 pack 改变再次阻断；portable/sourceDevelopment 规则保持 |
| Reference | 未登记 asset、hash 不符、rights 不符、scope 未审核、全局参考不隔离时均拒绝 |
| Worker | role/event 闭合、48 kHz frame-exact、取消/超时/OOM/残留清理、未知 preset/path/command fail-closed |
| Harmony/masking | chord mismatch 阻断 pitched layer；无 vocal stem 时 masking 为 unknown 而非 pass |
| Analyzer | 技术坏音频、只变响度、flat onset、段落边界无 novelty、可接受发展、intentional minimal；失败/超时为 inconclusive |
| 状态机 | render success≠quality success；proxy reject/pass/inconclusive；使用此版本/再生成一个；带警告接受；重启恢复；新抽卡不覆盖 |
| UI | 简单/高级直接 guarded 全曲；专家预览范围；候选池、代理警告、使用/再生成；表单和历史候选保留；pending 不显示最终成功 |
| 回归 | 现有 SFX 不受影响；现有 ModelPack admission、单 GPU dispatcher、48 kHz、Prompt Writer 网络边界继续通过 |

每个 Batch 至少执行：

```powershell
cargo fmt --check
cargo check --workspace --locked --offline
cargo test --workspace --locked --offline
npm.cmd run check:workspace
npm.cmd test
npm.cmd run build --workspace apps/desktop
python -m compileall workers tools
git diff --check
```

GPU/真实模型验收单独执行：必须用户明确授权、离线、写入全新 staging 目录、记录 seed/argv/model revision/hash，不覆盖 `outputs/double-channel`。

## 14. 工程规范与注意事项

1. UI 不实现权威计划逻辑；所有入口都调用应用层同一编译器。
2. 远端 Prompt Writer 继续只返回 prompt/lyrics；不要为方便而增加隐藏控制字段。
3. 不原地改变 ProjectDocument v1 语义；音乐生成外部合同直接升级为破坏性 v2，只提供一次性明确迁移，不维护旧音乐 wire 兼容分支。
4. 外部 JSON、MCP、worker 输入全都严格拒绝未知字段；所有集合和文本有上限。
5. 不能以 message 文本解析 typed error；IPC/MCP structured fields 保持一致。
6. 不能把本地目录存在、Think=true、LM loaded 或技术 QA pass 当成角色履约证据。
7. `instrumentLayer` 是执行提示，不是质量证明；只有事件 manifest 和人工听审能补充证据。
8. 机器不得创建 human reviewer、人工分数、人工批准或 source-quality-90 结论。
9. 同一创作者可以接受普通项目候选，但必须完整试听并执行明确动作；机器告警仍需保留，不能伪装成无告警通过。
10. 不删除、覆盖或“修正”旧 evidence；每次抽卡追加 hash-linked attempt，候选只由用户显式清理。
11. 不清理当前脏工作树，不覆盖用户未提交修改；每批先做 scoped diff 审计。
12. 不触碰发布、签名、安装、RAR 和 `BBBBILD_SOUND`。
13. 新依赖和素材先过许可证、rights、SBOM、offline lock；运行时不得隐式联网下载。

## 15. 证据、回滚与失败处理

### 15.1 每批证据

- 合同/算法/编译器版本和 canonical hash；
- 测试命令、返回码、环境和跳过项；
- route capability snapshot；
- worker 输入投影、事件 manifest、输出 hash；
- proxy 指标和三态结果；
- 人工记录仅由真实 reviewer 提交；
- 源音频及派生音频父 hash。

### 15.2 回滚原则

- schema 和 ProjectDocument 迁移只做加法；v2 写入失败保持原文档不变。
- section-aware worker 异常时禁用该 route，让 guarded 请求阻断；不能静默退回单混音并显示成功。
- analyzer 异常时回滚为 `pending_human_review/inconclusive`，不能回滚为 final。
- UI/MCP v2 出现问题时关闭对应新入口并显示 blocker，不恢复已废弃的旧音乐合同。
- 已生成候选和证据保留，可标记 superseded，不删除。

## 16. 最终验收标准

本计划只有在以下条件全部满足后才可标记“防复发风险已关闭”：

1. 简单和高级固定 guarded 全曲、专家独占预览和极简编曲，且无后端绕过路径。
2. guarded/candidate-only 与 full-song/section/layer 正交；克制演唱/稀疏编曲解耦回归全部通过。
3. 摇滚、R&B、民谣、说唱、EDM、主流流行、流行抒情分别完成素材、许可、角色模板、执行和人工听审验收；未通过的风格不虚报 ready。
4. guarded profile 在不具备可信 route 时提交前阻断；具备 route 时有计划→事件→音频证据闭合。
5. 未通过编曲/结构听审的参考候选不能作为全局参考进入 guarded route。
6. 《双声道》人工标注负例在只读校准中不会出现任何自动 final。
7. 机器代理不能代替人工最终听审；同一创作者可以接受普通项目候选，带 proxy 告警时必须保留警告且不能升级 90 分。
8. “再生成一个”创建新 seed/attempt、不覆盖旧音频；候选池在重启后可恢复，磁盘不足时 fail-closed 提示。
9. 破坏性 MCP v2 合同拒绝旧音乐 payload；ProjectDocument、MCP 幂等、managed delivery、48 kHz frame 和 ModelPack admission 全部回归通过。
10. 无网络越界、自动条款接受、路径注入、许可缺口或旧 evidence 覆盖。

## 17. 已确认的产品决策

1. **质量策略与渲染范围分离**：`arrangement_guarded/candidate_only` 不表示音频长短；`full_song/section/layer` 单独表示渲染范围。
2. **模式权限**：简单和高级固定 guarded 直接生成全曲；专家提供 candidate-only 的全曲/section/layer 预览，并可提交最终 guarded 全曲。
3. **极简权限**：`intentional-minimal-v1` 只允许专家模式；简单和高级的 sparse/minimal 冲突请求由后端拒绝并引导专家模式。
4. **首批风格范围**：同一轮覆盖摇滚、R&B、民谣、说唱、EDM、主流流行和流行抒情，架构保留继续扩展能力。
5. **素材缺口同轮解决**：完成盘点后继续做合法素材来源确认、intake 和接入；允许商业使用/再分发优先，付费、登录或特殊条款单独请示，AI/软件不代签。
6. **普通用户抽卡**：同一创作者完整试听后可“使用这个版本”，不喜欢则“再生成一个”；每次是新 attempt，旧候选不覆盖。
7. **质量认证分层**：普通项目不要求专业评分；`source_quality_90` 仍使用原有独立人工复核，不由普通抽卡接受自动升级。
8. **破坏性新接口**：音乐 MCP 直接升级 v2，不保留旧合同兼容；本轮只把 Timbre 自身和 MCP 服务端做好，总控客户端以后另行开发。

上述产品决策已冻结。只有用户进一步明确授权“开始开发”后，才从 Batch 0 实施。
