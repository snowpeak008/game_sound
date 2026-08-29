# SFX Production Platform Batch 1 — Application Entry Brief

- Status: implemented; full local regression passed
- Date: 2026-08-15
- Scope: application-owned request, provider planning admission, bounded candidate batch, and the existing ProjectDocument generation ledger
- Out of scope: real provider adapter qualification, new model inference, Desktop/MCP migration, human approval UI, audio generation, ModelPack/cache mutation

## 1. Required outcome

Batch 1 introduces the only model-independent SFX production use case:

```text
SfxProductionRequestV1
  -> strict intent validation
  -> provider/category capability admission
  -> bounded provider candidate planning
  -> one atomic timbre.generation ledger checkpoint
  -> existing GenerationService dispatcher
```

The existing legacy `generate_sfx(SfxGenerationParams)` path remains only as a migration seam until Desktop/MCP move in Batch 5. It is not the new production authority.

## 2. Public request boundary

The public request contains only:

- schema version;
- caller request ID and optional workflow ID;
- strict `SfxProductionIntentV1`;
- candidate count from 2 through 8.

It must reject unknown fields and cannot carry prompt, negative prompt, seed, steps, CFG, sampler, checkpoint, model path, runtime profile, provider ID, or provider-native controls.

## 3. Provider planning boundary

`SfxProviderPlanningPort` is trusted application DI, not a wire DTO. It returns:

- one strict provider capability snapshot;
- exactly the requested number of candidate drafts;
- one strict PromptPlan per candidate;
- provider-owned integer runtime settings needed by the existing engine bridge.

The application independently validates the capability, category route, PromptPlan closure, runtime profile binding, unique internal seeds, requested count, hashes, and no-fallback/human-review invariants. Production submission currently admits only local-offline capabilities whose category route is `source_development_qualified`.

## 4. Durable batch and idempotency

Every candidate persists the parent request fingerprint, exact intent, capability snapshot, PromptPlan, provider runtime binding, candidate index/count, and canonical hashes inside the existing `timbre.generation` ledger record. The legacy engine parameters are a deterministic projection and must close with that record on first submit and restore.

All candidates are inserted and checkpointed in one ProjectDocument compare-and-swap before the first dispatcher send. No second store or candidate database is permitted.

The parent request ID is the logical idempotency key:

- same request ID + same public request returns the existing ordered job batch without calling the provider planner again;
- same request ID + different public request returns `SFX_PRODUCTION_REQUEST_CONFLICT` before provider planning or dispatch;
- a first-flight race may plan twice, but only one canonical batch may commit; the other side must replay it or receive a stable conflict;
- persistence failure leaves zero jobs visible to the dispatcher.

## 5. Engine bridge

Batch 1 reuses `GenerationService`, ModelPack admission, its single dispatcher, output policy, cancellation, result/mastering audit, and ProjectDocument asset recording. It does not launch a model during tests. The engine continues to receive the existing validated `SfxGenerationParams`, but callers cannot construct those parameters through the new production request.

## 6. Required RED-to-GREEN tests

1. Strict public decode rejects seed/steps/CFG/prompt/provider/model fields.
2. Candidate count 1 and 9 fail before provider planning.
3. Missing, unqualified, diagnostic-only, cloud, fallback-enabled, or category-mismatched capability fails before persistence/dispatch.
4. Wrong candidate count, duplicate seed, bad PromptPlan hash, runtime-profile mismatch, or provider-native negative inconsistency fails closed.
5. One valid 3-candidate request creates one atomic durable batch before any engine call.
6. Same request replay returns the same ordered jobs with zero additional planner calls.
7. Same ID with changed intent/count conflicts before planner/engine work.
8. Store failure results in zero engine calls and no partial in-memory batch.
9. Persisted candidate metadata and legacy engine projection rehydrate strictly; tampering fails startup.
10. Existing legacy music/SFX jobs and raw/mastered/mastering audit results remain compatible.

## 7. Human testing handoff

No listening is required in Batch 1. User listening resumes only after the provider adapter and review packaging are connected. The first handoff will be one category at a time, exactly 12 raw generations (2 scenarios × 2 prompt strategies × 3 shared seeds) with raw/mastered pairs and a fixed rejection-code sheet. No post-hoc seed extension is allowed.
