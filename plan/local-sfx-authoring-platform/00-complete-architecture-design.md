# Timbre 本地音效创作平台完整设计

> 文档状态：设计基线，尚未授予下载、购买、安装、激活、生成、训练或生产发布权限
>
> 日期：2026-08-27
>
> 适用版本：Timbre 1.1 源码开发阶段
>
> 下一份文件：[01-development-roadmap.md](./01-development-roadmap.md)

## 1. 产品定义

本项目要开发的不是“几个外部软件的启动器”，也不是“把提示词转发给在线服务”的聚合页面。目标是一套完全在本机完成音效设计、生成、导入、分层组合、审核和资产入库的创作平台：

- 第一方程序化引擎在 Timbre 仓库内实现，可由严格 CLI 和应用端直接调用；
- 用户依法安装并持有许可的 GameSynth 可作为本地自动化创作引擎；
- Tsugi DSP、Krotos 等没有已验证自动化合同的工具通过人工创作与受控导入接入；
- UI SFX 等开放项目只作为本地、可冻结的盲听基线，不自动成为产品资产；
- 已有 Stable Audio 3 路线作为独立的模型生成 provider 保留，不作为任何本地程序化引擎的隐藏 fallback；
- 所有声音最终都经过同一套资产谱系、人工听审和项目持久化合同。

“本地部署”不等于把第三方专有软件的二进制复制进仓库。第一方引擎属于源码树；第三方闭源软件由用户安装在本机，Timbre 只保存经许可的本地绑定、版本、能力和文件指纹。

## 2. 设计目标

### 2.1 必须实现

1. 一个 provider-neutral 的声音任务合同：先描述事件、因果阶段、材料、空间、时长和禁用解释，再选择引擎。
2. 一个真正可复现的第一方程序化生成 CLI，而不是对 ChipTone 网页的抓取或逆向包装。
3. 一个按能力选择本地引擎的注册表，能够区分自动引擎、人工工具、模型 provider 和参考库。
4. 一个按因果角色组织层的音效工作台；每一层必须说明它在事件中做什么。
5. 一个把原始渲染、转换输入、composition effects、delivery safety 和交付文件分别冻结的资产系统。
6. 一个只由人耳授予质量资格的盲听流程；机器只判断技术完整和是否值得试听。
7. 一个权利与网络门禁：许可证、可自动化性、能否公开服务、能否进入训练集必须逐项记录。
8. 与现有 `ProjectDocument`、48 kHz integer-frame 时间轴、受控相对路径和安全本地 worker 对齐。

### 2.2 明确不做

- 不提供破解、补丁、许可证绕过或试用期绕过。
- 不逆向、反编译或复制 GameSynth、ChipTone、Tsugi DSP、Krotos 的专有实现与界面。
- 不把网页自动化当作正式音频引擎合同。
- 不把远端音频 API 引入产品运行时。
- 不把任何第三方输出自动加入 LoRA 或全量训练语料。
- 不用一个统一的“风格/明亮度/未来感”旋钮覆盖所有引擎。
- 不让机器评分、编译成功或无削波替代人工质量结论。
- 不在本计划内恢复已经停止的 Stable Audio 3 Prompt 文字迭代，也不自动开始 adapter 训练。
- 不把 VberAI 纳入当前范围。

## 3. 核心原则

### 3.1 事件先于引擎

每次生成先建立 `SfxIntent` 与 `SfxEventScore`。它们说明用户行为、系统结果、阶段顺序、可听对象和边界。引擎只能实现既定设计，不能反过来用自身 preset 决定事件是什么。

### 3.2 机制先于形容词

引擎选择按声音机制进行，例如：接触与共振、双稳态机械动作、带限数字振荡、颗粒运动、流体/噪声、采样重组、模型生成。`soft`、`magic`、`futuristic` 等词不能直接映射为全局滤波器。

### 3.3 统一合同，不统一算法

