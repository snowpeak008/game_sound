# Independent engine routing

Choose a mechanism, not an adjective-to-filter shortcut.

## Soft modal

- Mechanism: band-limited excitation into a damped modal resonator bank.
- Identity evidence: modal frequency/decay set, excitation profile, and resonator topology.
- Useful for: gentle acknowledgement, low-fatigue completion, subtle message events.
- Pollution checks: excessive attack peak, hiss, overly long release, unresolved ringing.

## Crystal FM

- Mechanism: multi-operator FM with non-integer ratios and independently decaying modulation indices.
- Identity evidence: operator graph, frequency ratios, modulation envelopes, sideband trajectory.
- Useful for: synchronization, data state, digital connection, precise discoveries.
- Pollution checks: harsh-band dwell, piercing partials, musical melody drift, long high-frequency tails.

## Mechanical physical

- Mechanism: deterministic contact excitation plus slide/latch/mass-spring resonators.
- Identity evidence: contact sequence, material resonances, damping, stick-slip model.
- Useful for: lock, dock, plug, snap, placement, physical commitment.
- Pollution checks: unexplained contacts, loose debris, repeated bounce, uncontrolled metallic ring.

## Warm subtractive

- Mechanism: band-limited harmonic source through a time-varying subtractive filter and mild deterministic saturation.
- Identity evidence: oscillator partial structure, filter topology/trajectory, saturation curve, amplitude contour.
- Useful for: login, wake/suspend, calm state transition, warm product acknowledgement.
- Pollution checks: hum, DC, aliasing, muddy low tail, distortion, using only low cutoff to claim warmth.

## Prohibited architecture

Do not implement these engines as `source_sample(engine_enum, ...)` branches sharing the same source function. Shared utilities may encode WAV, meter signals, remove DC, fade boundaries, and apply safety ceilings. Engine-owned generation remains in separate modules with separate implementation fingerprints.

Before human review, verify graph/implementation identity for every participating engine. A cross-theme common event is an optional diagnostic only when each theme declares that event native; it is not a prerequisite. Theme-native expansion must use the accepted native anchor and pass the executable event-score preflight in `event-score-contract.md`.
