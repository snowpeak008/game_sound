# SFX Production Platform Batch 3 — 候选、技术 QA 与人工审核开发计划

- 日期：2026-08-15
- 前置门禁：Batch 0–2 已完成；Batch 2 Independent Review 03 为 PASS，P0/P1/P2 全为 0
- 本批目标：把已规划并已派发的 bounded SFX candidate 连接到严格的结果归档、技术 QA、blind raw/mastered A/B 与人工审核持久化
- 质量声明：本批只闭合软件生产链和审核事实，不生成试听包、不执行 Stage A/B、不把任何 provider/category 标成 qualified/green

## 0. 新窗口启动指令

实施者开始写代码前必须完整读取：

1. 根 `AGENTS.md`、`AI_README.md`、`knowledge/ai_memory/INDEX.md`；
2. `plan/sfx-production-platform/00-development-plan.md`；
3. 本任务书；
4. Batch 1 brief/implementation report；
5. Batch 2 development plan、implementation report、Review 01/02/03；
6. `crates/application/src/sfx_generation_entry.rs` 与 `crates/application/src/generation.rs`；
7. `schemas/sfx/sfx-production-candidate.v1.schema.json`、`sfx-qualification-report.v1.schema.json`、`sfx-mastering-audit.v1.schema.json`；
8. `crates/infrastructure/src/engine_worker.rs` 中 SFX mastering result 校验；
9. `tools/sfx/sfx-technical-quality-pack.mjs`、`tools/sfx/sfx-human-review-pack.mjs` 及其测试，只用于识别历史经验和缺口，不作为生产事实源；
10. Desktop audio preview、IPC job DTO 与 ProjectDocument store/CAS 实现。

先执行 `git status --short`、`git diff --stat`，记录 dirty tree。禁止 reset、checkout、clean、删除或覆盖不属于本批的用户改动。

新窗口可直接使用：

> 请严格按 `plan/sfx-production-platform/BATCH3-candidate-qa-human-review-development-plan.md` 实施 Batch 3。先完整读取第 0 节并盘点 dirty tree；只修改授权范围，RED→GREEN，全部离线，不联网、不运行模型/GPU、不生成真实试听音频、不写 qualification report、不升级任何 provider route。完成 3A 后再做 3B，写实现报告后停止写入，交不同 reviewer 独立只读审查，不自行判定 PASS。

## 1. 产品目标（不可改写）

产品目标仍是模型无关、可替换 provider、可审计、可人工把关的 SFX 生产平台。本批要回答的不是“模型好不好”，而是：

- bounded candidate 是否完整进入 durable SSOT；
- runtime failure、technical rejection 与 human rejection 是否全部计入真实分母；
- raw/mastered 是否用不可伪造的 hash closure 进入 blind A/B；
- 机器通过后人工失败是否形成 `machine_false_reassurance`，而不是被隐藏；
- 人工审核是否只能由明确 human 身份提交，并在重启、并发和重放后保持一致；
- Desktop 是否能完成 blind review，而不暴露 seed、provider-native 参数或偷偷授予 qualification。

## 2. 当前基线与缺口

### 2.1 已具备

- `SfxProductionEntryService` 已验证 provider-neutral request、qualified route、PromptPlan 与 bounded 2–8 candidate；
- 每个候选已以 `SfxProductionCandidateRecordV1` 原子写入 `timbre.generation`，绑定 request/intent/capability/prompt/runtime hashes；
- generation ledger 已持久化 job lifecycle、失败、取消、成功 result 与 SFX mastering report；
- worker boundary 已验证 mastered WAV、raw sibling、mastering audit、profile fingerprint 和三类 SHA-256；
- `GenerationService::get_job()` / `list_jobs()` 能读取当前 job truth；
- ProjectDocument store 已有 CAS、重启恢复、跨进程锁和 extension coexistence；
- Desktop 已有本地 audio preview primitives；
- Batch 0 qualification contract 已冻结真实分母、human review 字段、拒绝码和 false-reassurance 定义。

### 2.2 尚未闭合

