# SFX Production Platform Batch 3 — Candidate QA and Human Review Implementation Report

- Status: complete; Independent Review 05 PASS (P0=0, P1=0, P2=0)
- Date: 2026-08-15
- Scope: durable candidate review, offline technical QA, blind raw/mastered A/B, human-only review, IPC and Desktop review UI
- Quality claim: software-chain completion only; no provider/category, listening, commercial, qualification, or release approval

## 1. Outcome

Batch 3 closes the production-candidate review chain without changing the existing generation authority:

```text
timbre.generation candidate/job truth
  -> read-only synchronization
  -> offline raw/mastered/audit verification and technical QA
  -> durable timbre.sfx-review extension through ProjectDocument CAS
  -> deterministic blind A/B package with private answer key
  -> explicit human-only append-only revisions
  -> recomputed true-denominator summary
  -> IPC and Desktop review surface
```

Technical pass means only `awaiting_human_review`. Human review records a source-development disposition only. Every public and durable Batch 3 projection fixes `qualificationGranted` to `false`; no code in this batch upgrades a provider route or writes a qualification report.

## 2. Application contracts, state and persistence

`crates/application/src/sfx_candidate_review.rs` owns the strict Batch 3 contracts and service. It adds:

- the versioned `timbre.sfx-review` ProjectDocument extension;
- candidate states for planned, terminal runtime failure/cancellation, technical rejection, awaiting human review and human reviewed;
- exact ordered 15-check technical assessments with canonical fixed-point evidence and hashes;
- authoritative validation of policy, candidate, job result, mastering closure, the exact mandatory/loop/one-shot check applicability truth table and non-finite metrics instead of trusting the injected QA port; a pass requires every applicable check to pass and a failure requires at least one uniquely projected failed check/code;
- deterministic blind raw/mastered A/B packages whose public DTO contains no path, job, provider, model, prompt, seed or answer-key fields;
- opaque artifact tokens bound to package hash, slot, variant and artifact SHA;
- human-only structured submissions, append-only superseding revisions, trusted timestamps, replay idempotency and bounded CAS retry;
- restart-time rebinding of every durable revision to the recomputed current package, slot, candidate and A/B hashes;
- a chained event log with exact sequence, previous hash, canonical event hash, committed count/head, derived event ID, kind-specific fields, and one-to-one batch/review referential closure;
- true-denominator summaries recomputed from records, including runtime failure/cancellation, technical rejection, duplicate, human failure, severe failure and `machine_false_reassurance`;
- qualification permanently false.

`crates/application/src/generation.rs` and `sfx_generation_entry.rs` expose only the bounded private projections needed to join durable candidate records to authoritative jobs. `project_store.rs` adds the reserved-extension validator hook required to reject corrupt or future Batch 3 state during load/CAS. This is the only necessary implementation file outside the task book's suggested application list; it does not create a second store or sidecar.

The 50-way synchronization and human-review tests establish one logical batch/revision under concurrency, replay stability, append-only supersession and restart preservation of the denominator.

## 3. Offline technical QA

`crates/infrastructure/src/sfx_technical_qa.rs` implements the read-only QA and artifact-reader ports. It:

- accepts only the authoritative output root and exact mastered/raw/audit siblings;
- rejects absolute/traversal paths, substitution, symlink/reparse escape and unmanaged files;
- rehashes all three artifacts and verifies the mastering ledger/audit closure;
- strictly decodes RIFF PCM24 at 48 kHz with one or two channels, exact RIFF size, PCM fmt size, byte rate, block alignment, unique fmt/data chunks and complete padded chunk boundaries; odd chunks require one canonical zero pad byte in both Rust and Desktop decoders;
- measures bounded duration, silence, clipping, peak, RMS/loudness, one-shot tail, loop boundary and loop energy;
- rejects exact mastered-SHA duplicates and bounded perceptual duplicates;
- detects non-finite mastering metrics before fixed-point conversion;
- emits every one of the 15 checks as `passed`, `failed` or `not_applicable`; loop checks and one-shot tail checks are mutually intent-dependent;
- never repairs, remasters or writes audio.

The infrastructure suite uses only small programmatically created PCM24 files in isolated temporary directories. It covers valid one-shot and loop cases; rate, width, channel and truncated-RIFF faults; valid odd ancillary traversal, nonzero/missing/truncated padding and partial trailing headers; path/hash tamper; silence, clipping, duration, tail and loop faults; exact/perceptual duplicates; non-finite metrics; and read-only behavior.

