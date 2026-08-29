# Batch 2 Repair-01 实现报告（待独立复验）

> 状态：实现与规定验证已完成，**未作 PASS/FAIL 自判**。请由与实现者不同的同一独立 reviewer 按 `BATCH2-repair-01-brief.md` 复验。
> 范围：只关闭 Independent Review-01 的 P1.1、P1.2、P2；未改变 Batch 2 route matrix、worker/model/material/audio/outputs/evidence 或生产 MCP 工具名。

## 1. 落盘范围

- `crates/application/src/music_generation_entry.rs`
  - Expert 流程先做 local draft/context/project preflight，再查询同 request ID 的严格持久化记录；只有无记录时才进入 ModelPack、route、provider resolve、Prompt Writer。
  - 初次提交在实际 `provider.id` 已选定后计算 draft fingerprint；Prompt Writer 返回文本后、compile/CAS/dispatcher 前执行最终 vocal/lyrics 验证，并把实际 provider ID 交给 Batch 1 authority。
- `crates/application/src/music_arrangement.rs`
  - 新增 execution-stage vocal/lyrics validator；持久化边界也调用它。
  - 新增 private `resolved_prompt_provider_id` 到 internal/raw/execution projection、request/persistent fingerprint 和 raw rehydrate validation。
  - Expert replay 在 caller `None` 时仅使用 validated record 的 resolved provider/hash/text；caller 显式 provider 不一致时在任何 dispatcher 前 conflict。
- `crates/application/src/expert_generation.rs`
  - 最小必要兼容：Prompt Writer JSON 中 `lyrics: null` 仅映射为 text-only `None`，prompt 仍必须是非空字符串、未知/畸形字段仍严格拒绝；随后由 execution-stage validator 统一给 vocal 返回 `ARRANGEMENT_PLAN_INVALID` / `field=lyrics`。
- `schemas/project/timbre-music-arrangement-extension.v1.schema.json`、`tests/js/pop-arrangement-contracts-batch0.test.mjs`
  - private field required + bounded；hash/provider 成对条件；vocal private execution lyrics 的 schema 下限。Batch 0 public request/intent fixture 未改，只补 private internal submission v2 事实与正反例。
- `apps/desktop/src/ipc/generation.ts`、`tests/js/desktop-model-runtime-status.test.mjs`
  - `normalizeCommandError` 只接受严格、有界、允许字段集合内的 plain object DTO；删除 string / `Error.message` JSON parser。其它输入统一是 bounded `IPC_ERROR`，不会恢复 typed context。
- 仅为测试/编译闭合：
  - `crates/ipc/src/lib.rs` 增加 external `resolvedPromptProviderId` injection 拒绝测试；未改变 production wire。
  - `crates/mcp-server/tests/stdio_protocol.rs` 增加真实 stdio harness 的 vocal 零副作用、默认 provider replay 和 pre-network conflict 测试；未改 MCP production tool/router。
  - `crates/infrastructure/src/music_arrangement_dispatcher.rs` 仅补测试 projection literal 的新 private 字段。

## 2. Independent Review-01 finding：RED → GREEN

### P1.1 vocal 最终歌词在 CAS 前闭合

- 原 RED：`PrepareAndSubmitMusicGeneration::prepare_and_submit` 可接受 vocal `lyrics=null` 并写入 internal/outbox。
- GREEN：`validate_execution_vocal_lyrics` 在 `music_generation_entry.rs` Prompt Writer 文本回写后运行，并在 `prepare_and_submit_with_context_and_expert_draft` 的持久化入口再次运行。lead vocal/duet 拒绝 null、空、trim 后空白和 `[Instrumental]`；instrumental 保持 `lyrics=null` 可持久化，但 adapter sentinel 自身也不能回写至 durable v2 projection。
- 实测：
  - `music_arrangement::vocal_execution_without_usable_lyrics_is_rejected_before_persistence_or_dispatch`：四种毒值均为 `ARRANGEMENT_PLAN_INVALID` / `lyrics`，revision=0、dispatcher=0。
  - `music_arrangement::legacy_instrumental_sentinel_is_never_persisted_but_null_instrumental_lyrics_are`：sentinel 拒绝；真实 instrumental 的 persisted projection 仍为 `lyrics=null`。
  - `stdio_protocol::vocal_prompt_writer_missing_or_sentinel_lyrics_never_persist_or_dispatch`：Prompt Writer raw `null`、empty、whitespace、sentinel 各 1 次调用；每次 ProjectDocument bytes/revision 不变、candidate/outbox 空、ledger/job 空、engine 0。
  - raw extension 负例覆盖 vocal null/empty/whitespace/sentinel，均在 strict load 返回 `PROJECT_DOCUMENT_PERSISTENCE_FAILED`，不自动升级或改写。

### P1.2 实际 resolved Prompt provider 成为 durable 事实

- 原 RED：caller `providerId=None` 时 draft fingerprint 把 `None` 编入 hash，private record 不保存实际默认 `writer-a`。
- GREEN：首次无记录提交在 `select_ai_provider` 之后，对 canonical `provider.id` 调用 `canonical_expert_draft_fingerprint`；该 ID 随 hash/context 进入 `InternalMusicSubmissionV1`、raw rehydrate、execution projection、request replay fingerprint、submission fingerprint 和 persistent fingerprint。
- replay 行为：
  - 同 ID + caller `None` 先 strict-load record，取 record 内 `resolved_prompt_provider_id` 和 original prompt/lyrics，不查询新的默认 provider、不联网。
  - caller 显式 ID 与 stored ID 不同、draft/context/hash 不同，均在 ModelPack/provider/Prompt Writer/dispatcher 前 `ARRANGEMENT_DISPATCH_CONFLICT`。
  - pending restart test 重新构造 Batch 1 use case 后，以 caller `None` 重放同一 durable provider/attempt；显式 `writer-b` 前置冲突。