- 没有生产级 candidate-result/review extension；
- job success 与 durable candidate 之间没有 raw/mastered/audit review closure；
- 没有 Rust 技术 QA port/adapter 与版本化 policy；
- 没有把 runtime failure、duplicate、technical reject、human reject 聚合成真实 batch summary；
- 没有 blind review package、private answer key 和 A/B hash binding；
- 没有 human-only、append-only、CAS-safe review application service；
- Desktop 当前只能预览单个 job result，不能浏览 candidate batch、做 blind raw/mastered A/B 或提交结构化拒绝原因；
- 历史 PX-064/PX-065 是 evidence/report 工具，字段、路径和 authority 不等于正式应用链。

## 3. Batch 3 唯一目标与分段

### Batch 3A：后端合同、持久化与技术 QA

实现：

1. production candidate review 严格合同；
2. `timbre.sfx-review`（或同等明确命名）ProjectDocument extension；
3. generation ledger 到 review extension 的只读同步；
4. 版本化 Rust technical QA port 与 offline WAV adapter；
5. 真分母、失败、duplicate、false-reassurance 聚合；
6. blind review package 与 private answer key；
7. human review CAS application service。

### Batch 3B：IPC 与 Desktop blind review

实现：

1. list/get candidate review batch；
2. 获取 path-safe、blind 的 A/B review package；
3. raw/mastered 双目标试听；
4. 完整结构化 human review form；
5. stale/tamper/conflict 错误展示；
6. 审核后只显示 source-development review disposition，不显示 qualified/green。

Batch 3B 不迁移 SFX 生成表单；provider-neutral 生成入口和 MCP 迁移仍属于 Batch 5。

## 4. 冻结架构

### 4.1 双 SSOT 边界

- `timbre.generation` 继续是 job/candidate planning/runtime lifecycle/result 的事实源；
- 新 `timbre.sfx-review` 只拥有技术评估、review package、human review、summary 和 append-only review events；
- review extension 不复制 seed、steps、CFG、positive prompt 或绝对路径；必须用 candidate/request/prompt/capability/job/result hashes 形成引用闭包；
- review extension 不修改 generation record，不把 review decision 回写成 job success/failure；
- extension 须使用现有 ProjectDocument CAS；禁止另建第二个权威数据库或裸 JSON sidecar。

最低 extension root：

```text
schemaVersion
policyId / policySha256
batches: requestId -> ReviewBatchRecord
events: append-only bounded log
```

每个 batch 必须保存：

- request id/fingerprint、intent id/hash、category、candidate_count；
- 每个 candidate index、candidate fingerprint、job id；
- runtime state 与 terminal error code（若失败）；
- raw/mastered/audit artifact closure（若成功）；
- technical assessment/hash；
- blind package id/hash 与 private A/B answer binding；
- human review current pointer 与 append-only revision hashes；
- batch summary 与 summary hash。

### 4.2 状态机

候选状态只允许：

```text
planned
  -> runtime_failed | runtime_cancelled
  -> generated_pending_technical
       -> technical_rejected
       -> awaiting_human_review
            -> human_reviewed
```

规则：

- terminal runtime failure/cancelled 永远计入 denominator；
- technical reject 不得删除、重试或换 seed；后续新生成必须是新 request/batch identity；
- `human_reviewed` 只是事实已记录，不等于 qualified、commercial approved 或 release ready；
- human correction 通过新 revision `supersedes_review_sha256` 追加，旧记录不可覆盖；
- 同 review request/hash 重放幂等，不同内容复用同 id 必须 conflict；
- 任意状态跳跃、hash mismatch、缺失父记录或未来 schema version 均 fail-closed。

### 4.3 Artifact closure

成功 candidate 必须从可信 `JobResult.mastering` 读取并重新闭合：

- mastered WAV：relative managed path、SHA-256、bytes、frames、sample rate、channels、sample width；
- raw WAV：relative managed path、SHA-256；
- mastering audit：relative managed path、SHA-256；
- mastering policy/profile/profile fingerprint；
- raw/final metrics、action count、passed；
- job result SHA 必须等于 mastered SHA；
- raw 与 mastered path/hash identity 必须独立，禁止同路径；
- 所有路径必须位于该 job 的受管 output root，拒绝 traversal、absolute injection、symlink/reparse escape 与 sibling substitution。

内部 service 可使用绝对 `PathBuf` 做文件验证；ProjectDocument、IPC 和 Desktop review DTO 只能保存/投影 managed relative ref 或 opaque review artifact token，不能暴露 model/runtime 路径。

