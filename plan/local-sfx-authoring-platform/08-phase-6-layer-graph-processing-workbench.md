# Phase 6：因果分层与综合处理工作台

## 1. 目标

先用 1–4 层证明不同本地来源能按因果角色真正组合，而不是一开始建设 16 层 DAW。整合的核心仍是不可变音源、因果层图、确定性组合和可审计比较。

## 2. 复用与扩展

复用现有 `timbre.sfx-postproduction`、managed artifact、48 kHz compositor、mastering audit 和 ProjectDocument CAS。新增版本只表达旧合同缺少的内容：engine-native identity、manual intake、phase/causal role、rights propagation 和多引擎 provenance。

现有 postproduction 只接受旧 generation/review source，因此必须先实现 `ReviewedSourceAuthorityV2` discriminated union；local/manual/open-benchmark 分支各自从所属 owner 重验 source closure，不能伪装成 ModelPack candidate。不得建立第二套 mixer 事实源，也不得把历史 composition 原地升级后改变含义。

Phase 6A 先实现 `GeneralGameSourceLayerReviewPackBuilder`、write-once submission endpoint 与 `GeneralGameSourceLayerEligibilityService`；general/game postproduction 的每个 source 必须在目标 composition spec/phase/causal role 上取得 `usableAsLayer=true`。未审 source 只能进入隔离的 provisional preview，不能注册 ProjectAsset、导出 master 或取得资格。本计划禁止完整 system-interaction cue 作为 postproduction layer，不能把现有 `productionUsable` 当成 `usableAsLayer`。系统音效的内部 causal graph 可以作为 renderer 实现细节，但最终整条 candidate 仍走现有 system pipeline。Phase 8 对完成后的 composition 再做 final exact qualification。

Layer eligibility 是角色适配判断，不是成品判断：五项 `roleIntelligibility/causalFit/pollutionFree/comfort/editSuitability`、rights 与 exact bindings 全通过，且 confidence=high、complete=true，唯一 service 才写 `usableAsLayer=true`。support/tail source 不需要独自表达完整事件；receipt 也不能进入 final supported inventory。

## 3. `SfxCausalLayerGraphV2`

顶层包含：

- source event score 与 theme envelope hashes；
- MVP 1–4 个 layer；扩展 profile 才允许 5–16 层；
- 显式 DAG edge；
- composition duration、channel layout 和 render policy；
- rights intersection；
- revision parent 与 canonical hash。

每层包含：

- managed source artifact；
- source engine/tool closure；
- `phaseId`；
- `causalRole = primary | support | transition | tail | space`；
- 独立的现有 `acousticLayerRole`；二者不隐式互相映射；
- offset/trim/gain/pan/fade；
- 允许的 deterministic processor；
- `audibilityPurpose` 与 removal consequence；
- bypass/solo 只作为 UI 状态，不改变已保存 revision。

## 4. 组合规则

- 一个可听撞击不能由多个未声明 primary 叠成“更厚”；
- support 层不得形成新的独立事件；
- UI 单对象声音默认最多一个 primary body；
- magic 多阶段允许不同 source family，但 charge/release/impact/tail 必须完整并有能量关系；
- space 不得用长混响制造事件逻辑；
- layer offset 与 phase window 必须一致；
- rights 采用最严格交集，任何输入禁止训练则组合也禁止训练。

## 5. 处理器分层

### 5.1 Composition effects

MVP 只实现 trim、offset、gain、pan 和 fade。创作性 filter、convolution、delay/early reflection 属于扩展 profile：只有 Q2 证明最小组合器有价值、且冻结具体声音问题后才实现；它们必须绑定 layer/phase/score、processor closure 与新 composition master，并对最终 audible output 重新人审。IR 必须是权利明确的本地资产。

### 5.2 Delivery safety

只允许必要的 deterministic resample、DC removal、边界 fade、attenuation-only peak ceiling 和已冻结的防超声/次声安全滤波。它不能增加响度、空间、材料身份或事件阶段。

两层都不引入隐藏 AI enhancer、远端处理或 loudness gain-up。

每个 processor 有 schema、source/version hash、参数和 before/after metrics。Mastering 不能制造缺失的 phase，也不能把素材身份修饰成另一种材料。任何可听输出都绑定自己的 exact hash。

## 6. 编辑与比较

工作台支持：

- phase 时间轴；
- 层颜色按 causal role 而非 provider；
- solo/bypass A/B；
- 两个 revision 的匿名试听；
- 显示每层来源与权利但在正式 blind page 隐藏 provider；
- 保存新 revision，不覆盖旧 master；
- 从 reject revision fork 时保留完整负向 lineage。

## 7. 渲染

Renderer 只读取已验证 managed source。所有时间转换为 48 kHz integer frames，内部使用足够精度累加，最终量化 PCM24。输出包含 source list、graph hash、processor closure、frames、peak/clip/DC、WAV hash 与 render receipt。

## 8. 测试

- DAG cycle、缺 phase、无 primary、多 primary、越界 trim、rights 升级拒绝；
- 同图重渲 byte-identical；
- layer 顺序变化但语义等价时 canonical rule 明确；
- source 替换/processor 漂移改变 composition hash；
- bypass/solo 不污染 saved revision；
- crash 不覆盖旧 master；
- MVP 1/4 层、mono/stereo、极短 UI、多阶段 magic 边界；扩展 profile 再测 16 层；
- eligibility package/response rebind、重复提交、覆盖与断电写入失败均 fail closed；
- 人工 reject 后不能把同 master 重签成新候选。

## 9. 完成标准

fixture 只能结束为 `general_compositor_mechanics_complete`。至少一个真实的 non-system general/game source 取得 `usableAsLayer=true` 并完成 1–4 层组合闭环，才是 `core_single_source_integration_complete`；至少两个不同 source kind 才是 `multi_source_integration_complete`。16 层和高级 processor 不属于 MVP 完成条件。第一方完整 system cue 只证明 system renderer/internal graph，不计为这里的 source。
