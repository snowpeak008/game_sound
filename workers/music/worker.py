"""Offline ACE-Step sidecar for Timbre music generation."""

from __future__ import annotations

import argparse
import contextlib
import os
from pathlib import Path
import sys
import tempfile
import time
import traceback
from typing import Any


sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "shared"))

from engine_protocol import (  # noqa: E402
    WorkerInputError,
    configure_offline_environment,
    configure_stdio,
    emit_error,
    emit_progress,
    emit_result,
    emit_started,
    expect_object,
    inspect_pcm24_wav,
    load_job,
    require_bool,
    require_existing_directory,
    require_int,
    require_number,
    require_string,
    validate_job_envelope,
)


ENGINE = "acestep"
RUNTIME_REVISION = "dce621408bee8c31b4fcf4811682eb9359e1bc94"
MODEL_REVISION = "19671f406d603126926c1b7e2adc169acbcade22"


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Run one offline Timbre ACE-Step job")
    parser.add_argument("--job", required=True, help="UTF-8 JSON job path, or - for stdin")
    return parser.parse_args()


def validate_job(job: dict[str, Any]) -> tuple[str, Path, dict[str, Any], dict[str, Any]]:
    job_id, output_path = validate_job_envelope(job, ENGINE)
    runtime = expect_object(
        job["runtime"],
        "runtime",
        required={"source_path", "checkpoints_path", "dit_config_path"},
        optional={
            "quantization",
            "vae_device",
            "offload_to_cpu",
            "offload_dit_to_cpu",
            "lm_model_path",
            "lm_backend",
            "lm_device",
            "lm_offload_to_cpu",
        },
    )
    parameters = expect_object(
        job["parameters"],
        "parameters",
        required={"prompt", "lyrics", "duration_seconds", "seed", "steps", "guidance", "thinking"},
        optional={
            "instrumental",
            "bpm",
            "key",
            "time_signature",
            "use_cot_metas",
            "use_cot_caption",
            "use_cot_lyrics",
            "use_cot_language",
            "use_constrained_decoding",
        },
    )

    source_path = require_existing_directory(runtime["source_path"], "runtime.source_path")
    checkpoints_path = require_existing_directory(
        runtime["checkpoints_path"], "runtime.checkpoints_path"
    )
    if not (source_path / "acestep").is_dir():
        raise WorkerInputError("RUNTIME_INVALID", "ACE-Step source does not contain acestep/")
    dit_config_path = require_string(runtime["dit_config_path"], "runtime.dit_config_path", maximum=128)
    if Path(dit_config_path).is_absolute() or ".." in Path(dit_config_path).parts:
        raise WorkerInputError("JOB_INVALID", "runtime.dit_config_path must be a safe relative path")

    normalized_runtime = {
        "source_path": source_path,
        "checkpoints_path": checkpoints_path,
        "dit_config_path": dit_config_path,
        "quantization": runtime.get("quantization", "none"),
        "vae_device": runtime.get("vae_device", "gpu"),
        "offload_to_cpu": runtime.get("offload_to_cpu", True),
        "offload_dit_to_cpu": runtime.get("offload_dit_to_cpu", False),
        "lm_model_path": runtime.get("lm_model_path", "acestep-5Hz-lm-1.7B"),
        "lm_backend": runtime.get("lm_backend", "pt"),
        "lm_device": runtime.get("lm_device", "cuda"),
        "lm_offload_to_cpu": runtime.get("lm_offload_to_cpu", False),
    }
    if normalized_runtime["quantization"] not in {"none", "int8_weight_only"}:
        raise WorkerInputError("JOB_INVALID", "runtime.quantization is unsupported")
    if normalized_runtime["vae_device"] not in {"cpu", "gpu"}:
        raise WorkerInputError("JOB_INVALID", "runtime.vae_device is unsupported")
    if normalized_runtime["lm_backend"] not in {"pt", "vllm"}:
        raise WorkerInputError("JOB_INVALID", "runtime.lm_backend is unsupported")
    if normalized_runtime["lm_device"] not in {"auto", "cuda", "cpu", "mps", "xpu"}:
        raise WorkerInputError("JOB_INVALID", "runtime.lm_device is unsupported")
    for field in ("offload_to_cpu", "offload_dit_to_cpu", "lm_offload_to_cpu"):
        normalized_runtime[field] = require_bool(normalized_runtime[field], f"runtime.{field}")
    normalized_runtime["lm_model_path"] = require_string(
        normalized_runtime["lm_model_path"], "runtime.lm_model_path", maximum=128
    )

    prompt = require_string(parameters["prompt"], "parameters.prompt", maximum=1200)
    lyrics = require_string(parameters["lyrics"], "parameters.lyrics", maximum=4096)
    duration_seconds = require_number(
        parameters["duration_seconds"], "parameters.duration_seconds", 1.0, 600.0
    )
    seed = require_int(parameters["seed"], "parameters.seed", 1, 2**63 - 1)
    steps = require_int(parameters["steps"], "parameters.steps", 1, 200)
    guidance = require_number(parameters["guidance"], "parameters.guidance", 0.0, 30.0)
    thinking = require_bool(parameters["thinking"], "parameters.thinking")
    instrumental = require_bool(parameters.get("instrumental", True), "parameters.instrumental")
    bpm_value = parameters.get("bpm", 112)
    bpm = None if bpm_value is None else require_int(bpm_value, "parameters.bpm", 30, 300)
    key = require_string(parameters.get("key", "D minor"), "parameters.key", maximum=40)
    time_signature = require_string(
        parameters.get("time_signature", "4"), "parameters.time_signature", maximum=2
    )
    if not time_signature.isdigit() or not (1 <= int(time_signature) <= 99):
        raise WorkerInputError("JOB_INVALID", "parameters.time_signature must be 1..99")
    normalized_parameters = {
        "prompt": prompt,
        "lyrics": lyrics,
        "duration_seconds": duration_seconds,
        "seed": seed,
        "steps": steps,
        "guidance": guidance,
        "thinking": thinking,
        "instrumental": instrumental,
        "bpm": bpm,
        "key": key,
        "time_signature": time_signature,
        "use_cot_metas": require_bool(
            parameters.get("use_cot_metas", True), "parameters.use_cot_metas"
        ),
        "use_cot_caption": require_bool(
            parameters.get("use_cot_caption", True), "parameters.use_cot_caption"
        ),
        "use_cot_lyrics": require_bool(
            parameters.get("use_cot_lyrics", False), "parameters.use_cot_lyrics"
        ),
        "use_cot_language": require_bool(
            parameters.get("use_cot_language", True), "parameters.use_cot_language"
        ),
        "use_constrained_decoding": require_bool(
            parameters.get("use_constrained_decoding", True),
            "parameters.use_constrained_decoding",
        ),
    }
    _validate_assets(normalized_runtime, thinking)
    return job_id, output_path, normalized_runtime, normalized_parameters


