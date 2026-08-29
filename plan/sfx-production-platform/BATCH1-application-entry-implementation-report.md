# SFX Production Platform Batch 1 — Implementation Report

- Status: implemented and locally verified
- Date: 2026-08-15
- Scope: model-independent application request, trusted provider planning boundary, bounded durable candidate batch, and existing generation engine bridge
- Quality claim: software-contract completion only; no provider/category or generated-audio quality approval

## 1. Outcome

Batch 1 adds `SfxProductionEntryService` as the new application-owned SFX production authority:

```text
SfxProductionRequestV1
  -> strict provider-neutral validation
  -> trusted provider plan + independent capability/category validation
  -> exact bounded candidate validation
  -> one atomic timbre.generation ProjectDocument checkpoint
  -> existing ModelPack admission, dispatcher, engine, mastering and result ledger
```

The public request cannot carry prompts, negative prompts, seeds, steps, CFG, sampler, checkpoint, model path, runtime profile or provider identity. The legacy direct `SfxGenerationParams` entry remains only as the pre-Batch-5 migration seam.

## 2. Durable and replay guarantees

- Candidate count is bounded to 2–8.
- Every candidate stores the exact intent, capability snapshot, PromptPlan, runtime binding, request identity, workflow identity, candidate position and canonical hashes.
- The parent request fingerprint is recomputed from the embedded public facts during every load.
- PromptPlan, intent, capability and engine projections are independently rehashed and revalidated.
- All candidates enter one ProjectDocument CAS checkpoint before the first dispatcher send.
- Same request ID and same request returns the original ordered job batch without replanning.
- Same request ID and changed request fails before provider or engine work.
- A failed checkpoint leaves no partial in-memory batch and produces no engine call.
- Startup rejects malformed private candidate data, an altered parent fingerprint, or a changed legacy engine projection.
- Explicit nullable fields remain required in both Rust decoding and JSON Schema.

## 3. Provider boundary

The Batch 1 provider port is trusted dependency injection and cannot be populated from IPC/MCP. The application still validates all returned facts. Production submission currently requires:

- local-offline locality and no network audio;
- no implicit provider fallback;
- all seven category routes represented exactly once;
- the requested route to be `source_development_qualified` with paired qualification ID/hash;
- frozen internal seed support for a qualified route;
- exact PromptPlan linkage to the intent, capability and verified runtime profile;
- unique internal seeds and provider-owned bounded runtime settings;
- unsupported negative prompt represented as omitted/null, which becomes an empty legacy wire value and is converted to `None` by the existing worker.

No real provider adapter or qualification authority was added in this batch; that is Batch 2.

## 4. Contract and test coverage

Added:

- strict request and durable candidate JSON Schemas;
- a canonical public request fixture;
- Rust integration coverage for strict public decoding, nullable-field parity, route/capability failures, malformed plans, atomic checkpointing, replay/conflict, checkpoint rollback, restart tamper rejection and 50-way first-flight concurrency;
- Node/Ajv coverage for provider-neutral request shape and composed candidate shape.

The new known-extension validator exposed four historical store/CAS fixtures that used placeholder `timbre.generation` JSON. They were changed to the actual strict ledger representation; production validation was not weakened.

## 5. Verification

Passed locally:

- `cargo fmt --all -- --check`;
- `cargo check --workspace --locked --offline`;
- `cargo test -p timbre-application --test sfx_production_entry_contract --locked --offline`;
- `cargo test --workspace --locked --offline`;
- `node --test tests/js/sfx-production-entry-batch1.test.mjs`;
- `npm.cmd run check:workspace`;
- `npm.cmd test` (327 pass, 1 environment-only symlink skip, 0 fail at the verification point);
- `npm.cmd run build --workspace apps/desktop`;
- scoped `git diff --check`.

The existing GPU Stable Audio 3 E2E remained ignored because it requires an idle NVIDIA GPU and local runtime; this batch intentionally did not run model inference. Clippy could not run because the pinned `1.96.1-x86_64-pc-windows-msvc` toolchain has no applicable `cargo-clippy.exe`; compilation and all executable regressions passed.

## 6. Safety and scope audit

- Network requests: 0
- Model invocations: 0
- Generated or modified audio: 0
- ModelPack/cache mutation: 0
- Worker/process invocation by the new production path tests: 0
- Desktop/MCP public SFX migration: deferred to Batch 5
- Human listening: not requested in Batch 1

## 7. Next gate

Batch 2 must implement the Stable Audio 3 Small-SFX adapter as one replaceable provider that consumes only validated PromptPlans and verified runtime profiles. Human listening begins only after the review pack path is connected: one category, exactly 12 raw generations (2 scenarios × 2 strategies × 3 shared seeds), paired raw/mastered files, and a fixed rejection-code sheet with no extra seed draw.
