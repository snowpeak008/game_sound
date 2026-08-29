# Batch 1 任务书：应用层权威计划编译器与 ProjectDocument 原子持久化

> 状态：等待 Batch 0 独立验收通过后派发。  
> 执行者：子 Agent（Codex 5.6 Terra，max）。  
> 本文件是实现任务书，不是授权主 Agent 直接改源码。

## 1. 目标

在 Rust domain/application 层建立唯一的音乐请求 v2、`ArrangementIntent v1`、`SectionArrangementPlan v1` 与 `MusicQualityDisposition v1` 权威实现，使简单、专家、高级以及未来 MCP v2 服务端最终都调用同一确定性编译器与同一准入规则。

本批只完成“请求 -> 本地计划 -> ProjectDocument 原子事实 -> 可排队内部参数”的应用层闭环，不接桌面 UI、MCP wire、engine 路线选择、worker、素材、音频分析或真实生成。

## 2. 开始前必读与冻结输入

执行前必须完整阅读：

1. 根 `AGENTS.md`、`AI_README.md`、`knowledge/ai_memory/INDEX.md` 及其当前状态所要求的最新记忆；
2. `plan/pop-arrangement-quality/00-development-plan.md`；
3. `plan/pop-arrangement-quality/BATCH0-contract-freeze-brief.md`；
4. `plan/pop-arrangement-quality/BATCH0-amendment-02-vocal-advanced-brief.md`；
5. 经 amendment-02 独立复验后的 Batch 0 ADR 和五个 schema；
6. `.claude/plans/music-quality-optimization-v1.md`；
7. 当前 `crates/domain/src/project_document.rs`、`crates/application/src/generation.rs`、`crates/application/src/expert_generation.rs`、`crates/application/src/project_store.rs`；
8. `schemas/project/project-document.v1.schema.json` 和现有 ProjectDocument store/restart tests。

若 Batch 0 schema、ADR 和本任务书有冲突：先停止实现并向主 Agent报告，不得自行发明第三种语义。schema 字段名、枚举值和条件约束是本批 DTO 的 canonical wire 事实。

## 3. 允许与禁止范围

### 3.1 允许修改

- `crates/domain/src/**`：纯值对象、ProjectDocument extension 的 typed 聚合/校验；
- `crates/application/src/**`：请求 v2、编译器、use case、错误、原子持久化与内部 DTO 投影；
- `crates/infrastructure/src/project_document_store.rs` 及对应 restart tests：仅当证明现有 store 无法满足本批原子/恢复测试时，做最小修改；
- `crates/ipc/src/lib.rs`：仅可机械更新 `#[cfg(test)] TestProjectDocumentStore` 的 CAS trait 实现及其测试；不得修改任何 production IPC command/DTO/wire；
- `schemas/project/project-document.v1.schema.json`：只增加已由 Batch 0 ADR 冻结的 extension 约束，不改变 48 kHz、既有资产/时间线语义；
- 对应 Rust/Node contract tests 和最小 JSON fixtures；
- 本任务完成报告，不更新历史证据。

### 3.2 明确禁止

- 不改 `apps/desktop/**`、`crates/mcp-server/**`；除上节唯一 test-store 例外外，不改 `crates/ipc/**`；
- 不改 `workers/**`、模型、ModelPack、`offline-cache/**`、素材、许可证结论；
- 不改或重写 `outputs/double-channel/**` 及任何现有试听 WAV/manifest/metrics；
- 不运行 GPU、ACE、FFmpeg 或联网；
- 不接 Prompt Writer 网络；Prompt Writer 仍只产生 `prompt`/`lyrics` 文本，不能产生或控制本地计划字段；
- 不实现 candidate UI、人工听审 UI、proxy analyzer、arranger 或总控客户端；
- 不保留外部旧音乐请求的兼容分支，不将 v1 payload 猜测迁移为 v2 成功请求；
- 不清理、覆盖或回滚共享脏工作树的无关改动。

## 4. 必须实现的 domain/application 合同

### 4.1 严格 typed DTO

Rust 类型必须与 Batch 0 schema 一一对应，至少包括：

- `MusicGenerationRequestV2`；
- `ArrangementIntentV1`；
- `SectionArrangementPlanV1` 及 section/六角色/transition/motif/evidence 子类型；
- `MusicQualityDispositionV1`；
- `MusicDesignPlanV2` 的应用层聚合或明确的 typed 投影；
- `ProductMode`、`QualityPolicy`、`RenderScope`、严格 `RenderTarget`、六角色、`StyleProfileId`、`DensityProfileId` 等封闭枚举。