平台统一以下内容：任务、作业、资产、谱系、权利、审核、交付。平台不要求不同引擎共享载波、源模型、包络骨架或事件语法。

### 3.4 原件不可变，派生物可追溯

每个渲染原件只写一次。重采样、组合、母带和试听转码都创建新身份，不能覆盖源文件。每个派生物记录输入 SHA-256、算法版本、参数、输出 SHA-256。

### 3.5 人耳是质量权威

技术检查可阻止静音、削波、错格式、错哈希、非法相位和危险响度进入试听，但只能产生 `eligible_for_bounded_human_review`。只有人工六维字段、quality tier、confidence 和原始文字能授予窄范围资格。

### 3.6 纵切先于平台广度

先完成“一条事件、一个机制、一个 renderer、一个 exact review”的最小闭环，再增加第二个机制、第三方工具或复杂工作台。任何新 schema、port、processor 或 UI 页面都必须由当前纵切无法表达的具体 gap 触发；不得为了“以后可能需要”一次性实现全部抽象。

GameSynth 自动化、UI SFX benchmark、16 层图、convolution/delay 和公开 MCP 都是扩展轨，不阻塞核心 MVP。核心 MVP 允许第三方工具诚实缺失，也允许首条声音被人耳 reject；它必须证明系统能生成、审计、听审、停止和保存真实结论。

## 4. 总体架构

```text
Product event / user brief
        |
        v
SfxIntent + SfxEventScore + Theme/Material/Profile envelope
        |
        v
Capability Resolver -----> LocalSfxEngineRegistry + Rights/Network policy
        |
        +--> First-party procedural CLI
        +--> GameSynth local API/CLI adapter (optional)
        +--> Manual/self-owned authoring intake (core)
        +--> Local benchmark (UI SFX, optional)
        +--> Existing model-generated provider (separate authority)
        |
        v
Immutable source artifacts + render receipts
        |
        +--> system-interaction: existing Pipeline/gates/review/asset service
        |          |
        |          v
        |    Exact system cell or negative evidence
        |
        +--> general/game: source/layer eligibility gate
                   |
                   v
             Causal Layer Graph / deterministic compositor
                   |
                   v
             Composition effects + delivery-safety derivative
                   |
                   v
             Hash-bound final blind listening review
                   |
                   v
             Exact-scope qualification -> ProjectDocument managed asset
```

系统分为五层：

1. **领域设计层**：事件语义、阶段、主题和材料。
2. **生成层**：不同本地引擎与人工工具。
3. **资产与组合层**：不可变音频、层图和处理谱系。
4. **审核与资格层**：技术门禁、人耳门禁、窄范围支持清单。
5. **产品与编排层**：Desktop、IPC/MCP、`ProjectDocument` 和本地任务状态。

## 5. 领域合同

### 5.1 `SfxIntentV1`

必须包含：

- `eventId`、用户动作、可见结果和播放时机；
- 频率、显著性、是否可打断、是否可逆；
- 目标时长与最小/最大时长；
- 成功时闭眼应听到的事件解释；
- 禁止解释，例如通知、奖励、枪击、激光炮、第二次撞击、长混响；
- 适用播放设备和重复场景。

### 5.2 `SfxEventScoreV1`

它是声音的因果时间表，而非抽象提示词：

- 按领域 profile 限制的有序 phase；system interaction 继续遵守现有 1–3 phase 约束，其他领域不得借通用合同放宽它；
- 每个 phase 的动作、声源、状态模型、可听角色和时间范围；
- phase 之间的连续转移、能量传递或明确分界；
- 每个可听层必须归属于一个 phase 和因果角色；
- `primary`, `support`, `transition`, `tail`, `space` 等角色不可互相冒充。

### 5.3 `SfxThemeEnvelopeV1`

主题不是 EQ preset。它冻结材料词汇、动作词汇、空间、响度层级、重复策略、允许的引擎族和禁止的结构。资格只覆盖听过的 exact event/spec/theme/material/profile/compiler envelope。

