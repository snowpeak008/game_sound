# Batch 2 任务书：桌面、IPC 与 MCP v2 音乐入口统一

> 状态：**Batch 1 Repair-03 已于独立第四审 `PASS（P0=0/P1=0/P2=0）`；本任务现已获准派发**。
> 执行者：子 Agent（Codex 5.6 Terra，max）。
> 本任务是入口切换与真实 dispatcher adapter，不实现七风格 arranger、代理音频分析或人工最终听审。

## 1. 目标

让简单、专家、高级、IPC 与 Timbre MCP 服务端的所有音乐提交都经过 Batch 1 的同一 `PrepareAndSubmitMusicGeneration` 权威用例；删除产品入口对旧 `MusicGenerationParams -> GenerationService::generate_music` 的直接调用。

本批必须做到：

- UI 只采集受限选择，不在前端编译权威 arrangement plan；
- simple/advanced 固定 `arrangement_guarded + full_song + balanced-v1`；
- expert 默认 `candidate_only + full_song`，可表达 intentional minimal 与 full/section/layer，但真实 route 未就绪时在联网/持久化/派发前 fail-closed；
- Prompt Writer 仍只在 Expert 使用，且只返回 `prompt`/`lyrics`；
- 当前 ACE 单混音只允许 Expert full-song candidate，不得被 simple/advanced 或 guarded 冒充最终编曲；
- MCP 音乐工具做破坏性 v2 替换，不保留旧音乐 payload/工具兼容层；
- 渲染成功在产品里仍是“候选已渲染”，不是人工已接受成品。

## 2. 开始前门槛与必读

开始前门槛已由 `BATCH1-independent-review-04-report.md` 满足：Batch 1 Repair-03 独立审查 `PASS（P0=0/P1=0/P2=0）`。该结论只解除入口统一的依赖阻断，不允许重写或绕过已冻结的store、outbox、source90与JCS合同。

执行前完整阅读：

1. 根 `AGENTS.md`、`AI_README.md`、`knowledge/ai_memory/INDEX.md`；
2. `00-development-plan.md` 与 Batch 0 ADR/schema/tests；
3. Batch 1 原任务书、Repair-01/02/03 brief与实现报告、独立报告01/02/03，以及最终PASS的`BATCH1-independent-review-04-report.md`；
4. 当前 `music_arrangement.rs`、`generation.rs`、`expert_generation.rs`、`model_runtime.rs`、ProjectDocument store；
5. 当前 desktop `App.tsx`、Simple/Expert/Advanced panels、presets、IPC wrappers；
6. `crates/ipc`、`crates/mcp-server`、desktop/MCP production composition roots 与所有相关 tests；
7. 主计划路线能力矩阵，尤其 ACE single mix 只能是 Expert candidate 的冻结事实。

发现 Batch 1 public API 与本任务书不一致时，先报告并由主 Agent修订计划；不得在 IPC/MCP 复制第二套 arrangement compiler。

## 3. 范围

### 3.1 允许修改

- `crates/application/src/music_arrangement.rs`：只增加执行 adapter 所需的安全只读投影、orchestration context 和入口 facade；不得放宽敏感类型构造/Deserialize；
- `crates/application/src/expert_generation.rs`、`translation_prompt.rs`：把 Expert 服务收窄为 prompt/lyrics writer，并保留联网前 admission；
- `crates/application/src/generation.rs` / `orchestration.rs`：只做 durable dispatcher adapter 与现有 generation ledger 对接所必需的最小修改；
- `crates/infrastructure/src/**`：composition/route-admission adapter 的最小实现；不改真正 engine worker 路线；
- `crates/ipc/src/**`、desktop Tauri composition/command registration；
- `crates/mcp-server/src/**`；
- `apps/desktop/src/**`；
- 对应 Rust/JS schemas、fixtures、tests；
- 本批完成报告。

### 3.2 明确禁止

