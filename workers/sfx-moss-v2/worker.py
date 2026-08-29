"""Offline MOSS-SoundEffect v2 sidecar for Timbre SFX provider jobs."""

from __future__ import annotations

import argparse
import contextlib
import json
import math
import os
from pathlib import Path
import shutil
import sys
import tempfile
import time
import traceback
from typing import Any


sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "shared"))

from engine_protocol import (  # noqa: E402
    WorkerInputError,
    cast_floating_module_preserving_complex,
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
    sha256_file,
    validate_job_envelope,
)
from sfx_mastering import (  # noqa: E402
    SfxMasteringError,
    apply_mastering,
    canonical_json,
    profile_by_id,
)


ENGINE = "sfx_provider"
PROVIDER_ENGINE = "moss-soundeffect-v2"
MODEL_REVISION = "e35df4d82fbe87fcd5d14e5d100e349c0c3c076d"
RUNTIME_REVISION = "58b20a0d5fcc6766658d50967a90a9d890009a46"
EXPECTED_ARTIFACTS = {
    "transformer/diffusion_pytorch_model.safetensors": (
        5_664_274_560,
        "bda86e4d6730ff47cea47851d219880191e9d21d4d264b21a6ffe7cb2db9dfb0",
    ),
    "text_encoder/model-00001-of-00002.safetensors": (
        3_441_185_608,
        "169ad53ec313c3a34b06c0809216e4fc072cce444a5d4ff2b59690d064130ed5",
    ),
    "text_encoder/model-00002-of-00002.safetensors": (
        622_329_984,
        "912becff8d60672aa8628ef08c05898d9adf17c2ad4ae3caf99b065622fdeff9",
    ),
    "vae/vae_128d_48k.pth": (
        1_486_465_965,
        "07e6139ff33bd21ba8a7a7f40ed24aab13ac0d100cd686f8a9f3e03dc5251cb1",
    ),
}


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Run one offline Timbre MOSS v2 SFX job")
    parser.add_argument("--job", required=True, help="UTF-8 JSON job path, or - for stdin")
    return parser.parse_args()


def _require_sha256(value: Any, field: str) -> str:
    normalized = require_string(value, field, minimum=64, maximum=64)
    if any(character not in "0123456789abcdef" for character in normalized):
        raise WorkerInputError("INVALID_REQUEST", f"{field} must be lowercase SHA-256")
    return normalized


