# SFX model-led quality route: provider-neutral design and comparison framework

## Leadership decision

The existing SFX workflow plumbing is implemented, but it has no qualified real-generation provider. MOSS-SoundEffect v2.0 is retained only as historical/development evidence and must not be extended as the quality mainline after the user's negative listening result.

This plan develops the deterministic, offline-safe foundation required to compare replacement SFX models without downloading models, accepting terms, running inference, or changing release scope. A later, separately authorized task may prepare an approved local ModelPack and execute the comparison.

## Scope

Implement a provider-neutral SFX design and comparison-planning layer for these production-probe candidates:

1. Stable Audio 3 Small SFX
2. Stable Audio 3 Medium
3. Stable Audio Open 1.0
4. Dasheng-AudioGen

The same canonical scenarios must be planned for every candidate: snow footsteps, bear roar, tiger roar, continuous sword clashes, firearm shot, air-conditioner hum, and nonverbal girl crying. The default plan is three deterministic seeds per scenario/provider.

## Explicit non-goals and hard boundaries

- Do not download, install, invoke, benchmark, or otherwise execute any model.
- Do not accept gated terms, modify license approval records, or claim a provider is green.
- Do not add cloud endpoints, API keys, telemetry, network fallback, shell-concatenated commands, or model-specific prompts as a new source of truth.
- Do not modify user Unity projects, copy user audio, or create final audio assets.
- Do not delete MOSS, caches, the E-drive source directory, or unrelated user changes.
- Do not touch release/signing/manual-gate work (P5-020 onward).

All outputs must be deterministic, schema-validated, path-safe, and fail closed. `ProjectDocument` remains the only editing SSOT.

## Existing integration points

- `schemas/sfx/sfx-brief-intent.v1.schema.json` and `tools/sfx/sfx-brief-parser.mjs` produce the existing SFX intent.
- `tools/sfx/sfx-provider.mjs` currently has fake, fixture DSP, and blocked ModelPack provider slots.
- `schemas/provider/sfx-provider-result.v1.schema.json` and PX-055 define the future generated-audio DTO boundary.
- PX-061/062/056 correctly remain blocked until an approved local ModelPack is ready.
- `knowledge/ai_memory/project_understanding/sfx_model_research.md` contains the candidate and rights rationale.

## Implementation phases

### Phase 1 — Provider-neutral SoundDesignSpec contract

1. Add `schemas/sfx/sound-design-spec.v1.schema.json`.
2. Define a concise, model-independent contract that references the originating SFX brief/intent and records:
   - stable IDs and schema version;
   - event/action/material;
   - target duration/loop and scene use;
   - transient, body, tail, rhythm, perspective and space;
   - desired timbral qualities and forbidden artifacts;
   - human-nonverbal constraints where relevant;
   - provenance hashes/versions and explicit design overrides.
3. The schema must reject absolute paths, arbitrary command fields, unknown required major versions, invalid duration/loop combinations, and empty/unsafe required content.
4. Add deterministic conversion tooling in `tools/sfx/sound-design-spec.mjs` from an already valid `SfxBriefIntent` plus bounded design overrides. It must not mutate the source brief or produce a provider prompt directly.
5. Add valid, malformed, and adversarial fixtures plus focused tests. Follow the existing JSON schema validation patterns.

### Phase 2 — Candidate capability profiles and prompt-adapter boundary

1. Add a schema-validated static candidate registry (for example `schemas/sfx/sfx-provider-profile.v1.schema.json` plus a tool module) for only the four scoped candidates.
2. Each profile must distinguish declared capability from verified capability, and record the local ModelPack/terms/hash prerequisites without asserting that they exist.
3. Add a provider-prompt/request contract and deterministic adapters from `SoundDesignSpec` to a structured provider request for each of the four candidates.
4. Provider requests may contain model-specific textual prompt fields and generation parameters, but must be derived outputs—not SSOT—and must never contain shell commands, URLs, credentials, absolute paths, or terms-acceptance state.
5. Preserve intent fidelity: the same `SoundDesignSpec` must retain action/material/duration/forbidden-artifact constraints across all adapters. Differences must be explicit capability translations, never silent omissions.
6. Add tests covering each candidate, malformed profiles, unsupported capabilities, prompt injection-like text, forbidden fields, deterministic output, and no implicit provider fallback.

### Phase 3 — Offline comparison-plan builder (PX-087)

1. Add a canonical comparison scenario fixture containing the seven agreed scenarios and their quality focus (recognizability, naturalness, artifact absence, loop continuity where relevant, and scene fit).
2. Add `tools/sfx/build-sfx-model-comparison-plan.mjs` to expand that fixture across the four profiles and three seeds per scenario into a schema-valid, hash-linked comparison manifest.
3. The plan must make the expected 84 attempts visible, but mark every attempt `blocked_pending_approved_local_modelpack` by default. It must not spawn a process or read external networks.
4. Record each attempt's `SoundDesignSpec`, adapter request hash, provider profile hash, seed, expected duration/category, technical-screen requirements, and later human-listening criteria.
5. Add a PX-087 README and findings document that state this is a planning/readiness artifact, not generated audio or a quality/provider approval.
6. Add tests that prove the expected matrix cardinality, stable ordering/hashes, no model invocation, and fail-closed behavior when a provider profile or local readiness input is missing.

### Phase 4 — Runtime-ready adapter seam, still disabled by default

1. Extend the existing modelpack provider layer only as needed so a future approved ModelPack can inject a model-specific generation bridge behind the PX-055 `SfxProviderResult` contract.
2. A bridge must receive only validated structured requests, use staging outputs, report modelpack revision/bytes/SHA-256/provenance, and return schema-valid generated-audio DTOs.
3. With no verified pack, approved terms, hash closure, and declared runtime entrypoint, `probe()` and `run()` must remain blocked and must not invoke a process.
4. Add fake/injected bridge tests for success, cancellation, malformed result, unsafe path, missing output, and no-silent-fallback behavior. Do not create a real Stable Audio/Dasheng runner in this task because no approved local ModelPack is available.

### Phase 5 — Documentation, memory, and verification

1. Update `knowledge/ai_memory/project_understanding/sfx_model_research.md` and the relevant current-status memory/plan document to point to PX-087 and the new provider-neutral boundary.
2. Add a session-history entry only after the implementation and verification results are known; do not claim the four models were run.
3. Run focused JS tests for every added module, schema/fixture validation, and `npm.cmd run ci`.
4. If public schema generation is affected, run the established schema generation/round-trip checks and include only required generated changes.
5. Inspect `git diff --stat` and preserve all unrelated dirty-worktree changes. Do not commit.

## Acceptance criteria

- A validated `SfxBriefIntent -> SoundDesignSpec -> ProviderRequest` chain exists for all four candidate profiles.
- The comparison plan yields exactly 84 deterministic blocked-by-default attempts (4 providers × 7 scenarios × 3 seeds).
- No default path accesses network, accepts terms, launches models/processes, or changes provider approval.
- The future ModelPack bridge fails closed unless full local readiness is present and has tests for unsafe/error paths.
- Existing PX-055/056/061/062/064/065/067 behavior and their safety boundaries remain compatible.
- Targeted tests and the project CI pass, with results reported in the worker handoff.

## Deferred follow-on, not part of this plan

Once the user provides or explicitly authorizes a local, license-evidenced ModelPack, a separate plan will:

1. intake and hash-validate that pack;
2. bind one candidate's real runner;
3. execute the PX-087 matrix subject to GPU/resource gates;
4. run PX-064 technical screening and PX-065 human listening;
5. only then consider PX-067 asset intake for human-promoted audio.