- 不改 `workers/**`、素材、ModelPack 内容、模型、offline-cache、许可结论；
- 不运行 ACE、sfizz、FFmpeg、模型、GPU 或生成/改写音频；
- 不改 `outputs/double-channel/**`、`outputs/**`、`evidence/**`；
- 不实现 total-controller 客户端；只把 Timbre MCP 服务端合同做好；
- 不实现 Batch 3 的完整 route capability probe、Batch 4B arranger、Batch 5 proxy analyzer、Batch 6 human/source90 transition；
- 不把现有 5 个 support-layer preset 当作 seven-style guarded route；
- 不保留旧音乐工具或旧 payload 的双栈 fallback；SFX 工具/合同不在破坏性范围；
- 不清理或覆盖共享工作树无关修改。

## 4. 单一入口 facade

新增一个应用层 facade（名称可调整，但只能有一个权威入口），例如：

```text
MusicGenerationEntryService
  preview_local_arrangement(draft)
  submit_direct(request, orchestration_context)
  submit_expert(expert_draft, provider, orchestration_context)
  list_candidate_projections()
```

### 4.1 direct flow

```text
strict local DTO
  -> application mode/policy/scope validation
  -> ModelPack admission
  -> current route admission
  -> PrepareAndSubmitMusicGeneration
  -> durable dispatcher ensure_enqueued
  -> candidate projection
```

simple/advanced 没有任何 Prompt Writer 或网络路径。

### 4.2 expert flow 与联网顺序

```text
strict expert draft
  -> validate mode/profile/policy/scope/target/vocal/reference/duration
  -> compile/read-only local plan shape as needed
  -> ModelPack admission
  -> current route admission
  -> resolve provider
  -> Prompt Writer network (prompt + lyrics only)
  -> locally assemble MusicGenerationRequestV2
  -> PrepareAndSubmitMusicGeneration
```

以下任一情况，Prompt Writer 调用次数必须为 0：

- local field invalid/unknown/legacy；
- simple/advanced 尝试 candidate/minimal/section/layer；
- guarded section/layer；
- render target 不存在；
- ModelPack missing/invalid/incompatible；
- route unavailable；
- provider ID 不存在/禁用；
- request ID/project ID/managed delivery invalid。

`test_prompt_writer` 保留既有特殊语义：它只测试 provider 的 prompt/lyrics 响应，不排队、不要求音乐 ModelPack；UI 文案必须明确它不代表可生成音乐。

## 5. Batch 1 internal submission 的执行闭包

不得从 persisted plan 的 message/debug JSON 反解析执行参数。Batch 1 的 private `InternalMusicSubmissionV1` 必须通过受限只读 getter 或 crate-owned projection向 dispatcher 提供完整、持久化、hash-linked 的执行事实，至少包括：

- submission/request/candidate identity；
- seed；
- description/prompt、nullable lyrics、instrumental；
- `duration_frames`；
- product mode、style profile、quality policy、render scope/target、density profile；
- resolved steps、guidance_milli、BPM、key、time signature、LM thinking；
- section count/结构投影；
- canonical arrangement plan hash；
- optional orchestration context（workflow + managed delivery）。

新增字段必须进入 private raw extension schema、persistent fingerprint、load validator 和 restart tests；不能只留在内存参数。

### 5.1 orchestration context

桌面默认无 delivery。MCP 可以提供现有受限 `ArtifactDeliveryRequest`，但它必须：

- 作为 arrangement request 外的严格 versioned submission context；
- 在首次 pending commit 前校验并持久化到 private internal submission；
- 进入 persistent fingerprint；
- pending/restart recovery 后仍能产生相同 delivery；
- 只允许已注册 root ID + safe relative path，不允许绝对路径、`..`、设备名、ADS、命令或 URL；
- 不建立 sidecar/map/global mutable state保存 request->delivery。