- 数据合同与防篡改：old Batch 2 record 缺该 required field、unpaired hash/provider、unknown provider field、非法 provider 值和 fingerprint mismatch 全部 stable fail-closed；IPC `resolvedPromptProviderId` injection 被 `deny_unknown_fields` 测试锁定。
- 实测：
  - `stdio_protocol::expert_default_provider_identity_is_a_durable_private_record_fact` 断言 caller None 首次记录的 private ID=`writer-a`。
  - `stdio_protocol::expert_none_replay_uses_the_durable_provider_before_any_new_default_lookup` 首次 `writer-a` 后将 store 默认切至 `writer-b`：同 ID/None replay 的 Prompt Writer calls 仍为 1、provider store loads 仍为 1、同 logical job；显式 `writer-b` conflict 且无新增网络/lookup。
  - `music_arrangement::expert_pending_replay_reuses_the_persisted_provider_and_conflicts_before_dispatch_on_change` 覆盖 pending/restart、stored `writer-a`、caller None recover 与显式 `writer-b` 的 dispatcher 前 conflict。

### P2 frontend object-only CommandError

- 原 RED：string 和 `Error.message` 会 JSON.parse 成 typed `route/guidance/...`。
- GREEN：`readCommandError` 只读取 plain object、白名单字段、稳定 code pattern、bounded text/identifier、capability/profile/policy/scope enum；unknown/malformed object、array/null/string/Error 都返回无 typed context 的 bounded `IPC_ERROR`。
- 实测：`desktop-model-runtime-status.test.mjs` 同时断言真实 object 保留合法 ModelPack/route context，JSON string 与 `new Error(JSON)` 不能伪造字段，普通 string/Error/unknown enum/unknown key 均 generic。

## 3. 保留的 Batch 2 production 边界证据

Repair-01 未改变入口、route matrix 或 SFX。复查当前 production composition：

- Desktop Tauri command：`preview_music_arrangement_v2`、`submit_music_v2`、`submit_expert_music_v2`、`list_music_candidates_v2`，见 `apps/desktop/src-tauri/src/lib.rs` 与 `build.rs`。
- MCP advertised/callable music tool 同为以上四个，见 `crates/mcp-server/src/lib.rs`；旧 `generate_music`、`submit_music_job`、`submit_expert_music_job` 是 unknown-tool 负例而非广告。`src-tauri/lib.rs:222` 的 `generate_music` 是 portable composition test call，不是 invoke handler；旧 autogenerated permission 已移除，`desktop-shell.test.mjs` 锁定此事实。
- current route 仍只有 Expert + `candidate_only` + `full_song` 到 ACE single-mix candidate；Simple/Advanced、guarded、section/layer 的 existing production harness 继续验证 network/ProjectDocument/ledger/dispatcher 零副作用。
- legacy adapter sentinel 边界仍由 `music_arrangement_dispatcher` 测试锁定：v2 persisted lyrics null 不变，sentinel 仅 adapter projection，`instrumental=true` 且 vocal 不得借 sentinel。

## 4. 规定验证

| 命令 | 结果 |
|---|---|
| `cargo fmt --all -- --check` | 通过 |
| `cargo check --workspace --locked --offline` | 通过 |
| `cargo test -p timbre-domain --locked --offline` | 13 passed |
| `cargo test -p timbre-application --locked --offline` | 97 passed, 0 failed/ignored |
| `cargo test -p timbre-infrastructure --locked --offline` | 98 unit + 4 concurrency + 4 restart passed；1 ignored（真实 SA3 WAV，需 idle NVIDIA GPU/read-only runtime） |
| `cargo test -p timbre-ipc --locked --offline` | 10 passed |
| `cargo test -p timbre-mcp-server --locked --offline` | 3 unit + 15 stdio integration passed |
| `cargo test --workspace --locked --offline` | 通过；同一 SA3 GPU test 为唯一 ignored |
| `node --test tests/js/pop-arrangement-contracts-batch0.test.mjs tests/js/desktop-model-runtime-status.test.mjs` | 29 passed |
| `npm.cmd run check:workspace` | 通过（2 manifests） |
| `npm.cmd test` | 307 passed, 0 failed, 1 skipped（Windows 环境无 symlink 创建权限，`EPERM`） |
| `npm.cmd run build --workspace apps/desktop` | 通过（`tsc -b && vite build`） |
| `git diff --check -- crates/application crates/infrastructure crates/ipc crates/mcp-server apps/desktop tests schemas plan/pop-arrangement-quality` | 通过 |

### MCP 50 × 8

`stdio_music_v2_pressure_fifty_rounds_by_eight_threads_is_idempotent_and_cleans_up` 在完整 MCP test 中通过：50 rounds × 8 concurrent stdio calls = 400 calls；首轮只取到一个 engine job，之后均 durable replay 为同一 job，末尾 receiver 无 duplicate engine request，owned temp directory 经 `cleanup_test_directory` 清理。

## 5. 范围与禁止区审计

- 本 Repair 未修改 `workers/**`、ModelPack/model/material、offline cache、真实 audio、`outputs/**`、`evidence/**`；未运行 GPU/ACE/FFmpeg/音频生成，未联网。
- 未修改 production MCP router/tool name、Tauri route matrix、SFX 代码合同、ProjectDocument CAS/JCS、delivery authority。
- 共享工作树在 Repair 开始前已含大量无关 dirty/untracked 改动；未清理、覆盖或回滚它们。

## 6. 交接

实现者已停止写入。请派发原独立 reviewer 对本报告、`BATCH2-repair-01-brief.md`、当前 scoped diff 和上述命令结果进行只读复验；本报告不替代最终裁决。
