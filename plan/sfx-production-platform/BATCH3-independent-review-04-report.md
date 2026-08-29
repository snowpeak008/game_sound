# SFX Production Platform Batch 3 Independent Review 04

- Review date: 2026-08-15
- Scope: independent, read-only review of Review 03's sole notes-boundary finding and the previously closed Review 02 regression surface
- Verdict: **FAIL**
- Finding count: **P0 = 0, P1 = 0, P2 = 2**

Review 03 的 ordinary-notes control-character 与 1000-scalar 生产边界已经在 standalone Ajv、embedded Ajv、Rust 和 Desktop helper 中对齐，且 Desktop 实际 submit gate 会本地禁用并提示。但是 `other_described` 的 UI 最短长度仍按 UTF-16 code units 计算，且计划明确要求的 1000/1001 emoji paired regression 并没有在 Node/Ajv/Desktop tests 中真正执行。因此尚不满足全零退出条件。

## 1. Review boundaries

本轮只读复核两份 human-review schema、Rust authoritative validator、Desktop contracts/panel、Batch 3 Rust/Node tests、Review 02/03 报告与 implementation report 对应声明，并抽查 technical-QA applicability、blind player binding、RIFF padding 等已关闭面。未运行网络、模型、GPU、音频播放或 `npm test`，未写 qualification/evidence/route。除本报告外未修改任何任务文件。

工作树的既有 dirty/untracked 状态不属于本轮；findings 均局限于 Batch 3 notes 修复与其声明的回归覆盖。

## 2. Findings

### P2-01 — Desktop `other_described` 最短长度仍按 UTF-16 units，而 Rust/Ajv 按 Unicode scalar values

- Desktop 的 ordinary-notes gate 正确调用 `isSafeHumanNotes`（`apps/desktop/src/sfx-review/SfxReviewPanel.tsx:155-156`），但同一 `consistent` 表达式对 `other_described` 使用 `notes.trim().length >= 8`（`:156`）。JavaScript `.length` 计算 UTF-16 code units。
- Rust 对同一约束使用 `submission.notes.trim().chars().count() < 8`（`crates/application/src/sfx_candidate_review.rs:2454-2463`），计算 Unicode scalar values。
- standalone 与 embedded Ajv 都使用 `minLength: 8`（`schemas/sfx/sfx-human-review-submission.v1.schema.json:54-56`; `schemas/sfx/sfx-candidate-review-extension.v1.schema.json:194-196`），JSON Schema 也按 Unicode code points 计算。

独立 runtime probe 使用 4 个 U+1F941 emoji 作为 `other_described` 备注，得到：

```text
standalone=false embedded=false desktopNotesSafe=true desktopMeaningfulGate=true utf16Length=8 scalarLength=4
```

只要其他人工判断字段完整，Desktop 就会启用提交，但 schema/Rust 会拒绝同一 payload。这是 fail-closed 的跨语言/UI 不一致，故定为 P2。

最小修复建议：让 UI meaningful gate 使用与 helper/Rust/Ajv 相同的 scalar counter，例如 `[...notes.trim()].length >= 8`，并加入 4/8 个 supplementary-code-point 的 paired negative/positive tests。

### P2-02 — 声称的 1000/1001 emoji paired tests 未真正存在

生产实现本身的 1000-scalar 上限是正确的：

- Rust `validate_safe_text` 使用 `value.chars().count()`（`crates/application/src/sfx_candidate_review.rs:2698-2713`）。
- 两份 schema 都使用 `maxLength: 1000` 和完整 `\p{Cc}` 排除（`schemas/sfx/sfx-human-review-submission.v1.schema.json:31`; `schemas/sfx/sfx-candidate-review-extension.v1.schema.json:184`）。
- Desktop `isSafeHumanNotes` 使用 `[...value].length <= 1_000` 和 `/\p{Cc}/u`（`apps/desktop/src/sfx-review/contracts.ts:25-27`），并由实际 submit gate、`aria-invalid`、本地提示和 disabled button 使用（`apps/desktop/src/sfx-review/SfxReviewPanel.tsx:155-156,188-190`）。
- 本轮独立 probe 对 1000/1001 个 U+1F941 emoji 得到 standalone Ajv、embedded Ajv、Desktop helper 一致的 `true/false`。

但 checked-in regression 并非 implementation report 所称的 paired emoji matrix：