### 5.4 领域权威路由

新平台只增加 orchestration、engine provenance、rights 与 artifact closure，不新建第二套声音资格权威：

- `system_interaction` 必须绑定现有 Catalog/root slot、`timbre_system_sound_event_score_v1`、Rust `SystemInteractionCandidatePipeline`、causal-audibility/radiation gates、现有 review-pack constructor 与 `SystemInteractionReviewedCandidateAssetService`；
- 第一方 CLI 只是该 pipeline 的 renderer 实现之一，不能绕过 existing target/score/preflight/review；
- 游戏技能、魔法和 cinematic SFX 不伪装成 system-interaction；它们走独立的 model-generated/game-SFX domain authority；
- 新 `exact-scope` 合同只是既有人工决定的投影与跨 provider 索引，不能自行授予资格。

## 6. 本地引擎注册表

`LocalSfxEngineManifestV1` 至少记录：

- `engineId`、`engineKind`、版本与实现身份；
- 本地安装模式：`repository_owned`、`user_installed`、`manual_only`、`reference_only`；
- 可支持的机制、事件拓扑、时长、声道、采样率和输出格式；
- seed 与确定性声明；
- 自动化方式：进程 CLI、stdio、localhost TCP、人工导入或不可自动化；
- 可执行文件/源码/配置/关键资产的 bytes 与 SHA-256；
- 许可证证据、权利矩阵和最后复核日期；
- 网络验证行为、离线复验状态和公开服务限制；
- 纯运行状态。

Registry 另行连接只读 `exactQualifiedCells[]` projection；它不属于 engine manifest。每个 cell 绑定 event/spec/theme/material/profile/compiler/engine/artifact/review closure。

运行状态只能取以下有限集合：

- `missing`
- `installed_unverified`
- `available_manual`
- `available_automated`
- `blocked_license`
- `blocked_network_validation`
- `blocked_offline_unverified`
- `blocked_rights`
- `retired`

`AuthoringResolver` 根据 mechanism capability 选择可用于开发 unqualified candidate 的引擎，并强制 `productionReachable=false`。`ProductionResolver` 只读取 exact qualified cells。两者无匹配时都返回结构化阻断，不得转而调用模型或其他引擎。

引擎本身永不获得全局质量资格。同一个引擎可以同时拥有“`select` exact cell 已合格”“`dismiss` 未审”“`error` 已拒绝”三种 item 状态；same-bytes 退休属于 candidate disposition，不属于引擎运行状态。

## 7. 引擎与工具角色

### 7.1 第一方程序化 CLI

这是平台的核心可开发资产。它必须从公共、通用的 DSP 原理 clean-room 实现，不能复制 ChipTone 或商业工具的源码、布局、参数集合和 preset。

规划中的引擎族分为三个独立实现身份：

1. `band_limited_digital_event`：复古/数字瞬态、有限谐波、受控噪声和明确逻辑包络；
2. `modal_contact_body`：接触激励、材料模态、辐射与阻尼；
3. `mechanical_state_transition`：弹簧/质量/双稳态/卡扣等连续状态变化。

每族使用独立 renderer、参数 schema、source hash 和机器门禁。公共 CLI 只负责分派、I/O、安全和 receipt，不允许一个 renderer 通过换 preset 冒充三个机制。首个纵切只实现与冻结事件最匹配的一族；在该纵切完成技术闭包和一次 exact 人耳结论前，不同时开发另外两族。

### 7.2 GameSynth 本地适配器

GameSynth 是用户安装和授权的闭源本地创作工具。官方提供 localhost TCP API，能够查询版本/模型、加载 patch、设置参数与曲线、选择 variation、渲染 patch。适配器只在以下条件全部满足后进入自动化：

