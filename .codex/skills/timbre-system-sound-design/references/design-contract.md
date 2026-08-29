# System sound design contract

## Event brief

Freeze these fields before rendering:

- `event_id` and plain-language outcome;
- trigger and repetition frequency;
- causal phases in chronological order;
- prominence and interruption policy;
- minimum/target/maximum duration;
- forbidden interpretations and forbidden extra objects;
- optional visual, material, motion, and spatial cues;
- success criteria that can be judged with eyes closed.

Function semantics do not prescribe notes. “Success” does not automatically mean an ascending interval; “warning” does not automatically mean two beeps. Those are possible scores, not universal definitions.

## Score and engine separation

An event score is a small sequence of explainable actions such as `approach -> contact -> latch` or `request -> acknowledgement -> settled`. Every audible component must belong to one action. An engine translates the actions through its own material model.

Apply causal economy: a simple system state normally uses one or two audible actions. Do not expand it into a multi-stage story merely to demonstrate an engine. Begin with familiar product-feedback grammar—contact, acknowledgement, closure, stable decay—then spend a limited identity budget on theme-specific material.

Reject a design when:

- an audible component has no causal role;
- style is expressed only with pitch, loudness, EQ, cutoff, reverb, or oscillator choice;
- multiple themes share the same pulse positions and only change timbre;
- generic music-theory gestures replace the actual interaction;
- random noise or decorative tails obscure the outcome;
- a high-frequency event becomes painful under repetition;
- a sound is technically different but functionally ambiguous.
- a theme is clearly independent but still strange, unnameable, uncomfortable, or unsuitable for repetition.
- a new event merely renames the same audible phase topology used by its anchor and changes carrier pitch, timing, or emphasis;
- noise is labelled as a physical material without a causal state model, or a closure impact is mixed as an independent interruption instead of emerging from the preceding action.

Independence is a boundary condition, not the primary aesthetic goal. Prefer `familiar interaction grammar + concise causal action + theme-owned material` over maximum acoustic distance.

Before expanding an accepted native anchor, compare the candidate's audible topology against that anchor. At least one causal dimension must genuinely change: phase topology, material motion, energy transfer, or action relationship. New action names, module IDs, graph IDs, carrier frequencies, gaps, and amplitude envelopes do not prove a new event score.

## Quality levels

Keep usability and quality separate:

- `usable floor`: the listener can understand and tolerate the sound, but may still feel it is generic, compromised, or only barely acceptable;
- `solid target`: the listener can approve it without hesitation for realistic repetition and the sound has deliberate, polished material identity;
- `exceptional`: the sound is both functionally effortless and a strong product-theme signature without calling attention to itself.

An anchor or theme is not qualified by a usable-floor or marginal pass. Theme development requires at least one solid-or-better, high-confidence native anchor from that theme's own supported event inventory plus solid representative theme-native events. A cross-theme common event is diagnostic only and may not block a theme whose native vocabulary does not support it. Do not turn listener generosity into quality evidence.

## Variation

Within an approved theme, preserve a stable event-to-timbre mapping. Optional variants may use a bounded variation budget and deterministic seeds. Across themes, redesign the engine, material palette, envelope family, modulation method, spatial behavior, and event score where appropriate.

Silence is valid. A theme may omit an event. Missing support must be visible and typed; never silently substitute another theme.

## Delivery baseline

- 48 kHz, stereo, PCM24 WAV;
- no non-finite samples, clipping, unintended DC, leading/trailing clicks, or noncanonical WAV structure;
- bounded true/sample peak and a theme/event-class loudness target;
- no unbounded randomness;
- frequent events remain short and unobtrusive, while state changes may be longer when their causal action needs time;
- final qualification always requires human listening.

## Knowledge adapted from open skills

- Use source/material/action/space language for model-generated SFX, but do not use diffusion models as the default for deterministic UI sounds.
- Use reference analysis as a starting point, not as proof of equivalence.
- Keep semantic mappings stable inside one product theme and redesign them across themes.
- Prefer cached deterministic one-shots; continuous sounds need explicit start/update/release/stop behavior.
- Keep the preview-listen-refine loop, but replace infinite refinement with bounded candidates and architecture-level stopping rules.
