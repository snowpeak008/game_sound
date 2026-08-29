# SFX Production Platform Batch 3 Independent Review 01

- Review date: 2026-08-15
- Reviewer role: independent reviewer, different from the implementation agent
- Scope: Batch 3 candidate QA / blind package / human review / persistence / IPC / Tauri / Desktop implementation and tests
- Verdict: **FAIL**
- Finding count: **P0 = 0, P1 = 2, P2 = 3**

Batch 3 does not satisfy the exit rule in `BATCH3-candidate-qa-human-review-development-plan.md:478-495`, which permits PASS only when P0/P1/P2 are all zero. Batch 4 and Stage A must not start from this state.

## 1. Review method and boundaries

I read the repository rules (`AGENTS.md`, `AI_README.md`, `knowledge/ai_memory/INDEX.md`), the complete Batch 3 development plan and implementation report, and the Batch 3 scoped contracts, profiles, fixtures, Rust application/infrastructure/IPC/Tauri code, Desktop review code, and tests. I did not trust the implementation report as evidence of correctness.

The review was offline. I made no network request, did not run a model, worker, GPU or real-audio E2E, did not listen to audio, did not write qualification/listening evidence, did not change provider routes, and did not modify implementation, tests, schemas, profiles, fixtures, plans, memory, or the implementation report. The only source-tree file created by this review is this report.

The worktree was already extensively dirty across prior work and prior batches. This review did not reset, delete, clean, or attribute those pre-existing changes to Batch 3. All findings below are in Batch 3 scoped code rather than pre-existing unrelated deletions/changes.

## 2. Findings

### P1-01 — Restart validation does not re-bind durable human reviews to the current blind package

The online submit path correctly calls `validate_submission_package_binding` at `crates/application/src/sfx_candidate_review.rs:934-941`. That function verifies package id/hash, slot id, candidate fingerprint, and A/B artifact hashes at `crates/application/src/sfx_candidate_review.rs:2336-2372`.

The durable/startup path does not make the same check:

- `validate_batch` validates candidates, recomputes the summary, and recomputes the blind package at `crates/application/src/sfx_candidate_review.rs:1380-1447`.
- `validate_candidate` validates each stored review's human fields, revision/parent chain, local submission hash, review hash, and derived pass bit at `crates/application/src/sfx_candidate_review.rs:1558-1579`.
- Neither path calls `validate_submission_package_binding`, and `validate_candidate` has no package argument.

Consequently, a forged durable review can substitute `packageId`, `packageSha256`, `slotId`, `variantASha256`, or `variantBSha256`, recompute the submission/revision/current/summary hashes, and still pass startup validation while the independently recomputed blind package remains unchanged. This violates the explicit stale/substitution/hash-tamper rejection requirements at plan lines 228, 371 and 382, and the forged-extension restart requirement at line 392. The existing 50-way/restart tests validate denominator persistence but do not tamper these stored review binding fields.

Minimum fix: after recomputing the private package in `validate_batch`, validate every stored review against that exact package (including slot/candidate/A/B identity), then add restart tamper cases for every bound field with canonical dependent hashes recomputed.

### P1-02 — The claimed append-only review event log has no durable semantic or hash closure

`append_event` derives `eventId` from kind/request/candidate/review/time at `crates/application/src/sfx_candidate_review.rs:2403-2437`. On load, however, `validate_extension` only checks safe ids/timestamp, uniqueness of event ids, and optional SHA syntax at `crates/application/src/sfx_candidate_review.rs:1358-1376`.

It does not:

- recompute and verify the derived `eventId`;
- enforce kind-specific nullability (`batch_synchronized` versus `human_review_appended`);
- require the request, candidate fingerprint, or review SHA to resolve to a durable batch/revision;
- require one human-review event per appended review revision; or
- detect removal of previously committed events.

Thus an event can be edited, replaced with a syntactically valid unrelated event, or deleted without changing any batch/review/summary field, and startup still accepts the extension. That contradicts `events: append-only bounded log` at plan line 107 and `corrupt/future/forged extension` startup fail-closed at line 392. It also makes the implementation report's append-only/restart claim stronger than the implemented validator.