如需新 wrapper schema，命名为 submission/envelope，不改 Batch 0 的 arrangement request SSOT含义。

## 6. Durable generation dispatcher adapter

为现有 `GenerationService::submit_music` 实现 production `MusicArrangementDispatcherPort` adapter：

1. 相同 submission ID + persistent fingerprint 必须返回同一 logical `JobId`；
2. identity 相同但 fingerprint 不同返回 `IdentityFingerprintConflict`；
3. adapter 重启后从 ProjectDocument generation ledger找到同一 job；
4. receipt 的 submission ID/fingerprint/job reference 与 Batch 1 validator完全闭合；
5. ModelPack 在 facade 联网前检查，generation/engine dispatch前仍保留第二次 admission；
6. generation ledger save失败不得返回 accepted receipt；
7. outbox pending + generation job已存在的 crash window必须 recover为同一 receipt，不重复 job；
8. 不通过新的进程内 map充当 durable idempotency。

执行参数映射：

- frames 到 seconds 只能用统一 `frames / 48000` 映射，先验证 frame 可整除/worker允许的精确边界；不能累计浮点；
- `guidance_milli -> guidance` 只在最终旧 engine adapter边界转换；persistent identity仍用固定点；
- key/time signature/section count 采用版本化本地映射；Prompt Writer不参与；
- 现阶段 `instrument_layer=None`，不得把旧 checkbox/preset偷偷映射进 v2；
- 不能因旧 `MusicGenerationParams` 有 default 就丢弃 advanced controls、vocal presence 或 plan hash。

## 7. 当前路线 fail-closed

本批不谎称 arranger 已完成。冻结当前执行矩阵：

| 请求 | 当前行为 |
|---|---|
| Expert + candidate_only + full_song + balanced/minimal | 可走 ACE single mix，返回 candidate |
| Expert + candidate_only + section/layer | `ARRANGEMENT_ROUTE_UNAVAILABLE`，Batch 3/4B 前不派发 |
| Expert + arrangement_guarded + full_song | `ARRANGEMENT_ROUTE_UNAVAILABLE` |
| Simple/Advanced + arrangement_guarded + full_song | `ARRANGEMENT_ROUTE_UNAVAILABLE` |
| 任何 simple/advanced candidate/minimal/section/layer | 先返回 policy/scope typed error |

route admission 必须是后端权威，UI/MCP重复门禁只是用户体验。错误至少包含：

- `code=ARRANGEMENT_ROUTE_UNAVAILABLE`；
- `profileId`、`route`、`qualityPolicy`、`renderScope`；
- `guidance`；
- 若同时 ModelPack 缺失，按冻结顺序先返回 ModelPack admission，但 Expert 仍必须网络调用 0。

不能把 route unavailable写成 dispatcher pending；它不是已接受队列的瞬态失败。不能先持久化 planned/pending 后再发现静态 route 不支持。

## 8. Read-only arrangement preview

Expert section/layer target 不能由前端复制七套 section ID。增加纯本地 read-only preview：

- 输入受限 Expert arrangement draft；
- 不联网、不检查 provider、不持久化、不生成 attempt/seed、不调用 dispatcher；
- 后端 compiler 返回安全投影：profile/density/compiler version、target frames、section ID/function/frame range、六角色的可显示状态；
- UI 用返回的真实 section/role选择 render target；submit 时 application再次编译并验证 target存在；
- preview 不是执行证据、route readiness、质量通过或音频；文案必须这样说明；
- race/乱序请求使用 epoch/abort/卸载保护，旧响应不能覆盖新选择；
- malformed backend response前端 fail-closed，不从缺字段猜默认。

## 9. IPC v2

### 9.1 wire

domain/application 持久化继续 `snake_case`；IPC 使用显式 `camelCase` DTO/mapper。不得直接在权威类型上加 `rename_all=camelCase` 或同一事实双 serde。

建议 command：