- 用户自行完成购买、安装、许可接受和激活；
- exact 版本与 API 命令集已冻结；
- 仅连接 `127.0.0.1`，不开放公网；
- patch 来源、所有权和权利字段清楚；
- 离线/许可证行为完成单独实机复验；
- 输出不进入 ML 训练，除非取得 Tsugi 书面授权。

无法满足时保留 `available_manual`，不能伪装成无网络的产品运行时引擎。

### 7.3 Tsugi DSP 工具

DSP Fantasy、Sci-Fi、Motion、Action 是独立的本地人工设计工具。当前没有已验证的无人值守 CLI 合同，而且官方说明这些产品需要联网做许可证验证。平台通过显式人工导入接入：用户在工具中设计并导出 WAV，Timbre 校验并记录来源、工具版本、参数/工程文件证据和使用权。

其输出可用于项目，但不得自动进入可再销售声音库或训练集。任何自动化、离线运行或长期无人值守结论都必须由后续实机证据授予。

### 7.4 Krotos

Krotos 当前定位为人工工作流学习与已授权音频导入，不是 Timbre 的自动生成 runtime。试用版与教育许可必须走官方渠道；禁止破解。受限 demo、带噪/语音水印或禁用保存的输出只能标记 `evaluation_only`，不得进入质量资格和产品资产。

### 7.5 ChipTone

ChipTone 是有价值的复古声音设计参考，官方页面允许其生成声音按 CC0 使用，但没有已确认的官方 CLI/API/源码发布。Timbre 不对其网页或二进制做逆向封装，也不命名“ChipTone CLI”。第一方 CLI 只借鉴可自由使用的通用 sfxr 类设计思想，并以自己的合同、算法和测试实现。

### 7.6 UI SFX

外部 `romainsimon/uisfx` 是一个独立的开放项目，不等同于本仓库以前失败的系统音效生成链。它可作为固定 commit 的本地确定性参考。当前上游声明代码 MIT，并仅把 `packages/uisfx/sounds` 内的程序化音频置于 CC0；`.generated` 中 provider-backed research/evaluation output 不在该声明内。上游 portable assets 可能是 MP3/OGG，Timbre 的 PCM24 WAV 必须作为有转换 receipt 的派生物，不能冒充上游原件。首次接入只做盲听 benchmark；未通过本项目的人耳标准就不能成为运行时 preset、校准集或训练标签。

### 7.7 模型生成 provider

Stable Audio 3 等模型生成保留在现有 provider 路径：模型身份、request、model-native audio、重采样、delivery-safety processing 和 review 单独闭合。模型不得被本地程序化引擎静默调用，也不能在某个本地工具失败时自动 fallback。

## 8. 权利与网络策略

每个引擎、patch、输入样本和输出资产都有 `SfxRightsDecisionV1`。每个权利项不是裸布尔，而是：

```text
{ decision, sourceClass, conditions, requiredNotice,
  attribution, expiry, evidenceClause, evidenceVersion, evidenceSha256 }
```

用途至少拆分为：

- `evaluationListening`
- `sourceDevelopment`
- `finalProductNoncommercial`
- `finalProductCommercial`
- `binaryRedistribution`
- `patchRedistribution`
- `soundLibraryRedistribution`
- `modelTraining`
- `automation`
- `publicService`
- `networkValidation`

decision metadata 另含 `reviewedAt`、`decisionRevision` 与 `supersedes`。

任何 `unknown` 都按禁止处理。当前整个平台固定 `trainingIntakeAuthority=false`，没有训练 route。未来只有独立训练计划建立专用 training root、immutable allowlist、rights hash gate 与用户授权后，`modelTraining=allowed` 的 exact 音频才可能进入训练 intake。

Timbre 的产品运行时继续遵守本地音频生成和无远程音频 fallback 原则。根网络政策当前只允许 Prompt Writer；用户一次运行授权不能改变这一基线。需要在线许可证验证的第三方软件只属于 source-development 工具。任何自动适配前必须先批准独立 ADR：联网者是用户启动的 vendor process，Timbre 只连 loopback，portable runtime 与无人值守 MCP 保持阻断。

