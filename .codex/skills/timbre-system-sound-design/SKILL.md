---
name: timbre-system-sound-design
description: Design, prototype, evaluate, and integrate deterministic system-interaction sounds and independent sound themes for Timbre. Use for UI/system event sounds, style/theme expansion, procedural DSP prototypes, reference-sound analysis, listening packs, or diagnosing why generated styles sound like parameter variants. Do not use for model-generated foley, animals, ambience, weather, or cinematic effects.
---

# Timbre System Sound Design

Treat system sounds as event semantics expressed by a sound theme. A theme is not a preset on one global synthesizer.

## Route the request

- For a new or revised system sound, read [references/design-contract.md](references/design-contract.md).
- For a new style/theme or a complaint that styles sound alike, also read [references/engine-routing.md](references/engine-routing.md).
- Before expanding a heard anchor into additional events, read [references/theme-vocabulary-contract.md](references/theme-vocabulary-contract.md), the current [references/theme-vocabularies.v2.json](references/theme-vocabularies.v2.json), and [references/theme-vocabulary-review-status.v3.json](references/theme-vocabulary-review-status.v3.json).
- For every theme-native expansion, read [references/event-score-contract.md](references/event-score-contract.md) and run its fail-closed preflight before building a listening pack.
- For listening-review preparation, also read [references/listening-gate.md](references/listening-gate.md).
- For provenance or when revising this workflow, read [references/open-source-learning.md](references/open-source-learning.md).
- Route foley, animals, environments, weather, magic/cinematic skills, and other naturalistic sounds to the model-generated SFX workflow; do not force them through deterministic system DSP.

## Required workflow

1. Freeze the event brief before synthesis: trigger, user-visible outcome, causal phases, prominence, repetition frequency, duration range, forbidden interpretations, and optional visual/material cues.
2. Select an engine because its physical or synthesis mechanism expresses the event. Do not choose a waveform from an adjective alone.
3. Write the event score separately from the theme engine. Bind it to the exact engine source SHA-256 and accepted anchor, then run `scripts/preflight_native_expansion.py`. Self-declared architecture fields in a render manifest are not a gate.
4. Render deterministically at 48 kHz PCM24. Random texture must use an explicit frozen seed and remain subordinate to the causal sound.
5. Apply common delivery safety only after rendering: DC removal, short boundary fades, peak ceiling, loudness target, and file validation. Never use common mastering to manufacture theme identity.
6. Run technical and executable architectural gates before asking for human listening. Bind the exact causal-audibility registry and require event-specific active duration plus every declared phase's energy, active time, relative peak, transition contrast, and any exact radiation contract to pass. A nonzero historical Python preflight exit, Rust `passed: false`, `causal_phase_legibility_passed: false`, or `causal_radiation_passed: false` blocks review-pack creation.
7. Treat the Rust `SystemInteractionCandidatePipeline` as the only candidate render/preflight authority. Legacy enum-backed cells use `SystemInteractionCandidateReviewPackV1::build`; approved Catalog expansions use `SystemInteractionCatalogCandidateReviewPackV1::build` with a registered event-to-slot binding; a genuinely new theme with no accepted audio anchor uses `execute_root_anchor` plus `SystemInteractionRootAnchorReviewPackV1::build`, a self-bound root score, and a frozen root brief. These are the only listening-pack constructors. A root review must contain no borrowed or rejected reference audio. The historical Python renderer is regression evidence only and must never write a new review page, even if its older Python checks pass.
8. Ask humans only questions machines cannot answer: event meaning, causal logic, independent theme identity, pollution, comfort, and production usability.
9. Persist a human-positive candidate through `SystemInteractionReviewedCandidateAssetService`, but keep it `production_ready=false` until the exact score, renderer source, WAV, preflight receipt, and human review hashes are frozen into a production-registry revision.
10. Stop a review immediately when two themes are heard as the same family with minor timbre changes. Return to engine architecture; do not continue adjusting pitch, loudness, cutoff, or reverb.

## Independence invariant

Different themes may share event IDs, WAV encoding, meters, asset storage, and safety mastering. They must not share a complete carrier/source renderer, event skeleton, instrument/material palette, or implicit fallback. Each theme declares an engine implementation fingerprint and supported event inventory. Unsupported events fail closed.

Signal metrics such as different WAV hashes, low waveform correlation, spectral distance, and different timing labels are necessary diagnostics but never grant perceptual independence or production qualification.

## Reference use

When a reference WAV exists, analyze its envelope, onset structure, spectral evolution, tonality/noise balance, decay, and spatial behavior. Use those observations to choose an engine and score; do not reduce the reference to brightness, pitch, and duration or attempt to clone it.

## Prototype tooling

`scripts/render_style_anchors.py` preserves the first architecture-only experiment. After a distinct-but-strange result, use `scripts/analyze_product_sound_references.py` to measure external references without copying audio, then render the product-conventional v2 pack with `scripts/render_product_style_anchors.py`. Validate it with `scripts/validate_product_style_manifest.py <manifest.json>` before presenting it. Both packs are development evidence, not production code or automatic qualification.