def _validate_assets(runtime: dict[str, Any], thinking: bool) -> None:
    checkpoints = runtime["checkpoints_path"]
    dit = runtime["dit_config_path"]
    required = (
        f"{dit}/config.json",
        f"{dit}/model.safetensors",
        "Qwen3-Embedding-0.6B/config.json",
        "Qwen3-Embedding-0.6B/model.safetensors",
        "Qwen3-Embedding-0.6B/tokenizer.json",
        "vae/config.json",
        "vae/diffusion_pytorch_model.safetensors",
    )
    if thinking:
        lm = runtime["lm_model_path"]
        required += (f"{lm}/config.json", f"{lm}/model.safetensors", f"{lm}/tokenizer.json")
    missing = [relative for relative in required if not (checkpoints / relative).is_file()]
    if missing:
        raise WorkerInputError("ASSET_MISSING", f"ACE-Step assets are missing: {', '.join(missing)}")


def run_job(
    job_id: str,
    output_path: Path,
    runtime: dict[str, Any],
    parameters: dict[str, Any],
) -> dict[str, Any]:
    configure_offline_environment()
    os.environ.update(
        {
            "ACESTEP_CHECKPOINTS_DIR": str(runtime["checkpoints_path"]),
            "ACESTEP_VAE_ON_CPU": "1" if runtime["vae_device"] == "cpu" else "0",
            "MAX_CUDA_VRAM": "8",
        }
    )
    sys.path.insert(0, str(runtime["source_path"]))
    emit_progress(job_id, 0.05, "import_dependencies")

    with contextlib.redirect_stdout(sys.stderr):
        import numpy as np
        import soundfile as sf
        import torch
        import torchaudio.functional as audio_functional
        from transformers import AutoModel

        from acestep.handler import AceStepHandler
        from acestep.inference import GenerationConfig, GenerationParams, generate_music
        from acestep.llm_inference import LLMHandler

    if not torch.cuda.is_available():
        raise WorkerInputError("CUDA_UNAVAILABLE", "torch.cuda.is_available() returned false")

    original_from_pretrained = AutoModel.from_pretrained

    def local_low_memory_from_pretrained(*model_args: Any, **model_kwargs: Any) -> Any:
        model_kwargs["local_files_only"] = True
        model_kwargs["low_cpu_mem_usage"] = True
        model_kwargs["device_map"] = {"": "cuda"}
        return original_from_pretrained(*model_args, **model_kwargs)

    AutoModel.from_pretrained = local_low_memory_from_pretrained

    class OfflineAceStepHandler(AceStepHandler):
        def _ensure_models_present(
            self, *, checkpoint_path: Any, config_path: Any, prefer_source: Any, vae_variant: Any = None
        ) -> None:
            del checkpoint_path, config_path, prefer_source, vae_variant

        @staticmethod
        def _sync_model_code_if_needed(config_path: Any, checkpoint_path: Any) -> None:
            del config_path, checkpoint_path

    torch.cuda.empty_cache()
    torch.cuda.reset_peak_memory_stats()
    started = time.perf_counter()
    emit_progress(job_id, 0.12, "initialize_model")
    handler = OfflineAceStepHandler()
    initialize_started = time.perf_counter()
    with contextlib.redirect_stdout(sys.stderr):
        status, enabled = handler.initialize_service(
            project_root=str(runtime["source_path"]),
            config_path=runtime["dit_config_path"],
            device="cuda",
            use_flash_attention=False,
            compile_model=False,
            offload_to_cpu=runtime["offload_to_cpu"],
            offload_dit_to_cpu=runtime["offload_dit_to_cpu"],
            quantization=None if runtime["quantization"] == "none" else runtime["quantization"],
            prefer_source=None,
            use_mlx_dit=False,
            vae_checkpoint="official",
        )
    initialize_seconds = time.perf_counter() - initialize_started
    if not enabled:
        raise RuntimeError(f"ACE-Step initialization failed: {status}")

    llm_handler = None
    if parameters["thinking"]:
        emit_progress(job_id, 0.32, "initialize_language_model")
        llm_handler = LLMHandler()
        with contextlib.redirect_stdout(sys.stderr):
            lm_status, lm_enabled = llm_handler.initialize(
                checkpoint_dir=str(runtime["checkpoints_path"]),
                lm_model_path=runtime["lm_model_path"],
                backend=runtime["lm_backend"],
                device=runtime["lm_device"],
                offload_to_cpu=runtime["lm_offload_to_cpu"],
                dtype=None,
            )
        if not lm_enabled:
            raise RuntimeError(f"ACE-Step language model initialization failed: {lm_status}")

    generation_parameters = GenerationParams(
        task_type="text2music",
        instruction="Fill the audio semantic mask based on the given conditions:",
        caption=parameters["prompt"],
        lyrics=parameters["lyrics"],
        instrumental=parameters["instrumental"],
        vocal_language="instrumental" if parameters["instrumental"] else "unknown",
        bpm=parameters["bpm"],
        keyscale=parameters["key"],
        timesignature=parameters["time_signature"],
        duration=parameters["duration_seconds"],
        inference_steps=parameters["steps"],
        seed=parameters["seed"],
        guidance_scale=parameters["guidance"],
        thinking=parameters["thinking"],
        lm_temperature=0.85,
        lm_cfg_scale=2.0,
        lm_top_k=0,
        lm_top_p=0.9,
        lm_negative_prompt="NO USER INPUT",
        use_cot_metas=parameters["thinking"] and parameters["use_cot_metas"],
        use_cot_caption=parameters["thinking"] and parameters["use_cot_caption"],
        use_cot_lyrics=parameters["thinking"] and parameters["use_cot_lyrics"],
        use_cot_language=parameters["thinking"] and parameters["use_cot_language"],
        use_constrained_decoding=(
            parameters["thinking"] and parameters["use_constrained_decoding"]
        ),
        dcw_enabled=False,
        enable_normalization=False,
    )
    generation_config = GenerationConfig(
        batch_size=1,
        use_random_seed=False,
        seeds=[parameters["seed"]],
        audio_format="wav",
    )

    output_path.parent.mkdir(parents=True, exist_ok=True)
    generation_started = time.perf_counter()
    emit_progress(job_id, 0.4, "generate_audio")
    with tempfile.TemporaryDirectory(prefix=f".timbre-music-{job_id}-", dir=output_path.parent) as temp:
        with contextlib.redirect_stdout(sys.stderr):
            generation = generate_music(
                handler,
                llm_handler,
                generation_parameters,
                generation_config,
                save_dir=temp,
            )
        generation_seconds = time.perf_counter() - generation_started
        if not generation.success or not generation.audios:
            message = generation.error or generation.status_message or "no audio returned"
            raise RuntimeError(f"ACE-Step generation failed: {message}")
        source_path = _first_audio_path(generation.audios)
        emit_progress(job_id, 0.9, "write_pcm24")
        waveform, source_sample_rate = sf.read(source_path, dtype="float32", always_2d=True)
        if waveform.shape[0] == 0 or waveform.shape[1] not in (1, 2):
            raise RuntimeError(f"unexpected generated waveform shape: {waveform.shape}")
        if not bool(np.isfinite(waveform).all()):
            raise RuntimeError("generated waveform contains NaN or infinity")
        if waveform.shape[1] == 1:
            waveform = np.repeat(waveform, 2, axis=1)
        if source_sample_rate != 48_000:
            tensor = torch.from_numpy(waveform.T)
            waveform = audio_functional.resample(tensor, source_sample_rate, 48_000).T.numpy()
        staged_path = output_path.with_name(f".{output_path.name}.{os.getpid()}.tmp")
        try:
            sf.write(staged_path, waveform, 48_000, format="WAV", subtype="PCM_24")
            os.replace(staged_path, output_path)
        finally:
            staged_path.unlink(missing_ok=True)

    wav = inspect_pcm24_wav(output_path)
    total_seconds = time.perf_counter() - started
    result = {
        "engine": ENGINE,
        "output_path": str(output_path.resolve()),
        **wav,
        "elapsed_seconds": total_seconds,
        "initialize_seconds": initialize_seconds,
        "generation_seconds": generation_seconds,
        "gpu_peak_allocated_bytes": int(torch.cuda.max_memory_allocated()),
        "gpu_peak_reserved_bytes": int(torch.cuda.max_memory_reserved()),
        "gpu_name": torch.cuda.get_device_name(0),
        "runtime_revision": RUNTIME_REVISION,
        "model_revision": MODEL_REVISION,
    }
    emit_progress(job_id, 1.0, "complete")
    return result


