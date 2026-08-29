# Timbre Instrument Layer Worker

This directory contains Timbre 1.1's product-wired SFZ support-layer worker.
Tauri invokes it only after local AceStep generation when the user enables one
of the closed support presets.

## Boundary

- The layer is accompaniment only: chord beds, ensemble sustains, rhythmic
  group pulses, and mixed accents. Every stem records `exposed_solo: false`.
- The caller may select only `warm-underscore`, `epic-orchestral`,
  `atmospheric-shimmer`, `organic-rhythm`, or `sacred-choral`. Together these
  presets exercise all 16 locally mapped and licensed instruments. Instrument
  IDs, SFZ paths, executable paths, commands, and arbitrary runtime fields are
  rejected.
- `sacred-choral` is the only preset that selects the authorized SSO
  `choir-pad`; it remains a non-lyrical mixed-chorus bed with
  `exposed_solo: false`.
- Preset-to-instrument mappings are compiled into `worker.py`. Activation first
  uses `workers/instrument-render/sfizz_render.py` catalog validation, then
  cross-checks every selected `(instrument_family, library_name)` against
  `license-inventory.csv`. Missing, ambiguous, empty, or unknown authorization
  blocks the job before rendering.
- Rendering is CPU-only through the retained local `sfizz_render.exe`, NumPy,
  and `pedalboard.Reverb`. The worker never accesses AceStep, CUDA/GPU, a
  network endpoint, telemetry, or an external impulse response.
- Output is one frame-exact 48 kHz stereo PCM24 WAV, validated by
  `workers/shared/engine_protocol.inspect_pcm24_wav` before adjacent atomic
  promotion. A deterministic audit manifest is written beside it as
  `<output-stem>.instrument-layer.json`.

The approved sfizz executable remains the internal default from
`workers/instrument-render/sfizz_render.py`; it is a retained binary runtime,
not a PyPI dependency. Python dependencies are pinned in `pyproject.toml`.

## Stdio job

Like the music and SFX workers, pass a UTF-8 job file or `-` for stdin:

```powershell
python workers/instrument-layer/worker.py --job D:\jobs\instrument-layer.json
```

The job envelope is:

```json
{
  "schema_version": "1.0.0",
  "job_id": "instrument-layer-example",
  "engine": "instrument_layer",
  "output_path": "D:\\renders\\instrument-layer.wav",
  "runtime": {},
  "parameters": {
    "style_preset": "warm-underscore",
    "key": "D minor",
    "bpm": 112,
    "duration_seconds": 30.0,
    "structure": "4",
    "seed": 1
  }
}
```

`bpm` is an integer in `30..300`, duration is `1..600` seconds, structure is a
string in `1..99`, and seed is a positive 63-bit integer. Keys use the product
form such as `D minor`, `G major`, or `C# minor`. Unknown fields fail closed.

The stdout JSON-lines sequence is `started`, zero or more `progress` events,
then exactly one `result` or `error`, matching the shared worker protocol.
