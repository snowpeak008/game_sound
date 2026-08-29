# SFX Production Platform Batch 2 — Stable Audio 3 Provider Adapter 开发计划

- 状态：Ready for implementation
- 日期：2026-08-15
- 实施窗口：新 Codex 任务
- 本批目标：把 Stable Audio 3 Small-SFX 接成第一个严格、离线、可替换的 provider planning adapter
- 本批不包含：人工试听、质量准入、Desktop/MCP 迁移、联网、下载模型或生成新的随机试听包

## 0. 新窗口启动指令

新窗口先完整读取：

1. `AGENTS.md`
2. `AI_README.md`
3. `knowledge/ai_memory/INDEX.md`（若存在）
4. `plan/sfx-production-platform/00-development-plan.md`
5. `plan/sfx-production-platform/BATCH1-application-entry-brief.md`
6. `plan/sfx-production-platform/BATCH1-application-entry-implementation-report.md`
7. 本文件

然后盘点共享 dirty worktree。不得 reset、checkout、清理或覆盖其他批次的已有改动。先写 RED 测试，再改生产代码；在每个安全节点汇报实际测试结果。

可以直接把下面这句话发给新窗口：

> 请严格按 `plan/sfx-production-platform/BATCH2-provider-adapter-development-plan.md` 实施 Batch 2。先完整读取其第 0 节列出的文件并盘点 dirty tree；只修改授权范围，测试先行，不联网、不下载、不生成试听音频、不伪造任何 category qualification。完成后写实现报告并停止写入，交独立 reviewer，不自行判定 PASS。

## 1. 产品目标（不可改写）

我们正在开发一套通用、可替换模型的音效生产能力，服务于整个 Timbre 音乐/音效软件：

- 覆盖 UI、动作、技能、武器、冲击、拟音、环境等类别；
- 验证 provider 能否稳定产出可用素材，而不是大量抽 seed 偶然中奖；
- 建立分类 Prompt、有限候选、人工审核、分层组合和多套后处理配置；
- 当前本地模型只用于验证软件链路；未来更换更强本地或云端 provider 时，不重写上层设计、候选、审核、ProjectDocument 与交付合同。

Stable Audio 3 Small-SFX 只是第一个可替换 provider，不是产品本身，也尚未获得任何类别的质量准入。

## 2. 已完成基线

### Batch 0

已冻结并跨 Rust/Node/Ajv 验证：

- `SfxProductionIntentV1`
- `SfxProviderCapabilityV1`
- `SfxPromptPlanV1`
- qualification report 与分类状态机
- 七类 taxonomy、三类 Prompt strategy、有限候选与人工审核合同

### Batch 1

已完成唯一 application 入口 `SfxProductionEntryService`：

- 公共请求只允许 schema/request/workflow/candidate count/生产 intent；
- 公共请求不允许 prompt、negative prompt、seed、steps、CFG、model/provider 路径或旋钮；
- trusted `SfxProviderPlanningPort` 返回 capability、PromptPlan 和 provider-owned runtime settings；
- 只允许 `source_development_qualified` 的 category route 派发；
- 所有候选在第一次 dispatcher 调用前原子写入既有 `timbre.generation` ledger；
- replay、冲突、restart、tamper、父子 fingerprint 和 nullable 字段均已严格闭合；
- 仍复用现有 ModelPack gate、dispatcher、Stable Audio worker 与 mastering；
- legacy `SfxGenerationParams` 暂时保留到 Batch 5 Desktop/MCP 迁移。

实施证据见 `BATCH1-application-entry-implementation-report.md`。不要在 Batch 2 重写 Batch 1 入口。

## 3. 当前真实 provider 结论

现有本地目标的冻结识别事实用于独立交叉核对，但生产代码不得只信任旧 JS 常量：

- provider：`stable-audio-3-small-sfx`
- provider id：`sfx.candidate.stable_audio_3_small_sfx`
- prompt adapter 基线：`stable-audio-3-small-sfx-px097-v1`
- model revision：`ae12755283df9d62ca39a9b050a39a0b607b8c20`
- model SHA-256：`ed9cf1b6172f1a8c2921a9560c21109ff3239524563ced9dce6dcdef41e2f515`
- runtime/code revision：`9ae61a0ae72fb22c80caf00378c61882fff25921`
- 标准推理配置：FP16、8 steps、CFG 1.0、batch 1、chunked decode、CUDA
- 原生输出：44.1 kHz stereo float32；现有交付链转换为 48 kHz PCM24
- negative prompt：post-trained Small-SFX 路线上未证实有效，必须标记 `unsupported_no_effect`，不得发送或宣称生效
- 网络：关闭；不得隐式换 provider
- 本地完整性与技术生成曾验证，但质量准入为 false

