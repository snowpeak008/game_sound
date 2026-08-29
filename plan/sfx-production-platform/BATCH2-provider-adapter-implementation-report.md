# SFX Production Platform Batch 2 — Provider Adapter Implementation Report

- Status: complete; review 01/02 findings repaired; independent review 03 PASS with P0=0/P1=0/P2=0
- Date: 2026-08-15
- Scope: Stable Audio 3 Small-SFX local-offline planning adapter only
- Quality claim: software-contract completion only; no provider/category, listening, commercial, or release approval

## 1. Outcome

Batch 2 adds `StableAudio3SfxPlanningAdapter` as the first infrastructure implementation of the existing `SfxProviderPlanningPort`.

Each planning call now performs this read-only sequence:

```text
validated SfxProductionIntentV1
  -> re-resolve SoundEffects ModelPack
  -> require external verified ModelPack source
  -> keep model artifact SHA distinct from approved manifest SHA
  -> fail closed because no release ModelPack manifest is approved yet
  -> decode and canonical-hash frozen provider profile
  -> project path-free diagnostic-only capability
  -> compile bounded deterministic PromptPlans and runtime settings
```

The adapter does not create jobs, persist a ledger, launch a worker, generate audio, access the network, invoke a subprocess, or grant qualification authority. The production constructor embeds the checked-in strict profile; test-only qualified capabilities remain outside this adapter.

## 2. ModelPack and profile closure

- Provider ID: `sfx.candidate.stable_audio_3_small_sfx`.
- ModelPack ID: `stable-audio-3-small-sfx`.
- Required external pack revision: `ae12755283df9d62ca39a9b050a39a0b607b8c20`.
- Known model artifact SHA-256: `ed9cf1b6172f1a8c2921a9560c21109ff3239524563ced9dce6dcdef41e2f515`.
- Approved release ModelPack manifest SHA-256: none (`null`), intentionally fail-closed until a real release manifest is approved.
- Runtime/code revision: `9ae61a0ae72fb22c80caf00378c61882fff25921`.
- Canonical provider profile SHA-256 shared by Rust and Node: `04e5e1a89c40d304ec65b37548d81e38c57a1cccf624c92f71073325dae354f2`.

`ModelRuntimeResolver::resolve_sound_effects()` remains the live inspection authority and is called on every plan. The adapter rejects missing/invalid/incompatible/I/O resolution, `SourceDevelopmentLegacy`, wrong capability, wrong pack ID, wrong revision, missing/malformed closure hash, and any manifest not explicitly approved by the profile. The production profile has no approved release manifest, so it currently returns `SFX_PROVIDER_UNAVAILABLE` after inspection instead of inventing a pin. A test-only tiny external ModelPack passes the real trust catalog, manifest signature, runtime binding and payload hash inspector, then binds its actual manifest SHA and distinct model artifact SHA into the adapter; tampering its model payload is rejected on the next plan. Resolver paths are never projected or copied into application DTOs or errors.

The profile fixes FP16, CUDA, batch 1, chunked decode, 8 steps, CFG milli 1000, network disabled, no fallback, approximate duration, internal-only deterministic seed, and unsupported/no-effect negative prompt. The existing historical `sfx-provider-profile.v1.schema.json` was not repurposed; Batch 2 adds a clearly named planning-profile schema.

## 3. Prompt and candidate planning

