# Executable event-score contract

Before rendering a theme-native expansion, write one strict `timbre_system_sound_event_score_v1` JSON file for the accepted anchor and one for the candidate. The score is independent of the renderer: event labels, graph names, frequencies, gaps, and amplitudes are not accepted as evidence that the audible event changed.

The formal cross-language shape is `schemas/sfx/system-interaction-event-score.v1.schema.json`. The Skill validator, Rust application authority, and Ajv tests must remain behaviorally aligned with that schema.

Run:

```powershell
python .codex/skills/timbre-system-sound-design/scripts/preflight_native_expansion.py `
  --anchor-score <anchor-score.json> `
  --candidate-score <candidate-score.json> `
  --anchor-wav <accepted-anchor.wav> `
  --candidate-wav <candidate.wav> `
  --engine-source <candidate-engine.py> `
  --report <preflight-report.json>
```

The Python command remains useful for historical regression diagnosis, but it no longer grants listening-pack authority. New candidates must receive a strict `timbre_system_interaction_candidate_preflight_v1` receipt from the Rust `SystemInteractionCandidatePipeline`; only its opaque machine-approved type can be passed to `SystemInteractionCandidateReviewPackV1::build` for legacy enum-backed cells or `SystemInteractionCatalogCandidateReviewPackV1::build` for registered Catalog-slot bindings. This prevents a raw WAV, self-written JSON, or legacy script from bypassing the application gate.

Only Rust pipeline `passed: true` together with `review_pack_allowed: true` permits creation of a human listening pack. A blocked report is design feedback, not a review candidate. Human approval produces a reviewed project asset, not immediate production eligibility; the embedded exact-cell registry remains the final production authority.

Every score-driven renderer admitted by the Rust pipeline must also have one exact identity entry in `schemas/sfx/qualification/system-interaction-causal-audibility-registry.v1.json`. The identity is `(theme_id, event_id, engine_render_function)`. Its ordered phase list and transition list must equal the score, and the preflight receipt binds the registry byte SHA-256. Missing, stale, or rebound entries fail closed.

## Standalone action boundary

An independently callable renderer, a new score hash, and `sourceWavSlicingUsed: false` do not prove that an
action is independent. A standalone action candidate MUST NOT be obtained by cropping, re-rendering, parameter-identically
recreating, lengthening, or renaming a phase of an accepted compound event.

Before audio is rendered, the action definition must own all of the following without referring to a parent event phase:

- one observable trigger and precondition;
- one causal state transition;
- one independently meaningful completed outcome;
- its own audible onset, body, and closure;
- a scheduling use case in which hearing only this action is coherent.

If removing the parent event context turns the candidate into “the first half”, “the tail”, “contact before latch”, or
another incomplete fragment, it remains an internal score phase and is ineligible for the validated action library.
Re-synthesizing the same phase with the same carrier, timing, modulation, material gesture, or causal order is still
phase reuse even when the PCM bytes differ.

Machine comparison against the parent WAV and its contiguous phase windows may reject a near-copy, but low waveform
correlation cannot prove independence. A human standalone-context question remains mandatory.

## What the preflight proves

- strict, ordered one-to-three-phase score with exact fields and bound anchor identity;
- at least one declared causal dimension actually differs from the accepted anchor;
- every engine-local helper reachable from the candidate render function is assigned to a phase;
- the score is bound to the exact engine source SHA-256;
- declared noise participation agrees with the Python AST;
- sustained noise cannot serve as a named physical body;
- a continuous mechanical transition uses one state model and continuous energy transfer;
- the rendered active duration stays inside the event-specific range;
- every declared phase owns enough energy, active time, and relative peak to remain audible;
- adjacent phases have enough RMS contrast to be distinguishable without collapsing into one body, but not so much that one phase masks the other;
- when an exact radiation contract is present, the rendered waveform retains enough above-300-Hz material energy and crest to prevent slow modal displacement or a control envelope from masquerading as audible surface radiation;
- both artifacts are uncompressed stereo PCM24/48 kHz WAVs, with onset topology retained only as a diagnostic.

This gate does not decide whether a sound is beautiful, familiar, comfortable, or semantically correct. Human review still decides those dimensions after the machine gate passes.

## Noise rule

Deterministic noise is allowed as a frozen, short impulse excitation or subordinate texture. It cannot be the sustained `primary_causal_body`. Filtering a noise stream and naming it polymer, wood, air, or another material does not create a physical state model.

## Continuous mechanics rule

For `continuous_state_transition`, all phases must share one non-null `state_model_id`, and every phase transition must be `continuous_transfer`. An independently generated closure hit after an unrelated press texture fails even if timing and labels appear plausible.

## Frozen regression fixtures

The files under `references/event-scores/` describe the exact accepted Batch 52 anchors and the two rejected Batch 54 candidates. They deliberately preserve the failed implementation facts so future workflow changes must continue blocking them.
