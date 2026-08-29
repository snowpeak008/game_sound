# SFX Production Platform Batch 3 Independent Review 03

- Review date: 2026-08-15
- Scope: independent, read-only review of the four remaining findings in `BATCH3-independent-review-02-report.md` and their regression surface
- Verdict: **FAIL**
- Finding count: **P0 = 0, P1 = 0, P2 = 1**

Review 02 的 technical-QA 真值表、双播放器状态机和 RIFF odd-chunk 严格性已经实质关闭；token grammar 与 1024-batch budget 也已对齐。但是 ordinary `notes` 的控制字符集合在 Rust、Ajv 和实际 Desktop 输入之间仍不一致。因此本轮不满足 P0/P1/P2 全为零的退出条件。

## 1. Review boundaries

本轮完整复核了 Review 02 的四项 finding 所涉及的 Rust application/infrastructure、两份 human-review schema、blind package schema、Desktop 实际组件与 waveform/player state machine、Batch 3 Rust/Node tests，以及 implementation report 的对应声明。检查与测试均为离线、只读；未运行网络、模型、GPU 或音频播放，未写 qualification/evidence/route，也未运行会改写 PX-088 evidence 的 `npm test`。除本报告外未修改任务文件。

工作树的大量既有 dirty/untracked 状态早于本轮审查；下述 finding 仅属于 Batch 3 Review 02 的修复面。

## 2. Findings

### P2-01 — `notes` 的 Rust/Ajv/Desktop 字符边界仍不一致

Review 02 指出的“空备注被 schema/UI 接受、被 Rust 拒绝”已经修复，但 implementation report 所称的 `notes` 跨 Rust/Ajv/UI 完全一致仍不成立。

- Rust 对普通备注调用 `validate_safe_text(..., allow_empty=true)`（`crates/application/src/sfx_candidate_review.rs:2418`），但该 helper 通过 `value.chars().any(char::is_control)` 拒绝所有 Unicode control characters（`:2698-2713`），包括 textarea 可正常产生的 TAB、LF、CR，以及 DEL/C1 controls。
- standalone schema 的 `notes` pattern 只排除了部分 C0 controls，明确允许 TAB/LF/CR，且没有排除 U+007F–U+009F（`schemas/sfx/sfx-human-review-submission.v1.schema.json:31`）；embedded schema 使用相同边界（`schemas/sfx/sfx-candidate-review-extension.v1.schema.json:184`）。
- Desktop 使用多行 `<textarea>`，仅设置 `maxLength={1000}`，没有与 Rust 相同的字符过滤（`apps/desktop/src/sfx-review/SfxReviewPanel.tsx:186`）；提交时只做 `notes.trim()`，内部换行仍会进入 wire payload（`:167`）。
- 独立 Ajv stdin probe 将 canonical human submission 的备注分别改为包含 TAB、LF、CR、U+007F 和 U+0085，五项均返回 `true`。同样的值会在 Rust 上命中 `char::is_control` 并返回 `ContractInvalid`。因此一个 schema-valid、Desktop 可输入的多行人工备注仍会在 authoritative service 边界失败。

这是 fail-closed 的跨语言/UX 不一致，没有造成 qualification 绕过，故定为 P2。

最小修复建议：冻结一个精确字符策略。若允许 textarea 的 TAB/LF/CR，则 Rust helper 应仅拒绝 schema 所禁止的集合，并在 Rust/Ajv/UI paired tests 中覆盖；若全部 control 都禁止，则两份 schema 应补齐相同范围，Desktop 应在提交前给出一致的本地校验，而不是让服务端晚失败。至少加入 TAB、LF、CR、DEL、C1 的正反矩阵。

## 3. Review 02 closure matrix