def validate_job(
    job: dict[str, Any],
) -> tuple[str, Path, dict[str, Any], dict[str, Any], dict[str, Any]]:
    job_id, output_path = validate_job_envelope(job, ENGINE, optional_fields={"settings"})
    runtime = expect_object(
        job["runtime"],
        "runtime",
        required={"model_root", "verify_model_hashes", "verified_pack_manifest_sha256"},
    )
    parameters = expect_object(
        job["parameters"],
        "parameters",
        required={
            "prompt",
            "negative_prompt",
            "duration_seconds",
            "seed",
            "mastering_profile",
        },
    )
    settings = expect_object(
        job.get("settings"),
        "settings",
        required={
            "provider_engine",
            "steps",
            "cfg_milli",
            "sigma_shift_milli",
            "cpu_offload",
            "max_inference_ms",
        },
    )
    provider_engine = require_string(settings["provider_engine"], "settings.provider_engine")
    if provider_engine != PROVIDER_ENGINE:
        raise WorkerInputError(
            "PROVIDER_MISMATCH",
            f"MOSS worker cannot execute provider_engine={provider_engine}",
        )
    model_root = require_existing_directory(runtime["model_root"], "runtime.model_root")
    missing = [
        relative_path
        for relative_path in EXPECTED_ARTIFACTS
        if not (model_root / relative_path).is_file()
    ]
    if missing:
        raise WorkerInputError("ASSET_MISSING", f"MOSS v2 assets are missing: {', '.join(missing)}")

    normalized_runtime = {
        "model_root": model_root,
        "verify_model_hashes": require_bool(
            runtime["verify_model_hashes"], "runtime.verify_model_hashes"
        ),
        "verified_pack_manifest_sha256": _require_sha256(
            runtime["verified_pack_manifest_sha256"],
            "runtime.verified_pack_manifest_sha256",
        ),
    }
    normalized_parameters = {
        "prompt": require_string(parameters["prompt"], "parameters.prompt", maximum=1200),
        "negative_prompt": require_string(
            parameters["negative_prompt"],
            "parameters.negative_prompt",
            minimum=0,
            maximum=1200,
        ),
        "duration_seconds": require_number(
            parameters["duration_seconds"], "parameters.duration_seconds", 0.1, 30.0
        ),
        "seed": require_int(parameters["seed"], "parameters.seed", 0, 9_223_372_036_854_775_807),
        "mastering_profile": require_string(
            parameters["mastering_profile"], "parameters.mastering_profile", maximum=64
        ),
    }
    profile_by_id(normalized_parameters["mastering_profile"])
    normalized_settings = {
        "provider_engine": provider_engine,
        "steps": require_int(settings["steps"], "settings.steps", 1, 100),
        "cfg_scale": require_int(settings["cfg_milli"], "settings.cfg_milli", 0, 30_000)
        / 1_000.0,
        "sigma_shift": require_int(
            settings["sigma_shift_milli"], "settings.sigma_shift_milli", 1, 30_000
        )
        / 1_000.0,
        "cpu_offload": require_bool(settings["cpu_offload"], "settings.cpu_offload"),
        "max_inference_ms": require_int(
            settings["max_inference_ms"], "settings.max_inference_ms", 100, 30_000
        ),
    }
    if not normalized_settings["cpu_offload"]:
        raise WorkerInputError("VRAM_POLICY_REQUIRED", "MOSS v2 requires staged CPU offload")
    minimum_inference_ms = math.ceil(normalized_parameters["duration_seconds"]) * 1_000
    if normalized_settings["max_inference_ms"] != minimum_inference_ms:
        raise WorkerInputError(
            "DURATION_POLICY_MISMATCH",
            "max_inference_ms must equal ceil(duration_seconds) * 1000",
        )
    return job_id, output_path, normalized_runtime, normalized_parameters, normalized_settings


def _verify_artifacts(model_root: Path) -> None:
    for relative_path, (expected_bytes, expected_sha256) in EXPECTED_ARTIFACTS.items():
        artifact = model_root / relative_path
        if artifact.stat().st_size != expected_bytes:
            raise WorkerInputError("ASSET_HASH_MISMATCH", f"MOSS byte size mismatch: {relative_path}")
        if sha256_file(artifact) != expected_sha256:
            raise WorkerInputError("ASSET_HASH_MISMATCH", f"MOSS SHA-256 mismatch: {relative_path}")