- Rust test 确实运行 1000/1001 个 emoji（`crates/application/src/sfx_candidate_review.rs:3157-3161`）。
- Node test 只有一个普通 emoji 正例，没有边界作用；长度负例是 1001 个 BMP 字符“音”（`tests/js/sfx-candidate-review-batch3.test.mjs:131-132`）。BMP 样本的 UTF-16 length 与 scalar length 相同，无法捕获把 helper 错写成 `value.length` 的回归。
- Node test 没有 1000 emoji 正例，也没有把 1000/1001 emoji 送入 standalone/embedded Ajv validators。implementation report 在 `plan/sfx-production-platform/BATCH3-candidate-qa-human-review-implementation-report.md:139` 所称的“paired ... 1000/1001 Unicode-scalar tests”因而不成立。

这是明确退出检查所要求的跨语言 regression gap，定为 P2。最小修复建议：在实际 Batch 3 Node suite 中用 escaped supplementary code point 构造 1000/1001 emoji，并对 standalone Ajv、embedded Ajv 和 `isSafeHumanNotes` 逐一断言 true/false；同时更新不准确的 implementation report/build count（当前独立 Desktop build 为 46 modules，而报告 `:117` 仍写 45）。

## 3. Confirmed closure and no-regression matrix

| Boundary | Result | Evidence |
|---|---|---|
| Unicode Cc ordinary-notes boundary | Closed | standalone/embedded schema 均为 `^[^\\p{Cc}]*$`；Rust 为 `char::is_control`；Desktop helper 为 `/\p{Cc}/u`。Checked-in TAB/LF/CR/DEL/C1 tests 位于 `tests/js/sfx-candidate-review-batch3.test.mjs:125-151` 和 `crates/application/src/sfx_candidate_review.rs:3148-3156`，本轮 focused suites 均真实通过。 |
| Desktop actual local gate | Closed except P2-01 | `isSafeHumanNotes` 参与 `consistent`，unsafe 时 textarea `aria-invalid`、显示具体提示且 submit button disabled（`apps/desktop/src/sfx-review/SfxReviewPanel.tsx:155-156,188-190`）。 |
| Technical-QA exact applicability/failure truth table | No regression found | Rust injected-QA/applicability test and paired Ajv negatives remain passing。 |
| Token grammar / 1024 batch budget | No regression found | Rust/Ajv exact token and batch budgets remain aligned。 |
| Independent A/B player and rejected binding | No regression found | Shared state machine remains used by actual component; focused behavior test passes。 |
| RIFF canonical odd padding | No regression found | Rust/Desktop zero-pad policy and mutation coverage remain present; focused technical-QA tests pass。 |

## 4. Independent verification

All commands ran from `D:\WorkWork\Assist\music_and_sound`:

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo check --workspace --locked --offline` | PASS |
| `cargo test -p timbre-application --locked --offline` | PASS: 139 passed, 0 failed |
| `cargo test -p timbre-infrastructure --locked --offline --test sfx_technical_qa` | PASS: 9 passed, 0 failed |
| `cargo test --workspace --locked --offline` | PASS: 317 passed, 1 intentional NVIDIA/real-model E2E ignored, 0 failed |
| `node --test tests/js/sfx-candidate-review-batch3.test.mjs` | PASS: 7 passed, 0 failed |
| Batch 0-3 focused Node command | PASS: 22 passed, 0 failed |
| Independent 1000/1001 emoji Ajv/Desktop stdin probe | Production boundary PASS; confirmed checked-in paired coverage is absent |
| Independent four-emoji `other_described` probe | Confirmed Desktop true versus standalone/embedded Ajv false |
| `npm.cmd run check:workspace` | PASS: 2 manifests |
| `npm.cmd run build --workspace apps/desktop` | PASS: 46 modules transformed |
| `git diff --check` | PASS |

`npm test` was intentionally not run. Read-only PX-088 hashes remained exactly:

- `contracts.json`: `6df32733c570f3b8c87f8c899bfb2ee938f01d864806ba5eff3930f8bd896b78`
- `manifest.json`: `e98725679b89417c75dda3f04f3e4c624e04a8ff5844b00302ac9987cfc26dd7`

## 5. Final decision

**FAIL — P0 = 0, P1 = 0, P2 = 2.**

先统一 Desktop `other_described` scalar-count gate，补齐真正的 1000/1001 emoji standalone/embedded/Desktop paired tests，并更正实施报告计数与覆盖声明，再交由不同 reviewer 复验。全零独立报告之前不得开始 Batch 4 或 Stage A。