### 4.4 Technical QA port 与 policy

应用层新增最小 port，例如：

```rust
pub trait SfxTechnicalQaPort: Send + Sync {
    fn assess(&self, input: &SfxTechnicalQaInputV1)
        -> Result<SfxTechnicalQaAssessmentV1, SfxTechnicalQaFailure>;
}
```

应用层拥有状态机、分母、hash closure 和 policy identity；infrastructure adapter 只读已经存在的 raw/mastered WAV 和 audit，不写音频、不修复、不重 master。

版本化 policy 至少冻结：

- 48 kHz、PCM24、1/2 channels；
- duration 与 intent tolerance；
- all-silence/near-silence；
- clipping/full-scale ratio；
- peak 与 RMS/loudness envelope；
- raw/final metric finite；
- exact duplicate mastered SHA 与 bounded perceptual duplicate fingerprint；
- one-shot tail energy/discontinuity；
- loop boundary discontinuity/energy drift；
- mastering audit/profile/hash consistency。

首版 stable technical failure codes：

- `runtime_failed`、`runtime_cancelled`；
- `artifact_missing`、`artifact_path_invalid`、`artifact_hash_mismatch`；
- `mastering_audit_mismatch`；
- `format_invalid`、`sample_rate_invalid`、`sample_width_invalid`、`channel_invalid`；
- `duration_out_of_tolerance`；
- `silent_or_near_silent`、`clipping_detected`、`peak_out_of_range`、`loudness_out_of_range`、`non_finite_metric`；
- `duplicate_audio`；
- `tail_discontinuity`、`loop_boundary_discontinuity`、`loop_energy_drift`。

所有 check 必须输出 `passed | failed | not_applicable`；不得把未实现检查默认为 pass。technical pass 仅表示可进入人工试听。

### 4.5 真实分母与 summary

batch summary 必须从 records 重算，禁止相信调用方提交的计数：

- `expected_candidate_count`；
- `observed_candidate_count`；
- `runtime_failure_count` / `runtime_cancelled_count`；
- `generated_count`；
- `technical_pass_count` / `technical_rejection_count`；
- `human_reviewed_count` / `human_pass_count` / `human_fail_count`；
- `severe_failure_count`；
- `machine_false_reassurance_count`；
- `duplicate_count`；
- `awaiting_human_review_count`。

约束：

- expected 必须等于原 request candidate count；
- observed 不能通过过滤失败项缩小；
- `machine_false_reassurance` = technical pass 且 human fail；
- summary 每次 mutation 后 canonical 重算并保存 hash；
- 本批 summary 不产生 qualification status，只允许 `incomplete | awaiting_human_review | review_complete_with_failures | review_complete`。

### 4.6 Blind raw/mastered A/B package

- package 仅收录 technical pass candidate；失败项仍保留在 denominator/summary；
- candidate 对外使用由 package hash 确定的 blind slot，不暴露 candidate index、job id、provider、model、prompt strategy、seed 或 runtime controls；
- raw/mastered 顺序确定性置换为 `A/B`，private answer key 留在 review extension，不进入 Desktop DTO；
- 每个 slot 绑定 candidate fingerprint、intent/spec hash、A/B artifact hashes、technical assessment hash、package policy/version；
- Desktop 播放使用 opaque artifact token；token 必须绑定 package hash、slot、variant 和 artifact SHA，不能由路径字符串伪造；
- package replay 字节稳定；candidate/result/policy 变化必须产生新 package id/hash；
- human submission 必须回带 package hash、slot id、A/B artifact hashes，stale package 拒绝。

### 4.7 Human review contract

每条 review 必须由明确 human 身份提交并包含：

- `reviewer_kind = human`、bounded reviewer id；
- package id/hash、blind slot、candidate fingerprint、A/B hashes；
- `recognizable_event`；
- `matches_design_spec`；
- `pleasant_and_safe`；
- `usable_as_layer`；
- `usable_as_finished_effect`；
- `commercial_readiness`：`not_ready | source_development_usable | commercial_candidate`；
- `preferred_variant`：`a | b | no_preference | both_unusable`；
- frozen rejection codes；
- notes；
- review id、revision、created-at（由受信 clock 提供）、parent/supersedes hash。