既有试听结论：自然环境类有过可靠样本；UI、动作、技能、武器、冲击、拟音等短事件质量波动明显，曾出现杂音、错误事件、刺耳声、错误时间包络和靠 seed 偶然命中的情况。因此本批所有七类 route 必须保持 `diagnostic_only` 或 `unqualified`，qualification id/hash 必须为 `null`。

## 4. Batch 2 唯一目标

实现一个 production-grade、path-free 对外投影、local-offline 的 Stable Audio 3 planning adapter：

```text
validated SfxProductionIntentV1
  + candidate_count (2..8)
  + verified local ModelPack/runtime snapshot
  + frozen provider planning policy
    -> SfxProviderCapabilityV1
    -> N × SfxPromptPlanV1
    -> N × SfxProviderRuntimeSettingsV1
```

它只“规划”候选，不在 `plan_candidates()` 内：

- 启动模型；
- 写音频；
- 建 job；
- 访问网络；
- 下载或删除模型；
- 自动通过任何质量 route。

真实 adapter 接入 Batch 1 后，应因 route 尚未 qualification 而在 ledger/dispatcher/worker 之前稳定返回 `SFX_PROVIDER_ROUTE_UNQUALIFIED`。这不是失败，而是当前真实质量事实。

## 5. 冻结架构

### 5.1 Adapter 类型

新增基础设施实现，建议名称：

- `StableAudio3SfxPlanningAdapter`
- 文件：`crates/infrastructure/src/sfx_provider_adapter.rs`
- 在 `crates/infrastructure/src/lib.rs` 仅导出必要 constructor/type

它实现现有 `timbre_application::SfxProviderPlanningPort`，不得新增第二套公开生成入口。

### 5.2 ModelPack 权威

adapter 必须复用现有 `ModelRuntimeInspector` / `ModelRuntimeResolver::resolve_sound_effects()` 或一个最小的只读、path-free snapshot seam：

- 每次规划前重新验证本地 SoundEffects ModelPack；
- 缺失、损坏、不兼容、I/O 失败映射为稳定 `SFX_PROVIDER_UNAVAILABLE` 上游错误；
- 只把 pack id、版本、verified manifest closure hash 和冻结 provider profile identity 投影到 capability；
- Python 路径、model root、worker 路径、绝对路径不得进入 application DTO、ledger 或 public error；
- source-development legacy runtime 不能冒充经过完整 ModelPack closure 验证的正式 provider。若当前环境只能解析 legacy source path，adapter 必须 fail-closed，除非任务书另有明确的 test-only fixture authority。

如果现有 `ModelRuntimeResolution` 不足以证明 capability 中的 model/runtime identity，只允许新增一个最小 path-free verified snapshot/accessor；不得绕过 ModelPack inspection，也不得从文件名或目录名反推 hash/版本。

### 5.3 Provider profile 的事实源

用一个严格、版本化、可 canonical hash 的本地 profile 表达：

- provider/capability/adapter id；
- model revision 与预期 artifact identity；
- runtime profile id/revision/hash；
- 8 steps、CFG milli = 1000；
- FP16、batch 1、chunked decode、local offline；
- supported Prompt strategies；
- `negative_prompt = unsupported_no_effect`；
- `duration_control = approximate`；
- `deterministic_seed = supported_internal_only`；
- 七类 route 的真实状态；
- no fallback / no network。

优先复用现有严格 schema；若旧 `sfx-provider-profile.v1.schema.json` 语义是历史候选 registry、无法表达本批 runtime profile，则新增名称清晰的 v1 schema/fixture，不得静默改变旧 schema 的含义。

生产 Rust 不得从 `tools/sfx/sa3-target.mjs` 动态读取事实。旧 JS 文件只作为迁移交叉 oracle，不能成为 runtime authority。

### 5.4 Capability 投影

真实 capability 必须满足：

