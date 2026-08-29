#!/usr/bin/env python3
"""Run one quality-first Woosh-Flow technical smoke with staged GPU residency."""

from __future__ import annotations

import argparse
import contextlib
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import subprocess
import sys
import tempfile
import time
from typing import Any
import zipfile


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "workers" / "shared"))
sys.path.insert(0, str(ROOT / "tools" / "sfx"))

from engine_protocol import configure_offline_environment, inspect_pcm24_wav, sha256_file  # noqa: E402
from sfx_mastering import PROFILE_REGISTRY_PATH, apply_mastering, canonical_json  # noqa: E402


SOURCE_REVISION = "f6ff658efc6d63dee9959964cd75c63415910a19"
MODEL_RELEASE = "v1.0.0"
RUNNER_VERSION = "timbre-sfx-woosh-flow-smoke-runner-v1"
ARCHIVE_BYTES = 1_253_883_744
ARCHIVE_SHA256 = "f748c70972798ca09f98fe49e505e700ccfe4d38b3b12b955a06cb89aa0e024c"
VRAM_CEILING_BYTES = 8_192 * 1024 * 1024
MAX_FUNCTION_EVALUATIONS = 256
SMOKE_CASE = {
    "case_id": "woosh-flow-smoke-wood-fire-burning",
    "scenario_id": "wood-fire-burning",
    "prompt_text": (
        "A steady close recording of a natural wood fire burning, warm flames with irregular "
        "small crackles and occasional soft ember pops. Continuous realistic environmental "
        "soundscape, no voice, no music, no explosion, no mechanical noise, no rhythmic pattern."
    ),
    "seed": 304253,
    "latent_frames": 501,
    "duration_ms": 5_000,
    "cfg_milli": 4_500,
    "rtol_millionths": 1_000,
    "atol_millionths": 1_000,
    "ode_method": "dopri5",
    "mastering_profile": "ambience_natural",
}


class WooshFlowSmokeError(RuntimeError):
    """Fail-closed intake, runtime, generation, or evidence error."""


