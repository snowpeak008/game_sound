# ADR-012: Model-independent, typed SFX mastering

- Status: Accepted
- Date: 2026-08-13

## Context

Stable Audio 3 Small-SFX can produce useful game sound effects locally, but raw generations vary substantially in spectral balance. A single UI-oriented EQ made short confirmation tones safer while also proving unsuitable for impacts, bright materials, ambience, and intentional low-frequency content. Prompt changes and seed selection alone cannot provide a reliable delivery boundary.

The model is replaceable. Timbre's quality, provenance, and fail-closed behavior must remain software-owned when a local or cloud model changes.

## Decision

Timbre applies a typed mastering profile after SFX model inference and before publishing the job result. The public SFX request carries `masteringProfile`; Desktop exposes the profile explicitly and MCP publishes the same enum.

The v1 policy contains one compatibility profile and eight content-specific profiles:

| Profile | Intended content |
|---|---|
| `general_transparent` | Legacy or uncategorized content; boundary filters, fades, and peak attenuation only |
| `ui_tonal_soft` | Short tonal UI confirmations and exits |
| `magic_energy` | Magic, energy, shields, and science-fiction tones |
| `projectile_whoosh` | Launches, swings, fly-bys, arrows, and fireballs |
| `impact_heavy` | Hits, explosions, slams, and heavy collisions |
| `material_bright` | Metal, ice, glass, crystal, and brittle debris |
| `ambience_natural` | Weather, water, birds, rooms, and long environments |
| `foley_natural` | Footsteps, cloth, objects, doors, and close physical detail |
| `low_frequency_cinematic` | Dark drones, pulses, heavy energy beds, and intentional bass |

Profiles are frozen in `workers/shared/sfx_mastering_profiles.v1.json` and structurally verified by `schemas/sfx/sfx-mastering-profiles.v1.schema.json`. The DSP implementation is in `workers/shared/sfx_mastering.py`, outside any model-specific package.

## Processing invariants

1. The profile is selected from a closed enum. The worker never infers an EQ profile from prompt text.
2. Processing is attenuation-only: DC removal, high-pass/low-pass filters, bounded adaptive notch cuts, bounded broad presence cuts, fades, and a peak ceiling. No profile may boost a band or normalize quiet material upward.
3. Each profile owns distinct analysis bands, thresholds, filter bounds, fade behavior, and maximum adaptive action counts.
4. Long audio uses at most three bounded FFT windows; duration cannot cause an unbounded full-file spectral allocation.
5. The worker rejects NaN/infinity, unsupported audio shapes, wrong sample rate, silent/under-level output, clipping, and profile-specific spectral failures.
6. A successful SFX job publishes three sibling artifacts: raw PCM24 WAV, mastered PCM24 WAV, and a strict mastering audit JSON.
7. The mastered WAV is the commit point. Partial publication rolls back all newly published siblings.
8. Rust independently verifies the requested profile, sidecar paths, PCM24 contracts, hashes, audit root fields, action count, and final WAV before accepting the worker result.
9. Machine checks are technical gates, not a claim of subjective quality. Human listening remains required for product acceptance.

## Calibration protocol

Profile tuning uses a separate high-budget audition path rather than silently changing the product default. `tools/sfx/run_sfx_mastering_calibration.py` loads the pinned local model once and generates one representative scenario for every frozen profile with 50 diffusion steps, CFG 1.0, and the `pingpong` sampler. The standard pack contains:

- the exact raw and mastered PCM24 WAV files;
- a separate calibration-only mastering audit for every pair, including technical rejection reasons that production would not publish;
- deterministic blind A/B copies whose answer key is stored separately;
- a blank Chinese human review sheet; and
- a strict, hashed batch manifest with no absolute model path.

The calibration manifest is governed by `schemas/sfx/sfx-mastering-calibration.v1.schema.json`; individual audit files use `schemas/sfx/sfx-mastering-calibration-audit.v1.schema.json`. Its only initial quality status is `awaiting_human_review`, and it forbids automatic approval. A technically rejected pair may remain in the blind pack for diagnosis, but it is never a production deliverable. A machine-pass does not promote a profile, change the product's 8-step compatibility default, or establish a model-quality ceiling. Raising the product default requires human evidence that the extra inference budget produces a material and repeatable quality improvement.

## Provenance

The audit contract is `schemas/sfx/sfx-mastering-audit.v1.schema.json`. It binds:

- model/runtime revisions and a request fingerprint;
- profile identifier and canonical profile fingerprint;
- raw and mastered file names, hashes, and audio metadata;
- before/after spectral and level metrics;
- every bounded DSP action;
- a success assertion with no residual failure reason.

Application `JobResult.mastering` exposes the raw WAV and audit paths so Desktop and orchestration clients can inspect the transformation. The final job SHA remains the mastered WAV SHA.

## Consequences

- Replacing Stable Audio with another local or cloud provider does not replace the mastering contract.
- A wrong explicit profile can still be a poor artistic choice; the software records that choice rather than silently guessing another category.
- `general_transparent` preserves legacy compatibility without applying the UI curve to unrelated content.
- Some valid but unusual content will fail a specific profile. The correct recovery is selecting or designing the right typed profile, not widening all profiles into a universal EQ.
- Profile revisions require a new policy version and new fingerprints; existing audit records remain interpretable.