- `locality = local_offline`
- `network_audio_allowed = false`
- `no_implicit_provider_fallback = true`
- `runtime_control_owner = verified_provider_profile`
- positive prompt supported
- negative prompt unsupported/no-effect
- 三种策略只声明 adapter 确实实现的集合
- 七类恰好各一条 route
- 本批七类均不得为 `source_development_qualified`
- 所有 qualification report id/hash 为 `null`

禁止为了跑通 application happy path，给真实 capability 填假的 qualification report。qualified capability 只能存在于隔离单元测试 fixture 中，用于保留 Batch 1 的持久化/派发覆盖。

### 5.5 Prompt 编译

Prompt 是 intent 的可重建 provider projection，不是事实源。至少实现并独立测试：

1. `official_caption_short`
   - 单一核心声源；
   - 单一明确动作；
   - 必要材质/能量；
   - 简短时间包络和录音视角；
   - 不堆叠形容词，不编造 intent 中没有的事件。

2. `structured_physical_event`
   - core source、action、material/energy；
   - onset/body/tail 或等价 temporal shape；
   - perspective、space、recording character；
   - 保留 recognition cues 与禁止伪影作为审核约束，但不把它们伪装成已生效 negative prompt。

3. `isolated_layer`
   - 仅当 intent 明确表示一个 layer role 时使用；
   - 不得把完整事件 intent 自动降成孤立层；
   - 不得把 layer 输出声明为 finished effect。

`candidate_count` 是有限预算，不是“抽更多 seed”。默认规划策略必须版本化、确定性：

- 完整事件在支持的前提下按固定序列分配 short/structured；
- layer intent 只使用 isolated-layer 规则；
- 不允许根据生成结果回头改变策略；
- 相同 intent + capability/profile + count 必须生成逐字节相同计划。

### 5.6 内部 seed

公共请求仍不得携带 seed。adapter 采用版本化确定性推导，例如：

```text
SHA-256(
  planning_policy_version
  + intent_sha256
  + capability_sha256
  + candidate_index
)
  -> map to integer 1..2_147_483_647
```

要求：

- 同一输入稳定；
- 2–8 个候选内 seed 唯一；
- 碰撞处理有界且确定性；
- seed 只出现在 trusted PromptPlan/runtime binding 和 durable candidate 中；
- 不能由用户、Desktop、IPC 或 MCP 覆盖。

Stage A 的“两个策略 × 三个共享 frozen seeds”属于后续 qualification orchestration，不得通过给公共请求重新开放 seed 来实现。

### 5.7 Runtime 参数

本 provider 首版固定：

- `steps = 8`
- `cfg_milli = 1000`
- batch = 1
- local CUDA/FP16/chunked decode 由 verified runtime profile 所有

`SfxProviderRuntimeSettingsV1` 只携带现有 Batch 1 所需的 steps/cfg。其他事实保留在 profile/capability provenance，不扩张公共请求。

不得把“更多 steps”当成通用品质修复，也不得加入 fast/high-quality 用户模式。

### 5.8 Negative prompt 边界

adapter 产出的每个 PromptPlan 必须是：

- `status = omitted_unsupported_no_effect`
- `text = null`
- `source_constraints_preserved_in_review = true`

legacy engine projection 最终可以使用空字符串兼容既有 `SfxGenerationParams`，但 worker invocation 必须得到 `None`/未发送的 negative，而不是一段看似有效的禁止词文本。

需要静态与运行时 spy 两类回归，证明 negative 没有进入 Python worker payload。

### 5.9 组合边界

本批可以提供供后续 Desktop/MCP composition 使用的 constructor/factory，但：

- 不替换 Desktop 命令；
- 不替换 MCP tool；
- 不删除 legacy direct SFX route；
- 不改变 UI；
- 不运行真实模型。

Desktop/MCP 破坏性迁移固定留给 Batch 5。

## 6. RED → GREEN 测试矩阵

先固化以下失败，再改生产实现。

### 6.1 ModelPack / provider identity

1. 合法、完整、离线 ModelPack fixture 可产生 path-free capability。
2. pack 缺失、manifest hash 改变、runtime binding 错误、engine/task 错误、模型 revision/hash 不一致分别 fail-closed。
3. legacy source path 不得冒充 verified external ModelPack。
4. capability 的 model/runtime/profile hash 与实际 verified snapshot/profile canonical hash 双向闭合。
5. 绝对路径、URL、token、环境变量值不得出现在 capability、PromptPlan、ledger 或 error message。