def run_job(
    job_id: str,
    output_path: Path,
    runtime: dict[str, Any],
    parameters: dict[str, Any],
    settings: dict[str, Any],
) -> dict[str, Any]:
    configure_offline_environment()
    os.environ.setdefault("CUBLAS_WORKSPACE_CONFIG", ":4096:8")
    emit_progress(job_id, 0.05, "verify_assets")
    hashes_verified = False
    model_root: Path = runtime["model_root"]
    if runtime["verify_model_hashes"]:
        _verify_artifacts(model_root)
        hashes_verified = True

    emit_progress(job_id, 0.1, "import_dependencies")
    with contextlib.redirect_stdout(sys.stderr):
        import numpy as np
        import soundfile as sf
        import torch
        import torchaudio.functional as audio_functional

        from moss_soundeffect_v2 import MossSoundEffectPipeline

    if not torch.cuda.is_available():
        raise WorkerInputError("CUDA_UNAVAILABLE", "torch.cuda.is_available() returned false")
    device = torch.device("cuda")
    torch.backends.cudnn.benchmark = False
    torch.backends.cudnn.deterministic = True
    torch.use_deterministic_algorithms(True, warn_only=True)
    torch.cuda.empty_cache()
    torch.cuda.reset_peak_memory_stats(device)

    started = time.perf_counter()
    emit_progress(job_id, 0.2, "initialize_model")
    load_started = time.perf_counter()
    with contextlib.redirect_stdout(sys.stderr):
        pipeline = MossSoundEffectPipeline.from_pretrained(
            str(model_root),
            torch_dtype=torch.bfloat16,
            device="cpu",
            local_files_only=True,
        )
        cast_floating_module_preserving_complex(pipeline.engine.dit, torch.bfloat16)
        pipeline.engine.device = device
        pipeline.engine.torch_dtype = torch.bfloat16
        pipeline.engine.vram_management_enabled = True
    initialize_seconds = time.perf_counter() - load_started

    emit_progress(job_id, 0.45, "generate_audio")
    generation_started = time.perf_counter()
    with torch.inference_mode(), contextlib.redirect_stdout(sys.stderr):
        audio = pipeline(
            prompt=parameters["prompt"],
            seconds=parameters["duration_seconds"],
            num_inference_steps=settings["steps"],
            cfg_scale=settings["cfg_scale"],
            sigma_shift=settings["sigma_shift"],
            seed=parameters["seed"],
            negative_prompt=parameters["negative_prompt"],
            max_inference_seconds=settings["max_inference_ms"] // 1_000,
        )
    torch.cuda.synchronize(device)
    generation_seconds = time.perf_counter() - generation_started
    waveform = audio[0].detach().to(torch.float32).cpu()
    del audio
    if waveform.ndim != 2 or waveform.shape[0] != 1 or waveform.shape[1] == 0:
        raise RuntimeError(f"unexpected generated waveform shape: {tuple(waveform.shape)}")
    if not bool(torch.isfinite(waveform).all()):
        raise RuntimeError("generated waveform contains NaN or infinity")
    if int(pipeline.sample_rate) != 48_000:
        waveform = audio_functional.resample(waveform, int(pipeline.sample_rate), 48_000)
    raw_waveform = waveform.repeat(2, 1)
    raw_output_waveform = raw_waveform.T.numpy()
    if not bool(np.isfinite(raw_output_waveform).all()):
        raise RuntimeError("resampled waveform contains NaN or infinity")

    emit_progress(job_id, 0.82, "master_sfx")
    mastered = apply_mastering(
        raw_waveform,
        48_000,
        parameters["mastering_profile"],
        torch_module=torch,
        audio_functional=audio_functional,
    )
    if not mastered.passed:
        raise SfxMasteringError(
            "SFX_MASTERING_REJECTED",
            f"profile {mastered.profile_id} rejected the generated waveform: "
            f"{', '.join(mastered.failure_reasons)}",
            {"failure_reasons": list(mastered.failure_reasons)},
        )
    final_output_waveform = mastered.waveform.T.cpu().numpy()
    if not bool(np.isfinite(final_output_waveform).all()):
        raise SfxMasteringError(
            "SFX_MASTERING_OUTPUT_INVALID", "mastered waveform contains NaN or infinity"
        )

    emit_progress(job_id, 0.9, "write_mastered_pcm24")
    output_path.parent.mkdir(parents=True, exist_ok=True)
    raw_output_path = output_path.with_name(f"{output_path.stem}.raw.wav")
    audit_output_path = output_path.with_name(f"{output_path.stem}.mastering.json")
    stage_root = Path(
        tempfile.mkdtemp(prefix=f".{output_path.stem}.mastering-stage-", dir=output_path.parent)
    )
    published_paths: list[Path] = []
    try:
        staged_raw = stage_root / raw_output_path.name
        staged_final = stage_root / output_path.name
        staged_audit = stage_root / audit_output_path.name
        sf.write(staged_raw, raw_output_waveform, 48_000, format="WAV", subtype="PCM_24")
        sf.write(staged_final, final_output_waveform, 48_000, format="WAV", subtype="PCM_24")
        raw_wav = inspect_pcm24_wav(staged_raw)
        final_wav = inspect_pcm24_wav(staged_final)
        raw_sha256 = sha256_file(staged_raw)
        mastered_sha256 = sha256_file(staged_final)
        audit = {
            "schema_version": "1.0.0",
            "policy_version": mastered.policy_version,
            "profile": mastered.profile_id,
            "profile_fingerprint": mastered.profile_fingerprint,
            "engine": ENGINE,
            "runtime_revision": RUNTIME_REVISION,
            "model_revision": MODEL_REVISION,
            "request_fingerprint": _request_fingerprint(parameters, settings, runtime),
            "raw_file_name": raw_output_path.name,
            "raw_sha256": raw_sha256,
            "raw_audio": raw_wav,
            "mastered_file_name": output_path.name,
            "mastered_sha256": mastered_sha256,
            "mastered_audio": final_wav,
            "raw_metrics": mastered.raw_metrics,
            "final_metrics": mastered.final_metrics,
            "actions": list(mastered.actions),
            "passed": True,
            "failure_reasons": [],
        }
        staged_audit.write_bytes(
            json.dumps(audit, ensure_ascii=False, indent=2, sort_keys=True).encode("utf-8") + b"\n"
        )
        audit_sha256 = sha256_file(staged_audit)
        os.replace(staged_raw, raw_output_path)
        published_paths.append(raw_output_path)
        os.replace(staged_audit, audit_output_path)
        published_paths.append(audit_output_path)
        os.replace(staged_final, output_path)
        published_paths.append(output_path)
    except Exception:
        for published_path in reversed(published_paths):
            published_path.unlink(missing_ok=True)
        raise
    finally:
        shutil.rmtree(stage_root, ignore_errors=True)

    wav = inspect_pcm24_wav(output_path)
    result = {
        "engine": ENGINE,
        "output_path": str(output_path.resolve()),
        **wav,
        "elapsed_seconds": time.perf_counter() - started,
        "initialize_seconds": initialize_seconds,
        "generation_seconds": generation_seconds,
        "gpu_peak_allocated_bytes": int(torch.cuda.max_memory_allocated(device)),
        "gpu_peak_reserved_bytes": int(torch.cuda.max_memory_reserved(device)),
        "gpu_name": torch.cuda.get_device_name(device),
        "runtime_revision": RUNTIME_REVISION,
        "model_revision": MODEL_REVISION,
        "model_hashes_verified": hashes_verified,
        "mastering": {
            "policyVersion": mastered.policy_version,
            "profile": mastered.profile_id,
            "profileFingerprint": mastered.profile_fingerprint,
            "rawWavPath": str(raw_output_path.resolve()),
            "rawSha256": raw_sha256,
            "masteredSha256": mastered_sha256,
            "auditJsonPath": str(audit_output_path.resolve()),
            "auditSha256": audit_sha256,
            "rawMetrics": _metrics_wire(mastered.raw_metrics),
            "finalMetrics": _metrics_wire(mastered.final_metrics),
            "actionCount": len(mastered.actions),
            "passed": True,
        },
    }
    emit_progress(job_id, 1.0, "complete")
    return result