- `preview_music_arrangement_v2`；
- `submit_music_v2`（simple/advanced/direct expert prompt 已完成的内部路径只供 facade）；
- `submit_expert_music_v2`；
- `list_music_candidates_v2`。

旧 `generate_music`、`expert_generate_music` production command 必须从 Tauri invoke handler移除；SFX 命令保持。

返回 projection 至少包含 request/candidate/job reference、idempotent replay、profile/policy/scope、dispatch status、quality status。不得把 private internal submission/source90 transition constructor暴露到 wire。

### 9.2 typed error

IPC `CommandError` 扩展可省略 camelCase字段：`profileId`、`route`、`qualityPolicy`、`renderScope`、`guidance`，并继续保留 ModelPack 的 `packId/capability`。所有字段来自 typed error，不解析 message。

## 10. MCP v2 破坏性替换

删除音乐工具：

- `generate_music`；
- `submit_music_job`；
- `submit_expert_music_job`。

新增（命名可统一但必须带清晰 v2语义）：

- `preview_music_arrangement_v2`；
- `submit_music_v2`；
- `submit_expert_music_v2`；
- `list_music_candidates_v2`。

要求：

- `tools/list` 不再广告旧三项；调用旧名字稳定 `unknown tool`；
- 新 inputSchema strict、`additionalProperties:false`、完整 required nullable；
- 旧 `MusicGenerationParams` payload 不能被默认值“升级”为 v2；
- MCP direct simple/advanced/expert仍受相同 application mode权限；transport身份不授予 expert/minimal权限；
- Expert 工具只让 Prompt Writer写 prompt/lyrics；不能返回/覆盖 profile、policy、scope、vocal、advanced或delivery；
- managed delivery只用受限 root/relative path；
- MCP text JSON与 structuredContent错误一致；
- `get_capabilities` 广告 `musicContractVersion=2`、七 profiles、模式权限、当前 route readiness、candidate/final区别；不声称总控已实现；
- SFX、app info、job query、model runtime工具保持兼容，除非新 candidate projection需要最小扩展。

## 11. Desktop UX

### 11.1 Simple

- 精确七个 profile：Rock、R&B、Folk、Rap、EDM、Mainstream Pop、Pop Ballad；
- 固定 guarded/full/balanced，UI 不显示可改 policy/scope/minimal；
- 保留时长、人声表现和安全情绪描述；“克制演唱”只能映射 vocal performance；
- 移除“叠加真实乐器层”checkbox及五个 support preset作为质量开关；
- 当前 route未就绪时表单可编辑、生成按钮 disabled，显示 `ARRANGEMENT_ROUTE_UNAVAILABLE` 和后续所需能力；不得回退旧生成。

### 11.2 Advanced

- 固定 guarded/full/balanced；
- 允许受限 BPM、key、time signature、steps、guidance、LM thinking；
- 不暴露 seed、model/path/worker/instrument-layer/arbitrary structure；
- 若用户输入 sparse/minimal冲突，显示 typed guidance去 Expert；
- 当前 guarded route未就绪时字段仍可编辑，提交门禁与 Simple一致。

### 11.3 Expert

- 默认 candidate-only/full-song；
- 选择七 profile、balanced/intentional-minimal（minimal必填原因）、candidate/full guarded、full/section/layer；
- section/layer用后端 preview section map，不复制计划；
- 显示 provider只写文本、本地 plan权威、当前 route readiness；
- ACE full-song preview可提交；guarded或section/layer route blocked时在联网前阻断；
- 所有 ModelPack/route/error状态下保留 user text、provider、profile、scope和target。

### 11.4 Candidate wording

- 音乐 `JobStatus::Succeeded` 显示“候选已渲染”，不显示“最终成功/成品通过”；SFX不受此文案改变；
- candidate list保留旧候选；“再生成一个”生成新 request ID，若已有真实 candidate SHA才填 parent，否则保持 null；不得伪造 hash；
- 本批不实现 human accepted/source90。“使用这个版本”若显示，只能明确为 Batch 6 前不可用或本地浏览选择，不能写权威 human acceptance；
- 普通重新生成不覆盖、删除旧 WAV/record/job。

