# Batch 1 返修 01：可恢复投递、可信质量状态与 schema 对齐

> 执行者：Batch 1 原实现子 Agent（Codex 5.6 Terra，max）。
> 依据：`BATCH1-independent-review-01-report.md`，首次结论 `FAIL / P0=0 / P1=2 / P2=3`。
> 返修完成后必须由同一独立 reviewer 复验；实现者不得自判最终 PASS。

## 1. 目标与红线

本轮关闭全部五项 finding，同时保留首次审查已经通过的 DTO、模式矩阵、七 profile、48 kHz frame、hash、CAS、reference、reroll 与 source90 默认 resolver 行为。

红线：

1. 不能把 dispatcher failure 仅改成更好看的错误文案；必须有持久、幂等、崩溃可恢复的投递状态机；
2. 在 Batch 6 trusted transition 未实现前，任何外部/其他 crate/manual JSON 都不能把 human final 或 source-quality-90 写进 `timbre.music-arrangement`；
3. 不能依靠“后续读回会拒绝”作为安全边界；污染必须在构造/写入前被阻止；
4. 不得把整个 ProjectDocument extension 机制封死；只对已知保留 key 做严格合同，未知 extension 保持既有扩展性；
5. 不得引入网络、路径、worker/model/audio 能力，不得修改 desktop/MCP/worker/models/assets/outputs/evidence；
6. 保留共享脏树，不清理或覆盖他人修改。

## 2. 必读与允许范围

重新完整读取：

- `AGENTS.md`、`AI_README.md`、`knowledge/ai_memory/INDEX.md`；
- 主计划、Batch 0 最终 ADR/schema/tests、Batch 1 原任务书与独立审查任务书；
- `BATCH1-independent-review-01-report.md` 与本任务书；
- ProjectDocument domain/schema/store、generation checkpoint、当前 arrangement 实现和全部 tests。

允许修改：

- `crates/domain` 中仅 ProjectDocument/已知 extension validation 所需代码与 tests；
- `crates/application` 中 arrangement DTO/use case/store port/generation CAS 与 tests；
- `crates/infrastructure/src/project_document_store.rs` 和对应 restart/store tests；
- `crates/ipc/src/lib.rs` 仅 `#[cfg(test)]` store 机械适配；production IPC/wire 仍禁止；
- `schemas/project/**`、受影响的 `schemas/music/music-design-plan.v2.schema.json`；
- ADR-011、Batch0/Batch1 对应 JS/Rust fixtures/tests。

## 3. P1.1：持久、幂等、可恢复的 dispatch outbox

### 3.1 冻结状态机

每个 persisted arrangement record 必须含版本化 dispatch 状态，至少：

- `dispatch_pending`：权威计划、identity、submission 与 submission fingerprint 已持久化，但尚未确认 dispatcher 接受；
- `dispatch_accepted`：dispatcher 已幂等接受，保存稳定 receipt/job reference 与同一 submission fingerprint。

状态只能 `pending -> accepted`；不能回退，不能因为普通重放生成新 identity/seed/candidate。dispatch 状态不改变 immutable plan/request/persistent arrangement fingerprint；它作为独立可验证的 mutable delivery fact 保存。

初始 CAS 必须写 `dispatch_pending`，成功后才触发投递。任何 CAS/save failure 均 dispatcher=0。

### 3.2 Dispatcher port 必须是“确保已投递”而非一次性副作用

把 port 合同收紧为等价的幂等操作，例如：

```text
ensure_enqueued(submission_id, submission_fingerprint, payload)
  -> accepted receipt
  -> same ID + same fingerprint: 返回同一 receipt，不重复 job
  -> same ID + different fingerprint: stable conflict
```

具体命名可调整，但必须满足：

- 去重键是本地生成且已持久化的 submission/candidate ID；
- payload fingerprint 覆盖所有内部 submission 语义；
- 同 key/同 fingerprint 跨重试、跨并发、跨重启返回同一 accepted receipt；
- 同 key/不同 fingerprint fail-closed；
- port 文档明确实现者必须提供 durable/idempotent guarantee，不能让应用层用进程内 HashSet 冒充生产保证；
- 本批测试 adapter 可模拟 durable dispatcher；真正 engine/ledger adapter 留给 Batch 2，但 seam 不能撒谎为已接生产。

### 3.3 Prepare/replay 算法

新请求：

1. validate/compile/identity；
2. CAS 写完整 record + `dispatch_pending`；
3. 调用 `ensure_enqueued`；
4. accepted 后以 CAS 将同一 record 标成 `dispatch_accepted(receipt)`；
5. CAS ack 冲突则重新读取：若同 receipt 已 accepted，返回成功；若仍 pending，用同 ID/fingerprint安全重投；若 payload/receipt 不一致，typed conflict。