规则：

- AI、machine、empty/unknown reviewer kind 一律拒绝；
- 任一核心布尔失败时至少一个 rejection code；全部通过时不得携带 rejection code；
- `other_described` 必须有明确 notes；
- `both_unusable` 不得判为 human pass；
- `commercial_candidate` 只是人工候选意见，仍不授予 category qualification 或 final release；
- technical pass 不得自动补写任何人工字段；
- review mutation 必须在一次 CAS 中同时追加 revision/event、更新 current pointer、重算 summary。

### 4.8 Desktop 3B 边界

Desktop 只新增审核能力：

- candidate batch 列表与真实计数；
- technical failure 明细；
- blind slot 选择；
- A/B 双播放器、波形、独立 seek/loop（适用时）；
- 完整 human review form 与拒绝码；
- stale/conflict/tamper 错误；
- review 保存后的 source-development disposition 与“未 qualification”提示。

禁止：

- 在 Review 03 后立即把现有 provider-native SFX form 改成新生成表单；
- 在 UI 显示或允许编辑 seed/steps/CFG/model path/provider-native negative；
- 默认勾选人工通过项；
- 根据技术 QA 自动批准；
- 通过隐藏失败候选美化通过率。

### 4.9 Legacy PX-064/PX-065 的地位

可复用：failure taxonomy、human-only boundary、false-reassurance 概念、raw/mastered audit 经验。

不可复用为 authority：

- `.project-evidence` 路径或 manifest；
- `source-stage` 历史 provider ids；
- 任意 AI/fixture review result；
- 宽松对象、自由 payload、绝对/项目路径；
- 历史 technical pass 或 human promotion 状态。

正式实现必须是 Rust application/infrastructure + ProjectDocument SSOT；Node/Ajv 只做独立 oracle。

## 5. 严格合同与建议文件

新增 schemas（名称可在不改变语义时微调）：

- `schemas/sfx/sfx-technical-qa-policy.v1.schema.json`；
- `schemas/sfx/profiles/sfx-technical-qa-policy.v1.json`；
- `schemas/sfx/sfx-candidate-review-extension.v1.schema.json`；
- `schemas/sfx/sfx-blind-review-package.v1.schema.json`；
- `schemas/sfx/sfx-human-review-submission.v1.schema.json`；
- 对应 `tests/fixtures/sfx/` canonical fixtures。

Rust：

- `crates/application/src/sfx_candidate_review.rs`（合同、service、state machine、summary、CAS use case）；
- `crates/application/src/lib.rs` 最小导出；
- `crates/application/src/generation.rs` 仅允许增加 bounded read-only production candidate/job projection 或复用现有 API；
- `crates/infrastructure/src/sfx_technical_qa.rs`（只读 adapter）；
- `crates/infrastructure/src/lib.rs` 最小导出；
- `crates/ipc/src/lib.rs`、`apps/desktop/src-tauri/src/lib.rs` 的 Batch 3 review commands；
- Desktop 建议拆出 `apps/desktop/src/sfx-review/`，避免继续膨胀单一 `App.tsx`。

关键 schema 规则：

- `additionalProperties: false` / Rust `deny_unknown_fields`；
- nullable 必须 required + explicit null；
- lower SHA-256、bounded ids/text/arrays；
- enum、整数、安全路径与 cross-field allOf；
- summary、state、review/rejection 与 artifact closure 必须用 Ajv tamper matrix 和 Rust validator 同时覆盖。

## 6. RED → GREEN 测试矩阵

### 6.1 Schema / cross-language

1. canonical fixtures 同时通过 Rust decode/validate 与 Ajv 2020 strict；
2. unknown/missing/null/numeric/casing/future-version/unsafe-path 拒绝；
3. summary/state/review/rejection/artifact contradictions 两端一致；
4. Rust 与 Node canonical hashes 一致；
5. legacy candidate batch/PX manifest 不能被当作新 extension decode。

### 6.2 Generation ledger 同步

1. 2 与 8 candidate 边界；
2. queued/running 不伪造 technical result；
3. failed/cancelled 稳定进入 denominator；
4. success 必须有完整 SFX mastering closure；
5. missing/raw/mastered/audit/path/hash/profile tamper fail-closed；
6. 非 SFX job、无 production metadata job 不进入 batch；
7. 同步重放字节稳定，不重复 event/revision；
8. generation record 变化或批次不完整拒绝。