## 9. 作业、资产与文件身份

### 9.1 执行状态与跨 owner 投影

`SfxAuthoringJobV1` 只拥有执行 attempt，不吞并 composition/review 状态。自动执行状态机是：

```text
planned -> preflight_blocked
planned -> preflight_passed -> execution_started -> rendered
                                             \-> failed_after_start_non_retryable
```

人工导入状态机是：

```text
intake_planned -> intake_blocked
intake_planned -> source_selected -> imported
                                \-> import_failed
```

跨 owner 只保存 hash reference，并由 domain router 投影合法后续：system 的 `rendered` 进入 existing system review authority，不经过 composition；non-system general/game 的 `rendered|imported` 进入 layer review，只有 `usableAsLayer=true` 才能进入 composition，随后才进入 final review。`composition_ready`、`review_ready`、`human_accepted_exact_scope | human_rejected | retired` 分别属于 postproduction/review/qualification owner，不回写为 authoring job 状态。

首次执行前必须原子写入 `execution_started`。进程崩溃后的不确定执行不可自动补跑；重试必须产生新 attempt 与新资产身份。

### 9.2 音频身份

至少区分：

- `engine_native_raw`
- `normalized_composition_input_48k_pcm24`
- `composition_master_48k_pcm24`
- `transparent_delivery_final_48k_pcm24`
- `audition_derivative`

试听衍生物不能冒充生产原件。所有 WAV 必须严格解析 RIFF、采样率、位深、声道、frames、chunk 边界和 SHA-256。

## 10. 因果分层工作台

层图不是“把几个好听的文件叠起来”。每一层必须绑定：

- 一个不可变 source artifact；
- 一个事件 phase；
- 一个 causal role；
- trim、offset、gain、pan、fade 和允许的 composition effect；
- 为什么该层存在，以及移除后损失什么。

合同上限为 16 层，但 MVP constructor 只允许 1–4 层；扩展 gate 通过后才开放 5–16 层。DAG 不得有环。一个 UI 单对象事件通常只允许一个 primary source 和少量不可独立成事件的 support；游戏魔法可以有 charge/release/impact/tail 多阶段，但每层必须在完整流程中有位置。机器可检测第二个无授权 onset、阶段缺失、尾部截断和过度相似，不能判定“像不像魔法”。

### 10.1 Source/layer eligibility

正式进入 general/game composition 的每个真实 source，必须先接受独立的 layer-eligibility review。它绑定 source artifact、目标 composition spec、目标 phase 与 causal role，保存 `roleIntelligibility`、`causalFit`、`pollutionFree`、`comfort`、`editSuitability`、rights decision、confidence 和原始 notes。只有五个听感字段全部为 true、rights 允许当前用途、`decisionConfidence=high`、提交完整且所有绑定精确时，唯一 writer 才能派生 `usableAsLayer=true`。

这不是对 source 的独立成品资格：它不要求一个 support/tail layer 自己表达完整事件，也不授予 production qualification。完整 system-interaction cue 不进入这条通用 layer route。

## 11. 人工试听与资格

试听包采用匿名、hash-bound、write-once 合同。用户每次点击只播放一遍；播放结束后可任意手动重听，不要求连续播放 N 次，也不把重听次数作为质量门槛。页面必须显示 outcome、因果阶段、机制/材料、目标身份和禁止解释，只隐藏 provider 身份。

每条至少保存：

- 事件清晰度；
- 因果连贯性；
- 主题身份清晰度；
- 舒适度；
- 重复适用性；
- 生产可用性；
- `reject | marginal | solid | exceptional`；
- `low | medium | high` confidence；
- 原始 notes，不 trim、不改写。