要求：

- serde 严格拒绝 unknown field；
- enum 不提供 `Other(String)`、宽松 lowercase、别名或静默默认；
- frame 均为非负 48 kHz integer sample frame，并维持既有 safe integer 上限；
- 外部 DTO 不包含模型路径、输出绝对路径、命令、worker 名称、SFZ 路径、任意 instrument ID；
- `prompt`/`lyrics` 只是音乐文本输入，不是 arrangement 参数控制器；
- `vocal_performance` 必须逐字段来自 request 的本地受限选择；不得从 description/lyrics/Prompt Writer 推断或覆盖；
- `advanced_controls` 只允许 advanced 且只能映射受限 render 参数；simple/expert 必须为 null，seed/attempt/instrument layer/model/path 永远不在其中；
- 不通过字符串 message 反向解析 typed error 字段。

### 4.2 模式权限必须在应用层执行

不能相信 UI/MCP 已过滤。应用层必须拒绝：

- simple/advanced 的 `candidate_only`；
- simple/advanced 的 `section` 或 `layer`；
- simple/advanced 的 `intentional-minimal-v1`；
- expert 的 guarded section/layer；guarded 只能是 full song；
- MCP/调用方仅凭 transport 身份绕过 product mode；
- unknown/legacy contract version。

simple/advanced 固定 canonical 为 `arrangement_guarded + full_song + balanced-v1`。expert 可提交 candidate-only full/section/layer，也可提交 guarded full song；只有 expert 可显式选择 intentional minimal。

`render_target` 必须在 typed validator 中再次执行：full-song 只能为 null；section 必须命中编译后计划中的真实 section ID；layer 必须命中真实 section ID，且 role 为六角色之一。不能因为 JSON Schema 已验证就跳过实际存在性校验。

### 4.3 “克制演唱”与“稀疏编曲”硬解耦

编译器必须分别处理 VocalPerformanceIntent 与 ArrangementIntent：

- `restrained`、`breathy`、`intimate`、`fragile` 只影响 vocal 表现投影；
- 不得由 mood、歌词、Prompt Writer caption 或上述词推导 sparse/minimal；
- balanced profile 下若 simple/advanced 原始文本含明确稀疏编曲指令，返回 typed `ARRANGEMENT_INTENT_CONFLICT`，保留用户文本并给出进入专家模式的 guidance；
- 冲突检测采用本地、版本化、可测试的受限词表/规则，不能联网，也不能大范围模糊情绪词；
- 必须有否定/上下文边界测试，至少证明“克制演唱但编曲丰满”不会误拦，并记录词表版本进入 canonical hash。

### 4.4 确定性 profile compiler

实现一个纯本地、版本化、确定性的编译器：

```text
MusicGenerationRequestV2
  -> validate_mode_policy_scope
  -> validate_text_arrangement_conflicts
  -> compile ArrangementIntentV1
  -> compile SectionArrangementPlanV1
  -> validate plan invariants
  -> canonical plan + compiler version + hash
```

必须覆盖七个独立 profile：

- `rock-balanced-v1`
- `rnb-balanced-v1`
- `folk-balanced-v1`
- `rap-balanced-v1`
- `edm-balanced-v1`
- `mainstream-pop-balanced-v1`
- `pop-ballad-balanced-v1`

不得只复制同一个模板改 `profile_id`。每个 profile 至少要有独立且经测试锁定的：

- section function/顺序规则；
- density arc；
- 六角色的 presence/activity/register/foreground 与 entry/exit；
- vocal space budget；
- transition/fill 窗口；
- motif 首现/复现/变奏或回答关系；
- chorus/final chorus 或该风格等价核心段落的非响度发展；
- bridge/breakdown/低密度段落的减法，避免全曲满载。

编译器计划只是“应当执行什么”，不得把角色标成已经由音频证明。`expectedObservableEvidence` 必须按当前可验证合同保守表达；route/worker 能力由 Batch 3 处理。

### 4.5 计划不变量

所有生成计划必须通过统一 validator：

