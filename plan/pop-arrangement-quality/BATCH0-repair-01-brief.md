# Batch 0 返修 01：独立审查 P1/P2 收敛

> 依据：Batch 0 独立审查结论 `P0=0 / P1=5 / P2=2 / FAIL`。  
> 执行者：原 Batch 0 开发 Agent。  
> 范围仍限 ADR/schema/fixture/Ajv tests；不得触碰生产 Rust/TS/Python、UI、MCP、worker、模型、素材、音频或历史证据。

## 1. 必修 P1

### 1.1 为 section/layer 冻结可执行 render target

在 `MusicGenerationRequest v2` 与 normalized `ArrangementIntent v1` 同步新增严格、必填的 `render_target`：

- `render_scope=full_song`：`render_target` 必须为 `null`；
- `render_scope=section`：对象必须含受限 `section_id`，`role` 必须为 `null`；
- `render_scope=layer`：对象必须含受限 `section_id` 和六角色之一的 `role`；
- object `additionalProperties:false`；section ID 使用受限、无路径语义的稳定 pattern；role 只允许 `rhythm/bass/harmony/motif_countermelody/texture_space/transition_fill`；
- simple/advanced 仍只能 full_song/null；expert guarded 仍只能 full_song/null；expert candidate_only 才可 section/layer target；
- Batch 1 semantic validator 再核对 section ID 确实存在，不在 schema 中猜计划。

新增真实 Ajv 正反例：scope/target 三组合、缺字段、错 role、full 带 target、section 带 role、layer 缺 role、unknown/path-like target。

### 1.2 `planned` 不得伪造 candidate WAV hash

将 `candidate_sha256` 顶层类型改为 `sha256 | null`，再按状态约束：

- `planned`：必须 `null`；
- 其余所有 render/proxy/skipped/human/source90 状态：必须为非空真实 SHA-256。

修复 fixture，不得使用 `bbbb...` 作为渲染前音频占位。测试必须证明 planned+hash 拒绝、planned+null 接受、rendered/proxy/human+null 拒绝。

### 1.3 绑定 reference scope 与 asset ID

`ArrangementIntent v1` 与 `MusicGenerationRequest v2` 的 `reference_use` 必须完全相同地约束：

- `scope=none` => `asset_id=null`；
- `scope!=none` => `asset_id` 为 ProjectDocument asset UUID；
- null + non-none、UUID + none 都拒绝。

ADR 明确 Batch 1 还要核对 asset 实际存在、rights/hash/quality scope/admission，以及 aggregate 内 request/intent 引用逐字段一致。

### 1.4 source-quality-90 引用形成可解析双人工证据闭包

不得修改或假装修复既有 `music-quality-review-aggregate.v1`。在本批新 `MusicQualityDisposition v1` 的 `source_quality_review` ref 中：

- 保留 review pack hash、aggregate hash、固定 schema id/version；
- 新增 `candidate_blind_label`，使用既有 `MQ-[0-9]{2}` 语义；
- 新增 `review_record_schema_id/version`，固定到既有 review-record v1；
- 新增 `review_record_sha256s`：必须 exactly 2、`uniqueItems:true`、每项 SHA-256；
- 移除或明确不作为证据的调用方自报 `independent_human_reviewer_count`、`independent_reviews_complete`、`provenance_blind`、`aggregate_status`。本破坏性新 schema 无需保留它们；推荐移除，避免双事实。

ADR 冻结 Batch 1 trusted resolver 的最低验证：按 hash 从可信 ProjectDocument 状态加载 pack/aggregate/两份 record，核对同一 pack、outer candidate SHA 到 blind label 映射、aggregate outcome=90、两份 record 的 reviewer kind=human 且 ID 不同、review_complete=true、completed_without_access_to_other_review=true、同 blind item/audio SHA、评分/处置/veto 满足既有 90 分规则。外部 payload 自报布尔值不能升级状态。

新增 Ajv 负例：0/1/3 record hash、重复 hash、缺 blind label、错 schema id/version、普通状态携带 source90 ref。正例只能证明结构，不得在测试名/说明中声称真人身份已验证。

### 1.5 修复所谓 minimal valid aggregate fixture

当前 fixture 的 request/form 为 144000 frames，而唯一 section 只到 48000，且 mainstream-pop full-song 声明 final chorus required 却没有 chorus/final chorus。

必须二选一，优先方案 A：

- A：把 canonical fixture 修成真正的语义一致最小 full-song 计划；至少 verse/chorus/final_chorus 连续覆盖 0..144000，三处 duration 相等，并使 final chorus 相对首次 chorus 有至少两项非响度变化、角色有退出/稀释策略；
- B：将现文件明确重命名为 `schema-only`，同时新增一份真正语义一致 fixture供 Batch 1 round-trip。不得继续把语义冲突文件称为 valid。

Batch 0 Node test至少直接断言：sections 首尾/连续、last end=request duration=form target、full-song balanced profile 的必要核心结构存在。完整 role/floor/motif semantic validator仍在 Batch 1。

## 2. P2 必须处理

### 2.1 lineage 跨对象绑定

不要向外部 request 开放 client-provided seed/attempt ID；它们由本地应用生成。

本批要在 ADR 与 fixture/test 锁定后续 Rust 责任：

- request parent、lineage parent、supersedes 关系一致；
- 同 request ID + 同 canonical fingerprint 重放不产生新 attempt；
- 用户“再生成一个”由本地生成新 seed、新 attempt，保留旧 candidate 可寻址；
- parent/supersedes/seed/attempt/compiler/intent/plan 进入持久化 canonical fingerprint；
- aggregate fixture 中 generation request parent 与 initial disposition lineage parent 必须一致；测试直接断言。

### 2.2 pending 状态卫生

为避免“pending 但字段看似人工已确认”的矛盾：

- `planned`、`rendered_pending_proxy`、三个 proxy pending/rejected 状态均要求 `reviewer=null` 且 `listened_complete=false`；
- `user_skipped_candidate` 是显式用户动作，应要求 human reviewer；`listened_complete` 可为 true/false，因为用户可以未听完就跳过；
- 两个普通接受状态与 source90 保持 human + complete；
- status 是唯一权威处置，不从 reviewer 字段推导升级。

补正反例，不允许 pending+human+complete 通过。

## 3. 必须同步的文件

- `docs/adr/ADR-011-music-arrangement-quality-v2-contract.md`
- `schemas/music/arrangement-intent.v1.schema.json`
- `schemas/music/music-generation-request.v2.schema.json`
- `schemas/music/music-quality-disposition.v1.schema.json`
- 如聚合嵌套字段自动变化，核对 `schemas/music/music-design-plan.v2.schema.json`
- `tests/fixtures/music/pop-arrangement-contracts-v2.minimal.json`（或 schema-only + semantic-valid 两份）
- `tests/js/pop-arrangement-contracts-batch0.test.mjs`

不得扩大到既有 review aggregate/record schema，除非先报告主 Agent 并获得授权。

## 4. 验证与报告

至少执行：

```powershell
node --test tests/js/pop-arrangement-contracts-batch0.test.mjs
npm.cmd run check:workspace
npm.cmd test
node tools/schema/verify-music-quality-schemas.mjs
git diff --check -- docs/adr schemas/music tests/js tests/fixtures
```

另外用独立 inline Ajv2020 实测上述所有原 P1/P2 反例已关闭；不要只调用测试文件中的 helper。

报告必须逐项映射 5 个 P1、2 个 P2，列文件/行号、命令/结果、skipped，并声明禁止区域未触碰。完成后主 Agent将让同一独立审查 Agent复验。