每份答卷还必须绑定实际被评分的 `{servedArtifactSha256,mediaType,codecOrContainer,artifactRole}`；只有 WAV 才额外要求 `servedWavSha256`。原件、delivery derivative 和 attenuation-only comparison derivative 是不同 item；pair preference 不能授予任一单体资格。如果同时提供两种音频，必须分别记录播放证据和逐维评分。

资格只允许两种结果：

1. `qualified_exact_scope`：绑定听过的 exact artifact/package/spec/theme/material/profile/compiler/engine closure；
2. `not_qualified`：保留负向证据，禁止同字节重新包装再送审。

## 12. Desktop、IPC 与本地编排

Desktop 提供四个工作区：事件设计、引擎与许可状态、层图编辑、盲听/资产提升。所有事实由现有 `ProjectDocument` 各 owner 扩展或其版本化 successor 持久化，不建立第二数据库，也不把相同对象双写到新扩展。

MCP/IPC 最多暴露：

- 查询本地引擎状态；
- 提交已验证的本地 authoring job；
- 查询作业/资产；
- 创建 composition proposal；
- 创建 review package。

外部调用不能传任意可执行文件、绝对输出路径、shell 片段或公网地址。闭源工具只允许本机私有使用，不提供面向公众的“生成即下载”服务。

## 13. 安全与故障模型

- 所有子进程使用 argv，不经过 shell；
- 可执行路径与工作目录先 canonicalize，并限制在受信安装根/任务 staging 根；
- Windows Job Object 负责进程树、取消、超时和资源上限；
- staging 写完并复验后原子 promote；
- localhost TCP 也要版本握手、命令 allowlist、超时、响应长度和编码限制；
- 运行前后复核 executable/source/patch SHA；漂移即阻断；
- 许可证弹窗、登录要求、网络错误和 demo 限制均是显式状态，禁止自动点击接受；
- 工具崩溃、未知是否已渲染、格式异常、哈希不符都不得自动换引擎。

## 14. 性能与资源边界

- 同一闭源工具默认单实例串行；
- 第一方 CLI 可按 CPU 预算并行，但同一 job 的输出顺序确定；
- composition effects 与 delivery safety 都以 48 kHz integer frames 计时并使用独立 ledger；
- MVP 单音最大 3 秒、1–4 层、立体声 PCM24；通过真实纵切、性能和人审后，扩展档才允许最大 10 秒、16 层；更长 ambience/loop 另立范围；
- 项目缓存按 content hash 去重，删除/迁移由独立清理任务授权；
- 不因磁盘压力覆盖原件或删掉人审证据。

## 15. 与现有系统的关系

本设计扩展而不替换以下现有权威：

- `ProjectDocument` 仍是编辑事实源；
- 现有 SFX provider、review 和 postproduction 合同继续有效；
- system-interaction Catalog 与 listening gate 继续决定系统音效语义和人工资格；
- ModelPack portable/source-development 分离继续约束模型；
- 当前没有完整合格主题，不能把新平台的“可生成”写成“已具备主题”。

实施时优先复用现有 application port、managed artifact、CAS、WAV QA 与 review 基础，不新建平行事实源；若旧合同无法表达 engine-native/手工导入/权利矩阵，则新增版本化扩展，不原地改变历史含义。

事实 owner 固定为：

| 事实 | 唯一 owner |
|---|---|
| 模型/既有 provider generation job | `timbre.generation` |
| 人工 review | `timbre.sfx-review` 或所属 system/game 领域 review authority |
| composition revision/mastering | `timbre.sfx-postproduction` 的兼容 v2 successor |
| 本地 engine/manual execution 与 source provenance | 新 `timbre.sfx-authoring-provenance` |
| qualification | 所属领域 authority；provenance 扩展只存 owner key/schema version/object SHA 引用 |

第一方/manual/open-benchmark source 进入 postproduction 时使用 discriminated `ReviewedSourceAuthorityV2`，各分支从自己的 owner 重载不可变 closure，禁止伪造 ModelPack、prompt plan 或旧 generation candidate。

