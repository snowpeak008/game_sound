# SFX Production Platform Batch 3 Independent Review 02

- Review date: 2026-08-15
- Scope: independent, read-only re-review of all five Review 01 findings and their regression surface
- Verdict: **FAIL**
- Finding count: **P0 = 0, P1 = 1, P2 = 3**

Review 01's durable review rebinding, event closure, Desktop implementation, and core RIFF header fixes are materially present. However, the technical-pass truth relation remains fail-open for `not_applicable`, several Rust/Ajv/wire semantics still diverge, and two explicitly required behavioral/mutation test boundaries are absent. Batch 3 therefore still fails the all-zero exit rule and must not start Batch 4 or Stage A.

## 1. Review boundaries

I re-read Review 01, the updated implementation report, all changed Batch 3 application/infrastructure/schema/Desktop code involved in the five fixes, and the corresponding Rust and Node tests. The work was offline and read-only except for this report. I did not run a model, worker, GPU, audio playback, network operation, or `npm test`; I did not modify evidence, implementation, tests, schemas, profiles, fixtures, plans, the implementation report, or Review 01.

The existing dirty tree remains pre-existing/prior-batch state. Findings below are confined to the Batch 3 repair surface.

## 2. Findings

### P1-01 — A technical assessment can pass while a mandatory check is `not_applicable`

The repaired failed-check/failure-code set projection is not yet a complete technical-pass truth relation.

- `validate_assessment_identity` derives pass from “no failed codes + metrics + closure” at `crates/application/src/sfx_candidate_review.rs:1844-1920`.
- `validate_check_applicability` only constrains the three tail/loop positions at `crates/application/src/sfx_candidate_review.rs:1707-1733`.
- It never requires the twelve always-applicable checks (`artifact_closure` through `duplicate`) to be `passed` for a technical pass.
- The Ajv pass branch similarly forbids only `failed`; it permits `not_applicable` for any check (`schemas/sfx/sfx-candidate-review-extension.v1.schema.json:115-117`).

An independent Ajv runtime probe changed only the canonical assessment's `format` status from `passed` to `not_applicable` while retaining `passed=true`, empty `failureCodes`, metrics and artifact closure. Ajv returned:

```text
{"passedWithFormatNotApplicable":true,"errors":null}
```

The Rust validator reaches the same result: the observed failure set stays empty, metrics/closure exist, and `format` is outside the three positions checked by `validate_check_applicability`. A faulty or incomplete injected QA adapter can therefore omit a mandatory check and still cause `awaiting_human_review`, contrary to the plan's rule that unimplemented checks must not masquerade as pass (`BATCH3-candidate-qa-human-review-development-plan.md:195`) and the Batch 3 exit condition that technical QA be fail-closed (`:484`).

There is a second Rust/Ajv passed-relation mismatch in the opposite direction: Rust accepts `passed=false` with no failed check/failure code when metrics or closure is absent, because the right-hand expression at lines 1910-1914 is false; Ajv requires at least one failed check and one failure code. The shipped tests cover pass-with-`failed` and mismatched codes, but neither pass-with-`not_applicable` nor Rust fail-without-failure (`tests/js/sfx-candidate-review-batch3.test.mjs:151-162`).

Minimum fix: define the exact applicable check set from `loopExpected`; require every applicable check to be `passed` for pass, allow `not_applicable` only for the mutually exclusive tail/loop branch, and require at least one unique failed check/code for failure. Enforce the same truth table in Rust and Ajv, with a fake-QA application test and paired cross-language cases.

### P2-01 — Rust/Ajv/wire strictness still diverges for notes, artifact tokens, and extension budget

The lowercase ID and `other_described` endpoint-trimming repairs are present, but the implementation report's broader “shared Rust/Ajv semantics” claim is still false:

1. The standalone and embedded human schemas allow `notes=""` for an otherwise passing review (`schemas/sfx/sfx-human-review-submission.v1.schema.json:30-31,55-56`; `schemas/sfx/sfx-candidate-review-extension.v1.schema.json:148-160`). Desktop also treats that path as complete and submits `notes.trim()` without requiring a note (`apps/desktop/src/sfx-review/SfxReviewPanel.tsx:154,167`). Rust rejects every empty/whitespace note before the conditional `other_described` rule through `validate_safe_text(..., allow_empty=false)` at `crates/application/src/sfx_candidate_review.rs:2399`. Independent Ajv output: `{"emptyPassingNotesAccepted":true,"errors":null}`. Thus a normal UI-valid passing review with no optional note fails at the authoritative service.
2. Both blind-package token schemas accept any 16–128 character `[A-Za-z0-9._-]+` value (`schemas/sfx/sfx-blind-review-package.v1.schema.json:22`; `schemas/sfx/sfx-candidate-review-extension.v1.schema.json:184`), while Rust accepts only `sfx-review-artifact-` followed by one lowercase SHA-256 at `crates/application/src/sfx_candidate_review.rs:2644-2653`. Ajv accepted the substituted token `AAAAAAAAAAAAAAAA`: `{"arbitraryTokenAccepted":true,"errors":null}`. This contradicts the implementation report's “unsafe-token” rejection claim.
3. Ajv caps extension batches at 1024 (`schemas/sfx/sfx-candidate-review-extension.v1.schema.json:12-16`); Rust permits 4096 at `crates/application/src/sfx_candidate_review.rs:1352`. The two validators therefore still accept different bounded domains.

Minimum fix: choose and freeze one notes policy (optional except meaningful `other_described`, or required everywhere) and apply it in Desktop/schema/Rust; use the exact opaque-token grammar in both schemas; use one batch limit in both authorities. Add direct paired tests for all three boundaries.

### P2-02 — The claimed independent A/B Desktop behavior test is still a helper/source test

The implementation itself now has per-`BlindAudio` local seek and loop state, renders a waveform, and gates the loop toggle with `loopExpected` (`apps/desktop/src/sfx-review/SfxReviewPanel.tsx:195-238`). `loopExpected` also participates in the public slot and blind package identity/hash (`crates/application/src/sfx_candidate_review.rs:2003-2021,2080-2165`). Those parts close the original missing-feature defect.

The new test does not exercise that UI behavior. `tests/js/sfx-candidate-review-batch3.test.mjs:185-203` uses regex assertions on source. The test at lines 207-238 calls the pure decoder/binding helper once and checks scalar clamp results; it never renders two A/B players, changes A seek/loop state, or proves B is unchanged. It also does not behaviorally prove that non-loop slots hide/disable looping or that a rejected binding cannot create a playable URL/waveform.

This does not meet the Review 02 requirement for token-bound waveform plus independent seek/applicable-loop **behavior tests**, even though the current component structure appears directionally correct.

Minimum fix: mount the review component (or extract an explicit two-player state model) and drive load/seek/loop events for A and B. Assert per-player independence, loop control absence for one-shots, and zero playable/waveform state after token/SHA/MIME rejection.

### P2-03 — The RIFF padding branch has no mutation coverage and does not validate pad bytes

The decoder now validates declared RIFF size, exact PCM fmt size, byte rate, block alignment, unique `fmt `/`data` chunks, and complete chunk boundaries at `crates/infrastructure/src/sfx_technical_qa.rs:592-705`. The six new mutations cover RIFF size, fmt size, byte rate, block align, duplicate fmt and duplicate data (`crates/infrastructure/tests/sfx_technical_qa.rs:174-215`). These close most of Review 01's P2-03.

None of the six mutations creates an odd-sized chunk. Therefore the padding path at `crates/infrastructure/src/sfx_technical_qa.rs:653-657` is never exercised: missing pad, truncated pad, trailing partial header, and padded-chunk traversal are absent. The decoder also skips the pad byte without validating its canonical value. This falls short of the explicit Review 02 instruction to verify strict padding **and mutation tests**, and the implementation report's claim that complete padded boundaries are covered by the six cases.