### 6.2 Capability truthfulness

1. 七类 route 恰好一次。
2. 七类均 diagnostic/unqualified，qualification evidence 全 null。
3. 任何协调篡改为 qualified、只补 id、只补 hash、改变 locality/network/fallback 均拒绝。
4. 真实 adapter 交给 `SfxProductionEntryService` 时，在 ledger/dispatcher/worker 前稳定 route-unqualified，副作用为零。

### 6.3 Prompt compiler

1. 七类各至少一个最小 intent golden。
2. short、structured、isolated-layer 各有正例。
3. 相同 intent/count 输出完全确定。
4. 不同事实字段会改变对应 segment/compiled prompt/fingerprint。
5. prompt 不出现 schema key dump、JSON、路径、URL、seed、steps、CFG 或 provider 名称。
6. speech/music forbidden、loop、layer role、spatial delivery、duration translation 逐项保存事实与 translation status。
7. dynamic/malformed/超长/控制字符不能穿透已有 application validation。

### 6.4 Candidate schedule / seeds

1. count 2、8 边界接受，1、9 已由 application 拒绝且 adapter 不被调用。
2. 2–8 个 seed 全部非零、在上限内、互不相同。
3. replay、restart、并发同 request 不改变计划。
4. intent/capability/profile/policy/index 任一变化会改变相应 identity。
5. 不得按结果追加 seed；planner 调用次数和候选数有断言。

### 6.5 Runtime / worker boundary

1. 每个 draft 都是 steps 8、CFG milli 1000。
2. public JSON 加 seed/steps/cfg/model/provider/negative 字段仍由 strict schema 拒绝。
3. negative plan 必须 null；legacy projection 后 worker spy 观察为 `None`。
4. adapter planning 不调用 worker、不创建音频、不写 output/cache/evidence。
5. generation engine 在真正派发前仍二次解析 ModelPack；不得只信 planning snapshot。

### 6.6 Fault / concurrency

1. resolver error、profile parse error、canonical hash error 均 stable typed failure。
2. 50 个并发相同 planning input 输出相同 canonical draft，不写共享临时文件。
3. planning 本身无网络、无 subprocess、无 shell extraction。
4. fake qualified test capability 只能由 test composition 注入，production constructor 不暴露该 authority。

### 6.7 Cross-language

1. Rust capability/PromptPlan fixture 经 Node/Ajv strict schema 接受。
2. missing/null/unknown/float/leading-zero/超界字段矩阵在 Rust/Ajv 一致。
3. Rust canonical bytes/hash 与 Node oracle 一致。
4. 旧 `tools/sfx/sa3-target.mjs` 的 identity 常量仅做差异告警；它不能覆盖新 Rust profile 或写生产状态。

## 7. 允许修改范围

预计最小范围：

- `crates/infrastructure/src/sfx_provider_adapter.rs`（新增）
- `crates/infrastructure/src/lib.rs`
- `crates/infrastructure/src/model_runtime.rs`（仅在需要最小 path-free verified snapshot seam 时）
- `crates/infrastructure/tests/sfx_provider_adapter.rs`（新增）
- `crates/application/src/sfx_generation_entry.rs`（原则上不改；只有发现无法表达真实闭包的明确 blocker 才可最小修改并报告）
- `schemas/sfx/` 下一个名称明确的新 provider runtime/planning profile schema（仅在现有 schema 不适用时）
- `tests/fixtures/sfx/` 下对应 tiny fixture
- `tests/js/` 下 Batch 2 cross-language 测试
- `plan/sfx-production-platform/BATCH2-provider-adapter-implementation-report.md`
- `plan/sfx-production-platform/00-development-plan.md`（仅在完成并通过实施者全量验证后更新 Batch 2 状态）

若实际必须触碰上述范围之外的 production seam，先停在安全节点，说明文件、原因、最小修改和为何不可绕开，不得自行扩 scope。

## 8. 明确禁止范围

本批不得：

