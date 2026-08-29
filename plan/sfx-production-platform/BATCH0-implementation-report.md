# SFX Production Platform Batch 0 Implementation Report

- Date: 2026-08-14
- Status: implementation complete, no model/category quality approval
- Scope: provider-neutral SFX contracts and offline validation only

## Outcome

Batch 0 establishes a strict software-owned boundary for SFX production before any provider invocation:

```text
SfxProductionIntentV1
  -> SfxProviderCapabilityV1
  -> SfxPromptPlanV1
  -> SfxQualificationReportV1
```

The public intent cannot carry `prompt`, `negative_prompt`, `seed`, `steps`, `cfg`, sampler, model path or checkpoint. Runtime controls are owned by a verified provider profile. Category readiness is route-scoped and a diagnostic-only capability cannot submit production work.

## Implemented files

- `schemas/sfx/sfx-production-intent.v1.schema.json`
- `schemas/sfx/sfx-provider-capability.v1.schema.json`
- `schemas/sfx/sfx-prompt-plan.v1.schema.json`
- `schemas/sfx/sfx-qualification-report.v1.schema.json`
- `tools/sfx/sfx-production-contract.mjs`
- `crates/application/src/sfx_production.rs`
- `tests/fixtures/sfx/sfx-production-intent.valid.v1.json`
- `tests/js/sfx-production-contracts-batch0.test.mjs`
- `plan/sfx-production-platform/00-development-plan.md`

`crates/application/src/lib.rs` exports the new Rust contract. The existing SFX generation path is unchanged in this batch.

## Frozen behavior

1. Seven category routes are independent: UI, action, skill, weapon, impact, foley and ambience.
2. Prompt strategies are `official_caption_short`, `structured_physical_event` and `isolated_layer`.
3. Stable Audio 3 post-trained `negative_prompt=unsupported_no_effect` produces `text=null`; source constraints remain attached to review evidence and are not falsely reported as runtime controls.
4. Diagnostic runs are exactly 2 scenarios × 2 strategies × 3 shared seeds = 12 trials.
5. Category qualification is exactly 8 scenarios × 1 strategy × 4 shared seeds = 32 trials.
6. Qualification requires at least 24/32 human source-development passes, at least 2/4 per scenario and zero severe failures.
7. Runtime failures remain in the denominator. Seed extension is forbidden.
8. Raw and mastered artifact paths are distinct and paired for every generated trial.
9. Machine false reassurance is counted when technical QA passes a human-rejected item.
10. Reports cannot auto-approve; summary, status, seed cells and thresholds are semantically recomputed.

## Validation evidence

- `cargo fmt --all -- --check`: PASS
- `cargo check --workspace --locked --offline`: PASS
- `cargo test -p timbre-application sfx_production --locked --offline`: 3 passed
- `node --test tests/js/sfx-production-contracts-batch0.test.mjs`: 8 passed
- `cargo test --workspace --locked --offline`: PASS; the existing real SA3 GPU E2E remains ignored because it requires an idle NVIDIA GPU and the read-only local runtime
- `npm.cmd run check:workspace`: PASS
- `npm.cmd test`: 326 total, 325 passed, 1 existing Windows symlink-environment skip, 0 failed
- scoped `git diff --check`: PASS

No network request, model inference, worker launch, audio generation, audio rewrite, ModelPack mutation or approval-state change occurred.

## Explicit remaining gap

The current production `SfxGenerationParams`, Desktop form and legacy SFX command still expose direct prompt/provider controls and still name Stable Audio 3 as the fixed engine. Batch 0 does not disguise that gap. Batch 1 must introduce the unique `SfxProductionEntryService`, persist the validated intent/provider/category/candidate plan before dispatch and then remove the public direct-control route after migration.