def _request_fingerprint(
    parameters: dict[str, Any], settings: dict[str, Any], runtime: dict[str, Any]
) -> str:
    import hashlib

    identity = {
        "parameters": parameters,
        "provider_engine": settings["provider_engine"],
        "steps": settings["steps"],
        "cfg_milli": round(settings["cfg_scale"] * 1_000),
        "sigma_shift_milli": round(settings["sigma_shift"] * 1_000),
        "max_inference_ms": settings["max_inference_ms"],
        "verified_pack_manifest_sha256": runtime["verified_pack_manifest_sha256"],
    }
    return hashlib.sha256(canonical_json(identity)).hexdigest()


def _metrics_wire(metrics: dict[str, float | int]) -> dict[str, float | int]:
    return {
        "peakDbfs": metrics["peak_dbfs"],
        "rmsDbfs": metrics["rms_dbfs"],
        "clipSampleCount": metrics["clip_sample_count"],
        "subBassRatio": metrics["sub_bass_ratio"],
        "bodyRatio": metrics["body_ratio"],
        "presenceRatio": metrics["presence_ratio"],
        "harshBandRatio": metrics["harsh_band_ratio"],
        "harshCenterHz": metrics["harsh_center_hz"],
        "dominantFrequencyHz": metrics["dominant_frequency_hz"],
    }


def main() -> int:
    configure_stdio()
    args = parse_args()
    job_id = "unknown"
    try:
        job = load_job(args.job)
        job_id, output_path, runtime, parameters, settings = validate_job(job)
        emit_started(job_id)
        result = run_job(job_id, output_path, runtime, parameters, settings)
        emit_result(job_id, result)
        return 0
    except WorkerInputError as error:
        emit_error(error.code, error.message)
        return 2
    except SfxMasteringError as error:
        emit_error(error.code, str(error))
        return 3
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
        emit_error("SFX_RUNTIME_ERROR", str(error))
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