- 联网、调用 Hugging Face、使用任何聊天中出现过的 token/credential；
- 下载、移动、覆盖或删除模型；
- 修改 offline-cache、model-runtime-staging、outputs、evidence 或试听目录；
- 运行真实音频生成、GPU 推理或真实音频测试；
- 修改 worker 模型实现或 mastering DSP；
- 修改 Desktop、IPC、MCP 公共音乐/音效入口；
- 删除 legacy `SfxGenerationParams` / `generate_sfx`；
- 将任何 route 标成 qualified/green；
- 写 qualification report；
- 生成新的随机试听包；
- 自动选择“最好听”的候选；
- 把 technical pass 写成 content/commercial pass；
- 新增云端 provider 或 fallback；
- 清理共享 dirty tree 或无关临时产物。

## 9. 实施顺序

1. 完整前置阅读与 dirty-tree 清单。
2. 确认现有 ModelPack resolver 能提供哪些 path-free verified facts。
3. 写 Batch 2 tiny profile/fixture 和 RED 测试。
4. 实现严格 profile decode/canonical hash。
5. 实现 ModelPack snapshot → truthful capability。
6. 实现三类 Prompt compiler 与 translation matrix。
7. 实现确定性 candidate strategy/seed schedule。
8. 实现 `SfxProviderPlanningPort` adapter。
9. 接入仅供未来 composition 使用的 constructor；证明真实 route 不派发。
10. 完成 cross-language、fault、concurrency 与 negative-worker spy。
11. 跑完整离线回归。
12. 做 scoped diff/禁止区/网络/模型/音频零触碰审计。
13. 写实现报告，停止写入，交不同 agent 独立只读审查；实施者不自判 PASS。

## 10. 必跑命令

根据实际文件名补充定向命令，但至少执行：

```powershell
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test -p timbre-application --locked --offline
cargo test -p timbre-infrastructure --locked --offline
cargo test --workspace --locked --offline
node --test tests/js/sfx-production-contracts-batch0.test.mjs
node --test tests/js/sfx-production-entry-batch1.test.mjs
node --test tests/js/<batch2-provider-adapter-test>.test.mjs
npm.cmd run check:workspace
npm.cmd test
npm.cmd run build --workspace apps/desktop
git diff --check -- <本批精确路径>
```

说明：

- SA3 GPU E2E 继续 ignored，不得为了凑绿而运行；
- Clippy 只有在当前 pinned toolchain 实际安装可用时运行；不可用需如实记录，不是源码失败；
- 全仓失败如来自共享 dirty tree，必须给出精确文件/测试归因，不得越界修复；稳定后只重跑一次全仓命令。

## 11. Batch 2 退出条件

同时满足才算实施完成、可交独立审查：

- 真实 Stable Audio 3 adapter 实现现有 planning port；
- ModelPack/profile/capability/prompt/runtime identities 严格闭合；
- 规划纯离线、无 worker/audio/job/network 副作用；
- internal seed、8 steps、CFG 1.0、negative omitted 均由 provider profile 所有；
- 同输入计划逐字节稳定，候选预算 2–8 且 seed 唯一；
- 七类 route 均如实保持未 qualification；
- 真实 entry 调用在持久化和派发前 fail-closed；
- Rust/Node/Ajv、fault、concurrency、workspace 回归通过或已精确隔离共享失败；
- 禁止目录、模型、音频、网络、credential 零触碰；
- 实现报告列出精确文件、RED→GREEN、命令结果、限制与下一步。

## 12. 用户是否需要参与

Batch 2 不需要用户试听，也不应给用户一批新音频。

下一次需要人工参与是在后续 Stage A 资格诊断链完整后：

- 2 个代表场景；
- `official_caption_short` 与 `structured_physical_event` 两种策略；
- 3 个共享 frozen seed；
- 共 12 条 raw generation；
- 每条绑定 raw/mastered、prompt plan、模型/runtime/profile hash；
- 禁止追加 seed；
- 用户盲审并记录结构化拒绝原因。

在那之前，继续人工听随机样本只会重复“抽奖”，不能回答 provider 是否稳定。

## 13. Batch 2 后续

Batch 2 通过独立审查后进入 Batch 3：候选、技术 QA、raw/mastered review package 与人工审核持久化。只有这些链路就绪后，才执行 Stage A；Stage A 只做 Prompt/模型/mastering 归因，不直接把任何 category 升级为商用或全局 ready。