### 6.3 Technical QA

用临时目录中的小型程序化 PCM24 测试 fixture；不得写 `.project-evidence` 或长期试听音频：

1. 正常 one-shot 与 loop fixture 通过相应 check；
2. wrong rate/width/channels、截断 RIFF、hash mismatch；
3. silence、near-silence、clipping、peak/loudness 越界；
4. non-finite mastering metric；
5. duration drift；
6. duplicate exact hash 与 bounded fingerprint；
7. one-shot tail discontinuity；
8. loop boundary discontinuity/energy drift；
9. unsupported/not-implemented check 必须 `not_applicable`，不能 pass；
10. assessment/policy/candidate hashes 任一变化都会改变 assessment hash。

### 6.4 Denominator / summary

1. runtime failed、cancelled、technical rejected 不会被过滤；
2. technical pass + human fail 精确计入 false reassurance；
3. severe rejection 精确计数；
4. forged summary、缩小 denominator、删失败项拒绝；
5. 任何 mutation 后 summary/hash 从 records 重算；
6. 不产生 `source_development_qualified` 或 provider green。

### 6.5 Blind package

1. deterministic slot 与 A/B order；
2. DTO 不含 provider/model/prompt/seed/index/job id/absolute path；
3. private answer key 不进入 IPC；
4. raw/mastered hash、candidate fingerprint、technical assessment/package policy 全闭合；
5. stale package/artifact substitution/slot swap/hash tamper 拒绝；
6. technical reject 不进入试听列表但仍留在 summary；
7. path token traversal、cross-package replay、symlink escape 拒绝。

### 6.6 Human review

1. AI/machine/empty reviewer 拒绝；
2. incomplete fields、invalid enum、missing required notes/rejection codes 拒绝；
3. passing/failing field与 rejection code 一致；
4. `both_unusable` 永不通过；
5. same id+same hash 幂等；same id+different content conflict；
6. stale package/candidate/technical/artifact hash 拒绝；
7. supersede append-only，旧 review bytes/hash 保留；
8. technical pass 不能自动产生 human record；
9. human commercial candidate 不升级 route/qualification/final release。

### 6.7 Persistence / fault / concurrency

1. ProjectDocument CAS conflict 重读并重试，不丢 generation/music extensions；
2. 失败写入不产生 partial review/event/current pointer；
3. restart 后 extension、package、review revisions 与 summary 完整；
4. corrupt/future/forged extension 启动 fail-closed；
5. 50-way same sync/review 只产生一个逻辑结果；
6. conflicting reviews 不互相覆盖；
7. lock/storage-full/interrupted write 保留前一 committed document；
8. technical analyzer panic/error 不写 pass，不改变 audio。

### 6.8 IPC / Desktop

1. commands/DTO camelCase strict，错误 stable typed；
2. Desktop 只拿 blind projection；
3. A/B 两目标可独立播放/seek，blocked target 不播放；
4. form 无默认通过，无模型旋钮；
5. technical/human/summary 状态正确显示；
6. failed candidate 可见但不能进入 blind playback；
7. stale/conflict/tamper 有明确恢复提示；
8. Desktop build/test 通过，MCP 工具列表不因本批改变。

## 7. 允许修改范围

- 第 5 节列出的新 schema/profile/fixtures；
- `crates/application/src/sfx_candidate_review.rs` 与最小 lib/generation read projection；
- `crates/infrastructure/src/sfx_technical_qa.rs` 与最小 lib export；
- application/infrastructure integration tests；
- Batch 3 review IPC、Tauri wiring 与 Desktop review UI/tests；
- `plan/sfx-production-platform/00-development-plan.md`；
- `plan/sfx-production-platform/BATCH3-candidate-qa-human-review-implementation-report.md`。

若发现必须修改未列生产文件，先在实现报告记录 blocker；除非该文件是实现本任务不可避免的最小边界，否则不得顺手扩 scope。

## 8. 明确禁止范围

