#!/usr/bin/env python3
"""Run the frozen 24-case MOSS v2 qualification pilot without human review."""

from __future__ import annotations

import argparse
import contextlib
from datetime import datetime, timezone
import hashlib
import json
import math
import os
from pathlib import Path
import sys
import time
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "workers" / "shared"))
sys.path.insert(0, str(ROOT / "tools" / "sfx"))

from engine_protocol import configure_offline_environment, inspect_pcm24_wav, sha256_file  # noqa: E402
from sfx_mastering import PROFILE_REGISTRY_PATH, apply_mastering, canonical_json  # noqa: E402
from run_moss_soundeffect_v2_smoke import (  # noqa: E402
    MODEL_REVISION,
    SOURCE_REVISION,
    cast_floating_module_preserving_complex,
    verify_model_artifacts,
)


RUNNER_VERSION = "timbre-sfx-moss-v2-qualification-runner-v1"
PLAN_ID = "sfx-moss-v2-qualification-v1"
EXPECTED_TRIAL_COUNT = 24
VRAM_CEILING_BYTES = 8_192 * 1024 * 1024
PLAN_CONFIGS = {
    PLAN_ID: {
        "expected_trial_count": EXPECTED_TRIAL_COUNT,
        "expected_scenario_count": 8,
        "seeds_per_scenario": 3,
        "trial_prefix": "moss-v2-trial",
    },
    "sfx-moss-v2-animal-vocalization-pilot-v1": {
        "expected_trial_count": 9,
        "expected_scenario_count": 3,
        "seeds_per_scenario": 3,
        "trial_prefix": "moss-v2-animal-trial",
    },
    "sfx-moss-v2-woosh-direct-comparison-v1": {
        "expected_trial_count": 12,
        "expected_scenario_count": 12,
        "seeds_per_scenario": 1,
        "trial_prefix": "moss-v2-direct-comparison-trial",
    },
}


class QualificationRunError(RuntimeError):
    """Fail-closed plan, resume, runtime, or evidence error."""


