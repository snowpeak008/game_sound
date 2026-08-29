# Theme vocabulary contract

A system-sound theme is a bounded vocabulary, not an adjective preset. Before rendering a second event for a theme, freeze:

- `semantic_domain`: which product situations the theme is naturally suited to;
- `material_palette`: two to four material or synthesis identities the theme owns;
- `action_lexicon`: a small set of causal audible actions, each with a plain-language meaning;
- `envelope_family`: how attacks, bodies, and releases behave under repetition;
- `spatial_behavior`: stable width, depth, and movement rules;
- `event_inventory`: explicit supported events and why each belongs to this theme;
- `pollution_boundaries`: interpretations, objects, gestures, and spectral behavior that fail the theme;
- `anchor_evidence`: exact heard artifact, quality tier, and decision confidence.

Different themes do not need identical event inventories. A native event may exist in one theme and fail closed in another.

Within a theme, events share material and delivery grammar.

Two event cells may share a score-family lineage only through a declared primary family-derivation edge; each cell keeps its own independent event-score identity (exact score hash). The derived cell's semantic attribute vector MUST differ from its parent exactly in the dimensions declared by that edge.

The theme realization MUST bind every changed semantic dimension to an explicit audible cue, and bounded human review MUST confirm that the intended relation is perceptually distinguishable.

Acoustic properties associated with unchanged semantic dimensions MUST remain within the family invariance tolerances. Exact equality of timing, pitch, or waveform is neither required nor sufficient.

Events without a declared derivation edge MUST NOT reuse a complete action, timing, and pitch skeleton. Label changes, graph identifiers, or parameter changes without a declared semantic derivation do not create a new event cell.

Exact reuse is not a family derivation: a reused slot points to an existing qualified cell and does not create a new derived cell.

Cross-theme reuse of a complete primary material source, renderer, event skeleton, or undeclared fallback remains prohibited. Shared delivery utilities and the project-wide asset-management system are allowed. The event score owns function-specific actions; the vocabulary owns how those actions are expressed.

The executable catalog, flagship profile, derivation-graph contract, and empty-until-reviewed action library are bound by `schemas/sfx/qualification/system-interaction-standard-approval-manifest.v1.json`. Graph and library files may cite immutable evidence hashes but must never self-declare status, quality, or confidence.

An expansion candidate must also differ from its accepted native anchor in audible causal topology, not only in labels or parameter values. If a listener hears “the same content with a different pitch/emphasis,” the candidate is marginal at best and cannot count as a second event. When a synthetic noise layer is heard as white noise rather than the declared material, replace the source mechanism; filtering or lowering it is not a repair.

## Qualification rule

An event rendered across several themes is a diagnostic comparison, not a required common anchor and not a qualification prerequisite. A theme may omit that event when its material and action vocabulary cannot express it naturally; unsupported theme/event bindings fail closed instead of borrowing another theme's grammar or forcing a cosmetic variant.

A theme needs one solid-or-better/high-confidence **native anchor** from its own supported event inventory plus solid representative native events before expansion or production promotion. An accepted event in one theme does not authorize the same event in another theme, and one accepted native anchor does not qualify a complete theme. Marginal, rejected, or unmeasured artifacts remain visible but cannot be counted as evidence.

The first representative pack after vocabulary design contains at most one new native event per theme. It shows the existing anchor for context without re-asking its old dimensions. Human review must separately record the new event's semantic clarity, causal coherence, comfort, repetition suitability, usability, quality tier, and decision confidence, plus theme cohesion against the anchor.