| Review 02 finding | Review 03 result | Independent evidence |
|---|---|---|
| P1-01 exact applicable-check truth table | **Closed** | Rust 在有 metrics 时强制前 12 项均 evaluated，并按 `loopExpected` 精确互斥 tail/loop checks（`crates/application/src/sfx_candidate_review.rs:1708-1749`）；failed assessment 必须投影至少一个 failed check/code（`:1887-1938`）。Ajv 的 evaluated/passed one-shot/loop schemas 与 failed branch 位于 `schemas/sfx/sfx-candidate-review-extension.v1.schema.json:86-119,151-154`，candidate 的 authoritative loop binding 位于 `:212-214`。Injected-QA Rust test 在 `crates/application/src/sfx_candidate_review.rs:3058-3141`，paired Ajv negatives 在 `tests/js/sfx-candidate-review-batch3.test.mjs:166-184`。 |
| P2-01 notes/token/batch parity | **Partially closed; one residual P2** | Empty ordinary notes 现在被 Rust 接受（`crates/application/src/sfx_candidate_review.rs:2418,3143-3149`）；token grammar 已在 standalone/embedded schemas 固定为 `sfx-review-artifact-` + 64 lowercase hex（`schemas/sfx/sfx-blind-review-package.v1.schema.json:22`; `schemas/sfx/sfx-candidate-review-extension.v1.schema.json:222`），与 Rust `validate_token` 一致（`crates/application/src/sfx_candidate_review.rs:2663-2672`）；batch budget 在 schema `:13` 与 Rust constant `:21` 均为 1024。剩余 notes 字符集合差异见 P2-01。 |
| P2-02 actual independent A/B behavior | **Closed** | Component 实际 import 并使用 shared state machine（`apps/desktop/src/sfx-review/SfxReviewPanel.tsx:17,196-229`）；每个 `BlindAudio` 有独立 state，one-shot 无 loop control，load 开始和 catch 都清空 URL/player，因此 binding failure 后无 playable/waveform。State model 在 `apps/desktop/src/sfx-review/waveform.ts:10-36`；behavior test 驱动两个实例的独立 seek/loop、one-shot loop rejection 与 binding rejection（`tests/js/sfx-candidate-review-batch3.test.mjs:230-285`）。 |
| P2-03 RIFF canonical odd padding | **Closed** | Rust decoder 校验 exact RIFF size、chunk bounds、canonical zero pad、完整 traversal/partial header（`crates/infrastructure/src/sfx_technical_qa.rs:592-665`）；Rust mutation test 覆盖 valid traversal、nonzero/missing pad 与 partial header（`crates/infrastructure/tests/sfx_technical_qa.rs:210-257`）。Desktop 同策略位于 `apps/desktop/src/sfx-review/waveform.ts:61-95`；checked-in Node test 覆盖 valid/nonzero pad（`tests/js/sfx-candidate-review-batch3.test.mjs:287-292`），本轮额外只读 probe 也确认 Desktop 拒绝 missing pad 与 partial header。 |

未发现上述修复引入新的 technical pass、blind identity、qualification、route、artifact write、network、model/GPU 或 audio-playback 回归。

## 4. Independent verification

所有命令均从 `D:\WorkWork\Assist\music_and_sound` 执行：

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo check --workspace --locked --offline` | PASS |
| `cargo test -p timbre-application --locked --offline` | PASS: 139 passed, 0 failed |
| `cargo test -p timbre-infrastructure --locked --offline --test sfx_technical_qa` | PASS: 9 passed, 0 failed |
| `cargo test --workspace --locked --offline` | PASS: 317 passed, 1 intentional NVIDIA/real-model E2E ignored, 0 failed |
| `node --test tests/js/sfx-production-contracts-batch0.test.mjs tests/js/sfx-production-entry-batch1.test.mjs tests/js/sfx-provider-adapter-batch2.test.mjs tests/js/sfx-candidate-review-batch3.test.mjs` | PASS: 22 passed, 0 failed |
| independent Ajv notes stdin probe | Confirmed TAB/LF/CR/DEL/C1 are accepted by schema while Rust rejects them |
| independent Desktop RIFF stdin probe | PASS: canonical odd pad traversed; nonzero pad, missing pad and partial header rejected |
| `npm.cmd run check:workspace` | PASS: 2 manifests |
| `npm.cmd run build --workspace apps/desktop` | PASS: 45 modules transformed |
| `git diff --check` | PASS |

`npm test` was intentionally not run. PX-088 evidence was checked read-only and remained exactly:

- `contracts.json`: `6df32733c570f3b8c87f8c899bfb2ee938f01d864806ba5eff3930f8bd896b78`
- `manifest.json`: `e98725679b89417c75dda3f04f3e4c624e04a8ff5844b00302ac9987cfc26dd7`

Implementation report 的 317 Rust passes、22 focused Node passes、45 Desktop modules 与 PX-088 hashes 均可独立复现；其“notes ... identical across Rust/Ajv/UI”声明因 P2-01 不成立。

## 5. Final decision

**FAIL — P0 = 0, P1 = 0, P2 = 1.**

先统一 human notes 的精确字符边界并加入跨语言/UI paired tests，再交由不同 reviewer 复验。在独立报告记录 P0=P1=P2=0 前，不应开始 Batch 4 或 Stage A。