- section 按 `start_frame` 排序、首段从 0 开始、连续、无空洞、无重叠；
- 每段 `end_frame > start_frame`，末段结束恰好等于 target frame count；
- duration 到 frame 的换算只能有一个 canonical 规则，不使用浮点累计；
- active role floor/ceiling 与各角色 presence 相容；
- balanced 的核心段落不能退化为仅 voice + rhythm；
- 相邻核心段落至少一个非响度变化；
- 首次副歌到最终副歌至少两个非响度变化；
- intentional minimal 仍要求至少一个可追踪 motif/节奏/和声/配器/空间发展，不接受全曲同一铺底仅改音量；
- 每个进入/持续角色最终有 exit/thin/替换策略；
- transition window 必须落在所属 section frame 范围内；
- motif ref 不得悬空或循环自指；
- 任何算术 overflow、safe integer 越界、空计划、unknown enum 均 fail-closed。

### 4.6 canonical hash 与幂等输入

定义单一 canonical serialization 和 compiler version。hash/fingerprint 至少纳入：

- 完整规范化 intent；
- 完整 section plan；
- arrangement contract version；
- compiler version；
- profile/density/quality policy/render scope；
- reference asset ID + scope；
- seed/attempt/candidate parent（若 schema 已包含）；
- 冲突词表版本；
- 影响计划的所有受限 override；
- vocal performance 与 advanced controls/default projection；`guidance_milli` 按固定点 canonical，不能先转为浮点文本再参与 hash。

要求：

- 相同合法请求重放产生逐字节相同 canonical JSON/hash；
- JSON key/Map 顺序、平台路径、当前时间、随机数、HashMap iteration 不得影响 hash；
- 改变任何上述语义字段必须改变 hash；
- 文本等价是否规范化必须由明确规则锁定，不得 trim/改写后让用户看不到原输入；
- 不以 serde/debug 输出或浮点格式的实现偶然性充当长期 canonical 合同。

### 4.7 ProjectDocument SSOT 与原子性

计划、intent、compiler/hash、候选初始质量状态必须写入 ProjectDocument 的版本化 extension；不得另建 SQLite/sidecar/worker manifest 作为第二事实源。

一次提交至少应满足：

1. 在内存副本上完成全部校验和 extension 更新；
2. 以 store 的 object-safe CAS/atomic-update 语义保存；单独 use-case Mutex 或无条件 `load -> save` 不足以防止 generation checkpoint 与 arrangement extension 的 stale-write 丢更新；
3. 保存成功后才能 ledger/dispatcher 排队；
4. 保存失败时 document revision、任务 ledger、dispatcher 调用次数均保持未提交；
5. 同一 requestId + 同 fingerprint 幂等返回既有语义；同 requestId + 不同 fingerprint 返回稳定冲突；
6. 进程重启后从 ProjectDocument 恢复相同 intent/plan/quality disposition/hash；
7. v1 MusicDesignPlan 只读迁移为 `v1_unverified` 投影，不自动宣称满足 v2，不覆写原 v1 证据；
8. 迁移发生在明确的 on-open/submit 边界，并有一次性、幂等、失败回滚测试。

如现有 `GenerationService` 事务边界无法同时保证文档与 job ledger 的不变量，必须先报告实际证据，再做最小重构；不得通过“先排队、后补文档”规避。

已确认现有 `ProjectDocumentStorePort::load/save` 与 generation checkpoint 的独立 read-modify-write 存在并发 stale save 风险。本批已授权最小重构：增加 object-safe compare-and-swap 或等价原子更新语义，并让既有 generation checkpoint 与新 arrangement use case 使用同一机制。要求：

- infrastructure 在同一个 store write lock 内读取当前 revision、比较 expected revision、原子替换；
- CAS conflict 是 typed、可有界重试，不与 IO/validation failure 混为一类；
- memory/fake stores 同样实现真实 revision compare，测试不能无条件成功；
- trait 不提供 load+save 或全局进程锁的默认 CAS fallback；所有实现者必须显式声明真实 compare 语义，避免未来生产 adapter 静默继承弱原子性；
- 更新成功后同步 service 内存快照，不能继续持有旧 document 覆盖新 extension；
- 并发 generation checkpoint 与 arrangement save 的压力测试证明两个 extension 均保留；
- 不通过新 sidecar、全局静态 Mutex 或单进程偶然顺序假装跨调用原子性。