Minimum fix: give the event log a durable chain/root or equivalent committed head, recompute event ids, enforce kind-specific fields and referential integrity, and validate a one-to-one relation between human review revisions and append events. Add edit/delete/orphan/wrong-kind restart tests.

### P2-01 — Ajv schemas and the Rust authority accept different Batch 3 payload languages

There are multiple independent parity gaps despite the plan requiring the Ajv tamper matrix and Rust validator to cover the same contradictions (`BATCH3-candidate-qa-human-review-development-plan.md:312-324`):

1. All three public/review schemas allow uppercase identifiers and `:` through `^[A-Za-z0-9][A-Za-z0-9._:-]*$` (`schemas/sfx/sfx-candidate-review-extension.v1.schema.json:20`, `schemas/sfx/sfx-blind-review-package.v1.schema.json:21`, `schemas/sfx/sfx-human-review-submission.v1.schema.json:60`). Rust accepts only lowercase ASCII/digits plus `.`, `_`, `-` at `crates/application/src/sfx_candidate_review.rs:2450-2471`.
2. The assessment schema constrains check order and individual failed/non-failed nullability, but does not require `failureCodes` to be the ordered projection of failed checks and does not prevent `passed: true` with a failed check (`schemas/sfx/sfx-candidate-review-extension.v1.schema.json:74-112`). Rust explicitly rejects both contradictions at `crates/application/src/sfx_candidate_review.rs:1730-1810`.
3. The human submission schema accepts eight whitespace characters for `other_described` (`schemas/sfx/sfx-human-review-submission.v1.schema.json:55-56`), while Rust trims and requires eight meaningful characters at `crates/application/src/sfx_candidate_review.rs:2313-2323`.

Independent runtime Ajv probes confirmed both primary mismatches:

- canonical human fixture with `reviewerId = "Reviewer:01"`: `uppercaseColonIdAccepted=true`;
- a 15-check assessment with `passed=true`, empty `failureCodes`, but `artifact_closure` marked failed with `format_invalid`: `accepted=true`.

The shipped Node “casing” test only mutates a SHA and does not exercise identifier casing/colon, whitespace-only notes, or check/failure/pass projection (`tests/js/sfx-candidate-review-batch3.test.mjs:41-62,109-140`).

Minimum fix: freeze one shared identifier grammar, encode the complete check/failure/pass relation in schema (or use an independently executed semantic validator), align meaningful-note behavior, and add paired positive/negative Rust and Ajv cases.

### P2-02 — Desktop omits the required waveform and applicable loop controls

The plan requires “A/B 双播放器、波形、独立 seek/loop（适用时）” at `BATCH3-candidate-qa-human-review-development-plan.md:264`. The Batch 3 player loads a token-bound blob and then renders only the browser-native `<audio controls>` element at `apps/desktop/src/sfx-review/SfxReviewPanel.tsx:195-208`.

The Batch 3 review component has no waveform projection/rendering and no loop/applicability state or control. The new public slot/DTO likewise carries no loop applicability. The existing non-review preview waveform/loop code in `App.tsx` is job-id based and is not wired into the blind token boundary. Native audio controls provide playback/seek, but not the specified review waveform or applicable loop control.

Minimum fix: add token/package-bound waveform retrieval, expose only non-sensitive loop applicability, and implement independent waveform seek and loop controls for A and B. Add behavioral component/IPC tests rather than source-regex-only checks.

### P2-03 — The “strict RIFF PCM24” decoder ignores contradictory RIFF/fmt header fields

`decode_pcm24_wav` at `crates/infrastructure/src/sfx_technical_qa.rs:592-674` verifies the outer magic, chunk bounds, PCM format tag, width, channel count, and data alignment. It never validates:

- the RIFF declared file size at bytes 4–7;
- `byteRate` or `blockAlign` in the `fmt ` chunk;
- consistency between those values, sample rate, channel count, and width; or
- duplicate `fmt ` / `data` chunks (later chunks silently replace earlier ones).

