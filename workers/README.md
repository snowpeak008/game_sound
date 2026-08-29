# Timbre engine workers

`music/worker.py` and `sfx/worker.py` are offline, one-job-per-process Python
sidecars. Rust owns their lifetime. The workers never download packages or
models and only write the requested output WAV (plus an atomic temporary file
in the same directory).

## Process contract

Invoke a worker with its existing runtime interpreter:

```text
python workers/<engine>/worker.py --job <absolute-job.json>
```

Pass `--job -` to read one UTF-8 JSON object from stdin. Job input is capped at
1 MiB. All paths in a job are absolute; runtime and model paths are read-only.
The worker writes only JSON objects, one per line, to stdout. Dependency logs
and tracebacks go to stderr.

Messages follow `schemas/worker/worker-protocol.v1.schema.json`:

```json
{"type":"started","job_id":"job-1"}
{"type":"progress","job_id":"job-1","progress":0.45,"stage":"generate_audio"}
{"type":"result","job_id":"job-1","payload":"{...escaped result JSON...}"}
{"type":"error","code":"GPU_OOM","message":"..."}
```

The result payload contains the absolute WAV path, SHA-256, byte/frame counts,
48 kHz stereo PCM24 metadata, elapsed/model-load/generation times, GPU peak
allocation/reservation, GPU name, and runtime/model revisions.

Exit codes are stable: `0` success, `1` inference/runtime failure, `2` invalid
job or missing local asset, `42` CUDA out-of-memory, and `130` cooperative
interrupt. Rust cancellation and timeout terminate the entire Job Object, so a
force-cancel may not give Python time to emit a final line.

## Job shapes

Both jobs use this envelope:

```json
{
  "schema_version": "1.0.0",
  "job_id": "job-1",
  "engine": "acestep",
  "output_path": "D:/absolute/output.wav",
  "runtime": {},
  "parameters": {}
}
```

ACE-Step runtime fields are `source_path`, `checkpoints_path`, and
`dit_config_path`. Optional runtime controls are `quantization`, `vae_device`,
`offload_to_cpu`, `offload_dit_to_cpu`, `lm_model_path`, `lm_backend`,
`lm_device`, and `lm_offload_to_cpu`. Parameters are `prompt`, `lyrics`,
`duration_seconds`, `seed`, `steps`, `guidance`, and `thinking`; optional music
metadata and language-model controls are exposed by the Rust request types.
The VAE defaults to `gpu`: on the supported 8 GB profile, GPU tiled decode fits
and avoids the extremely slow CPU tiled-decode path. `vae_device: "cpu"` remains
available as an explicit fallback.

Stable Audio 3 uses engine `stable_audio_3`, runtime field `model_root` (plus
optional `verify_model_hashes`), and parameters `prompt`, `negative_prompt`,
`duration_seconds`, `seed`, `steps`, and `cfg_scale`.

ACE-Step fields mirror the generation-plan job contract. Stable Audio fields
mirror the provider request's prompt, seed, duration, and channel contract.
Both outputs converge on the provider-result WAV contract: 48 kHz stereo
PCM24. There is no provider fallback.