def _first_audio_path(items: list[dict[str, Any]]) -> Path:
    for item in items:
        candidate = item.get("path") or item.get("audio_path") or item.get("file")
        if candidate:
            path = Path(candidate).resolve()
            if path.is_file():
                return path
    raise RuntimeError("ACE-Step returned no readable audio path")


def main() -> int:
    configure_stdio()
    args = parse_args()
    job_id = "unknown"
    try:
        job = load_job(args.job)
        job_id, output_path, runtime, parameters = validate_job(job)
        emit_started(job_id)
        result = run_job(job_id, output_path, runtime, parameters)
        emit_result(job_id, result)
        return 0
    except WorkerInputError as error:
        emit_error(error.code, error.message)
        return 2
    except KeyboardInterrupt:
        emit_error("CANCELLED", f"job {job_id} was cancelled")
        return 130
    except Exception as error:  # noqa: BLE001 - worker boundary converts every failure
        torch_module = sys.modules.get("torch")
        oom_type = getattr(getattr(torch_module, "cuda", None), "OutOfMemoryError", ())
        if oom_type and isinstance(error, oom_type):
            emit_error("GPU_OOM", str(error))
            return 42
        traceback.print_exc(file=sys.stderr)
        emit_error("MUSIC_RUNTIME_ERROR", str(error))
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