v1 迁移事实边界也已确认：仓库没有现成的 canonical ProjectDocument v1 music-plan extension key。不得发明并扫描未知 key 后声称自动 on-open migration。本批只实现显式 `v1_unverified` typed projection helper（输入调用方已明确提供的 v1 JSON/typed value），保证幂等、fail-closed、不写回、不升级质量；自动持久化迁移保持 unavailable，直到未来合同冻结真实来源 key。

### 4.8 本地 attempt/seed 与候选谱系

外部 `MusicGenerationRequestV2` 不允许调用方传 seed、attempt ID 或 candidate ID；这些身份由本地 application use case 生成并在排队前写入 ProjectDocument。

- 同 request ID 的幂等查找必须发生在生成新 attempt/seed 之前；same fingerprint 直接返回既有 attempt，不能因重试换 seed；
- “再生成一个”使用新的 request ID 并携带已存在的 parent candidate SHA，应用层生成新的 attempt ID、candidate ID 和安全整数 seed；
- seed 必须落在 schema/跨语言安全整数范围，生成器通过 port 注入以便确定性测试，不得使用当前时间戳作为唯一性；
- parent candidate 必须在 ProjectDocument 可寻址，lineage parent 与 request parent完全一致；supersedes 语义必须明确且不能删除/覆盖旧 candidate；
- planned disposition 的 `candidate_sha256` 必须为 null，只有完成 WAV hash 验证后才可进入 rendered 状态；不得写占位 hash；
- parent/supersedes/seed/attempt/candidate/compiler/intent/plan 均进入已持久化 canonical fingerprint 或其明确的 hash-linked envelope。

### 4.9 source-quality-90 可信迁移边界

普通生成 use case 只能创建 `planned`，不得接受外部 payload 直接指定 human/source90 状态。若本批实现 disposition transition，`source_quality_90_candidate` 只能由专用 trusted resolver 产生：

- 以 schema 中 pack/aggregate/two record hashes 从 ProjectDocument 的可信 extension/asset 注册中解析内容，不接受调用方自报布尔升级；
- 核对 pack SHA、candidate SHA↔blind label、aggregate outcome、两份 record 同 pack/同 item、human reviewer ID 不同、review complete/independent、评分/处置/veto；
- review record refs 必须 exactly two 且内容 hash 实际匹配；
- 任一缺记录、hash mismatch、同 reviewer、空 outcome、candidate mismatch 均 fail-closed；
- 不实现 AI reviewer，不自动填写人工字段，不把普通项目接受升级为 90 分。

若完整 transition 按主计划留到 Batch 6，本批至少必须封闭状态构造器：外部无法任意构造 final 状态，定义 resolver port/typed evidence，并用 fail-closed tests 锁住；在 Batch 6 接入实际人工流程前保持 source90 transition unavailable。

### 4.10 内部引擎 DTO 边界

现有 `MusicGenerationParams` 保留为 engine 内部 DTO，不再作为新外部权威合同。应用 use case 只能在 intent/plan 持久化成功后生成内部 params/submission。

- 不删除仍被 Batch 2 之前旧入口编译所需的代码，除非能证明本批所有调用点同步且测试通过；
- 但不得为外部 v2 新增回退到旧语义的兼容路径；
- instrument layer 不再由 `Option::None` 默认为“质量可通过”；实际 route/能力由 Batch 3 决定；
- 本批可以产生 route requirement，但不能声称某 worker/model ready。

## 5. 稳定错误合同

至少提供 typed 变体和可序列化 metadata：

- `ARRANGEMENT_PLAN_INVALID`
- `ARRANGEMENT_PROFILE_UNSUPPORTED`
- `ARRANGEMENT_INTENT_CONFLICT`
- `ARRANGEMENT_POLICY_NOT_ALLOWED`
- `ARRANGEMENT_SCOPE_NOT_ALLOWED`
- `ARRANGEMENT_CONTRACT_VERSION_UNSUPPORTED`
- `PROJECT_DOCUMENT_PERSISTENCE_FAILED`（可沿用现有稳定 persistence 类别，但 metadata 需明确）

字段按 Batch 0 ADR/schema 为准，至少保留适用的 `profile_id`、`product_mode`、`quality_policy`、`render_scope`、`field`、`guidance`。不要通过 message 解析字段；不要把内部路径、密钥、prompt provider secret 或 worker argv 放进错误。

## 6. 测试矩阵

