#!/usr/bin/env python3
"""Run the frozen 12-item Woosh-DFlow basic-capability acceptance batch."""

from __future__ import annotations

import argparse
import contextlib
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "workers" / "shared"))
sys.path.insert(0, str(ROOT / "tools" / "sfx"))

from engine_protocol import configure_offline_environment, inspect_pcm24_wav, sha256_file  # noqa: E402
from sfx_mastering import PROFILE_REGISTRY_PATH, apply_mastering, canonical_json  # noqa: E402
from build_woosh_dflow_acceptance_plan import (  # noqa: E402
    MODEL_RELEASE,
    PLAN_ID,
    SOURCE_REVISION,
)


RUNNER_VERSION = "timbre-sfx-woosh-dflow-acceptance-runner-v1"
EXPECTED_TRIAL_COUNT = 12
VRAM_CEILING_BYTES = 8_192 * 1024 * 1024


class WooshRunError(RuntimeError):
    """Fail-closed plan, runtime, model, or evidence error."""


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--plan", required=True, type=Path)
    parser.add_argument("--runtime-root", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--max-new-cases", type=int, default=None)
    return parser.parse_args()


def require_absolute_file(path: Path, label: str) -> Path:
    if not path.is_absolute() or not path.is_file():
        raise WooshRunError(f"{label} must be an existing absolute file")
    return path.resolve()


def load_plan(path: Path) -> dict[str, Any]:
    plan = json.loads(path.read_text(encoding="utf-8"))
    expected_keys = {
        "schema_version", "plan_id", "provider", "model_release", "source_revision",
        "weight_license", "purpose", "steps", "cfg_milli", "renoise_milli",
        "expected_trial_count", "allow_seed_extension", "human_review_item_count",
        "qualification_granted", "cases", "plan_payload_sha256",
    }
    if not isinstance(plan, dict) or set(plan) != expected_keys:
        raise WooshRunError("plan top-level shape is invalid")
    payload = dict(plan)
    claimed_payload_sha = payload.pop("plan_payload_sha256")
    if (
        plan["schema_version"] != "1.0.0"
        or plan["plan_id"] != PLAN_ID
        or plan["provider"] != "sony-woosh-dflow-public"
        or plan["model_release"] != MODEL_RELEASE
        or plan["source_revision"] != SOURCE_REVISION
        or plan["weight_license"] != "CC-BY-NC-4.0"
        or plan["purpose"] != "noncommercial_source_development_basic_capability_acceptance"
        or plan["steps"] != 4
        or plan["cfg_milli"] != 4_500
        or plan["renoise_milli"] != [0, 500, 500, 300]
        or plan["expected_trial_count"] != EXPECTED_TRIAL_COUNT
        or plan["allow_seed_extension"] is not False
        or plan["human_review_item_count"] != EXPECTED_TRIAL_COUNT
        or plan["qualification_granted"] is not False
        or hashlib.sha256(canonical_json(payload)).hexdigest() != claimed_payload_sha
        or not isinstance(plan["cases"], list)
        or len(plan["cases"]) != EXPECTED_TRIAL_COUNT
    ):
        raise WooshRunError("plan identity or frozen authority is invalid")
    expected_groups = ["fantasy_scifi_skill"] * 4 + ["ui_electronic_alarm"] * 4 + ["sustained_soundscape"] * 4
    identities: set[tuple[str, int]] = set()
    for ordinal, (case, expected_group) in enumerate(zip(plan["cases"], expected_groups, strict=True), start=1):
        expected_case_keys = {
            "trial_id", "ordinal", "group", "scenario_id", "label_zh", "prompt_text",
            "prompt_sha256", "expectation_zh", "seed", "latent_frames", "duration_ms",
            "mastering_profile", "qualification_granted",
        }
        if (
            not isinstance(case, dict)
            or set(case) != expected_case_keys
            or case["trial_id"] != f"woosh-dflow-acceptance-{ordinal:02d}"
            or case["ordinal"] != ordinal
            or case["group"] != expected_group
            or not isinstance(case["scenario_id"], str)
            or not case["scenario_id"]
            or not isinstance(case["seed"], int)
            or case["latent_frames"] != 501
            or case["duration_ms"] != 5_000
            or case["qualification_granted"] is not False
            or hashlib.sha256(canonical_json(case["prompt_text"])).hexdigest() != case["prompt_sha256"]
        ):
            raise WooshRunError("plan case failed strict validation")
        identity = (case["scenario_id"], case["seed"])
        if identity in identities:
            raise WooshRunError("plan case identity is duplicated")
        identities.add(identity)
    return plan


def verify_runtime_root(runtime_root: Path) -> dict[str, Any]:
    if not runtime_root.is_absolute() or not runtime_root.is_dir():
        raise WooshRunError("runtime root must be an existing absolute directory")
    try:
        actual_revision = subprocess.check_output(
            ["git", "-C", str(runtime_root), "rev-parse", "HEAD"], text=True, timeout=10
        ).strip()
    except (OSError, subprocess.SubprocessError) as error:
        raise WooshRunError("cannot inspect Woosh source revision") from error
    if actual_revision != SOURCE_REVISION:
        raise WooshRunError("Woosh source revision drift")
    artifacts = []
    for relative in (
        "checkpoints/Woosh-DFlow/config.yaml",
        "checkpoints/Woosh-DFlow/weights.safetensors",
        "checkpoints/TextConditionerA/config.yaml",
        "checkpoints/TextConditionerA/weights.safetensors",
        "checkpoints/Woosh-AE/config.yaml",
        "checkpoints/Woosh-AE/weights.safetensors",
    ):
        path = runtime_root / relative
        if not path.is_file() or path.stat().st_size <= 0:
            raise WooshRunError(f"missing Woosh runtime artifact: {relative}")
        artifacts.append({"path": relative, "bytes": path.stat().st_size, "sha256": sha256_file(path)})
    return {"source_revision": actual_revision, "artifacts": artifacts}


def initialize_or_resume(output: Path, plan_sha256: str) -> dict[str, Any]:
    state_path = output / "run-state.json"
    if not output.exists():
        output.mkdir()
        for name in ("raw", "mastered", "audits"):
            (output / name).mkdir()
        state = {
            "schema_version": "1.0.0", "runner_version": RUNNER_VERSION,
            "plan_sha256": plan_sha256, "expected_trial_count": EXPECTED_TRIAL_COUNT,
            "terminal_trial_count": 0, "status": "running", "created_at_utc": utc_now(),
            "updated_at_utc": utc_now(), "items": {}, "qualification_granted": False,
        }
        write_json_atomic(state_path, state)
        return state
    if not output.is_dir() or not state_path.is_file():
        raise WooshRunError("existing output is not a resumable run directory")
    state = json.loads(state_path.read_text(encoding="utf-8"))
    if (
        state.get("schema_version") != "1.0.0"
        or state.get("runner_version") != RUNNER_VERSION
        or state.get("plan_sha256") != plan_sha256
        or state.get("expected_trial_count") != EXPECTED_TRIAL_COUNT
        or state.get("qualification_granted") is not False
        or not isinstance(state.get("items"), dict)
        or state.get("terminal_trial_count") != len(state["items"])
    ):
        raise WooshRunError("existing run state failed resume validation")
    return state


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


def audio_artifact(output: Path, path: Path) -> dict[str, Any]:
    wav = inspect_pcm24_wav(path)
    return {"path": path.relative_to(output).as_posix(), "sha256": sha256_file(path), **wav}


def run_cases(
    runtime_root: Path,
    output: Path,
    plan: dict[str, Any],
    state: dict[str, Any],
    cases: list[dict[str, Any]],
) -> None:
    tokenizer_cache = runtime_root / "checkpoints" / "huggingface-cache"
    if not tokenizer_cache.is_dir():
        raise WooshRunError("pinned RoBERTa tokenizer cache is missing")
    os.environ["HF_HOME"] = str(tokenizer_cache)
    os.environ["HF_HUB_CACHE"] = str(tokenizer_cache / "hub")
    configure_offline_environment()
    os.environ.setdefault("CUBLAS_WORKSPACE_CONFIG", ":4096:8")
    sys.path.insert(0, str(runtime_root))
    original_cwd = Path.cwd()
    os.chdir(runtime_root)
    try:
        with contextlib.redirect_stdout(sys.stderr):
            import soundfile as sf
            import torch
            import torchaudio.functional as audio_functional
            from woosh.components.base import LoadConfig
            from woosh.inference.flowmap_sampler import sample_euler
            from woosh.model.flowmap_from_pretrained import FlowMapFromPretrained

        if not torch.cuda.is_available():
            raise WooshRunError("CUDA is required for Woosh acceptance")
        device = torch.device("cuda")
        torch.backends.cudnn.benchmark = False
        torch.backends.cudnn.deterministic = True
        torch.use_deterministic_algorithms(True, warn_only=True)
        torch.cuda.empty_cache()
        print("[woosh-dflow] loading official pinned model on CPU", flush=True)
        with contextlib.redirect_stdout(sys.stderr):
            model = FlowMapFromPretrained(LoadConfig(path="checkpoints/Woosh-DFlow")).eval()

        for case in cases:
            trial_id = case["trial_id"]
            print(f"[woosh-dflow] {case['ordinal']}/{EXPECTED_TRIAL_COUNT} {case['scenario_id']} seed {case['seed']}", flush=True)
            started = time.perf_counter()
            peak_allocated = 0
            peak_reserved = 0
            try:
                torch.manual_seed(case["seed"])
                torch.cuda.manual_seed_all(case["seed"])
                cpu_generator = torch.Generator(device="cpu").manual_seed(case["seed"])
                with torch.inference_mode(), contextlib.redirect_stdout(sys.stderr):
                    cond_cpu = model.get_cond(
                        {"audio": None, "description": [case["prompt_text"]]},
                        no_dropout=True,
                        device="cpu",
                    )
                cond = move_condition(cond_cpu, device)
                noise = torch.randn(
                    1, 128, case["latent_frames"], generator=cpu_generator, dtype=torch.float32
                ).to(device)
                model.dit.to(device)
                torch.cuda.empty_cache()
                torch.cuda.reset_peak_memory_stats(device)
                with torch.inference_mode(), contextlib.redirect_stdout(sys.stderr):
                    latent = sample_euler(
                        model=model, noise=noise, cond=cond, num_steps=plan["steps"],
                        renoise=[value / 1_000.0 for value in plan["renoise_milli"]],
                        cfg=plan["cfg_milli"] / 1_000.0,
                    )
                torch.cuda.synchronize(device)
                peak_allocated = max(peak_allocated, int(torch.cuda.max_memory_allocated(device)))
                peak_reserved = max(peak_reserved, int(torch.cuda.max_memory_reserved(device)))
                latent_cpu = latent.cpu()
                del latent, noise, cond, cond_cpu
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
                if peak_reserved >= VRAM_CEILING_BYTES:
                    raise WooshRunError("worker exceeded the frozen 8 GiB VRAM ceiling")
                if waveform.ndim != 2 or waveform.shape[0] != 1 or waveform.shape[1] < 2:
                    raise WooshRunError("unexpected Woosh waveform shape")
                if not bool(torch.isfinite(waveform).all()):
                    raise WooshRunError("Woosh waveform contains NaN or infinity")
                max_abs = float(waveform.abs().max())
                if max_abs > 1.0:
                    waveform = waveform / max_abs
                waveform = waveform.repeat(2, 1)
                mastered = apply_mastering(
                    waveform, 48_000, case["mastering_profile"],
                    torch_module=torch, audio_functional=audio_functional,
                )
                raw_path = output / "raw" / f"{trial_id}.raw.wav"
                mastered_path = output / "mastered" / f"{trial_id}.mastered.wav"
                sf.write(raw_path, waveform.T.numpy(), 48_000, format="WAV", subtype="PCM_24")
                sf.write(mastered_path, mastered.waveform.T.cpu().numpy(), 48_000, format="WAV", subtype="PCM_24")
                raw = audio_artifact(output, raw_path)
                mastered_artifact = audio_artifact(output, mastered_path)
                audit = {
                    "schema_version": "1.0.0", "audit_type": "woosh_dflow_basic_acceptance_noncommercial",
                    "trial_id": trial_id, "group": case["group"], "scenario_id": case["scenario_id"],
                    "prompt_sha256": case["prompt_sha256"], "seed": case["seed"],
                    "steps": plan["steps"], "cfg_milli": plan["cfg_milli"],
                    "renoise_milli": plan["renoise_milli"], "engine": "sony-woosh-dflow-public",
                    "runtime_revision": SOURCE_REVISION, "model_release": MODEL_RELEASE,
                    "raw": raw, "mastered": mastered_artifact,
                    "raw_metrics": mastered.raw_metrics, "final_metrics": mastered.final_metrics,
                    "actions": list(mastered.actions), "technical_passed": mastered.passed,
                    "technical_failure_reasons": list(mastered.failure_reasons),
                    "gpu_peak_allocated_bytes": peak_allocated, "gpu_peak_reserved_bytes": peak_reserved,
                    "qualification_granted": False,
                }
                audit_path = output / "audits" / f"{trial_id}.json"
                write_json_atomic(audit_path, audit)
                record = {
                    "trial_id": trial_id, "ordinal": case["ordinal"], "state": "generated",
                    "generation_seconds": round(time.perf_counter() - started, 3),
                    "raw": raw, "mastered": mastered_artifact,
                    "audit": {"path": audit_path.relative_to(output).as_posix(), "sha256": sha256_file(audit_path)},
                    "technical_passed": mastered.passed,
                    "technical_failure_reasons": list(mastered.failure_reasons),
                    "gpu_peak_allocated_bytes": peak_allocated, "gpu_peak_reserved_bytes": peak_reserved,
                    "qualification_granted": False,
                }
                del waveform
            except Exception as error:  # every failure remains in the denominator
                with contextlib.suppress(Exception):
                    model.dit.to("cpu")
                    model.autoencoder.to("cpu")
                torch.cuda.empty_cache()
                print(f"[woosh-dflow] terminal runtime failure {trial_id}: {type(error).__name__}: {error}", flush=True)
                record = {
                    "trial_id": trial_id, "ordinal": case["ordinal"], "state": "runtime_failed",
                    "generation_seconds": round(time.perf_counter() - started, 3),
                    "failure_code": type(error).__name__, "failure_message": str(error)[:500],
                    "technical_passed": False, "technical_failure_reasons": ["runtime_failed"],
                    "gpu_peak_allocated_bytes": peak_allocated, "gpu_peak_reserved_bytes": peak_reserved,
                    "qualification_granted": False,
                }
            state["items"][trial_id] = record
            state["terminal_trial_count"] = len(state["items"])
            state["status"] = "running"
            state["updated_at_utc"] = utc_now()
            write_json_atomic(output / "run-state.json", state)
    finally:
        os.chdir(original_cwd)


def write_manifest(
    output: Path, plan: dict[str, Any], plan_path: Path, state: dict[str, Any], runtime: dict[str, Any]
) -> None:
    ordered = [state["items"][case["trial_id"]] for case in plan["cases"]]
    manifest = {
        "schema_version": "1.0.0", "runner_version": RUNNER_VERSION,
        "plan_id": plan["plan_id"], "plan_file_sha256": sha256_file(plan_path),
        "provider": plan["provider"], "model_release": MODEL_RELEASE,
        "source_revision": SOURCE_REVISION, "weight_license": plan["weight_license"],
        "runtime_artifacts": runtime["artifacts"],
        "profile_registry_sha256": sha256_file(PROFILE_REGISTRY_PATH),
        "generation": {
            "steps": plan["steps"], "cfg_milli": plan["cfg_milli"],
            "renoise_milli": plan["renoise_milli"], "expected_trial_count": EXPECTED_TRIAL_COUNT,
            "terminal_trial_count": len(ordered), "allow_seed_extension": False,
        },
        "items": ordered, "human_review_item_count": EXPECTED_TRIAL_COUNT,
        "qualification_granted": False,
    }
    manifest["manifest_payload_sha256"] = hashlib.sha256(canonical_json(manifest)).hexdigest()
    write_json_atomic(output / "generation-manifest.json", manifest)


def main() -> int:
    args = parse_args()
    plan_path = require_absolute_file(args.plan, "plan")
    runtime_root = args.runtime_root.resolve()
    output = args.output.resolve()
    if not args.output.is_absolute() or not output.parent.is_dir():
        raise WooshRunError("output must be absolute and its parent must already exist")
    if args.max_new_cases is not None and not 1 <= args.max_new_cases <= EXPECTED_TRIAL_COUNT:
        raise WooshRunError(f"max-new-cases must be in 1..{EXPECTED_TRIAL_COUNT}")
    plan = load_plan(plan_path)
    runtime = verify_runtime_root(runtime_root)
    state = initialize_or_resume(output, sha256_file(plan_path))
    pending = [case for case in plan["cases"] if case["trial_id"] not in state["items"]]
    limit = len(pending) if args.max_new_cases is None else min(args.max_new_cases, len(pending))
    if limit:
        run_cases(runtime_root, output, plan, state, pending[:limit])
    state["terminal_trial_count"] = len(state["items"])
    state["status"] = "generation_complete" if len(state["items"]) == EXPECTED_TRIAL_COUNT else "paused"
    state["updated_at_utc"] = utc_now()
    write_json_atomic(output / "run-state.json", state)
    if state["status"] == "generation_complete":
        write_manifest(output, plan, plan_path, state, runtime)
    print(json.dumps({
        "status": state["status"], "terminalTrialCount": state["terminal_trial_count"],
        "expectedTrialCount": EXPECTED_TRIAL_COUNT, "output": str(output),
        "qualificationGranted": False,
    }))
    return 0


def write_json_atomic(path: Path, value: Any) -> None:
    temporary = path.with_name(f".{path.name}.tmp")
    temporary.write_bytes(json.dumps(value, ensure_ascii=False, indent=2, sort_keys=True).encode("utf-8") + b"\n")
    os.replace(temporary, path)


def utc_now() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except WooshRunError as error:
        print(f"WOOSH_DFLOW_ACCEPTANCE_ERROR: {error}", file=sys.stderr)
        raise SystemExit(2) from error
