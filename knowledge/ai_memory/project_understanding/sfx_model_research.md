# SFX Model Research Notes

Last updated: 2026-08-25

## 2026-08-25 Authority Update

Batch 80 completed only Phase A of the reviewed model-generated SFX quality and
adaptation plan. The exact authority is the Phase A dossier and the Batch 80
implementation report, not the older candidate list below.

- SA3 Medium and Small-SFX post-trained core model/T5 weights are physically
  present and hash-verified on the D staging tree, but their existing evidence
  does not enumerate a complete runtime directory closure; neither is globally
  qualified.
- Medium-base and Small-SFX-base are missing. The shared runtime also lacks the
  LoRA extras and has not passed a training preflight, so it is not train-ready.
- MOSS runnable weights are deleted but one 40-byte Hugging Face revision ref
  remains; Woosh and TangoFlux assets remain deleted. Their exact runtime
  artifact manifests and same-closure human dispositions are append-only history
  and must not be revived by redownload or prompt changes. DFlow same WAV bytes
  received conflicting labels across Batches 11/12/13, so those rows are not
  calibration, preference, or training truth.
- Stable Audio Open 1.0 and AudioLDM-S-full-v2 have no local complete closure or
  human evidence. They remain possible future intake decisions, not active models.
- The new Round A/B draft authority is an eight-item provider-neutral suite: four
  UI design facts and four magic phase clusters. It contains no prompt, seed,
  provider, model identity, audio path, or generation authority.
- Batch 73-79 outputs and audition derivatives are hash-bound in the Phase A
  snapshot but contain no strict human response. Conversation feedback must not
  be reconstructed into current qualification fields.

See `plan/sfx-production-platform/MODEL-GENERATED-SFX-QUALITY-ADAPTATION-DEVELOPMENT-PLAN-v1.md`
and `plan/sfx-production-platform/BATCH80-model-generated-sfx-phase-a-fact-freeze-implementation-report.md`.

## Context

The user rejected the current MOSS-SoundEffect v2.0 SFX route after listening to
snow footsteps, bear roar, tiger roar and sword clash outputs. The current goal
is not release, signing, networking or commercialization paperwork. The useful
scope is finding local/offline SFX model replacements that can run or be tested
on the user's 8 GB VRAM environment.

## Current Decision

- Keep `Stable Audio 3 Medium` and its isolated runtime as the current
  model-generated SFX research baseline. It has demonstrated useful narrow
  scenarios, but it remains unqualified for stable general production.
- Keep `Stable Audio 3 Small SFX` physical assets only as a temporary
  source-development compatibility slot. Medium already contains its own
  T5Gemma copy; Small may be removed after the runtime slot is migrated.
- MOSS-SoundEffect v2.0, Woosh and TangoFlux are no longer active candidates.
  Their project-local physical staging assets were removed on 2026-08-23 after
  bounded human evaluation; keep their reports, adapters and tests as history.
- Keep `sfx-evaluators-v1` for bounded automatic screening of future model
  candidates; it is an evaluator dependency, not a production sound model.
- Prompt lessons should not be stored as model-specific prompt strings. Store
  model-independent `SoundDesignSpec` fields first, then translate them through
  per-provider prompt adapters.

## Historical Candidate Matrix (superseded for execution by Batch 80)

| Candidate | Position | License / Rights Note | 8 GB Fit | Current Role |
|---|---|---|---|---|
| `Stable Audio 3 Small SFX` | Dedicated sound-effects model, about 433M params, up to 120s, supports text-to-audio and audio editing/inpainting style routes | Stability Community License; output/commercial terms need separate terms review before formal release | High | Existing post-trained baseline; historical `do_not_advance`, base missing |
| `Stable Audio 3 Medium` | Larger Stable Audio 3 family model for music and sound effects | Stability Community License plus Gemma-related terms; not as clean as MIT/Apache | Medium | Existing post-trained baseline; narrow legacy signals, globally unapproved, base missing |
| `Stable Audio Open 1.0` | 1B older Stable Audio open model; official card says it is stronger on sound effects and field recordings than music | Stability Community License | Medium | Worth testing for field recordings, ambience, impacts and mechanical sounds |
| `Dasheng-AudioGen` | 2B unified audio generator for speech, music, sound effects and environmental acoustics; supports structured tags such as sfx/env/music/speech | Apache-2.0 according to model card; best formal-license candidate among the researched options | Medium; original 2B may be heavy, GGUF Q4/Q8 variants exist | Secondary candidate, especially for complex scene/environment/nonverbal-human SFX |
| `HunyuanVideo-Foley` | Video/text Foley generation, likely useful when a visual clip or animation drives sound design | Tencent Hunyuan Community License; needs separate terms review | Low-to-medium; workflow is video-conditioned, not pure text-to-sfx | Conditional future probe, not the first text-only route |
| `Woosh` | Dedicated SFX reference model; includes distilled low-resource variants | Model weights are CC BY-NC 4.0 | Medium | Research benchmark only, not asset production |
| `AudioLDM2` | Older general text-to-audio model | CC BY-NC-SA style non-commercial family in common releases | Medium | Research reference only |
| `TangoFlux` | Fast general text-to-audio model, about 515M | Non-commercial/research checkpoint boundary in researched sources | Medium | Research reference only |
| `ThinkSound` | Chain-of-thought video Foley/audio editing research | Non-commercial in researched README/materials | Unknown | Research reference only |