Minimum fix: add a valid odd-sized ancillary chunk with canonical padding, then mutate/remove/truncate its pad and add a partial trailing header; define whether nonzero pad is accepted or rejected and freeze that choice in Rust plus the Desktop PCM24 decoder.

## 3. Review 01 closure matrix

| Review 01 finding | Review 02 result | Evidence |
|---|---|---|
| P1-01 durable review/package rebinding | Closed | `validate_batch` rebinds every stored revision to the recomputed package at `crates/application/src/sfx_candidate_review.rs:1532-1554`; rehashed package/slot/A/B substitutions are tested at `:3450-3480`; candidate fingerprint is also checked by `validate_submission_package_binding` at `:2459-2494`. |
| P1-02 event closure | Closed for the requested structural/referential cases | sequence/previous/id/hash/count/head and references are validated at `:1369-1473`; event construction is at `:2526-2588`; edit/delete/orphan/wrong-kind/forged-id tests are at `:3483-3516`. |
| P2-01 Rust/Ajv parity | **Not closed** | Lowercase IDs and trimmed `other_described` were repaired, but P1-01 and P2-01 above remain. |
| P2-02 waveform/loop | Feature present; **behavioral regression requirement not closed** | See P2-02. |
| P2-03 strict WAV | Core fields present; **padding mutation requirement not closed** | See P2-03. |

No new qualification, provider-route, private answer-key, job/path, model/prompt/seed, network, or audio-write regression was found in the repaired surface.

## 4. Independent verification

All commands ran from `D:\WorkWork\Assist\music_and_sound` in locked/offline mode where applicable:

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo check --workspace --locked --offline` | PASS |
| `cargo test -p timbre-application --locked --offline` | PASS: 138 passed, 0 failed |
| `cargo test -p timbre-infrastructure --locked --offline` | PASS: 131 passed, 1 intentional NVIDIA/real-model E2E ignored |
| `cargo test -p timbre-ipc --locked --offline` | PASS: 12 passed, 0 failed |
| `cargo test --workspace --locked --offline` | PASS: 315 passed, 1 intentional NVIDIA/real-model E2E ignored, 0 failed |
| `node --test tests/js/sfx-production-contracts-batch0.test.mjs tests/js/sfx-production-entry-batch1.test.mjs tests/js/sfx-provider-adapter-batch2.test.mjs tests/js/sfx-candidate-review-batch3.test.mjs` | PASS: 22 passed, 0 failed |
| independent Ajv stdin probes | Confirmed pass-with-mandatory-NA acceptance, empty-note acceptance, failed-without-failure rejection, and arbitrary-token acceptance |
| `npm.cmd run check:workspace` | PASS: 2 manifests |
| `npm.cmd run build --workspace apps/desktop` | PASS: 45 modules transformed |
| `git diff --check` | PASS |

`npm.cmd test` was not run because it rewrites ignored PX-088 evidence and this review was limited to writing only this report. Read-only SHA-256 checks remained exactly:

- `contracts.json`: `6df32733c570f3b8c87f8c899bfb2ee938f01d864806ba5eff3930f8bd896b78`
- `manifest.json`: `e98725679b89417c75dda3f04f3e4c624e04a8ff5844b00302ac9987cfc26dd7`

The implementer's Rust/Node/build counts and current PX-088 hashes are independently reproducible. Passing current tests does not cover the four findings above.

## 5. Final decision

**FAIL — P0 = 0, P1 = 1, P2 = 3.**

Repair and regress the remaining assessment truth relation, contract/wire mismatches, Desktop two-player behavior coverage, and RIFF padding coverage. Then hand the result to a different reviewer for another independent review. Do not start Batch 4 or Stage A before an independent report records P0=P1=P2=0.
