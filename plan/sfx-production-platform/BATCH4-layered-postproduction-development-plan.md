# SFX Production Platform Batch 4：分层与多 Profile 后处理开发计划

- 日期：2026-08-15
- 前置门禁：Batch 0–3 已完成；Batch 3 Independent Review 05 为 PASS（P0/P1/P2 全为 0）
- 本批目标：把已人工评审的正式候选、显式分层、可比较 mastering 变体和人工 promotion 串进同一条可恢复、可审计、provider-neutral 的应用链
- 质量声明：本批只闭合软件合同与 synthetic/offline 测试，不运行模型/GPU，不生成试听包，不执行 Stage A/B，不批准任何 provider/category route

## 1. 冻结边界

正式链路为：

```text
timbre.generation candidate
  -> timbre.sfx-review technical + human facts
  -> timbre.sfx-postproduction source closure
  -> optional explicit layer composition
  -> zero or more explicit mastering variants
  -> human-only promotion
  -> future Batch 5/交付读取投影
```

本批新增独立严格 ProjectDocument 扩展 `timbre.sfx-postproduction`。不得修改或重解释已经通过审查的 `timbre.sfx-review` v1；后处理扩展只保存对其不可变事实的 hash 引用和自身 append-only 事实。

事实所有权：

- `timbre.generation`：provider planning、job lifecycle、原始生成结果；
- `timbre.sfx-review`：技术 QA、raw/mastered closure、blind A/B、人工评审；
- `timbre.sfx-postproduction`：显式 layer request、composition revision、mastering variant、promotion 与 event chain；
- 旧 `tools/sfx/sfx-layer-composition.mjs` 和 variant metadata 仅作历史经验/下游工具，不是正式 SSOT。

## 2. 不可变规则

1. 后处理 source 必须重新解析当前 Batch 3 durable record，不能信任调用方复制的 review、artifact 或 candidate 字段。
2. layer source 必须 technical pass，且当前 human review 明确满足 `recognizable_event && matches_design_spec && pleasant_and_safe && usable_as_layer`。
3. finished-effect source 必须 technical pass，且当前 human review明确满足 `recognizable_event && matches_design_spec && pleasant_and_safe && usable_as_finished_effect`。
4. layer-only 候选允许 `usable_as_finished_effect=false`；这不把它伪装成 finished-effect pass，也不授予 qualification。
5. 每个 source ref 必须绑定 request fingerprint、intent hash、candidate fingerprint、technical assessment hash、current human review hash、artifact kind 和 artifact SHA-256。
6. complex layer request 只能从已持久化父 intent 派生；`useCase=isolated_layer`、恰好一个显式 role、确定性 child identity，不暴露 seed/steps/CFG/model path/negative prompt。
7. composition 为 revisioned/append-only：1–16 层，显式 role、source ref、trim/offset/gain；旧 revision、source candidate 和原音频不得修改或删除。
8. composition renderer 只消费已经闭合的 managed artifacts；输出必须是新的 PCM24/48 kHz mono/stereo artifact + SHA-256，不覆盖任一输入。
9. mastering variant 的 profile 必须由调用方显式选择，禁止从 prompt/category 猜测；同一 source 可生成多个 profile，但 `(sourceSha256, profile, policy/profile fingerprint)` 必须幂等。
10. 每个 mastering 输出保存 source/mastered/audit 三件套和 fixed metrics；不得改变原始 raw、Batch 3 mastered 或 composition artifact。
11. 所有 variant 初始为 `awaiting_human_promotion`；机器、QA、profile 或数值评分都不能自动选择 winner。
12. promotion 只能由 `reviewerKind=human` 提交，绑定当时完整 comparison set hash；修订采用 supersedes + append-only，不覆盖历史。
13. promotion 只产生 `source_development_selection`，不得写 route qualification、commercial approval、final release 或 delivery approval。
14. extension 的每次 mutation 使用现有 ProjectDocument CAS；事件序列、前链、eventId、canonical event hash、对象引用闭包必须在每次加载时重验。
15. restart 时必须重新验证 Batch 3 当前 source/review/hash binding；stale review、被替换 current review、缺失源或 artifact substitution 一律 fail-closed。