## Superseded Practical Test Plan

The list below is retained only as historical research context. It is not an
authorized execution list and must not override the Batch 80 fixed UI/magic
suite, same-bytes rules, or later exact model-intake decisions.

Next SFX model quality probe should compare:

1. `Stable Audio 3 Small SFX`
2. `Stable Audio 3 Medium`
3. `Stable Audio Open 1.0`
4. `Dasheng-AudioGen`

Use the same prompt set for every model:

- snow footsteps
- bear roar
- tiger roar
- continuous sword clashes with combat rhythm
- firearm shot
- air-conditioner low hum
- girl crying / nonverbal human sobbing

Generate 3 seeds per model per category where runtime allows. Evaluate first by
human recognition and pleasantness, then by technical screens. Machine checks
must not claim final SFX quality.

## PX-087 Provider-Neutral Planning Boundary

PX-087 now records the above comparison as an offline, deterministic planning
artifact. `SoundDesignSpec` preserves the design intent from a validated
`SfxBriefIntent`; a per-candidate adapter derives a structured
`ProviderRequest`. The four static profiles are explicitly unverified and
blocked pending an approved local ModelPack, terms/rights evidence, hash
closure and a declared runtime entrypoint.

The comparison manifest expands the seven scenarios across four candidates and
three deterministic seeds into 84 attempts, all with status
`blocked_pending_approved_local_modelpack`. It is not generated audio, a model
execution record, a quality result, or a provider approval.

The future bridge seam accepts only validated structured requests and a safe
staging directory, then validates the returned PX-055 DTO, ModelPack
revision/bytes/SHA-256/provenance and output hash. Its default remains blocked;
PX-087 neither downloads, installs nor invokes a model, accepts terms, changes
approval records, nor makes any provider green.

## Engineering Pattern

Use this implemented boundary:

```text
User request -> SfxBriefIntent -> SoundDesignSpec -> ProviderRequest
```

`SoundDesignSpec` captures model-independent sound attributes: event,
material, action, transient, body, tail, rhythm, perspective, space, forbidden
artifacts and target duration. Each provider then owns its own prompt adapter:

- `SoundDesignSpec -> StableAudio3SmallSfxProviderRequest`
- `SoundDesignSpec -> StableAudio3MediumProviderRequest`
- `SoundDesignSpec -> StableAudioOpenProviderRequest`
- `SoundDesignSpec -> DashengAudioGenProviderRequest`

Any model-specific prompt text is a derived `ProviderRequest` field, not an
SSOT. This avoids coupling SFX knowledge to one model's prompt style.

## Source URLs Consulted

- https://huggingface.co/stabilityai/stable-audio-3-small-sfx
- https://github.com/Stability-AI/stable-audio-3
- https://stability.ai/news-updates/meet-stable-audio-3-the-model-family-built-for-artistic-experimentation-with-open-weight-models
- https://huggingface.co/stabilityai/stable-audio-3-medium
- https://huggingface.co/stabilityai/stable-audio-open-1.0
- https://huggingface.co/mispeech/Dasheng-AudioGen
- https://huggingface.co/audiohacking/dasheng-audiogen-gguf
- https://huggingface.co/tencent/HunyuanVideo-Foley
- https://github.com/Tencent-Hunyuan/HunyuanVideo-Foley
- https://github.com/SonyResearch/Woosh
- https://huggingface.co/drbaph/Woosh
- https://creativecommons.org/licenses/by-nc/4.0/
