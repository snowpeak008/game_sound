# Listening gate

## Machine gate

Require before presenting audio:

- expected item count and no hidden retries;
- deterministic byte-stable rerender;
- unique engine implementation and graph fingerprints;
- exact supported-event declaration and fail-closed unsupported behavior;
- for Catalog-native review, an application-registered event-to-slot binding that closes the approval manifest, Catalog version, Required Profile, exact slot, candidate score, action ontology, and theme/style target without aliasing through a legacy event enum;
- valid PCM24/48 kHz WAV, finite samples, no clipping/DC/boundary clicks;
- peak/loudness consistency suitable for direct comparison;
- engine-local pollution metrics;
- strict event-score preflight bound to the exact anchor WAV, candidate WAV, and engine-source SHA-256;
- exact causal-audibility registry binding, with the registry byte SHA-256 frozen into the preflight receipt;
- AST-verified phase helper coverage and truthful noise participation;
- event-specific active-duration bounds plus per-phase energy share, active duration, relative peak, and adjacent-phase contrast;
- any exact renderer/event radiation contract, including high-pass energy share and crest, with `causal_radiation_passed: true`;
- for a cell with a declared family-derivation edge: the catalog semantic-vector difference must exactly equal its semantic operations, every changed dimension must have a controlled audible cue, and every unchanged dimension must remain inside the parent-plus-family-root invariance tolerance contract;
- for a cell without a derivation edge: at least one real causal-topology change and no reuse of a complete action/timing/pitch skeleton;
- no automatic semantic, style, or production qualification.

The current Stage 0 gate dataset registry is `schemas/sfx/qualification/system-interaction-gate-dataset-registry.v1.json`. Keep its four evidence layers isolated:

1. The checked-in historical rejected or below-A batches are a permanent regression/challenge set (currently ten after Batch 71). They may shape rule categories but must not fit thresholds and are not a performance holdout.
2. Reference-corpus material is calibration data and must be split by source package. Each currently accepted A-grade anchor calibrates only its declared event/material scope; revoked anchors are removed immediately (currently only `dry_tactile/item_docked` remains).
3. A sealed holdout may be revealed only after the gate version is frozen; after evaluation it loses holdout status.
4. Future candidates are recorded prospectively against the already-frozen gate, then move to regression only after human judgment.

While the registry says `bootstrap_one_anchor_only_reference_corpus_pending` and the holdout says `not_constructed`, the gate is not calibrated and cannot claim generalization. Its maximum possible machine result remains `eligible_for_bounded_human_review`. A revoked historical anchor remains regression evidence and must not stay in calibration merely because an older review once graded it A.

Do not treat WAV SHA inequality, low correlation, or spectral distance as proof that styles are independent.

Do not treat a first-order high-pass energy share or crest threshold as proof that a sound is open, near-field, dry, or materially clear. A broad filter transition can count narrow low-mid resonance while missing absent upper transient detail. After a human reports muffled, occluded, or underwater transmission, freeze the artifact and calibrate actual band distribution, sub-bass share, transient detail, spectral flatness/tonality, and modal damping against accepted and rejected anchors before another review; do not simply raise the same threshold.

Do not create or serve a listening page when the Rust candidate pipeline returns `passed: false`, `causal_phase_legibility_passed: false`, or `causal_radiation_passed: false`. A nonzero `preflight_native_expansion.py` result remains useful historical diagnostic evidence, but a zero result does not grant review authority. Failed reports belong to machine regression evidence; they are not invitations for a listener to rescue the design.

## Minimal human pack

Use the exact accepted native anchor for each participating theme. A cross-theme common event may be included only when every theme independently declares it supported; it is never required. Show, before each item:

- event outcome;
- causal action sequence;
- engine/material mechanism;
- intended theme identity;
- forbidden interpretations.

Ask the listener:

1. What event or physical logic do you hear?
2. Is the sequence coherent from start to end?
3. Does this sound belong to a genuinely different theme?
4. Is there any unexplained, harsh, noisy, or fatiguing component?
5. Would it remain acceptable under realistic repetition?

The review contract must record separate required fields for event clarity, causal coherence, independent identity, comfort/pollution, repetition suitability, and production usability. A single independence verdict plus optional notes is insufficient. No positive field may imply another.

When expanding one existing theme, question 3 becomes theme cohesion against that theme's own accepted native anchor. Do not compare it against a rejected common artifact or ask the listener to re-score the accepted anchor.

Also record a separate `quality_tier` (`reject`, `marginal`, `solid`, or `exceptional`) and `decision_confidence` (`low`, `medium`, or `high`) whenever the review may influence an anchor or theme qualification. `production_usability=usable` is only a usability floor; it does not mean the sound is high quality, confidently approved, or eligible to represent a whole theme. A marginal pass remains design evidence but blocks theme expansion and production promotion until a solid, confident anchor exists.

## Stop rules

- Same-family verdict for any pair: stop the pack and redesign the engine boundary.
- Distinct-but-strange verdict: preserve engine separation, reject the score/material settings, and calibrate against familiar product sound grammar before another render.
- Wrong causal logic: redesign the event score, not the theme EQ.
- Pollution: remove or replace the responsible source layer; do not hide it with lower volume.
- Marginal pass after a targeted repair: do not ask the listener to keep approving the same clip. Preserve the result as a provisional floor, then improve the theme vocabulary or material design offline before a bounded representative review.
- Two failed architecture attempts: pause generation and return to reference/engine research.
- Human approval applies only to the heard item or explicitly evaluated theme set.