- 联网、下载、云音频 provider、读取/记录 credential；
- 运行 Stable Audio 模型、GPU worker、Stage A/B、生成真实试听包；
- 写 `.project-evidence` qualification/listening evidence；
- 修改 provider planning adapter/profile/route 为 qualified；
- 创建或修改 qualification report；
- 追加 seed、失败后 reroll、自动选优；
- layer composition、多 mastering variant（Batch 4）；
- SFX 生成表单与 MCP model-independent migration（Batch 5）；
- local model qualification（Batch 6）；
- 第二 provider（Batch 7）；
- 把历史 PX-064/PX-065 状态搬入产品 SSOT；
- 通过技术 gate 自动补写人工字段；
- 改写或删除已有 dirty tree、evidence、audio、ModelPack/cache/output。

## 9. 实施顺序

1. dirty-tree 与基线盘点；
2. RED：schema/fixtures/cross-language tamper matrix；
3. RED：application state machine、summary、human review tests；
4. RED：generation sync/mastering closure/restart/concurrency；
5. RED：technical QA PCM24 fault matrix；
6. 实现 strict Rust contracts 与 review extension validator；
7. 实现 generation read projection 和 CAS review service；
8. 实现 technical QA adapter/policy；
9. 实现 blind package/private answer key/human application；
10. 完成 3A focused + workspace 回归；
11. RED：IPC/DTO/Desktop blind review；
12. 实现 3B commands 与 UI；
13. 完成 3B focused + full offline 回归；
14. 审计无 network/model/audio/evidence/qualification 写入；
15. 写 implementation report，停止生产写入；
16. 交不同 reviewer 独立只读审查，实施者不自判 PASS。

## 10. 必跑命令

至少：

```powershell
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test -p timbre-application --locked --offline
cargo test -p timbre-infrastructure --locked --offline
cargo test -p timbre-ipc --locked --offline
cargo test --workspace --locked --offline
node --test tests/js/sfx-production-contracts-batch0.test.mjs tests/js/sfx-production-entry-batch1.test.mjs tests/js/sfx-provider-adapter-batch2.test.mjs tests/js/<batch3-contract-test>.test.mjs
npm.cmd run check:workspace
npm.cmd test
npm.cmd run build --workspace apps/desktop
git diff --check -- <Batch3 scoped tracked files>
```

若 `npm.cmd test` 会重写既有 ignored evidence，必须先后记录 hash，证明是否 byte-identical；不得静默改写、删除或回滚越界文件。

Clippy 仅在 pinned toolchain 可用时执行；不可用必须如实记录，不得联网安装。

## 11. Batch 3 退出条件

同时满足：

- generation candidate/result 到 `timbre.sfx-review` hash closure 成立；
- 2–8 bounded denominator 保留全部 runtime/technical/human failures；
- technical QA 是版本化、只读、fail-closed，未实现检查不伪装 pass；
- duplicate、tail/loop、format/duration/silence/clipping/peak/loudness/finite/audit 均有回归；
- blind package 不泄露 provider/model/prompt/seed/index/path；
- raw/mastered A/B 与 private answer key 不可替换；
- human-only review、拒绝码、supersede、CAS、restart、concurrency 闭合；
- false reassurance 与 severe failure 从 records 重算；
- Desktop 完成 blind A/B 与结构化审核，但生成入口/MCP 未越界迁移；
- route/qualification/final release 状态零升级；
- 全部 offline tests/build 通过；
- implementation report 完成；
- 不同 reviewer 记录 P0/P1/P2 全为 0。

任一条件不满足，Batch 3 不得宣称完成，不得启动 Batch 4 或 Stage A。

## 12. 用户是否需要参与

本批软件实现和 synthetic fixture 验证不需要用户听审。用户只需在出现以下情况时决策：

- 技术 QA 阈值会改变产品安全/质量定义且现有 ADR/contract 无法裁决；
- Desktop blind review 交互有两个 materially different 的产品方向；
- 要求接入真实音频或人工试听。

默认不得要求用户试听，也不得用 AI 模拟人工 review。

## 13. Batch 3 后续

Batch 3 独立审查通过后进入 Batch 4：layer composition 与多 mastering profile 变体进入同一候选/review 链。Stage A 仍不启动，直到 Batch 4 完成且正式应用链能够对同一 frozen seed 保存 raw/mastered 与处理变体的完整 lineage。
