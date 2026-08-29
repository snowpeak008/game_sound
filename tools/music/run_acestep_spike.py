"""Run the pinned ACE-Step 1.5 turbo checkpoint without download fallback."""

from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
import os
import platform
import subprocess
import sys
import threading
import time
import traceback
from pathlib import Path
from typing import Any


_STARTED_AT = time.perf_counter()
_CURRENT_STAGE = "startup"


def configure_stdio_utf8() -> None:
    for stream in (sys.stdout, sys.stderr):
        reconfigure = getattr(stream, "reconfigure", None)
        if callable(reconfigure):
            reconfigure(encoding="utf-8", errors="replace")


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--checkpoints", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--duration", type=float, default=60.0)
    parser.add_argument("--seed", type=int, default=20260712)
    parser.add_argument("--inference-steps", type=int, default=8)
    parser.add_argument("--max-runtime-seconds", type=float, default=0.0)
    parser.add_argument(
        "--task-type",
        choices=("text2music", "repaint", "cover", "cover-nofsq", "extract", "lego", "complete"),
        default="text2music",
    )
    parser.add_argument("--instruction", default="Fill the audio semantic mask based on the given conditions:")
    parser.add_argument("--src-audio", type=Path)
    parser.add_argument("--reference-audio", type=Path)
    parser.add_argument("--repainting-start", type=float, default=0.0)
    parser.add_argument("--repainting-end", type=float, default=-1.0)
    parser.add_argument("--audio-cover-strength", type=float, default=1.0)
    parser.add_argument("--cover-noise-strength", type=float, default=0.0)
    parser.add_argument("--quantization", choices=("none", "int8_weight_only"), default="none")
    parser.add_argument("--vae-device", choices=("cpu", "gpu"), default="cpu")
    parser.add_argument("--lyrics", default="[Instrumental]")
    parser.add_argument("--lyrics-file", type=Path)
    parser.add_argument("--instrumental", action=argparse.BooleanOptionalAction, default=True)
    parser.add_argument("--vocal-language", default="instrumental")
    parser.add_argument("--bpm", type=int, default=112)
    parser.add_argument("--keyscale", default="D minor")
    parser.add_argument("--timesignature", default="4")
    parser.add_argument("--fade-in-duration", type=float, default=0.0)
    parser.add_argument("--fade-out-duration", type=float, default=0.0)
    parser.add_argument("--offload-dit-to-cpu", action="store_true")
    parser.add_argument("--no-offload-to-cpu", dest="offload_to_cpu", action="store_false")
    parser.set_defaults(offload_to_cpu=True)
    parser.add_argument("--thinking", action=argparse.BooleanOptionalAction, default=False)
    parser.add_argument("--lm-model-path", default="acestep-5Hz-lm-0.6B")
    parser.add_argument("--lm-backend", choices=("pt", "vllm"), default="pt")
    parser.add_argument("--lm-device", choices=("auto", "cuda", "cpu", "mps", "xpu"), default="cuda")
    parser.add_argument("--lm-offload-to-cpu", action=argparse.BooleanOptionalAction, default=False)
    parser.add_argument("--use-cot-metas", action=argparse.BooleanOptionalAction, default=True)
    parser.add_argument("--use-cot-caption", action=argparse.BooleanOptionalAction, default=True)
    parser.add_argument("--use-cot-lyrics", action=argparse.BooleanOptionalAction, default=False)
    parser.add_argument("--use-cot-language", action=argparse.BooleanOptionalAction, default=True)
    parser.add_argument("--use-constrained-decoding", action=argparse.BooleanOptionalAction, default=True)
    parser.add_argument("--lm-temperature", type=float, default=0.85)
    parser.add_argument("--lm-cfg-scale", type=float, default=2.0)
    parser.add_argument("--lm-top-k", type=int, default=0)
    parser.add_argument("--lm-top-p", type=float, default=0.9)
    parser.add_argument("--lm-negative-prompt", default="NO USER INPUT")
    parser.add_argument(
        "--caption",
        default=(
            "instrumental adaptive game soundtrack, mysterious electronic pulse, "
            "restrained percussion, seamless evolving texture, no vocals"
        ),
    )
    return parser.parse_args()


