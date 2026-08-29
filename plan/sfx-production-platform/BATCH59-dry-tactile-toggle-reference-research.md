# Batch 59 dry-tactile toggle reference research

## Why generation paused

`toggle_engaged` has now failed two materially different architectures:

1. a filtered-noise press followed by an unrelated detent hit;
2. one continuous low-mid harmonic state body.

The second candidate fixed causal continuity but received a high-confidence human rejection for
event clarity, production usability, and dry-tactile theme cohesion. The listening gate therefore
requires reference and mechanism research before another render. Pitch, gain, EQ, and duration-only
repairs are prohibited.

## Measured evidence

| Artifact | File duration | Active duration | Median spectral centroid | Early dominant region | Human meaning |
| --- | ---: | ---: | ---: | ---: | --- |
| accepted `item_docked` anchor | 460 ms | 245 ms | 224.8 Hz | 150–183 Hz | dry contact followed by latch |
| rejected continuous toggle V2 | 445 ms | 430 ms | 289.8 Hz | 166–358 Hz | clean continuous pressure release; not a switch |
| KDE Ocean `button-pressed` reference measurement | 99.7 ms | 30 ms | 667.3 Hz | not copied | concise product-button transient |
| Materia `ui_tap` reference measurement | 85.2 ms | 45 ms | 313.9 Hz | not copied | restrained short tactile action |
| Materia `navigation_forward` reference measurement | 253.5 ms | 95 ms | 474.4 Hz | not copied | short selection action with bounded tail |

External reference measurements come from the checked-in
`outputs/sfx-batch50/product-conventionality-calibration/reference-analysis.json`; source audio was
not copied into the project. Local anchor/candidate measurements were performed read-only at 20 ms
frames and 5 ms hops.

## Diagnosis

- V2's active body occupied almost the entire file, unlike a conventional switch transient.
- Its low, smoothly varying harmonic body expressed pressure release rather than dry contact.
- A valid continuous-state declaration and one detected onset did not establish audible material
  identity. This is a semantic limitation of the machine gate, not evidence that the gate failed.
- Theme cohesion should come from a dry, rapidly damped contact family, not by copying the anchor's
  two-contact event topology or its exact carrier frequencies.

## Authorized replacement mechanism

The next bounded candidate uses a deterministic bistable-lever trajectory. A single continuous
lever coordinate crosses its center detent; changes in that physical state excite a short damped
modal bank. There is no sustained tonal body, filtered-noise material, or separately mixed closure
hit.

Frozen boundaries:

- file duration: approximately 340 ms;
- audible mechanical action: approximately 120–165 ms;
- causal sequence: short press/flex into one integrated detent snap and rapid seat;
- one detected onset; the closure inherits energy from the same lever state;
- modal energy is concentrated above the rejected V2 low-pressure region and decays rapidly;
- forbidden interpretations remain gas/air release, drum, wood block, drawer, loose debris,
  metallic ring, double click, and electronic notification.

Human listening remains the only authority for event clarity, material identity, comfort, theme
cohesion, and production usability.