## 4. Cross-language schemas and fixtures

New strict Draft 2020-12 contracts are:

- `schemas/sfx/sfx-technical-qa-policy.v1.schema.json` and frozen profile `schemas/sfx/profiles/sfx-technical-qa-policy.v1.json`;
- `schemas/sfx/sfx-candidate-review-extension.v1.schema.json`;
- `schemas/sfx/sfx-blind-review-package.v1.schema.json`;
- `schemas/sfx/sfx-human-review-submission.v1.schema.json`;
- corresponding canonical fixtures under `tests/fixtures/sfx/`.

Rust and Node share canonical policy hash `9c79700e8942642f8685d6af5868faf6165c14ff377c8776d79eb32cf75bc815`. Schemas use `additionalProperties: false`, explicit required nullability, the same lowercase-safe ID and exact package-bound artifact-token grammars as Rust, the same 1024-batch budget, bounded text/arrays, lowercase hashes, safe managed paths, exact ordered and applicable technical checks, unique failed-check/failure-code set projection, optional ordinary notes plus meaningful trimmed `other_described` notes, and cross-field state/review constraints. Human notes reject the complete Unicode `Cc` control category and use the same Unicode-scalar 1000-character boundary in Rust, Ajv and Desktop. The Ajv matrix rejects unknown, missing, null, numeric, casing, future-version, legacy, unsafe-token, blind-leakage, human-identity, control-character, assessment and judgment contradictions.

## 5. IPC, Tauri and Desktop

The IPC/Tauri composition adds six typed commands:

- `list_sfx_review_batches`;
- `get_sfx_review_batch`;
- `sync_sfx_review_batch`;
- `get_sfx_blind_review_package`;
- `get_sfx_review_audio`;
- `submit_sfx_human_review`.

I/O and mutations run on blocking tasks, errors preserve stable typed codes, and startup validates the frozen QA policy plus any existing review extension before exposing commands. Tauri permissions are generated and explicitly included in the default capability.

`apps/desktop/src/sfx-review/` adds the review contracts, IPC client, panel, bounded PCM24 waveform decoder and styles. A public slot exposes only hash-bound `loopExpected`; each independently token/package/SHA-bound A/B payload drives its own waveform, seek slider, native transport and applicable loop toggle through the same tested player state machine used by the component. Binding rejection clears URL and waveform/player state before reporting the error. The panel shows real batch counts and technical failures, requires a real human reviewer ID and five explicit initially-null judgments, supports structured rejection codes and locally validates notes with the same control-character/scalar-count rule as Rust/Ajv, displays revision/stale/conflict/tamper guidance, and never presents a technical or human decision as qualification. The existing provider-native SFX generation form was not migrated; that remains Batch 5.

An in-app browser check at 1280×720 confirmed the SFX page and review panel render with no horizontal overflow or console errors. In the browser-only environment, missing Tauri `invoke` is shown as a fail-closed `IPC_ERROR`; generation and synchronization controls remain disabled. No audio was played and no review was submitted.

## 6. Files changed for Batch 3

Primary implementation and tests:

- `crates/application/src/sfx_candidate_review.rs`;
- minimal exports/projections/extension validation in `crates/application/src/lib.rs`, `generation.rs`, `sfx_generation_entry.rs` and `project_store.rs`;
- `crates/application/tests/sfx_candidate_review_contract.rs` and additions to `sfx_production_entry_contract.rs`;
- `crates/infrastructure/src/sfx_technical_qa.rs`, export in `lib.rs`, and `tests/sfx_technical_qa.rs`;
- Batch 3 command/service wiring in `crates/ipc/src/lib.rs` and `apps/desktop/src-tauri/src/lib.rs`;
- Tauri build, default capability and six generated Batch 3 permission files;
- `apps/desktop/src/sfx-review/contracts.ts`, `ipc.ts`, `SfxReviewPanel.tsx`, `sfx-review.css`, plus minimal `App.tsx` composition;
- five strict schemas/profile, four canonical fixtures and `tests/js/sfx-candidate-review-batch3.test.mjs`;
- `plan/sfx-production-platform/00-development-plan.md` and this report.

The worktree already contained extensive unrelated and prior-batch changes. They were preserved: no reset, checkout, clean, deletion or broad rewrite was used.