## 16. 成功定义

核心 MVP 不是“能启动六个工具”，而是同时满足：

1. 第一方 CLI 可在断网环境从冻结 score 确定性生成并复现字节；
2. 一条真实 system candidate 经过现有 Rust authority 和 exact 人耳提交，pass/reject 都能诚实持久化；
3. 人工/自有本地音频导入 mechanics 能保存来源、权利与音频身份；
4. 1–4 层最小图、处理与 delivery closure 可复现；
5. Desktop/IPC 重启后从 `ProjectDocument` 恢复同一事实；
6. 同字节、同算法近变体和无权训练材料被 fail closed；
7. 所有产品音频在本地生成与交付，没有远程音频依赖。

完整多引擎平台是第二档：至少一个真实非-system source 通过 layer eligibility；至少一个可选第三方轨完成真实闭包或被明确选择为不实施；高级处理与 16 层扩展通过独立性能/质量门。核心 MVP 不因用户尚未购买商业工具而失败。

### 16.1 状态术语

- `operationalState`：工具是否能被本机调用，不含质量结论；
- `humanHighQualityPass`：一份 exact response 的机械谓词；
- `qualifiedExactCell`：由现有领域 authority 写入、绑定完整 closure 的合格单元；
- `supportedInventory`：所有 qualified exact cells 的只读投影；
- `qualificationGranted`：只允许出现在 exact cell/response projection，永不出现在 engine operational state。

## 17. 许可证事实快照

下列事实仅为 2026-08-27 的规划证据，执行前必须重新核对官方条款：

- GameSynth 官方 FAQ 与 API 文档说明本地 TCP 控制、联网许可验证和项目内使用；EULA 限制公开服务，并禁止未经书面授权将 patch/生成音频用于 ML 训练：<https://tsugi-studio.com/web/en/products-faq.html>、<https://tsugi-studio.com/web/gamesynth/api/en/commands.html>、<https://tsugi-studio.com/Software/EULAs/GameSynth%20Tool%20EULA%20(EN).pdf>。
- Tsugi DSP FAQ 说明 Fantasy/Sci-Fi/Motion/Action 需要联网许可验证；生成音频可用于项目，但不能作为声音库/素材包再分发：<https://tsugi-studio.com/web/en/products-faq.html>。
- ChipTone 官方页说明生成声音为 CC0，但未提供本计划可依赖的官方 CLI/API/source 合同：<https://sfbgames.itch.io/chiptone>。
- UI SFX 仓库声明代码 MIT；`LICENSE-AUDIO` 只覆盖 `packages/uisfx/sounds` 的程序化音频并排除 `.generated`。必须冻结 commit、许可原文、原生 MP3/OGG 或 render artifact 与逐文件证据：<https://github.com/romainsimon/uisfx>、<https://github.com/romainsimon/uisfx/blob/main/LICENSE-AUDIO>。
- Krotos 官方提供学生/教师教育折扣与受限 demo；本计划不使用非官方破解：<https://www.krotosaudio.com/support/faq/educational-discount/>、<https://www.krotosaudio.com/support/faq/i-start-demo/>。

## 18. 架构决策摘要

| 决策 | 结果 |
|---|---|
| 是否做在线音效 API 聚合 | 否 |
| 是否将第三方二进制纳入仓库 | 否 |
| 是否开发第一方本地 CLI | 是，clean-room |
| 是否自动化 GameSynth | 有许可且实机门禁通过后才是 |
| 是否自动化 Tsugi DSP/Krotos | 当前否，只做人工导入 |
| 是否直接包装 ChipTone | 否 |
| UI SFX 是否直接成为产品库 | 否，先盲测 |
| 模型失败是否 fallback 到程序化引擎 | 否 |
| 第三方输出是否可进训练集 | 默认否 |
| 最终质量权威 | 人工听审 |