def configure_moss_execution_environment() -> None:
    """Freeze the proven Windows eager path before importing torch/MOSS."""

    configure_offline_environment()
    os.environ["TORCHDYNAMO_DISABLE"] = "1"


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--plan", required=True, type=Path)
    parser.add_argument("--model-root", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--max-new-cases", type=int, default=None)
    return parser.parse_args()


def require_absolute_file(path: Path, label: str) -> Path:
    if not path.is_absolute() or not path.is_file():
        raise QualificationRunError(f"{label} must be an existing absolute file")
    return path.resolve()


def load_plan(path: Path) -> dict[str, Any]:
    plan = json.loads(path.read_text(encoding="utf-8"))
    expected_keys = {
        "schema_version",
        "plan_id",
        "compiler_version",
        "suite_sha256",
        "model_revision",
        "source_revision",
        "steps",
        "cfg_milli",
        "sigma_shift_milli",
        "expected_trial_count",
        "allow_seed_extension",
        "human_review_required",
        "qualification_granted",
        "cases",
    }
    if (
        not isinstance(plan, dict)
        or set(plan) != expected_keys
        or plan["schema_version"] != "1.0.0"
        or plan["plan_id"] not in PLAN_CONFIGS
        or plan["compiler_version"] != "moss-natural-event-compiler-v1"
        or plan["model_revision"] != MODEL_REVISION
        or plan["source_revision"] != SOURCE_REVISION
        or plan["steps"] != 100
        or plan["cfg_milli"] != 4_000
        or plan["sigma_shift_milli"] != 5_000
        or plan["expected_trial_count"]
        != PLAN_CONFIGS[plan["plan_id"]]["expected_trial_count"]
        or plan["allow_seed_extension"] is not False
        or plan["human_review_required"] is not False
        or plan["qualification_granted"] is not False
        or not isinstance(plan["cases"], list)
        or len(plan["cases"]) != PLAN_CONFIGS[plan["plan_id"]]["expected_trial_count"]
    ):
        raise QualificationRunError("qualification plan identity or authority is invalid")
    config = PLAN_CONFIGS[plan["plan_id"]]
    expected_trial_ids = [
        f"{config['trial_prefix']}-{ordinal:02}"
        for ordinal in range(1, config["expected_trial_count"] + 1)
    ]
    if [case.get("trial_id") for case in plan["cases"]] != expected_trial_ids:
        raise QualificationRunError("qualification cases are not in canonical order")
    identities = set()
    by_scenario: dict[str, list[dict[str, Any]]] = {}
    for case in plan["cases"]:
        expected_case_keys = {
            "trial_id",
            "ordinal",
            "category",
            "scenario_id",
            "intent_sha256",
            "prompt_profile",
            "prompt_text",
            "prompt_sha256",
            "evaluation_positive_caption",
            "confuser_captions",
            "seed",
            "duration_ms",
            "mastering_profile",
            "human_review_required",
            "qualification_granted",
        }
        if (
            not isinstance(case, dict)
            or set(case) != expected_case_keys
            or case["ordinal"] != len(identities) + 1
            or case["prompt_profile"] != "moss_natural_event_v1"
            or case["human_review_required"] is not False
            or case["qualification_granted"] is not False
            or not 100 <= case["duration_ms"] <= 30_000
            or hashlib.sha256(canonical_json(case["prompt_text"])).hexdigest()
            != case["prompt_sha256"]
        ):
            raise QualificationRunError("qualification case failed strict validation")
        identity = (case["scenario_id"], case["seed"])
        if identity in identities:
            raise QualificationRunError("qualification case identity is duplicated")
        identities.add(identity)
        by_scenario.setdefault(case["scenario_id"], []).append(case)
    if len(by_scenario) != config["expected_scenario_count"] or any(
        len(cases) != config["seeds_per_scenario"] for cases in by_scenario.values()
    ):
        raise QualificationRunError(
            "qualification plan does not contain the frozen scenario x seed matrix"
        )
    return plan


def initialize_or_resume(
    output: Path, plan_sha256: str, expected_trial_count: int
) -> dict[str, Any]:
    state_path = output / "run-state.json"
    if not output.exists():
        output.mkdir()
        for name in ("raw", "mastered", "audits"):
            (output / name).mkdir()
        state = {
            "schema_version": "1.0.0",
            "runner_version": RUNNER_VERSION,
            "plan_sha256": plan_sha256,
            "expected_trial_count": expected_trial_count,
            "terminal_trial_count": 0,
            "status": "running",
            "created_at_utc": utc_now(),
            "updated_at_utc": utc_now(),
            "items": {},
            "human_review_required": False,
            "qualification_granted": False,
        }
        write_json_atomic(state_path, state)
        return state
    if not output.is_dir() or not state_path.is_file():
        raise QualificationRunError("existing output is not a resumable qualification directory")
    state = json.loads(state_path.read_text(encoding="utf-8"))
    if (
        state.get("schema_version") != "1.0.0"
        or state.get("runner_version") != RUNNER_VERSION
        or state.get("plan_sha256") != plan_sha256
        or state.get("expected_trial_count") != expected_trial_count
        or state.get("human_review_required") is not False
        or state.get("qualification_granted") is not False
        or not isinstance(state.get("items"), dict)
        or state.get("terminal_trial_count") != len(state["items"])
    ):
        raise QualificationRunError("existing qualification state failed resume validation")
    return state


def audio_artifact(output: Path, path: Path) -> dict[str, Any]:
    wav = inspect_pcm24_wav(path)
    return {
        "path": path.relative_to(output).as_posix(),
        "sha256": sha256_file(path),
        **wav,
    }


def run_cases(
    model_root: Path,
    output: Path,
    plan: dict[str, Any],
    state: dict[str, Any],
    cases: list[dict[str, Any]],
    expected_trial_count: int,
) -> None:
    configure_moss_execution_environment()
    os.environ.setdefault("CUBLAS_WORKSPACE_CONFIG", ":4096:8")
    with contextlib.redirect_stdout(sys.stderr):
        import soundfile as sf
        import torch
        import torchaudio.functional as audio_functional

        from moss_soundeffect_v2 import MossSoundEffectPipeline

    if not torch.cuda.is_available():
        raise QualificationRunError("CUDA is required for MOSS qualification")
    device = torch.device("cuda")
    torch.backends.cudnn.benchmark = False
    torch.backends.cudnn.deterministic = True
    torch.use_deterministic_algorithms(True, warn_only=True)
    torch.cuda.empty_cache()

    print("[moss-v2] loading pinned model once with staged CPU offload", flush=True)
    with contextlib.redirect_stdout(sys.stderr):
        pipeline = MossSoundEffectPipeline.from_pretrained(
            str(model_root), torch_dtype=torch.bfloat16, device="cpu", local_files_only=True
        )
        cast_floating_module_preserving_complex(pipeline.engine.dit, torch.bfloat16)
        pipeline.engine.device = device
        pipeline.engine.torch_dtype = torch.bfloat16
        pipeline.engine.vram_management_enabled = True

    for case in cases:
        trial_id = case["trial_id"]
        print(
            f"[moss-v2] {case['ordinal']}/{expected_trial_count} "
            f"{case['scenario_id']} seed {case['seed']}",
            flush=True,
        )
        torch.cuda.empty_cache()
        torch.cuda.reset_peak_memory_stats(device)
        started = time.perf_counter()
        try:
            duration_seconds = case["duration_ms"] / 1_000.0
            with torch.inference_mode(), contextlib.redirect_stdout(sys.stderr):
                generated = pipeline(
                    prompt=case["prompt_text"],
                    seconds=duration_seconds,
                    num_inference_steps=plan["steps"],
                    cfg_scale=plan["cfg_milli"] / 1_000.0,
                    sigma_shift=plan["sigma_shift_milli"] / 1_000.0,
                    seed=case["seed"],
                    negative_prompt="",
                    max_inference_seconds=math.ceil(duration_seconds),
                )
            torch.cuda.synchronize(device)
            waveform = generated[0].detach().to(torch.float32).cpu()
            del generated
            peak_allocated = int(torch.cuda.max_memory_allocated(device))
            peak_reserved = int(torch.cuda.max_memory_reserved(device))
            if peak_reserved >= VRAM_CEILING_BYTES:
                raise QualificationRunError("worker exceeded the frozen 8 GiB VRAM ceiling")
            if waveform.ndim != 2 or waveform.shape[0] != 1 or waveform.shape[1] < 2:
                raise QualificationRunError("unexpected MOSS waveform shape")
            if not bool(torch.isfinite(waveform).all()):
                raise QualificationRunError("MOSS waveform contains NaN or infinity")
            if int(pipeline.sample_rate) != 48_000:
                waveform = audio_functional.resample(waveform, int(pipeline.sample_rate), 48_000)
            waveform = waveform.repeat(2, 1)
            mastered = apply_mastering(
                waveform,
                48_000,
                case["mastering_profile"],
                torch_module=torch,
                audio_functional=audio_functional,
            )
            raw_path = output / "raw" / f"{trial_id}.raw.wav"
            mastered_path = output / "mastered" / f"{trial_id}.mastered.wav"
            sf.write(raw_path, waveform.T.numpy(), 48_000, format="WAV", subtype="PCM_24")
            sf.write(
                mastered_path,
                mastered.waveform.T.cpu().numpy(),
                48_000,
                format="WAV",
                subtype="PCM_24",
            )
            raw = audio_artifact(output, raw_path)
            mastered_artifact = audio_artifact(output, mastered_path)
            audit = {
                "schema_version": "1.0.0",
                "audit_type": "moss_v2_qualification_diagnostic_only",
                "trial_id": trial_id,
                "intent_sha256": case["intent_sha256"],
                "prompt_sha256": case["prompt_sha256"],
                "seed": case["seed"],
                "steps": plan["steps"],
                "cfg_milli": plan["cfg_milli"],
                "sigma_shift_milli": plan["sigma_shift_milli"],
                "engine": "moss-soundeffect-v2",
                "runtime_revision": SOURCE_REVISION,
                "model_revision": MODEL_REVISION,
                "raw": raw,
                "mastered": mastered_artifact,
                "raw_metrics": mastered.raw_metrics,
                "final_metrics": mastered.final_metrics,
                "actions": list(mastered.actions),
                "technical_passed": mastered.passed,
                "technical_failure_reasons": list(mastered.failure_reasons),
                "gpu_peak_allocated_bytes": peak_allocated,
                "gpu_peak_reserved_bytes": peak_reserved,
                "human_review_required": False,
                "qualification_granted": False,
            }
            audit_path = output / "audits" / f"{trial_id}.json"
            write_json_atomic(audit_path, audit)
            record = {
                "trial_id": trial_id,
                "ordinal": case["ordinal"],
                "state": "generated",
                "generation_seconds": round(time.perf_counter() - started, 3),
                "raw": raw,
                "mastered": mastered_artifact,
                "audit": {
                    "path": audit_path.relative_to(output).as_posix(),
                    "sha256": sha256_file(audit_path),
                },
                "technical_passed": mastered.passed,
                "technical_failure_reasons": list(mastered.failure_reasons),
                "gpu_peak_allocated_bytes": peak_allocated,
                "gpu_peak_reserved_bytes": peak_reserved,
                "human_review_required": False,
                "qualification_granted": False,
            }
            del waveform
        except Exception as error:  # frozen failures remain in the denominator
            print(
                f"[moss-v2] terminal runtime failure {trial_id}: "
                f"{type(error).__name__}: {error}",
                flush=True,
            )
            record = {
                "trial_id": trial_id,
                "ordinal": case["ordinal"],
                "state": "runtime_failed",
                "generation_seconds": round(time.perf_counter() - started, 3),
                "failure_code": type(error).__name__,
                "failure_message": str(error)[:500],
                "technical_passed": False,
                "technical_failure_reasons": ["runtime_failed"],
                "human_review_required": False,
                "qualification_granted": False,
            }
        finally:
            torch.cuda.empty_cache()
        state["items"][trial_id] = record
        state["terminal_trial_count"] = len(state["items"])
        state["status"] = "running"
        state["updated_at_utc"] = utc_now()
        write_json_atomic(output / "run-state.json", state)


def write_manifest(
    output: Path, plan: dict[str, Any], plan_path: Path, state: dict[str, Any]
) -> None:
    ordered = [state["items"][case["trial_id"]] for case in plan["cases"]]
    manifest = {
        "schema_version": "1.0.0",
        "runner_version": RUNNER_VERSION,
        "plan_id": plan["plan_id"],
        "plan_file_sha256": sha256_file(plan_path),
        "model_revision": MODEL_REVISION,
        "source_revision": SOURCE_REVISION,
        "profile_registry_sha256": sha256_file(PROFILE_REGISTRY_PATH),
        "generation": {
            "steps": plan["steps"],
            "cfg_milli": plan["cfg_milli"],
            "sigma_shift_milli": plan["sigma_shift_milli"],
            "expected_trial_count": plan["expected_trial_count"],
            "terminal_trial_count": len(ordered),
            "allow_seed_extension": False,
        },
        "items": ordered,
        "human_review_required": False,
        "qualification_granted": False,
    }
    manifest["manifest_sha256"] = hashlib.sha256(canonical_json(manifest)).hexdigest()
    write_json_atomic(output / "generation-manifest.json", manifest)


def main() -> int:
    args = parse_args()
    plan_path = require_absolute_file(args.plan, "plan")
    model_root = args.model_root.resolve()
    output = args.output.resolve()
    if not args.model_root.is_absolute() or not model_root.is_dir():
        raise QualificationRunError("model root must be an existing absolute directory")
    if not args.output.is_absolute() or not output.parent.is_dir():
        raise QualificationRunError("output must be absolute and its parent must already exist")
    plan = load_plan(plan_path)
    expected_trial_count = plan["expected_trial_count"]
    if args.max_new_cases is not None and not 1 <= args.max_new_cases <= expected_trial_count:
        raise QualificationRunError(
            f"max-new-cases must be in 1..{expected_trial_count}"
        )
    plan_sha256 = sha256_file(plan_path)
    verify_model_artifacts(model_root)
    state = initialize_or_resume(output, plan_sha256, expected_trial_count)
    pending = [case for case in plan["cases"] if case["trial_id"] not in state["items"]]
    limit = len(pending) if args.max_new_cases is None else min(args.max_new_cases, len(pending))
    if limit:
        run_cases(
            model_root,
            output,
            plan,
            state,
            pending[:limit],
            expected_trial_count,
        )
    state["terminal_trial_count"] = len(state["items"])
    state["status"] = (
        "generation_complete"
        if state["terminal_trial_count"] == expected_trial_count
        else "paused"
    )
    state["updated_at_utc"] = utc_now()
    write_json_atomic(output / "run-state.json", state)
    if state["status"] == "generation_complete":
        write_manifest(output, plan, plan_path, state)
    print(
        json.dumps(
            {
                "status": state["status"],
                "terminalTrialCount": state["terminal_trial_count"],
                "expectedTrialCount": expected_trial_count,
                "output": str(output),
                "userListeningRequired": False,
                "qualificationGranted": False,
            },
            ensure_ascii=False,
        )
    )
    return 0


def write_json_atomic(path: Path, value: Any) -> None:
    temporary = path.with_name(f".{path.name}.tmp")
    temporary.write_bytes(
        json.dumps(value, ensure_ascii=False, indent=2, sort_keys=True).encode("utf-8") + b"\n"
    )
    os.replace(temporary, path)


def utc_now() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except QualificationRunError as error:
        print(f"MOSS_V2_QUALIFICATION_ERROR: {error}", file=sys.stderr)
        raise SystemExit(2) from error
