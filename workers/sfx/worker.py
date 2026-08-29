"""Offline Stable Audio 3 sidecar for Timbre sound-effect generation."""

from __future__ import annotations

import argparse
import contextlib
import copy
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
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
    sha256_file,
    validate_job_envelope,
)
from sfx_mastering import (  # noqa: E402
    SfxMasteringError,
    apply_mastering,
    canonical_json,
    profile_by_id,
)


LEGACY_ENGINE = "stable_audio_3"
PROVIDER_ENGINE = "sfx_provider"
MODEL_REVISION = "ae12755283df9d62ca39a9b050a39a0b607b8c20"
RUNTIME_REVISION = "9ae61a0ae72fb22c80caf00378c61882fff25921"
MODEL_SHA256 = "ed9cf1b6172f1a8c2921a9560c21109ff3239524563ced9dce6dcdef41e2f515"
T5_SHA256 = "9b05ea5a4f211d023832f706fb2c0e83e4fc721b6da35ab69ceb0b55eb7800d3"

# The production sidecar still handles one job per process.  Bounded qualification tools may
# call run_job repeatedly in the same serial process; retain the already verified model session
# there so an eight-item frozen batch does not reload 9+ GiB of weights eight times.
_IN_PROCESS_MODEL_SESSION: tuple[tuple[str, ...], Any, Any] | None = None


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Run one offline Timbre Stable Audio 3 job")
    parser.add_argument("--job", required=True, help="UTF-8 JSON job path, or - for stdin")
    return parser.parse_args()


def validate_job(
    job: dict[str, Any],
) -> tuple[str, Path, dict[str, Any], dict[str, Any], dict[str, str]]:
    engine = job.get("engine")
    if not isinstance(engine, str) or engine not in {LEGACY_ENGINE, PROVIDER_ENGINE}:
        raise WorkerInputError("JOB_ENGINE_MISMATCH", "engine must be stable_audio_3 or sfx_provider")
    job_id, output_path = validate_job_envelope(
        job,
        engine,
        optional_fields={"settings"} if engine == PROVIDER_ENGINE else None,
    )
    if engine == LEGACY_ENGINE:
        runtime = expect_object(
            job["runtime"],
            "runtime",
            required={"model_root"},
            optional={"verify_model_hashes"},
        )
        parameters = expect_object(
            job["parameters"],
            "parameters",
            required={
                "prompt",
                "negative_prompt",
                "duration_seconds",
                "seed",
                "steps",
                "cfg_scale",
                "mastering_profile",
            },
        )
    else:
        runtime = expect_object(
            job["runtime"],
            "runtime",
            required={
                "model_root",
                "verify_model_hashes",
                "verified_pack_manifest_sha256",
            },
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
            required={"provider_engine", "model_variant", "steps", "cfg_milli"},
        )
        if settings["provider_engine"] != "stable-audio-3":
            raise WorkerInputError("JOB_ENGINE_MISMATCH", "settings.provider_engine must be stable-audio-3")
        if settings["model_variant"] != "medium":
            raise WorkerInputError("JOB_INVALID", "this provider envelope requires model_variant medium")
        parameters = {
            **parameters,
            "steps": require_int(settings["steps"], "settings.steps", 1, 200),
            "cfg_scale": require_int(settings["cfg_milli"], "settings.cfg_milli", 0, 30_000)
            / 1_000.0,
        }
    model_root = require_existing_directory(runtime["model_root"], "runtime.model_root")
    required_files = (
        model_root / "model_config.json",
        model_root / "model.safetensors",
        model_root / "t5gemma-b-b-ul2" / "model.safetensors",
    )
    missing = [str(path) for path in required_files if not path.is_file()]
    if missing:
        raise WorkerInputError("ASSET_MISSING", f"Stable Audio 3 assets are missing: {', '.join(missing)}")
    normalized_runtime = {
        "model_root": model_root,
        "verify_model_hashes": require_bool(
            runtime.get("verify_model_hashes", False), "runtime.verify_model_hashes"
        ),
        "verified_pack_manifest_sha256": None,
    }
    if engine == PROVIDER_ENGINE:
        normalized_runtime["verified_pack_manifest_sha256"] = _require_sha256(
            runtime["verified_pack_manifest_sha256"],
            "runtime.verified_pack_manifest_sha256",
        )
    normalized_parameters = {
        "prompt": require_string(parameters["prompt"], "parameters.prompt", maximum=1200),
        "negative_prompt": require_string(
            parameters["negative_prompt"], "parameters.negative_prompt", minimum=0, maximum=1200
        ),
        "duration_seconds": require_number(
            parameters["duration_seconds"], "parameters.duration_seconds", 0.05, 120.0
        ),
        "seed": require_int(parameters["seed"], "parameters.seed", 1, 2_147_483_647),
        "steps": require_int(parameters["steps"], "parameters.steps", 1, 200),
        "cfg_scale": require_number(parameters["cfg_scale"], "parameters.cfg_scale", 0.0, 30.0),
        "mastering_profile": require_string(
            parameters["mastering_profile"], "parameters.mastering_profile", maximum=64
        ),
    }
    profile_by_id(normalized_parameters["mastering_profile"])
    identity = (
        {
            "engine": LEGACY_ENGINE,
            "model_variant": "small-sfx",
            "model_revision": MODEL_REVISION,
            "runtime_revision": RUNTIME_REVISION,
            "model_sha256": MODEL_SHA256,
            "text_encoder_sha256": T5_SHA256,
        }
        if engine == LEGACY_ENGINE
        else _load_model_identity(model_root, "medium")
    )
    return job_id, output_path, normalized_runtime, normalized_parameters, identity