def utc_now() -> str:
    return dt.datetime.now(dt.timezone.utc).isoformat()


def elapsed_seconds() -> float:
    return time.perf_counter() - _STARTED_AT


def json_default(value: Any) -> str:
    return str(value)


def args_to_dict(args: argparse.Namespace) -> dict[str, Any]:
    result: dict[str, Any] = {}
    for key, value in vars(args).items():
        result[key] = str(value) if isinstance(value, Path) else value
    return result


def load_lyrics(args: argparse.Namespace) -> str:
    if args.lyrics_file is None:
        return args.lyrics
    return args.lyrics_file.read_text(encoding="utf-8")


def text_integrity(text: str) -> dict[str, Any]:
    encoded = text.encode("utf-8")
    return {
        "character_count": len(text),
        "utf8_byte_count": len(encoded),
        "sha256": hashlib.sha256(encoded).hexdigest(),
        "non_ascii_character_count": sum(1 for char in text if ord(char) > 127),
        "replacement_character_count": text.count("\ufffd"),
        "roundtrip_ok": encoded.decode("utf-8") == text,
    }


def write_json(path: Path, payload: dict[str, Any]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(
        json.dumps(payload, ensure_ascii=False, indent=2, default=json_default) + "\n",
        encoding="utf-8",
    )


def emit_event(output: Path, stage: str, payload: dict[str, Any] | None = None) -> None:
    global _CURRENT_STAGE
    _CURRENT_STAGE = stage
    output.mkdir(parents=True, exist_ok=True)
    record: dict[str, Any] = {
        "ts": utc_now(),
        "elapsed_seconds": elapsed_seconds(),
        "stage": stage,
    }
    if payload:
        record.update(payload)
    line = json.dumps(record, ensure_ascii=False, default=json_default)
    with (output / "acestep-events.jsonl").open("a", encoding="utf-8") as handle:
        handle.write(line + "\n")
    print(line, flush=True)


def nvidia_smi_snapshot() -> dict[str, Any]:
    command = [
        "nvidia-smi",
        "--query-gpu=name,memory.total,memory.used,memory.free,utilization.gpu,temperature.gpu,power.draw,driver_version",
        "--format=csv,noheader,nounits",
    ]
    try:
        result = subprocess.run(command, capture_output=True, check=False, text=True, timeout=10)
    except Exception as exc:  # pragma: no cover - diagnostic best effort
        return {"available": False, "error": f"{type(exc).__name__}: {exc}"}
    if result.returncode != 0:
        return {"available": False, "returncode": result.returncode, "stderr": result.stderr.strip()}
    fields = [field.strip() for field in result.stdout.strip().split(",", maxsplit=7)]
    keys = (
        "name",
        "memory_total_mib",
        "memory_used_mib",
        "memory_free_mib",
        "utilization_gpu_percent",
        "temperature_c",
        "power_draw_w",
        "driver_version",
    )
    return {"available": True, **dict(zip(keys, fields, strict=False))}


def torch_snapshot() -> dict[str, Any]:
    torch_module = sys.modules.get("torch")
    if torch_module is None:
        return {"loaded": False}
    snapshot: dict[str, Any] = {"loaded": True}
    try:
        snapshot["cuda_available"] = bool(torch_module.cuda.is_available())
        if snapshot["cuda_available"]:
            snapshot["gpu"] = torch_module.cuda.get_device_name(0)
            snapshot["gpu_total_bytes"] = torch_module.cuda.get_device_properties(0).total_memory
            snapshot["cuda_allocated_bytes"] = torch_module.cuda.memory_allocated()
            snapshot["cuda_reserved_bytes"] = torch_module.cuda.memory_reserved()
            snapshot["max_cuda_allocated_bytes"] = torch_module.cuda.max_memory_allocated()
            snapshot["max_cuda_reserved_bytes"] = torch_module.cuda.max_memory_reserved()
    except Exception as exc:  # pragma: no cover - diagnostic best effort
        snapshot["error"] = f"{type(exc).__name__}: {exc}"
    return snapshot


def runtime_snapshot() -> dict[str, Any]:
    return {
        "pid": os.getpid(),
        "python": sys.version,
        "platform": platform.platform(),
        "stage": _CURRENT_STAGE,
        "elapsed_seconds": elapsed_seconds(),
        "nvidia_smi": nvidia_smi_snapshot(),
        "torch": torch_snapshot(),
    }


def write_failure(output: Path, code: str, message: str, extra: dict[str, Any] | None = None) -> None:
    error: dict[str, Any] = {"code": code, "message": message}
    if extra:
        error.update(extra)
    payload = {
        "ok": False,
        "task": "P0-020",
        "stage": _CURRENT_STAGE,
        "elapsed_seconds": elapsed_seconds(),
        "error": error,
        "runtime": runtime_snapshot(),
    }
    write_json(output / "acestep-failure.json", payload)
    emit_event(output, "failure", {"error": error})


def start_watchdog(args: argparse.Namespace) -> threading.Timer | None:
    if args.max_runtime_seconds <= 0:
        return None

    def on_timeout() -> None:
        write_failure(
            args.output,
            "MUSIC_RUNTIME_TIMEOUT",
            f"ACE-Step run exceeded {args.max_runtime_seconds:.1f} seconds.",
            {"timeout_seconds": args.max_runtime_seconds, "timed_out_stage": _CURRENT_STAGE},
        )
        os._exit(124)

    timer = threading.Timer(args.max_runtime_seconds, on_timeout)
    timer.daemon = True
    timer.start()
    return timer


def configure_offline(source: Path, checkpoints: Path, vae_device: str) -> None:
    os.environ.update(
        {
            "HF_HUB_OFFLINE": "1",
            "TRANSFORMERS_OFFLINE": "1",
            "HF_HUB_DISABLE_TELEMETRY": "1",
            "DO_NOT_TRACK": "1",
            "TOKENIZERS_PARALLELISM": "false",
            "ACESTEP_CHECKPOINTS_DIR": str(checkpoints.resolve()),
            "ACESTEP_VAE_ON_CPU": "1" if vae_device == "cpu" else "0",
            "MAX_CUDA_VRAM": "8",
            "PYTORCH_CUDA_ALLOC_CONF": "expandable_segments:True",
        }
    )
    sys.path.insert(0, str(source.resolve()))


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def audio_entries(result_audios: list[dict[str, Any]]) -> list[dict[str, Any]]:
    entries: list[dict[str, Any]] = []
    for item in result_audios:
        audio_path = item.get("path") or item.get("audio_path") or item.get("file")
        if not audio_path:
            entries.append({"raw": item, "error": "missing path/audio_path/file"})
            continue
        path = Path(audio_path).resolve()
        entry: dict[str, Any] = {"path": str(path)}
        if path.is_file():
            entry["bytes"] = path.stat().st_size
            entry["sha256"] = sha256_file(path)
        else:
            entry["exists"] = False
        entries.append(entry)
    return entries


def run(args: argparse.Namespace) -> int:
    args.output.mkdir(parents=True, exist_ok=True)
    audio_to_audio_tasks = {"repaint", "cover", "cover-nofsq", "extract", "lego", "complete"}
    if args.task_type in audio_to_audio_tasks and args.src_audio is None:
        write_failure(
            args.output,
            "MUSIC_SRC_AUDIO_REQUIRED",
            f"task_type={args.task_type} requires --src-audio.",
            {"task_type": args.task_type},
        )
        return 2
    for label, path in (("src_audio", args.src_audio), ("reference_audio", args.reference_audio)):
        if path is not None and not path.is_file():
            write_failure(
                args.output,
                "MUSIC_AUDIO_INPUT_MISSING",
                f"{label} file is missing.",
                {"input": label, "path": str(path)},
            )
            return 2
    lyrics = load_lyrics(args)
    write_json(
        args.output / "acestep-attempt.json",
        {
            "task": "P0-020",
            "ts": utc_now(),
            "args": args_to_dict(args),
            "request": {
                "caption": args.caption,
                "lyrics": lyrics,
                "lyrics_sha256": hashlib.sha256(lyrics.encode("utf-8")).hexdigest(),
                "lyrics_utf8_integrity": text_integrity(lyrics),
                "caption_utf8_integrity": text_integrity(args.caption),
                "task_type": args.task_type,
                "instruction": args.instruction,
                "src_audio": str(args.src_audio) if args.src_audio else None,
                "reference_audio": str(args.reference_audio) if args.reference_audio else None,
                "repainting_start": args.repainting_start,
                "repainting_end": args.repainting_end,
                "instrumental": args.instrumental,
                "vocal_language": args.vocal_language,
                "bpm": args.bpm,
                "keyscale": args.keyscale,
                "timesignature": args.timesignature,
                "duration": args.duration,
                "thinking": args.thinking,
                "lm_model_path": args.lm_model_path,
                "lm_backend": args.lm_backend,
            },
            "runtime": runtime_snapshot(),
        },
    )
    emit_event(args.output, "configure_offline", {"args": args_to_dict(args)})
    configure_offline(args.source, args.checkpoints, args.vae_device)

    emit_event(args.output, "import_dependencies")
    import torch
    from transformers import AutoModel

    from acestep.handler import AceStepHandler
    from acestep.inference import GenerationConfig, GenerationParams, generate_music
    from acestep.llm_inference import LLMHandler

    required = (
        "acestep-v15-turbo/config.json",
        "acestep-v15-turbo/model.safetensors",
        "acestep-v15-turbo/silence_latent.pt",
        "Qwen3-Embedding-0.6B/config.json",
        "Qwen3-Embedding-0.6B/model.safetensors",
        "Qwen3-Embedding-0.6B/tokenizer.json",
        "vae/config.json",
        "vae/diffusion_pytorch_model.safetensors",
    )
    missing = [relative for relative in required if not (args.checkpoints / relative).is_file()]
    if missing:
        write_failure(args.output, "MUSIC_ASSET_MISSING", "Required ACE-Step files are missing.", {"files": missing})
        return 2
    if args.thinking:
        lm_required = (
            f"{args.lm_model_path}/config.json",
            f"{args.lm_model_path}/model.safetensors",
            f"{args.lm_model_path}/tokenizer.json",
        )
        lm_missing = [relative for relative in lm_required if not (args.checkpoints / relative).is_file()]
        if lm_missing:
            write_failure(
                args.output,
                "MUSIC_LM_ASSET_MISSING",
                "Required ACE-Step LM files are missing.",
                {"files": lm_missing, "lm_model_path": args.lm_model_path},
            )
            return 2
    if not torch.cuda.is_available():
        write_failure(args.output, "MUSIC_CUDA_UNAVAILABLE", "torch.cuda.is_available() returned false.")
        return 2

    original_from_pretrained = AutoModel.from_pretrained

    def local_low_memory_from_pretrained(*model_args: Any, **model_kwargs: Any) -> Any:
        model_kwargs["local_files_only"] = True
        model_kwargs["low_cpu_mem_usage"] = True
        model_kwargs["device_map"] = {"": "cuda"}
        return original_from_pretrained(*model_args, **model_kwargs)

    AutoModel.from_pretrained = local_low_memory_from_pretrained

    class OfflineAceStepHandler(AceStepHandler):
        def _ensure_models_present(self, *, checkpoint_path, config_path, prefer_source, vae_variant=None):
            del checkpoint_path, config_path, prefer_source, vae_variant
            return None

        @staticmethod
        def _sync_model_code_if_needed(config_path, checkpoint_path):
            del config_path, checkpoint_path

    torch.cuda.empty_cache()
    torch.cuda.reset_peak_memory_stats()
    started = time.perf_counter()
    handler = OfflineAceStepHandler()
    init_started = time.perf_counter()
    emit_event(
        args.output,
        "initialize_service_start",
        {
            "quantization": None if args.quantization == "none" else args.quantization,
            "offload_to_cpu": args.offload_to_cpu,
            "offload_dit_to_cpu": args.offload_dit_to_cpu,
            "vae_device": args.vae_device,
            "runtime": runtime_snapshot(),
        },
    )
    status, enabled = handler.initialize_service(
        project_root=str(args.source),
        config_path="acestep-v15-turbo",
        device="cuda",
        use_flash_attention=False,
        compile_model=False,
        offload_to_cpu=args.offload_to_cpu,
        offload_dit_to_cpu=args.offload_dit_to_cpu,
        quantization=None if args.quantization == "none" else args.quantization,
        prefer_source=None,
        use_mlx_dit=False,
        vae_checkpoint="official",
    )
    init_seconds = time.perf_counter() - init_started
    emit_event(
        args.output,
        "initialize_service_end",
        {"enabled": enabled, "status": status, "init_seconds": init_seconds, "runtime": runtime_snapshot()},
    )
    if not enabled:
        write_failure(args.output, "MUSIC_INIT_FAILED", status)
        return 2
    llm_handler = None
    if args.thinking:
        emit_event(
            args.output,
            "initialize_lm_start",
            {
                "lm_model_path": args.lm_model_path,
                "lm_backend": args.lm_backend,
                "lm_device": args.lm_device,
                "lm_offload_to_cpu": args.lm_offload_to_cpu,
                "runtime": runtime_snapshot(),
            },
        )
        llm_handler = LLMHandler()
        lm_status, lm_enabled = llm_handler.initialize(
            checkpoint_dir=str(args.checkpoints),
            lm_model_path=args.lm_model_path,
            backend=args.lm_backend,
            device=args.lm_device,
            offload_to_cpu=args.lm_offload_to_cpu,
            dtype=None,
        )
        emit_event(
            args.output,
            "initialize_lm_end",
            {"enabled": lm_enabled, "status": lm_status, "runtime": runtime_snapshot()},
        )
        if not lm_enabled:
            write_failure(args.output, "MUSIC_LM_INIT_FAILED", lm_status)
            return 2

    params = GenerationParams(
        task_type=args.task_type,
        instruction=args.instruction,
        reference_audio=str(args.reference_audio) if args.reference_audio else None,
        src_audio=str(args.src_audio) if args.src_audio else None,
        caption=args.caption,
        lyrics=lyrics,
        instrumental=args.instrumental,
        vocal_language=args.vocal_language,
        bpm=args.bpm,
        keyscale=args.keyscale,
        timesignature=args.timesignature,
        duration=args.duration,
        fade_in_duration=args.fade_in_duration,
        fade_out_duration=args.fade_out_duration,
        inference_steps=args.inference_steps,
        seed=args.seed,
        thinking=args.thinking,
        lm_temperature=args.lm_temperature,
        lm_cfg_scale=args.lm_cfg_scale,
        lm_top_k=args.lm_top_k,
        lm_top_p=args.lm_top_p,
        lm_negative_prompt=args.lm_negative_prompt,
        use_cot_metas=args.thinking and args.use_cot_metas,
        use_cot_caption=args.thinking and args.use_cot_caption,
        use_cot_lyrics=args.thinking and args.use_cot_lyrics,
        use_cot_language=args.thinking and args.use_cot_language,
        use_constrained_decoding=args.thinking and args.use_constrained_decoding,
        repainting_start=args.repainting_start,
        repainting_end=args.repainting_end,
        audio_cover_strength=args.audio_cover_strength,
        cover_noise_strength=args.cover_noise_strength,
        dcw_enabled=False,
        enable_normalization=False,
    )
    config = GenerationConfig(
        batch_size=1,
        use_random_seed=False,
        seeds=[args.seed],
        audio_format="wav",
    )
    generation_started = time.perf_counter()
    emit_event(
        args.output,
        "generate_music_start",
        {
            "duration": args.duration,
            "seed": args.seed,
            "inference_steps": args.inference_steps,
            "runtime": runtime_snapshot(),
        },
    )
    result = generate_music(handler, llm_handler, params, config, save_dir=str(args.output))
    generation_seconds = time.perf_counter() - generation_started
    emit_event(
        args.output,
        "generate_music_end",
        {
            "success": result.success,
            "audio_count": len(result.audios or []),
            "status": result.status_message,
            "error": result.error,
            "generation_seconds": generation_seconds,
            "runtime": runtime_snapshot(),
        },
    )
    total_seconds = time.perf_counter() - started
    if not result.success or not result.audios:
        write_failure(
            args.output,
            "MUSIC_GENERATION_FAILED",
            result.error or result.status_message,
            {"status": result.status_message},
        )
        return 2

    audios = audio_entries(result.audios)
    audio_paths = [item["path"] for item in audios if "path" in item]
    metrics = {
        "ok": True,
        "task": "P0-020",
        "runtime_revision": "dce621408bee8c31b4fcf4811682eb9359e1bc94",
        "model_revision": "19671f406d603126926c1b7e2adc169acbcade22",
        "profile": f"rtx-3060-ti-8gb-dit-only-{args.quantization}-offload",
        "gpu": torch.cuda.get_device_name(0),
        "gpu_total_bytes": torch.cuda.get_device_properties(0).total_memory,
        "init_seconds": init_seconds,
        "generation_seconds": generation_seconds,
        "total_seconds": total_seconds,
        "target_audio_seconds": args.duration,
        "rtf": generation_seconds / args.duration,
        "task_type": args.task_type,
        "caption": args.caption,
        "lyrics_sha256": hashlib.sha256(lyrics.encode("utf-8")).hexdigest(),
        "lyrics_character_count": len(lyrics),
        "src_audio": str(args.src_audio) if args.src_audio else None,
        "reference_audio": str(args.reference_audio) if args.reference_audio else None,
        "repainting_start": args.repainting_start,
        "repainting_end": args.repainting_end,
        "instrumental": args.instrumental,
        "vocal_language": args.vocal_language,
        "bpm": args.bpm,
        "keyscale": args.keyscale,
        "timesignature": args.timesignature,
        "max_cuda_allocated_bytes": torch.cuda.max_memory_allocated(),
        "max_cuda_reserved_bytes": torch.cuda.max_memory_reserved(),
        "seed": args.seed,
        "inference_steps": args.inference_steps,
        "thinking": args.thinking,
        "lm_loaded": llm_handler is not None,
        "lm_model_path": args.lm_model_path if llm_handler is not None else None,
        "lm_backend": args.lm_backend if llm_handler is not None else None,
        "quantization": None if args.quantization == "none" else args.quantization,
        "offload_to_cpu": args.offload_to_cpu,
        "offload_dit_to_cpu": args.offload_dit_to_cpu,
        "vae_device": args.vae_device,
        "audio_paths": audio_paths,
        "audio_files": audios,
        "status": result.status_message,
        "runtime": runtime_snapshot(),
    }
    write_json(args.output / "acestep-metrics.json", metrics)
    emit_event(args.output, "success", {"metrics_path": str((args.output / "acestep-metrics.json").resolve())})
    print(json.dumps(metrics, ensure_ascii=False, default=json_default), flush=True)
    return 0


def main() -> int:
    configure_stdio_utf8()
    args = parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    watchdog = start_watchdog(args)
    try:
        return run(args)
    except Exception as exc:
        write_failure(
            args.output,
            "MUSIC_RUNTIME_ERROR",
            str(exc),
            {"exception_type": type(exc).__name__, "traceback": traceback.format_exc()},
        )
        return 1
    finally:
        if watchdog is not None:
            watchdog.cancel()


if __name__ == "__main__":
    raise SystemExit(main())