## 3. Batch 4A：后端合同与应用用例

新增：

- `crates/application/src/sfx_postproduction.rs`
- `schemas/sfx/sfx-postproduction-extension.v1.schema.json`
- `schemas/sfx/sfx-layer-request.v1.schema.json`
- `schemas/sfx/sfx-composition-command.v1.schema.json`
- `schemas/sfx/sfx-mastering-variant-command.v1.schema.json`
- `schemas/sfx/sfx-postproduction-promotion.v1.schema.json`
- canonical valid/invalid fixtures 与 Rust/Ajv hash oracle

应用用例最少覆盖：

- `derive_layer_request(parentRequestId, candidateFingerprint, role)`；
- `create_composition(command)` / `revise_composition(command)`；
- `create_mastering_variant(command)`；
- `submit_human_promotion(submission)`；
- `get/list_postproduction_projection()`；
- known-extension boundary validator。

应用端 port：

- reviewed-source resolver：从 Batch 3 SSOT 投影受信 source closure；
- managed artifact reader：只读并重验 path/hash；
- composition renderer：输入不可变层规范，返回新 artifact closure；
- mastering processor：输入 source artifact + typed profile，返回新 raw/mastered/audit closure；
- clock：只提供受信时间。

## 4. Batch 4B：离线基础设施、IPC 与最小 Desktop 比较面

- 基础设施实现严格 PCM24 WAV 分层 renderer；校验 RIFF、48 kHz、1/2 channels、24-bit、有限增益、trim/offset、帧预算和输出 hash。
- 复用 `workers/shared/sfx_mastering.py` 的模型无关 mastering 算法，通过独立离线后处理入口处理既有 WAV；该入口不得加载生成模型。
- worker/adaptor 对 mastered WAV、source copy/ref、audit、profile fingerprint、metrics 和 sibling/path/hash closure 做与生成 worker 等价的严格校验。
- IPC 只暴露 provider-neutral 后处理 DTO，不暴露绝对路径和 provider-native 参数。
- Desktop 只提供 composition/variant comparison 与人工 promotion；不迁移公开 SFX generation form（留给 Batch 5），不默认选优。

## 5. 状态机

```text
source_registered
  -> composition_rendered | composition_failed
  -> mastering_variant_ready | mastering_variant_failed
  -> awaiting_human_promotion
       -> human_selection_recorded
```

- failure 永远保留在真实分母和 event log；重试必须是新 operation id/revision。
- idempotent replay：同 id + 同 canonical command hash 返回原记录且不追加事件；同 id + 不同 hash 为 conflict。
- promotion revision 可以 supersede 旧 revision；comparison set 中的候选、variant 和 hash 不得事后增删。

## 6. RED → GREEN 测试矩阵

### 6.1 合同与 source binding

- strict decode：unknown/missing/null/case/future version/unsafe id/path 全拒绝；
- Rust 与 Ajv canonical fixture/hash 一致；
- technical reject、无 human review、stale current review、hash substitution、layer/finished eligibility 交叉矩阵；
- raw/mastered 各自明确选择且 hash 不混淆；
- restart 后重新绑定真实 Batch 3 record，不信任 postproduction 自带快照。

### 6.2 Layer request / composition

- 父 intent 派生只改合法字段，恰好一个 role；父 intent/hash 和 child fingerprint 闭合；
- 1/16 层边界、重复 layer id、重复/冲突 role、trim/offset overflow、gain 边界；
- 任一层 source/review/artifact 变化均改变 composition fingerprint；
- revise 保留旧 revision；删除/覆盖旧 revision与 event 拒绝；
- mono/stereo mix、trim、offset、gain、clip protection、长度预算、odd chunk/padding、RIFF tamper。

### 6.3 多 mastering variant

- 九个 typed profile 全覆盖；未知/`auto` 拒绝；
- 同源不同 profile 产生独立身份；同源同 profile 幂等；
- raw/source bytes 不变，mastered/audit 为新 artifact；
- profile/policy/source/output/audit hash 任一 tamper 拒绝；
- processor error/panic/partial write 不提交 pass record。