同 fingerprint replay：

- 已 accepted：返回原 record/receipt，不再创建 job；
- pending：执行恢复投递，不能直接返回 replay success；
- dispatcher 仍失败：返回稳定 `ARRANGEMENT_DISPATCH_PENDING`（或等价 typed code）并保留 pending，明确可重试；不能声称最终 queued/succeeded。

崩溃窗口：如果 dispatcher 已接受但进程在 ack CAS 前崩溃，重启仍用同 ID/fingerprint调用 `ensure_enqueued`，由 dispatcher 返回同 receipt，再补 ack，不能重复 job。

并发：多个线程/进程可同时观察 pending；dispatcher 的 durable idempotency + CAS 状态校验必须保证最终一个 receipt/一个 job。局部 Mutex 不是正确性基础。

### 3.4 必测

- initial persistence failure：dispatcher 0；
- dispatcher first failure：record pending，调用报 typed pending；
- 同 request retry 和新 use case/restart retry：实际再次 ensure，成功后 accepted；
- crash-after-enqueue-before-ack：重启补 ack且只有一个 job；
- 100 个并发 pending recovery：一个 logical job、一个 receipt、所有成功结果一致；
- same submission ID + different fingerprint stable conflict；
- accepted replay：无新 identity/seed、无重复 job；
- generation extension 与 pending/accepted CAS 互不覆盖；
- disk restart round-trip 同时验证 pending 和 accepted，不再把“replay不调用dispatcher”写成 pending 的错误预期。

## 4. P1.2：已知 extension 与质量状态的可信写入边界

### 4.1 敏感 Rust 类型不再是自由构造 DTO

至少对以下 persisted 敏感对象收紧：

- `MusicQualityDispositionV1` 的 final/current 状态字段；
- `PersistedMusicArrangementRecordV1`；
- `MusicArrangementExtensionV1`；
- dispatch outbox/receipt。

要求：

- 字段私有或 `pub(crate)`；对外只提供只读 getter/view；
- 不向其他 crate 暴露可任意构造的 `Deserialize`；**只把字段设 private 但仍 public Deserialize 不算修复**；
- persisted decode 使用 application 内部 raw wire type，随后经过完整版本、hash、语义、状态迁移校验才转为 validated object；
- normal constructor 只能创建 planned + dispatch pending；Batch 1 不提供 human/source90 final constructor；
- `PreparedMusicGeneration` 可以暴露只读 record/receipt 投影，但不能让调用方 mutate/replace current disposition；
- source90 resolver seam 可保留，但没有可信 evidence transition 时不能被用于写入。

### 4.2 Store port 不再接受裸 ProjectDocument 写入

移除 `ProjectDocumentStorePort::save`，因为当前 production caller 只需 load/CAS，而裸 save 已成为绕过；测试初始化改用受控 fixture/helper或真实受验证 CAS。

CAS 的 document 参数改为 opaque validated mutation/document token，或采用等价强边界：

- token 内部持有 ProjectDocument，字段不可由外部构造；
-唯一公共构造入口执行 `ProjectDocument::validate` + 所有已知 reserved extension validator；
- `timbre.music-arrangement` 在 Batch 1 只允许严格 envelope、合法 fingerprints、planned disposition 与合法 dispatch pending/accepted；human/source90 状态一律拒绝；
- generation checkpoint 必须通过同一 validated token，并保留合法 arrangement extension；
- infrastructure/memory/IPC-test store 都显式消费 token，无 fallback；
- `load()` 在返回前也必须验证已知 extension，磁盘手工污染应在 load 分类失败，不能延迟到某个 use case；
- external crate 即使手工构造 raw JSON，也无法通过 token/store validator写入 reserved key。

若采用不同设计，必须用独立外部 crate 复现证明：public API 无法 literal 构造、serde 构造或 raw `set_extension + store` 持久化 source90/human final；同时正常 generation checkpoint 和 planned arrangement 可写。

### 4.3 ProjectDocument schema 的 reserved-key 合同

新增严格 schema（建议 `schemas/project/timbre-music-arrangement-extension.v1.schema.json`），覆盖：

- exact envelope/version/records map 与上限；
- persisted immutable fingerprints/compiled plan/design plan/identity；
- current disposition 在本版本仅为 planned；
- dispatch pending/accepted 的互斥 required/null/receipt/fingerprint；
- unknown fields拒绝。

