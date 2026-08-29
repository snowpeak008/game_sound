# War Multitrack Arrangement Notes

These notes capture lessons after PX-081 failed as a single long generative
render and PX-082 failed as a hand-written deterministic multitrack render.

Status: diagnostic only. The synthetic renderer route is rejected for final
music quality because it produced procedural-sounding audio. Future work must
use model-led section generation and optional model repaint; hand-coded DSP is
limited to references, fades, metronome guides, diagnostics and assembly.

## Lessons From PX-081

- Do not ask a text-to-music model to control a five minute score in one pass.
  Long prompts with timestamped sections are soft hints, not a timeline.
- A release section must keep a quiet bed active. If the bed drops below about
  -45 dBFS for multiple seconds, it reads as broken audio rather than tension.
- War tension should be built by adding tracks and density, not only by raising
  volume.
- A tragic ending needs a stable tension layer underneath a falling minor
  melody. If all percussion stops, the ending becomes just ambient sadness.
- Stems should be independently renderable so failures can be heard and fixed
  per role.
- A manually synthesized stem is not a real replacement for a music model. If
  stems are unavailable, represent them as planned arrangement roles and ask the
  model to generate sections or repairs that include those roles.

## Approximate War Structure

Duration is not fixed to five minutes. The planner should derive the final
length from phrase count, escalation curve and transition needs. A user duration
like "around five minutes" is a soft range unless strict timing is requested.

The default structure is:

- `0:00-0:45`: distant battlefield pressure. Low drone, sparse snare, low
  strings enter gradually.
- `0:45-1:45`: first build. Repeating low-string ostinato, military snare,
  war drums and brass swells increase density.
- `1:45-2:15`: release, not silence. Drums fall away but low drone, cello and
  soft piano remain.
- `2:15-3:45`: second build. Ostinato returns with more percussion, brass and
  metal impacts.
- `3:45-4:30`: tragic climax. Tension remains high while cello and brass move
  toward falling minor gestures.
- `4:30-5:00`: exhausted ending. Percussion thins, drone and sorrow melody
  remain, then fade without a hard gap.

## Track Roles

- `low_drone`: continuous pressure, prevents accidental silence.
- `low_strings_ostinato`: repeated short pattern that carries motion.
- `military_snare`: threat and forward movement.
- `war_drums_timpani`: large battlefield weight and section accents.
- `brass_swells`: scale and dread, used sparingly to avoid masking.
- `cello_sorrow`: human sadness, mainly release and final sections.
- `piano_bell`: small fragile notes during release and ending.
- `metal_impacts`: transition markers, not a constant rhythm.

## Local QA Rules

- Max near-silence gap below `-45 dBFS` should be `0` or very short.
- Final peak should stay near `-3 dBFS`, never near full scale.
- Section RMS should show: first build louder than opening, release lower but
  not silent, second build/climax louder than release.
- Each stem should be written separately for listening diagnosis.