### 11.5 Request ID 与重复提交

- Desktop 每次用户明确“生成/再生成”创建新的 `music-request-v2-` + 16 lowercase hex；
- 同一次 IPC重试必须复用原 request ID；直到获得明确 accepted/conflict前不能静默换 ID；
- UI重载后的 pending/accepted从 candidate projection恢复，不靠 React内存；
- MCP由调用方提供 strict request ID并获得 application idempotency；
- request ID不使用当前毫秒时间戳作为唯一性来源。

## 12. 测试矩阵

### 12.1 Application/dispatcher

- 四入口等价核心请求得到相同 profile/intent/plan hash；差异只来自合法模式字段；
- adapter首次成功、同 fingerprint replay、重启 replay、outbox ack crash、ledger save failure、同 ID异 fingerprint；
- delivery restart closure；invalid delivery不持久化/不派发；
- frames/guidance/key/time/section-count映射边界；
- internal submission缺字段/unknown/tamper load fail-closed；
- only Expert candidate full-song dispatches；其余 current route网络/持久化/dispatcher均0；
- ModelPack missing在Prompt Writer前，generation engine仍二次reinspect。

### 12.2 IPC/MCP

- camelCase DTO/response/error golden fixtures；
- old commands/tools不存在，old payload deterministic reject；
- simple/advanced无法candidate/minimal/section/layer；
- expert target必须真实；unknown field/max+1/NaN/path/command拒绝；
- MCP delivery traversal/device/ADS/absolute拒绝；
- structured error text/content一致；
- capabilities如实广告current route blocked/available；
- SFX与11个非音乐既有工具（按实际清单）无回归。

### 12.3 Desktop

- 七 profile唯一、canonical ID准确；
- Simple/Advanced固定 guarded/full/balanced且无instrument-layer toggle；
- Expert默认candidate/full，minimal reason条件，scope/target联动；
- preview乱序/错误/unmount fail-closed；
- invalid/model missing/route blocked时Prompt Writer调用0；
- fields保持可编辑，只有submit因门禁disabled；
- form/candidate在error后保留；reroll新ID且旧候选仍存在；
- music succeeded文案只说candidate，未出现final/human/source90；
- production build通过。

## 13. 规定命令

至少执行：

```powershell
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test -p timbre-application --locked --offline
cargo test -p timbre-infrastructure --locked --offline
cargo test -p timbre-ipc --locked --offline
cargo test -p timbre-mcp-server --locked --offline
cargo test --workspace --locked --offline
npm.cmd run check:workspace
npm.cmd test
npm.cmd run build --workspace apps/desktop
git diff --check -- crates/application crates/infrastructure crates/ipc crates/mcp-server apps/desktop tests schemas plan/pop-arrangement-quality
```

MCP stdio并行压力至少 50轮×8 threads，0 failure、0 owned temp leftover；所有skip/ignored逐项说明。不得以共享无关失败掩盖本批失败。

## 14. 退出标准

- desktop simple/expert/advanced与MCP音乐都只能进入同一 Batch 1 use case；
- production入口不存在旧 `generate_music`/legacy音乐tool绕过；
- 当前路线只有 Expert candidate full-song可派发，所有blocked路径在联网/持久化/dispatcher前fail-closed；
- Prompt Writer只处理prompt/lyrics，ModelPack/route阻断时网络0；
- dispatcher/restart/delivery/idempotency有durable闭包；
- UI不再把job succeeded写成最终作品通过；
- 全量Rust/JS/build/压力验证通过；
- 不触碰worker/model/material/audio/output/evidence；
- 实现者不自判最终PASS，必须交独立reviewer。