Therefore structurally contradictory WAV headers can receive a passing `format` check. The fault tests cover wrong rate/width/channels and a 30-byte truncation, but not these internally inconsistent headers (`crates/infrastructure/tests/sfx_technical_qa.rs:112-171`). This falls short of the frozen strict RIFF PCM24 format boundary and format-fault regression required by plan lines 173 and 345-352.

Minimum fix: validate RIFF size, exact/compatible PCM fmt length, byte rate, block alignment, unique required chunks, and final padded chunk boundary; add one mutation test per field and duplicate chunk case.

## 3. Independently verified behavior

The following important claims were confirmed and are not findings:

- The state model retains the complete 2–8 denominator and recomputes summary fields from candidate/review records.
- The infrastructure adapter emits exactly 15 ordered checks and distinguishes one-shot tail from loop boundary/energy applicability.
- Exact and perceptual duplicate checks, non-finite mastering metrics, managed path/hash/audit closure, and read-only technical QA behavior have focused coverage.
- Public blind projections omit provider/model/prompt/seed/index/job/path/private answer-key data.
- Playback artifact tokens are checked against the supplied current package and artifact SHA before the verified reader returns bytes.
- Online human submission is explicit `human`, initially non-defaulted in Desktop, append-revision CAS is atomic, and concurrent same-review submission is idempotent.
- Public, candidate, summary, and Desktop contracts keep `qualificationGranted=false`; no Batch 3 route/final-release upgrade was found.
- Tauri startup wires the review service, performs startup validation, and registers the six Batch 3 commands. Blocking operations use `spawn_blocking`.

These confirmed pieces do not close P1-01/P1-02 or the P2 contract/UI/format gaps.

## 4. Commands and results

All commands were run from `D:\WorkWork\Assist\music_and_sound` without network access:

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo check --workspace --locked --offline` | PASS |
| `cargo test -p timbre-application --locked --offline` | PASS: 136 passed, 0 failed |
| `cargo test -p timbre-infrastructure --locked --offline` | PASS: 130 passed, 1 intentional GPU/real-model E2E ignored |
| `cargo test -p timbre-ipc --locked --offline` | PASS: 12 passed, 0 failed; note that these unit tests contain no Batch 3 command-specific runtime case |
| `cargo test --workspace --locked --offline` | PASS: 312 passed, 1 intentional GPU/real-model E2E ignored, 0 failed |
| `node --test tests/js/sfx-production-contracts-batch0.test.mjs tests/js/sfx-production-entry-batch1.test.mjs tests/js/sfx-provider-adapter-batch2.test.mjs tests/js/sfx-candidate-review-batch3.test.mjs` | PASS: 21 passed, including Batch 3's 6 tests |
| independent Ajv stdin probes for identifier and assessment contradictions | Confirmed both schema/Rust mismatches described in P2-01 |
| `npm.cmd run check:workspace` | PASS: 2 manifests |
| `npm.cmd run build --workspace apps/desktop` | PASS: TypeScript/Vite, 44 modules transformed |
| `git diff --check` | PASS |
| `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | Not runnable: installed `cargo-clippy.exe` is not applicable to pinned toolchain `1.96.1-x86_64-pc-windows-msvc`; no component was downloaded |

I did not run `npm.cmd test` because that suite rewrites existing ignored PX-088 evidence and this independent review was explicitly limited to writing only this report. The current evidence hashes were read without modification and exactly match the implementation report:

- `.project-evidence/tests/PX-088-music-quality-contracts/contracts.json`: `6df32733c570f3b8c87f8c899bfb2ee938f01d864806ba5eff3930f8bd896b78`
- `.project-evidence/tests/PX-088-music-quality-contracts/manifest.json`: `e98725679b89417c75dda3f04f3e4c624e04a8ff5844b00302ac9987cfc26dd7`

The implementation report's Rust workspace count, focused Batch 3 Node count, Desktop build count, and current PX-088 hashes are reproducible. Its stronger claims about durable review/event restart closure, Ajv/Rust strict equivalence, and complete Desktop blind controls are not supported by the implementation.

## 5. Final decision

**FAIL — P0 = 0, P1 = 2, P2 = 3.**

Fix and regress the five findings, then hand the result to a different reviewer for a new independent review. Do not start Batch 4 or Stage A before an independent report records P0=P1=P2=0.