### 6.4 Human promotion

- comparison set 至少 2 个、至多 16 个，不得跨 source lineage；
- human-only、无默认 winner、selected id 必须属于 frozen set；
- set hash、artifact hash、review hash、stale source 任一变化拒绝；
- same id replay、conflict、supersede、restart、CAS concurrency；
- promotion 不改变 Batch 3 review，不写 qualification/route/release。

### 6.5 持久化与边界

- corrupt/future/forged extension 启动 fail-closed；
- event count/head/sequence/id/hash/reference/删除检测；
- CAS 冲突重读重试，不丢 generation/music/review extensions；
- 50-way idempotent submit 只有一个逻辑结果；
- storage-full/interrupted write 保留前一个 committed document。

### 6.6 IPC / Desktop

- camelCase strict DTO、stable error code；
- 不泄露 path/provider/model/prompt/seed/steps/CFG；
- comparison player 独立 seek/loop，不能播放 blocked artifact；
- UI 无默认 winner，必须显式 human acknowledgement；
- 显示“source-development selection；not qualified / not release approved”。

## 7. 明确禁止

- 联网、下载、云 provider、credential；
- 运行 Stable Audio 生成模型/GPU、生成真实试听包；
- 写 `.project-evidence`、qualification report 或 route readiness；
- 扩大 seed/候选预算、失败后 reroll；
- 自动选优、机器 promotion、AI 伪造人工审核；
- 覆盖 raw/mastered/source/composition 历史 revision；
- Batch 5 generation form/MCP 迁移、Batch 6 Stage A/B、Batch 7 第二 provider；
- reset/checkout/clean 或改写当前任务外的 dirty tree。

## 8. 实施顺序

1. 冻结 schemas/fixtures/hash oracle；
2. 增加 Batch 3 reviewed-source 内部投影与 restart rebinding；
3. 实现 strict postproduction extension validator/event closure/CAS service；
4. 实现 layer request 与 composition application port；
5. 实现 typed mastering variant port 与 comparison set；
6. 实现 human-only promotion；
7. 实现 offline infrastructure adapters 与 fault tests；
8. 实现 IPC/Desktop 最小比较与 promotion 面；
9. focused、workspace、Node/Ajv、Desktop 全量离线回归；
10. 写 implementation report，停止生产写入；
11. 交由不同 reviewer 只读审查；P0/P1/P2 全为 0 后才可标记 Batch 4 完成。

## 9. 必跑命令

```powershell
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test -p timbre-application --locked --offline
cargo test -p timbre-infrastructure --locked --offline
cargo test -p timbre-ipc --locked --offline
cargo test --workspace --locked --offline
node --test tests/js/sfx-production-contracts-batch0.test.mjs tests/js/sfx-production-entry-batch1.test.mjs tests/js/sfx-provider-adapter-batch2.test.mjs tests/js/sfx-candidate-review-batch3.test.mjs tests/js/sfx-postproduction-batch4.test.mjs
npm.cmd run check:workspace
npm.cmd test
npm.cmd run build --workspace apps/desktop
git diff --check -- <Batch4 scoped tracked files>
```

若 `npm test` 会触碰 PX-088，必须先后记录其两个 authoritative hash 并证明 byte-identical。不得把测试副作用当成授权写入。

## 10. 退出条件

只有同时满足以下条件才可宣称 Batch 4 完成：

- Batch 3 reviewed source 到 composition/mastering/promotion 的完整 hash lineage 成立；
- layer-only 与 finished-effect eligibility 不混淆；
- explicit isolated-layer request 不泄露 provider controls；
- composition revision、variant 与 promotion 全部 append-only/CAS/restart-safe；
- 九个 profile 可比较，原始候选始终不可变，且绝无自动选优；
- strict Rust/Ajv/IPC/Desktop/infrastructure 测试与全量离线回归通过；
- 没有模型/GPU/audio/evidence/qualification/route 写入；
- implementation report 完成；
- 独立 reviewer 的 P0/P1/P2 全为 0。

任一条件未满足，不得进入 Batch 5 或 Stage A。