在 `project-document.v1.schema.json` 的 `extensions` 中对精确 key `timbre.music-arrangement` 显式 `$ref`；其他未知 key 继续使用既有通用 ExtensionValue，不破坏扩展性。

Rust validated token 与 schema 必须有同一正反例矩阵。至少验证 malformed records、unknown field、source90/human final、dispatch shape mismatch、tampered fingerprint、valid pending、valid accepted。

## 5. P2.1：严格且可用的 v1_unverified 投影

不能继续只检查 `schema_version`，也不能复用“拒绝所有浮点”的 v2 canonicalizer。

必须：

- 按仓库 `music-design-plan.v1.schema.json` 实现完整严格 DTO/validator 或等价同源校验；
- unknown、缺 required、错误 type/enum/range、非有限/非法 JSON、语义不变量全部 fail-closed；
- 接受 schema 合法的普通小数；定义版本化 v1 canonical JSON 规则，key 稳定排序、JSON number 有确定表示、跨 Rust/Node 两个独立进程 hash 一致；
- 保留 source JSON 的只读语义，不写 ProjectDocument、不升级 v2/guarded/human/source90；
- 如无法在本轮完整实现，就删除/禁用 helper并返回明确 unavailable，不能保留半实现；但原 Batch 1 退出标准优先要求完成严格 helper。

测试：现有 PX-084/`buildWarTensionSorrowDesignPlan()` 合法 v1；畸形只有 version；unknown field；缺 required；小数边界；两次/跨进程同 hash；输入 Value 未变；无写入/dispatcher。

## 6. P2.2/P2.3：schema 对齐

### 6.1 Arrangement extension

按 4.3 完成并接 ProjectDocument schema；真实 Ajv 必须拒绝首次审查的 `records:"not-an-object"` 反例。

### 6.2 BPM

冻结为整数 BPM：

- `music-design-plan.v2.schema.json` 的 `bpm_start`/`bpm_end` 改为 `type: integer`，范围仍 30..300；
- ADR-011 写明理由：advanced request、resolved controls 与 Rust DTO 均是整数，MusicalForm 是确定性投影；
- Batch0 Ajv 增加 `120.5` 拒绝、30/300接受、29/301拒绝；
- Rust fixture serialize 仍经 Ajv；不改变其他 Batch0 合同。

## 7. 错误与边界

新增/调整错误必须 typed，不解析 message：

- dispatch pending/retryable；
- dispatch identity/fingerprint conflict；
- known extension invalid；
- legacy v1 invalid/unavailable。

错误 metadata 只含稳定 code/field/guidance，不泄露路径、worker、模型或内部 traceback。不要在 Batch 1 修改 IPC/MCP production wire；Batch 2 再做映射。

## 8. 完整测试矩阵与必跑命令

除上述每项专项测试，必须保留首次已通过的全部 79+ application 测试、七 profile 100×、模式36组合、frames、reference、reroll、CAS 与 source90 default denial。

必跑：

```powershell
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test --locked --offline -p timbre-domain
cargo test --locked --offline -p timbre-application
cargo test --locked --offline -p timbre-infrastructure project_document
cargo test --locked --offline -p timbre-ipc
cargo test --workspace --locked --offline
node --test tests/js/pop-arrangement-contracts-batch0.test.mjs
npm.cmd run check:workspace
npm.cmd test
git diff --check -- crates/domain crates/application crates/infrastructure/src/project_document_store.rs crates/infrastructure/tests crates/ipc/src/lib.rs schemas/project schemas/music docs/adr tests plan/pop-arrangement-quality
```

另用系统 temp 的独立外部 crate/harness复现首次五项 finding，证明：

- dispatcher failure/restart 可恢复且一个 job；
- source90 literal/serde/raw JSON/store 三条绕过全部失败；
- malformed v1拒绝、PX-084合法 v1接受；
- malformed reserved extension被 Ajv/Rust/store共同拒绝；
- fractional BPM被 schema/Rust共同拒绝。

真实 GPU/音频保持 ignored/skipped，不得运行。若并行 Batch 4A 造成 JS 瞬态失败，精确归因并在其稳定后复跑，不得修改其文件。

## 9. 完成报告

逐项映射 P1.1、P1.2、P2.1、P2.2、P2.3，列出：

- 状态机、port、validated token/schema 的设计与实际文件；
- 五个旧复现的新结果；
- 全部测试数量与 skip/ignored；
- production IPC/wire、desktop/MCP/worker/model/audio/outputs/evidence 未触碰；
- 仍留给 Batch 2 的真实 dispatcher adapter、留给 Batch 6 的 trusted human/source90 transition，不得误称已经实现。