## 7. Verification

Final GREEN after the last contract hardening:

- `cargo fmt --all -- --check`;
- `cargo check --workspace --locked --offline`;
- `cargo test --workspace --locked --offline`: 317 passed, 1 intentional NVIDIA/real-model E2E ignored, 0 failed;
- `node --test tests/js/sfx-candidate-review-batch3.test.mjs`: 7 passed;
- Batch 0–3 focused Node suite: 22 passed;
- `npm.cmd test`: 339 passed, 1 environment-only skip, 0 failed;
- `npm.cmd run check:workspace`: 2 manifests passed;
- `npm.cmd run build --workspace apps/desktop`: TypeScript and Vite build passed, 46 modules transformed;
- scoped tracked `git diff --check` and trailing-whitespace scan for new Batch 3 files passed;
- in-app browser DOM, full-page visual and overflow inspection passed.

The full Node run preserved the pre/post byte hashes of the existing ignored PX-088 evidence: `contracts.json` remained `6df32733c570f3b8c87f8c899bfb2ee938f01d864806ba5eff3930f8bd896b78`, and `manifest.json` remained `e98725679b89417c75dda3f04f3e4c624e04a8ff5844b00302ac9987cfc26dd7`.

## 8. Safety and remaining gates

- Network calls: 0.
- Model, worker or GPU invocations: 0.
- Real or long-lived listening audio generated: 0.
- Audio repair/remaster/write by technical QA: 0.
- Project evidence or qualification report writes: 0.
- Provider route or category qualification upgrades: 0.
- AI-simulated human reviews: 0.

Production sound generation remains intentionally unavailable because Batch 2 has no approved release ModelPack manifest, and all seven routes remain `diagnostic_only`. Batch 3 therefore proves the software review chain, not stable audible quality. Stable production output can only be claimed after later Stage A/B runs use real frozen-denominator audio and real human listening.

Independent Review 01 is recorded in `BATCH3-independent-review-01-report.md` with FAIL, P0=0/P1=2/P2=3. Its two P1 findings are repaired by restart package rebinding plus the chained/referential event closure and edit/delete/orphan/wrong-kind tests. Its original three P2 findings were repaired by shared Rust/Ajv semantics and probes, blind token-bound waveform/seek/applicable-loop controls, and strict RIFF validation.

Independent Review 02 is recorded in `BATCH3-independent-review-02-report.md` with FAIL, P0=0/P1=1/P2=3. The remaining technical-pass fail-open path is closed by an exact Rust/Ajv applicability table plus injected-QA and paired negative probes. Notes, token grammar and batch budget are now identical across Rust/Ajv/UI. The component uses the behavior-tested independent player state machine and clears rejected bindings. RIFF odd-padding traversal, nonzero/missing/truncated pad and partial-header mutations are frozen in Rust, with the same zero-pad policy in Desktop.

Independent Review 03 is recorded in `BATCH3-independent-review-03-report.md` with FAIL, P0=0/P1=0/P2=1. Its only residual finding is repaired by freezing notes to reject Unicode `Cc` controls in standalone/embedded Ajv, Rust and the actual Desktop submit gate; paired TAB/LF/CR/DEL/C1 and 1000/1001 Unicode-scalar tests cover the boundary.

Independent Review 04 is recorded in `BATCH3-independent-review-04-report.md` with FAIL, P0=0/P1=0/P2=2. The Desktop `other_described` eight-character gate now calls the same Unicode-scalar counter as its 1000-character gate. Checked-in tests now actually execute 4/8 emoji `other_described` and 1000/1001 emoji ordinary-note cases through Rust, standalone Ajv, embedded Ajv and the Desktop helpers used by the component. The verified Desktop build count is 46 modules.

Independent Review 05 is recorded in `BATCH3-independent-review-05-report.md` with PASS, P0=0/P1=0/P2=0. It independently confirmed the actual Desktop scalar-count gate, 4/8 emoji `other_described`, 1000/1001 emoji ordinary notes, TAB/LF/CR/DEL/C1 rejection, prior Review 02 closures, 317 Rust passes plus one intentional GPU ignore, 22 focused Node passes, 46-module Desktop build, and unchanged PX-088 evidence hashes.

Batch 3 therefore satisfies its software-chain exit rule. This does not grant provider/category quality qualification and does not establish stable audible production output; those claims remain gated by the later real-model and real-human Stage A/B work.