- Full-event requests alternate a frozen `official_caption_short` / `structured_physical_event` schedule.
- An `isolated_layer` request must already be valid with exactly one explicit role and uses only the isolated-layer compiler; the text states that the result is not a finished effect.
- Source, action/object, material/energy, onset/body/tail, perspective, space, timbre, recognition cues, duration, loop state, speech/music policy and layer roles are retained either in positive segments or explicit capability translations. Short, structured and isolated-layer worker-facing captions all contain perspective and space plus explicit bounded-non-loop or continuous-seamless-loop semantics.
- Forbidden-artifact constraints remain bound through the durable intent/hash and `source_constraints_preserved_in_review=true`; they are not fabricated as an effective negative prompt.
- Every negative plan is `omitted_unsupported_no_effect` with `text=null`; the legacy application projection remains an empty string. In addition to the static source guard, a Python AST runtime spy executes the worker's actual `wrapper.generate(...)` call expression and observes `negative_prompt is None` without importing a model, GPU or audio stack.
- Seeds are derived from policy version, intent hash, capability hash, candidate index, and a bounded deterministic collision counter. Counts 2–8 produce non-zero unique seeds within `1..=2147483647`.
- Runtime settings are always steps 8 and CFG milli 1000. They are trusted provider output, never public request fields.

All seven category routes are emitted exactly once as `diagnostic_only`, with both qualification fields `null`. When the real adapter is composed with `SfxProductionEntryService`, the application returns `SFX_PROVIDER_ROUTE_UNQUALIFIED` before any candidate ledger checkpoint or engine call.

## 4. Files changed

- `crates/infrastructure/src/sfx_provider_adapter.rs`: strict profile, ModelPack closure admission, capability projection, Prompt compilers, translations, seed schedule and planning-port implementation.
- `crates/infrastructure/src/lib.rs`: exports the adapter module; all other uncommitted exports in this shared dirty file predated Batch 2.
- `crates/infrastructure/tests/sfx_provider_adapter.rs`: path-free identity, seven-category compilation, isolated layer, deterministic seeds, resolver/legacy/tamper failures, 50-way concurrency and real-entry zero-side-effect coverage.
- `schemas/sfx/sfx-provider-planning-profile.v1.schema.json`: strict planning-profile contract.
- `schemas/sfx/profiles/stable-audio-3-small-sfx-planning-profile.v1.json`: production frozen profile.
- `tests/fixtures/sfx/stable-audio-3-small-sfx-planning-profile.v1.json`: independent cross-language fixture copy.
- `tests/js/sfx-provider-adapter-batch2.test.mjs`: Ajv strict/tamper/public-boundary/canonical-oracle, ordered unique category parity and negative-worker static plus runtime-spy coverage.
- `plan/sfx-production-platform/00-development-plan.md`: Batch 2 implementation status and independent-review gate.
- This report.

No application, worker, Desktop, IPC, MCP, model runtime implementation, ModelPack installer, audio, cache, output, or evidence file was changed by Batch 2.

## 5. RED to GREEN evidence

Initial RED:

- Rust integration test failed to compile because `timbre_infrastructure::sfx_provider_adapter` did not exist.
- The initial Node run exposed an unregistered request-schema `$ref`; the test composition was corrected by registering the existing intent schema before request compilation.

Final focused GREEN:

- adapter module tests: 8 passed;
- adapter integration tests: 2 passed;
- Batch 2 Node/Ajv/Python-boundary tests: 5 passed;
- Batch 0–2 combined Node tests: 15 passed;
- Batch 1 application entry integration tests: 9 passed.

The focused tests cover strict profile decode, unknown/qualified/network/fallback/negative/steps/CFG tamper, artifact/manifest identity separation, known cross-language canonical profile hash, real inspector/trust-catalog/manifest/runtime-binding/payload closure, path-free capability, all category routes, deterministic plan replay, loop/non-loop and short/structured provider-facing truth, isolated layer semantics, unique bounded seeds, 50 concurrent identical plans, inspector-backed route-unqualified zero ledger/dispatcher side effects, public request provider-neutrality, ordered unique route schema parity, and the executed negative-to-`None` Python call boundary.

## 6. Full verification

Passed:

- `cargo fmt --all -- --check`;
- `cargo check --workspace --locked --offline`;
- `cargo test -p timbre-application --locked --offline`;
- `cargo test -p timbre-infrastructure --locked --offline`;
- `cargo test --workspace --locked --offline`: 295 passed, 1 intentional SA3 GPU E2E ignored, 0 failed;
- `node --test tests/js/sfx-production-contracts-batch0.test.mjs tests/js/sfx-production-entry-batch1.test.mjs tests/js/sfx-provider-adapter-batch2.test.mjs`: 15 passed;
- `npm.cmd run check:workspace`;
- `npm.cmd test`: 332 passed, 1 environment-only symlink skip, 0 failed;
- `npm.cmd run build --workspace apps/desktop`;
- tracked scoped `git diff --check` and trailing-whitespace scan for all new Batch 2 files.

Clippy did not run because the pinned `1.96.1-x86_64-pc-windows-msvc` toolchain reports that `cargo-clippy.exe` is not applicable. This is the same toolchain limitation recorded in Batch 1; compilation and executable regression suites passed.

## 7. Safety and scope audit

- Network calls: 0.
- Model/worker/GPU invocations: 0.
- Generated or modified audio: 0.
- ModelPack/cache/output/audio content mutations: 0.
- Credential reads or writes: 0.
- Desktop/IPC/MCP migration: 0; remains Batch 5.
- Qualification reports or forged category evidence: 0.
- Provider fallback: none.

The only filesystem writes outside source files were ordinary compiler/test output under ignored build or isolated OS temporary directories, plus a known pre-existing full-suite behavior: `music-quality-planning-px-090.test.mjs` calls the deterministic PX-088 builder with its default evidence path and therefore rewrites the existing ignored `contracts.json` and `manifest.json` files under `.project-evidence/tests/PX-088-music-quality-contracts/`. The original implementer run did not capture pre-run hashes, so this report still does not backfill an unsupported byte-identity claim for that first run. The post-repair full-suite rerun did capture both sides: `contracts.json` remained `6df32733c570f3b8c87f8c899bfb2ee938f01d864806ba5eff3930f8bd896b78` and `manifest.json` remained `e98725679b89417c75dda3f04f3e4c624e04a8ff5844b00302ac9987cfc26dd7`; both before/after comparisons were byte-identical. They were preserved rather than reverted or deleted because they are outside Batch 2 scope. Inspector-backed adapter tests delete only their unique process/timestamp-scoped temporary directories after asserting payload closure or zero `timbre.generation` ledger writes.

## 8. Remaining limitations and next gate

- No release ModelPack was created or modified. Because no release manifest identity is approved, the production adapter intentionally reports `SFX_PROVIDER_UNAVAILABLE`; it never reuses the known model artifact SHA as a manifest identity, and source-development legacy paths cannot satisfy it.
- Even with a matching pack, every category remains diagnostic-only and the production entry intentionally returns `SFX_PROVIDER_ROUTE_UNQUALIFIED`.
- No listening, Stage A generation, quality comparison, qualification, Desktop/MCP migration, or provider replacement was performed.
- Existing engine pre-spawn ModelPack re-resolution remains unchanged and covered by its prior regression tests.

Independent review 01 is recorded in `BATCH2-independent-review-01-report.md` with FAIL, P0=0/P1=2/P2=3. Review 02 is recorded in `BATCH2-independent-review-02-report.md` with FAIL, P0=0/P1=0/P2=1: it closed the two P1 findings plus the negative runtime spy and ordered route schema, then found that isolated-layer captions still omitted perspective/space while sharing the positive-caption translation claim. The second repair carries perspective and space in isolated-layer worker-facing text and adds an explicit golden assertion. Independent Review 03 is recorded in `BATCH2-independent-review-03-report.md` with PASS, P0=0/P1=0/P2=0; it independently reran focused adapter 8+2, Batch 0–2 Node 15, Cargo workspace 295 with one GPU E2E ignored, formatting and diff checks. Batch 2 is complete and the Batch 3 planning gate is open; no provider category quality or release approval is implied.