def _require_sha256(value: Any, label: str) -> str:
    result = require_string(value, label, minimum=64, maximum=64)
    if re.fullmatch(r"[0-9a-f]{64}", result) is None:
        raise WorkerInputError("JOB_INVALID", f"{label} must be a lowercase SHA-256")
    return result


def _load_model_identity(model_root: Path, expected_variant: str) -> dict[str, str]:
    identity_path = model_root / "timbre-model-identity.v1.json"
    if not identity_path.is_file():
        raise WorkerInputError("ASSET_MISSING", "Stable Audio 3 model identity file is missing")
    try:
        raw = json.loads(identity_path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as error:
        raise WorkerInputError("ASSET_INVALID", f"Stable Audio 3 model identity is invalid: {error}") from error
    identity = expect_object(
        raw,
        "model_identity",
        required={
            "schema_version",
            "model_variant",
            "model_revision",
            "runtime_revision",
            "model_sha256",
            "text_encoder_sha256",
        },
    )
    if identity["schema_version"] != "1.0.0" or identity["model_variant"] != expected_variant:
        raise WorkerInputError("ASSET_INVALID", "Stable Audio 3 model identity variant is invalid")
    model_revision = require_string(identity["model_revision"], "model_identity.model_revision", maximum=128)
    runtime_revision = require_string(
        identity["runtime_revision"], "model_identity.runtime_revision", maximum=128
    )
    if any(character.isspace() or ord(character) < 0x20 for character in model_revision + runtime_revision):
        raise WorkerInputError("ASSET_INVALID", "Stable Audio 3 revisions contain unsafe characters")
    return {
        "engine": PROVIDER_ENGINE,
        "model_variant": expected_variant,
        "model_revision": model_revision,
        "runtime_revision": runtime_revision,
        "model_sha256": _require_sha256(identity["model_sha256"], "model_identity.model_sha256"),
        "text_encoder_sha256": _require_sha256(
            identity["text_encoder_sha256"], "model_identity.text_encoder_sha256"
        ),
    }


def run_job(
    job_id: str,
    output_path: Path,
    runtime: dict[str, Any],
    parameters: dict[str, Any],
    identity: dict[str, str],
) -> dict[str, Any]:
    configure_offline_environment()
    # CUDA deterministic algorithms require this value before importing torch/CuBLAS.
    os.environ.setdefault("CUBLAS_WORKSPACE_CONFIG", ":4096:8")
    emit_progress(job_id, 0.05, "verify_assets")
    hashes_verified = False
    model_root: Path = runtime["model_root"]
    if runtime["verify_model_hashes"]:
        if sha256_file(model_root / "model.safetensors") != identity["model_sha256"]:
            raise WorkerInputError("ASSET_HASH_MISMATCH", "Stable Audio 3 model SHA-256 mismatch")
        if (
            sha256_file(model_root / "t5gemma-b-b-ul2" / "model.safetensors")
            != identity["text_encoder_sha256"]
        ):
            raise WorkerInputError("ASSET_HASH_MISMATCH", "T5Gemma model SHA-256 mismatch")
        hashes_verified = True

    emit_progress(job_id, 0.1, "import_dependencies")
    with contextlib.redirect_stdout(sys.stderr):
        import numpy as np
        import soundfile as sf
        import torch
        import torchaudio.functional as audio_functional

        from stable_audio_3.loading_utils import load_diffusion_cond
        from stable_audio_3.model import StableAudioModel
        from stable_audio_3.models import transformer as stable_audio_transformer

    # Official transformer.py defines chunked-halo SDPA as the Tier-3 Windows fallback.
    # Without Triton, attempting its Tier-2 torch.compile(flex_attention) path can spend many
    # minutes compiling before failing. Select the same official Tier-3 path directly.
    if (
        stable_audio_transformer.flash_attn_func is None
        and importlib.util.find_spec("triton") is None
    ):
        stable_audio_transformer.flex_attention_available = False
        stable_audio_transformer.flex_attention_compiled = None

    if not torch.cuda.is_available():
        raise WorkerInputError("CUDA_UNAVAILABLE", "torch.cuda.is_available() returned false")
    torch.backends.cudnn.benchmark = False
    torch.backends.cudnn.deterministic = True
    torch.use_deterministic_algorithms(True, warn_only=True)
    torch.cuda.empty_cache()
    torch.cuda.reset_peak_memory_stats()

    config = copy.deepcopy(json.loads((model_root / "model_config.json").read_text(encoding="utf-8")))
    prompt_configs = [
        item
        for item in config["model"]["conditioning"]["configs"]
        if item.get("id") == "prompt" and item.get("type") == "t5gemma"
    ]
    if len(prompt_configs) != 1:
        raise RuntimeError("expected exactly one t5gemma prompt conditioner")
    conditioner = prompt_configs[0]["config"]
    conditioner.pop("repo_id", None)
    conditioner.pop("subfolder", None)
    conditioner["model_path"] = str((model_root / "t5gemma-b-b-ul2").resolve())

    started = time.perf_counter()
    emit_progress(job_id, 0.2, "initialize_model")
    load_started = time.perf_counter()
    session_key = (
        str(model_root.resolve()),
        identity["model_variant"],
        identity["model_revision"],
        identity["runtime_revision"],
        identity["model_sha256"],
        identity["text_encoder_sha256"],
    )
    global _IN_PROCESS_MODEL_SESSION
    if _IN_PROCESS_MODEL_SESSION is not None and _IN_PROCESS_MODEL_SESSION[0] == session_key:
        model, wrapper = _IN_PROCESS_MODEL_SESSION[1:]
        initialize_seconds = 0.0
    else:
        with contextlib.redirect_stdout(sys.stderr):
            model = load_diffusion_cond(
                config,
                str((model_root / "model.safetensors").resolve()),
                device="cuda",
                model_half=True,
            )
            wrapper = StableAudioModel(model, config, "cuda", True)
            torch.cuda.synchronize()
        initialize_seconds = time.perf_counter() - load_started
        _IN_PROCESS_MODEL_SESSION = (session_key, model, wrapper)

    emit_progress(job_id, 0.45, "generate_audio")
    generation_started = time.perf_counter()
    with torch.inference_mode(), contextlib.redirect_stdout(sys.stderr):
        audio = wrapper.generate(
            prompt=parameters["prompt"],
            negative_prompt=parameters["negative_prompt"] or None,
            duration=parameters["duration_seconds"],
            seed=parameters["seed"],
            steps=parameters["steps"],
            cfg_scale=parameters["cfg_scale"],
            batch_size=1,
            chunked_decode=True,
        )
    torch.cuda.synchronize()
    generation_seconds = time.perf_counter() - generation_started
    waveform = audio[0].detach().to(torch.float32).cpu()
    del audio
    if waveform.ndim != 2 or waveform.shape[0] not in (1, 2) or waveform.shape[1] == 0:
        raise RuntimeError(f"unexpected generated waveform shape: {tuple(waveform.shape)}")
    if not bool(torch.isfinite(waveform).all()):
        raise RuntimeError("generated waveform contains NaN or infinity")
    if waveform.shape[0] == 1:
        waveform = waveform.repeat(2, 1)
    source_sample_rate = int(wrapper.model.sample_rate)
    if source_sample_rate != 48_000:
        waveform = audio_functional.resample(waveform, source_sample_rate, 48_000)
    raw_waveform = waveform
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
            f"profile {mastered.profile_id} rejected the generated waveform: {', '.join(mastered.failure_reasons)}",
            {"failure_reasons": list(mastered.failure_reasons)},
        )
    final_output_waveform = mastered.waveform.T.cpu().numpy()
    if not bool(np.isfinite(final_output_waveform).all()):
        raise SfxMasteringError("SFX_MASTERING_OUTPUT_INVALID", "mastered waveform contains NaN or infinity")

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
            "engine": identity["engine"],
            "runtime_revision": identity["runtime_revision"],
            "model_revision": identity["model_revision"],
            "request_fingerprint": _request_fingerprint(parameters),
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
        staged_audit.write_bytes(json.dumps(audit, ensure_ascii=False, indent=2, sort_keys=True).encode("utf-8") + b"\n")
        audit_sha256 = sha256_file(staged_audit)
        os.replace(staged_raw, raw_output_path)
        published_paths.append(raw_output_path)
        os.replace(staged_audit, audit_output_path)
        published_paths.append(audit_output_path)
        # The mastered WAV is the commit point.  Sidecars are never interpreted as a
        # successful job without this exact final artifact.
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
        "engine": identity["engine"],
        "output_path": str(output_path.resolve()),
        **wav,
        "elapsed_seconds": time.perf_counter() - started,
        "initialize_seconds": initialize_seconds,
        "generation_seconds": generation_seconds,
        "gpu_peak_allocated_bytes": int(torch.cuda.max_memory_allocated()),
        "gpu_peak_reserved_bytes": int(torch.cuda.max_memory_reserved()),
        "gpu_name": torch.cuda.get_device_name(0),
        "runtime_revision": identity["runtime_revision"],
        "model_revision": identity["model_revision"],
        "model_sha256": identity["model_sha256"],
        "t5_sha256": identity["text_encoder_sha256"],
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


def main() -> int:
    configure_stdio()
    args = parse_args()
    job_id = "unknown"
    try:
        job = load_job(args.job)
        job_id, output_path, runtime, parameters, identity = validate_job(job)
        emit_started(job_id)
        result = run_job(job_id, output_path, runtime, parameters, identity)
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


def _request_fingerprint(parameters: dict[str, Any]) -> str:
    import hashlib

    return hashlib.sha256(canonical_json(parameters)).hexdigest()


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


if __name__ == "__main__":
    raise SystemExit(main())