def require(condition: bool, message: str) -> None:
    if not condition:
        raise WooshFlowSmokeError(message)


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runtime-root", required=True, type=Path)
    parser.add_argument("--archive", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--install-official-archive", action="store_true")
    return parser.parse_args()


def validate_smoke_case(case: dict[str, Any]) -> None:
    require(set(case) == {
        "case_id", "scenario_id", "prompt_text", "seed", "latent_frames", "duration_ms",
        "cfg_milli", "rtol_millionths", "atol_millionths", "ode_method", "mastering_profile",
    }, "smoke case shape drift")
    require(case["case_id"] == "woosh-flow-smoke-wood-fire-burning", "smoke identity drift")
    require(case["scenario_id"] == "wood-fire-burning", "smoke scenario drift")
    require(case["seed"] == 304253 and case["latent_frames"] == 501, "smoke seed/latent drift")
    require(case["duration_ms"] == 5_000 and case["cfg_milli"] == 4_500, "smoke duration/CFG drift")
    require(case["rtol_millionths"] == case["atol_millionths"] == 1_000, "smoke tolerance drift")
    require(case["ode_method"] == "dopri5", "smoke ODE method drift")
    require(case["mastering_profile"] == "ambience_natural", "smoke mastering drift")


def official_archive_members(archive: Path) -> dict[str, dict[str, Any]]:
    require(archive.is_absolute() and archive.is_file(), "official archive must be an existing absolute file")
    require(archive.stat().st_size == ARCHIVE_BYTES, "official archive byte count drift")
    require(sha256_file(archive) == ARCHIVE_SHA256, "official archive SHA-256 drift")
    expected = {
        "checkpoints/Woosh-Flow/config.yaml",
        "checkpoints/Woosh-Flow/weights.safetensors",
    }
    with zipfile.ZipFile(archive) as package:
        files = [item for item in package.infolist() if not item.is_dir()]
        names = [PurePosixPath(item.filename).as_posix() for item in files]
        require(len(names) == len(set(names)), "official archive contains duplicate members")
        for name in names:
            path = PurePosixPath(name)
            require(not path.is_absolute() and ".." not in path.parts and "." not in path.parts, "unsafe archive member")
        require(set(names) == expected, "official archive member set drift")
        result: dict[str, dict[str, Any]] = {}
        for item in files:
            digest = hashlib.sha256()
            with package.open(item) as source:
                for block in iter(lambda: source.read(1024 * 1024), b""):
                    digest.update(block)
            result[item.filename] = {"bytes": item.file_size, "sha256": digest.hexdigest()}
        return result


def install_official_archive(runtime_root: Path, archive: Path) -> list[dict[str, Any]]:
    """Install only the two verified Flow members without overwriting semantic drift."""
    require(runtime_root.is_absolute() and runtime_root.is_dir(), "runtime root must be an absolute directory")
    member_facts = official_archive_members(archive)
    installed: list[dict[str, Any]] = []
    with zipfile.ZipFile(archive) as package:
        for relative, expected in member_facts.items():
            target = runtime_root / relative
            require(target.parent.is_dir(), f"runtime checkpoint parent missing: {relative}")
            if target.exists():
                require(target.is_file(), f"runtime target is not a file: {relative}")
                if target.stat().st_size == expected["bytes"] and sha256_file(target) == expected["sha256"]:
                    installed.append({"path": relative, **expected, "action": "verified_existing"})
                    continue
                if relative != "checkpoints/Woosh-Flow/config.yaml":
                    raise WooshFlowSmokeError(
                        f"existing runtime artifact conflicts with official archive: {relative}"
                    )
                existing_bytes = target.read_bytes()
                official_bytes = package.read(relative)
                normalized_existing = existing_bytes.replace(b"\r\n", b"\n").replace(b"\r", b"\n")
                normalized_official = official_bytes.replace(b"\r\n", b"\n").replace(b"\r", b"\n")
                require(
                    normalized_existing == normalized_official,
                    f"existing runtime artifact conflicts with official archive: {relative}",
                )
                replacement_action = "normalized_line_endings_to_official"
            else:
                replacement_action = "installed"
            temporary_path: Path | None = None
            try:
                with tempfile.NamedTemporaryFile(
                    mode="wb", prefix=".woosh-flow-install-", suffix=".tmp",
                    dir=target.parent, delete=False,
                ) as destination, package.open(relative) as source:
                    temporary_path = Path(destination.name)
                    for block in iter(lambda: source.read(1024 * 1024), b""):
                        destination.write(block)
                    destination.flush()
                    os.fsync(destination.fileno())
                require(
                    temporary_path.stat().st_size == expected["bytes"]
                    and sha256_file(temporary_path) == expected["sha256"],
                    f"staged runtime artifact hash drift: {relative}",
                )
                os.replace(temporary_path, target)
                temporary_path = None
                installed.append({"path": relative, **expected, "action": replacement_action})
            finally:
                if temporary_path is not None:
                    with contextlib.suppress(OSError):
                        temporary_path.unlink()
    return installed


def verify_runtime(runtime_root: Path, archive: Path) -> dict[str, Any]:
    require(runtime_root.is_absolute() and runtime_root.is_dir(), "runtime root must be an absolute directory")
    try:
        revision = subprocess.check_output(
            ["git", "-C", str(runtime_root), "rev-parse", "HEAD"], text=True, timeout=10
        ).strip()
    except (OSError, subprocess.SubprocessError) as error:
        raise WooshFlowSmokeError("cannot inspect Woosh source revision") from error
    require(revision == SOURCE_REVISION, "Woosh source revision drift")
    archive_members = official_archive_members(archive)
    runtime_artifacts = []
    for relative in (
        "checkpoints/Woosh-Flow/config.yaml",
        "checkpoints/Woosh-Flow/weights.safetensors",
        "checkpoints/TextConditionerA/config.yaml",
        "checkpoints/TextConditionerA/weights.safetensors",
        "checkpoints/Woosh-AE/config.yaml",
        "checkpoints/Woosh-AE/weights.safetensors",
    ):
        path = runtime_root / relative
        require(path.is_file() and path.stat().st_size > 0, f"missing runtime artifact: {relative}")
        artifact = {"path": relative, "bytes": path.stat().st_size, "sha256": sha256_file(path)}
        if relative in archive_members:
            require(
                artifact["bytes"] == archive_members[relative]["bytes"]
                and artifact["sha256"] == archive_members[relative]["sha256"],
                f"installed Flow artifact does not match official archive: {relative}",
            )
        runtime_artifacts.append(artifact)
    return {
        "source_revision": revision,
        "official_archive": {"bytes": ARCHIVE_BYTES, "sha256": ARCHIVE_SHA256},
        "runtime_artifacts": runtime_artifacts,
    }


def move_condition(value: Any, device: Any) -> Any:
    if hasattr(value, "to"):
        return value.to(device)
    if isinstance(value, dict):
        return {key: move_condition(item, device) for key, item in value.items()}
    if isinstance(value, list):
        return [move_condition(item, device) for item in value]
    if isinstance(value, tuple):
        return tuple(move_condition(item, device) for item in value)
    return value


def integrate_flow(
    ldm: Any,
    torch: Any,
    odeint: Any,
    noise: Any,
    cond: dict[str, Any],
    no_cond: dict[str, Any],
    case: dict[str, Any] = SMOKE_CASE,
) -> tuple[Any, int]:
    function_evaluations = 0
    cfg = case["cfg_milli"] / 1_000.0

    def velocity(t: Any, latent: Any) -> Any:
        nonlocal function_evaluations
        function_evaluations += 1
        if function_evaluations > MAX_FUNCTION_EVALUATIONS:
            raise WooshFlowSmokeError("adaptive ODE exceeded function-evaluation budget")
        conditioned = ldm._denoise_dict_no_param(latent, 1 - t, cond=cond)["x_hat"]
        unconditional = ldm._denoise_dict_no_param(latent, 1 - t, cond=no_cond)["x_hat"]
        return conditioned + cfg * (conditioned - unconditional)

    times = torch.linspace(0, 1, steps=2, device=noise.device)
    latent = odeint(
        velocity,
        noise,
        times,
        atol=case["atol_millionths"] / 1_000_000.0,
        rtol=case["rtol_millionths"] / 1_000_000.0,
        method=case["ode_method"],
    )[-1]
    return latent, function_evaluations


def run_smoke(
    runtime_root: Path,
    output: Path,
    provenance: dict[str, Any],
    case: dict[str, Any] = SMOKE_CASE,
    runner_version: str = RUNNER_VERSION,
) -> dict[str, Any]:
    tokenizer_cache = runtime_root / "checkpoints" / "huggingface-cache"
    require(tokenizer_cache.is_dir(), "pinned RoBERTa tokenizer cache missing")
    os.environ["HF_HOME"] = str(tokenizer_cache)
    os.environ["HF_HUB_CACHE"] = str(tokenizer_cache / "hub")
    configure_offline_environment()
    os.environ.setdefault("CUBLAS_WORKSPACE_CONFIG", ":4096:8")
    sys.path.insert(0, str(runtime_root))
    original_cwd = Path.cwd()
    os.chdir(runtime_root)
    started = time.perf_counter()
    try:
        with contextlib.redirect_stdout(sys.stderr):
            import soundfile as sf
            import torch
            import torchaudio.functional as audio_functional
            from torchdiffeq import odeint
            from woosh.components.base import LoadConfig
            from woosh.model.ldm import LatentDiffusionModel
        require(torch.cuda.is_available(), "CUDA is required for Woosh-Flow smoke")
        device = torch.device("cuda")
        torch.backends.cudnn.benchmark = False
        torch.backends.cudnn.deterministic = True
        torch.use_deterministic_algorithms(True, warn_only=True)
        torch.manual_seed(case["seed"])
        torch.cuda.manual_seed_all(case["seed"])
        cpu_generator = torch.Generator(device="cpu").manual_seed(case["seed"])
        torch.cuda.empty_cache()
        print("[woosh-flow] loading official pinned model on CPU", flush=True)
        with contextlib.redirect_stdout(sys.stderr):
            model = LatentDiffusionModel(LoadConfig(path="checkpoints/Woosh-Flow")).eval()
            noise_cpu = torch.randn(
                1, 128, case["latent_frames"], generator=cpu_generator, dtype=torch.float32
            )
            cond_cpu = model.get_cond(
                {"audio": None, "description": [case["prompt_text"]]},
                no_dropout=True,
                device="cpu",
            )
            no_cond_cpu = model.no_cond(noise_cpu, cond=cond_cpu)

        cond = move_condition(cond_cpu, device)
        no_cond = move_condition(no_cond_cpu, device)
        noise = noise_cpu.to(device)
        model.dit.to(device)
        torch.cuda.empty_cache()
        torch.cuda.reset_peak_memory_stats(device)
        with torch.inference_mode(), contextlib.redirect_stdout(sys.stderr):
            latent, function_evaluations = integrate_flow(model, torch, odeint, noise, cond, no_cond, case)
        torch.cuda.synchronize(device)
        peak_allocated = int(torch.cuda.max_memory_allocated(device))
        peak_reserved = int(torch.cuda.max_memory_reserved(device))
        latent_cpu = latent.cpu()
        del latent, noise, noise_cpu, cond, no_cond, cond_cpu, no_cond_cpu
        model.dit.to("cpu")
        torch.cuda.empty_cache()

        model.autoencoder.to(device)
        torch.cuda.reset_peak_memory_stats(device)
        with torch.inference_mode(), contextlib.redirect_stdout(sys.stderr):
            generated = model.autoencoder.inverse(latent_cpu.to(device))
        torch.cuda.synchronize(device)
        peak_allocated = max(peak_allocated, int(torch.cuda.max_memory_allocated(device)))
        peak_reserved = max(peak_reserved, int(torch.cuda.max_memory_reserved(device)))
        waveform = generated[0].detach().to(torch.float32).cpu()
        del generated, latent_cpu
        model.autoencoder.to("cpu")
        torch.cuda.empty_cache()

        require(peak_reserved < VRAM_CEILING_BYTES, "worker exceeded frozen 8 GiB VRAM ceiling")
        require(waveform.ndim == 2 and waveform.shape[0] == 1 and waveform.shape[1] >= 2, "unexpected waveform shape")
        require(bool(torch.isfinite(waveform).all()), "waveform contains NaN or infinity")
        max_abs = float(waveform.abs().max())
        if max_abs > 1.0:
            waveform = waveform / max_abs
        waveform = waveform.repeat(2, 1)
        mastered = apply_mastering(
            waveform, 48_000, case["mastering_profile"],
            torch_module=torch, audio_functional=audio_functional,
        )
        raw_path = output / "raw.wav"
        mastered_path = output / "mastered.wav"
        sf.write(raw_path, waveform.T.numpy(), 48_000, format="WAV", subtype="PCM_24")
        sf.write(mastered_path, mastered.waveform.T.cpu().numpy(), 48_000, format="WAV", subtype="PCM_24")
        raw = {"path": raw_path.name, "sha256": sha256_file(raw_path), **inspect_pcm24_wav(raw_path)}
        mastered_artifact = {
            "path": mastered_path.name, "sha256": sha256_file(mastered_path), **inspect_pcm24_wav(mastered_path)
        }
        result = {
            "schema_version": "1.0.0",
            "runner_version": runner_version,
            "status": "generated",
            "case": {**case, "prompt_sha256": hashlib.sha256(canonical_json(case["prompt_text"])).hexdigest()},
            "model": {"provider": "sony-woosh-flow-public", "release": MODEL_RELEASE, **provenance},
            "generation": {
                "function_evaluations": function_evaluations,
                "generation_seconds": round(time.perf_counter() - started, 3),
                "gpu_peak_allocated_bytes": peak_allocated,
                "gpu_peak_reserved_bytes": peak_reserved,
            },
            "raw": raw,
            "mastered": mastered_artifact,
            "raw_metrics": mastered.raw_metrics,
            "final_metrics": mastered.final_metrics,
            "actions": list(mastered.actions),
            "technical_passed": mastered.passed,
            "technical_failure_reasons": list(mastered.failure_reasons),
            "profile_registry_sha256": sha256_file(PROFILE_REGISTRY_PATH),
            "human_quality_reviewed": False,
            "internal_stable_quality_granted": False,
        }
        result["result_payload_sha256"] = hashlib.sha256(canonical_json(result)).hexdigest()
        return result
    finally:
        os.chdir(original_cwd)


def main() -> int:
    args = parse_args()
    runtime_root = args.runtime_root.resolve()
    archive = args.archive.resolve()
    output = args.output.resolve()
    require(args.output.is_absolute() and output.parent.is_dir(), "output must be absolute and parent must exist")
    require(not output.exists(), "smoke output already exists")
    validate_smoke_case(SMOKE_CASE)
    if args.install_official_archive:
        actions = install_official_archive(runtime_root, archive)
        print(json.dumps({"status": "official_archive_installed", "artifacts": actions}, ensure_ascii=False), flush=True)
    provenance = verify_runtime(runtime_root, archive)
    output.mkdir()
    try:
        result = run_smoke(runtime_root, output, provenance)
        result_path = output / "result.json"
        result_path.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    except Exception:
        with contextlib.suppress(OSError):
            if not any(output.iterdir()):
                output.rmdir()
        raise
    print(json.dumps({
        "status": result["status"],
        "output": str(output),
        "technicalPassed": result["technical_passed"],
        "functionEvaluations": result["generation"]["function_evaluations"],
        "gpuPeakReservedBytes": result["generation"]["gpu_peak_reserved_bytes"],
        "internalStableQualityGranted": False,
    }, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
