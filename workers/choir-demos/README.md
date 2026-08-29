# Choir Six-Part Demo Runner

This worker is a thin composition root for the existing Timbre music
generation use-case. It constructs only the public `MusicGenerationParams`
DTO, calls `GenerationService::generate_music`, and polls the normal job API.
It does not call the Python worker directly and does not alter provider/runtime
fields.

All six requests are approximately 30 seconds, vocal
(`instrumental=false`), use 30 steps, and explicitly enable `lm_thinking`.
Every hand-written caption asks for multiple choir voices in a single isolated
age-and-gender part, singing wordless Ah/Ooh vowels. The existing
`PythonGenerationEngineAdapter` owns the fixed SFT model configuration and GPU
VAE. Every successful manifest entry records the returned GPU name and peak
allocation; missing GPU evidence, OOM, a worker failure, or twelve minutes
without completion stops the batch without retrying.

Run the first three-part checkpoint:

```powershell
$env:CARGO_TARGET_DIR = (Resolve-Path target)
cargo run --release --offline --manifest-path workers/choir-demos/Cargo.toml -- `
  boys-choir girls-choir young-adult-male-choir
```

Run the remaining parts only if the checkpoint completes without a stop
condition:

```powershell
cargo run --release --offline --manifest-path workers/choir-demos/Cargo.toml -- `
  young-adult-female-choir middle-aged-male-choir middle-aged-female-choir
```

Outputs remain below this directory: `generated/*.wav`, `manifest.json`, and
`state/project-document.json`. Re-running a completed part is a no-op when its
manifest-bound WAV still exists.

ACE-Step age control is soft and tends young. Child and middle-aged character
may be only partial, and isolated-part purity is not guaranteed. These demos
require user listening review.