### 6.1 DTO/schema 对照

- 五个 Batch 0 schema 的 canonical valid fixtures 可 Rust round-trip；
- unknown field、wrong casing、legacy version、unknown enum、null/omitted 边界确定性拒绝；
- JSON safe integer、frame overflow、空 section、悬空 motif、越界 transition 拒绝；
- full/section/layer 的 render target 形状与实际 section ID 存在性均验证；reference scope/asset 绑定与 aggregate 内 request/intent 一致；
- request/intent vocal performance 逐字段一致；instrumental/vocal conditional 与 delivery-density 正交；
- simple/expert advanced controls 必须为空；advanced controls 全部边界、vocal 时 LM 强制、固定点 guidance 和内部投影均验证；
- planned candidate SHA 必须为空，进入任一 rendered/proxy/human 状态前必须为实际 SHA；
- Rust serialisation 重新经 Ajv strict 验证。

### 6.2 权限矩阵

至少穷举：

- simple × guarded/candidate × full/section/layer × balanced/minimal；
- advanced 同上；
- expert 同上；
- transport=MCP 不能改变相同 product_mode 的结果；
- legacy v1/缺 contractVersion 必须拒绝。
- 外部 seed/attempt/candidate ID 必须作为 unknown control field 拒绝；本地生成器边界独立测试。

### 6.3 七风格确定性与差异

- 每个 profile 至少一份 golden canonical plan/hash；
- 同请求至少 100 次编译 hash 一致；
- 七 profile 不仅 profile ID 不同，至少核心 role schedule/section delta 的断言不同；
- frame totals 在多个边界时长下精确闭合；
- final chorus/等价结构发展、bridge/breakdown 减法、role exit 均逐 profile 断言。

### 6.4 语义解耦

- restrained vocal + balanced mainstream pop 合法且不降低 arrangement density；
- restrained vocal + balanced pop ballad 的 chorus/final chorus 仍展开；
- belting vocal + expert intentional minimal 只改变 vocal 轴；
- 相同 mood 切 balanced/minimal 只改变 arrangement 轴；
- simple/advanced 明确 sparse arrangement 冲突返回 typed guidance；
- “演唱克制/亲密，但编曲丰满”等否定/限定表达不误拦。

### 6.5 原子持久化与恢复

- store 成功后 plan/intent/quality state/revision/hash 一致；
- store 注入失败：dispatcher=0、ledger 无新 job、内存 document 不前移；
- 重启读取逐字段一致；
- 同 requestId/同 fingerprint 幂等；不同 fingerprint 冲突；
- v1_unverified 迁移幂等、不升级质量、不丢 v1；
- 并行相同/冲突请求无重复排队、无临时目录/backup 竞态。
- reroll 生成新 seed/attempt/candidate，parent/supersedes 一致且旧候选仍可寻址；同 request 重试不换 seed；
- source90 的任意外部自报、空 aggregate outcome、少于两份/重复 record、同 reviewer、candidate/blind mismatch 均无法升级状态。

## 7. 必跑验证

按实际 package 名补充定向命令，至少执行：

```powershell
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test --locked --offline -p timbre-domain
cargo test --locked --offline -p timbre-application
cargo test --locked --offline -p timbre-infrastructure project_document
npm.cmd run check:workspace
npm.cmd test
git diff --check -- crates/domain crates/application crates/infrastructure/src/project_document_store.rs crates/infrastructure/tests schemas/project schemas/music tests plan/pop-arrangement-quality
```

若共享工作树既有无关失败，必须给出精确命令、首个失败、与本批文件无关的证据；不得删除或改写别人测试使其变绿。

## 8. 完成报告格式

完成后向主 Agent提交：

1. 修改/新增文件完整清单；
2. 每条模式权限和计划不变量对应实现位置；
3. 七 profile 的实际差异摘要；
4. ProjectDocument extension key、revision/原子保存/恢复说明；
5. canonical hash 输入与 compiler/lexicon version；
6. 全部测试命令与结果；
7. 未运行、ignored、skipped 项和原因；
8. 禁止区域未触碰声明；
9. 共享脏树中观察到但未处理的无关变化；
10. 任何仍需 Batch 2/3 处理的明确 seam，不得写成已完成能力。

主 Agent会安排独立只读审查。任何 P0/P1/P2 合同或原子性问题会退回本执行者返修，直至复验通过。
