# Vocal Timbre Demo Runner

This worker is a thin composition root for the existing Timbre music
generation use-case. It constructs only the public `MusicGenerationParams`
DTO, calls `GenerationService::generate_music`, and polls the normal job API.
It does not call the Python worker directly and does not alter provider/runtime
fields.

All eight requests are 30 seconds, vocal (`instrumental=false`), and explicitly
enable `lm_thinking`. The existing `PythonGenerationEngineAdapter` owns the
fixed SFT model configuration and GPU audio decoder. Every successful manifest
entry records the returned GPU name and peak allocation; missing GPU evidence,
OOM, a worker failure, or twelve minutes without completion stops the batch.

Run a representative first checkpoint:

```powershell
$env:CARGO_TARGET_DIR = (Resolve-Path target)
cargo run --release --offline --manifest-path workers/vocal-demos/Cargo.toml -- `
  female-warm-mid female-clear-high male-warm-low androgynous-airy
```

Then run the remaining profiles only if the checkpoint completes without a
stop condition:

```powershell
cargo run --release --offline --manifest-path workers/vocal-demos/Cargo.toml -- `
  female-breathy male-clear-high power-belt rhythmic-chant
```

Outputs remain below this directory: `generated/*.wav`, `manifest.json`, and
`state/project-document.json`. Re-running a completed profile is a no-op when
its manifest-bound WAV still exists.
