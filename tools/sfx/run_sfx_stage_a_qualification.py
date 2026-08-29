"""Run the authorized fixed-denominator Batch 6 Stage A generation matrix.

This harness is local/offline, resumable at trial boundaries, and deliberately cannot
grant qualification or alter a production route. Runtime failures remain terminal
members of the frozen 48-trial denominator; there is no seed-extension option.
"""

from __future__ import annotations

import argparse
import contextlib
import copy
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import sys
import time
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
SHARED = ROOT / "workers" / "shared"
sys.path.insert(0, str(SHARED))

from engine_protocol import configure_offline_environment, sha256_file  # noqa: E402
from sfx_mastering import PROFILE_REGISTRY_PATH, apply_mastering, canonical_json  # noqa: E402

import run_sfx_mastering_calibration as calibration  # noqa: E402


RUNNER_VERSION = "timbre-sfx-stage-a-runner-v1"
SUITE_SHA256 = "ab70800fd7dbaffc57599f80e742c0d8fe6ce6d2f12001ded2cbb16babbdd321"
PLAN_SHA256 = "8bf337debed8548dff8915755713274cea8193c2ac3c95c291b4b51c80024efb"
RUNTIME_PROFILE_ID = "sa3-small-sfx-posttrained-standard-8step"
RUNTIME_PROFILE_SHA256 = "04e5e1a89c40d304ec65b37548d81e38c57a1cccf624c92f71073325dae354f2"
FROZEN_SEEDS = (104729, 130363, 155921)
FROZEN_STRATEGIES = ("official_caption_short", "structured_physical_event")
FROZEN_CATEGORIES = ("ui", "impact", "foley", "ambience")
EXPECTED_TRIAL_COUNT = 48


class StageARunError(RuntimeError):
    """Fail-closed Stage A plan, resume, model, or output error."""


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Run the authorized fixed 48-trial SFX Stage A matrix")
    parser.add_argument("--plan", required=True, type=Path)
    parser.add_argument("--model-root", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument(
        "--max-new-cases",
        type=int,
        default=None,
        help="Bound new terminal trials for a smoke/resume run; never changes the denominator.",
    )
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    plan_path = args.plan.resolve()
    model_root = args.model_root.resolve()
    output = args.output.resolve()
    if not args.plan.is_absolute() or not plan_path.is_file():
        raise StageARunError("plan must be an existing absolute file")
    if not args.model_root.is_absolute():
        raise StageARunError("model root must be absolute")
    if not args.output.is_absolute() or not output.parent.is_dir():
        raise StageARunError("output must be absolute and its parent must already exist")
    if args.max_new_cases is not None and not 1 <= args.max_new_cases <= EXPECTED_TRIAL_COUNT:
        raise StageARunError("max-new-cases must be between 1 and 48")

    plan = json.loads(plan_path.read_text(encoding="utf-8"))
    validate_run_plan(plan)
    calibration._verify_model_root(model_root)
    plan_file_sha256 = sha256_file(plan_path)
    state = initialize_or_resume(output, plan_file_sha256)
    pending = [case for case in plan["cases"] if case["trial_id"] not in state["items"]]
    if not pending:
        print(json.dumps({"status": state["status"], "output": str(output)}, ensure_ascii=False))
        return 0

    limit = len(pending) if args.max_new_cases is None else min(args.max_new_cases, len(pending))
    run_cases(model_root, output, plan, state, pending[:limit])
    terminal_count = len(state["items"])
    state["terminal_trial_count"] = terminal_count
    state["status"] = "generation_complete" if terminal_count == EXPECTED_TRIAL_COUNT else "paused"
    state["updated_at_utc"] = utc_now()
    write_json_atomic(output / "run-state.json", state)
    if terminal_count == EXPECTED_TRIAL_COUNT:
        write_generation_manifest(output, plan, state, plan_file_sha256)
    print(
        json.dumps(
            {
                "status": state["status"],
                "terminalTrialCount": terminal_count,
                "expectedTrialCount": EXPECTED_TRIAL_COUNT,
                "output": str(output),
            },
            ensure_ascii=False,
        )
    )
    return 0


def validate_run_plan(plan: Any) -> None:
    expected_root = {
        "schema_version",
        "run_plan_id",
        "suite_id",
        "suite_sha256",
        "plan_id",
        "plan_sha256",
        "runtime_profile_id",
        "runtime_profile_sha256",
        "steps",
        "cfg_milli",
        "expected_trial_count",
        "allow_seed_extension",
        "real_run_authorized",
        "qualification_granted",
        "cases",
    }
    if not isinstance(plan, dict) or set(plan) != expected_root:
        raise StageARunError("run plan root is not the strict v1 contract")
    if (
        plan["schema_version"] != "1.0.0"
        or plan["run_plan_id"] != "sfx-stage-a-sa3-run-plan-v1"
        or plan["suite_id"] != "sfx-stage-a-core-v1"
        or plan["suite_sha256"] != SUITE_SHA256
        or plan["plan_id"] != "sfx-stage-a-core-plan-v1"
        or plan["plan_sha256"] != PLAN_SHA256
        or plan["runtime_profile_id"] != RUNTIME_PROFILE_ID
        or plan["runtime_profile_sha256"] != RUNTIME_PROFILE_SHA256
        or plan["steps"] != 8
        or plan["cfg_milli"] != 1000
        or plan["expected_trial_count"] != EXPECTED_TRIAL_COUNT
        or plan["allow_seed_extension"] is not False
        or plan["real_run_authorized"] is not True
        or plan["qualification_granted"] is not False
    ):
        raise StageARunError("run plan identity, policy, denominator, or authority is invalid")
    cases = plan["cases"]
    if not isinstance(cases, list) or len(cases) != EXPECTED_TRIAL_COUNT:
        raise StageARunError("run plan must contain exactly 48 cases")
    expected_case_keys = {
        "trial_id",
        "ordinal",
        "category",
        "scenario_id",
        "intent_sha256",
        "prompt_strategy",
        "prompt_text",
        "prompt_sha256",
        "negative_prompt",
        "seed",
        "duration_ms",
        "mastering_profile",
        "human_review_required",
        "qualification_granted",
    }
    identities: set[tuple[str, str, int]] = set()
    category_counts = {category: 0 for category in FROZEN_CATEGORIES}
    scenario_matrix: dict[str, set[tuple[str, int]]] = {}
    for index, case in enumerate(cases, start=1):
        if not isinstance(case, dict) or set(case) != expected_case_keys:
            raise StageARunError(f"trial {index} is not the strict run-case contract")
        if (
            case["trial_id"] != f"stage-a-trial-{index:02d}"
            or case["ordinal"] != index
            or case["category"] not in FROZEN_CATEGORIES
            or case["prompt_strategy"] not in FROZEN_STRATEGIES
            or case["seed"] not in FROZEN_SEEDS
            or case["negative_prompt"] is not None
            or case["human_review_required"] is not True
            or case["qualification_granted"] is not False
            or not isinstance(case["duration_ms"], int)
            or not 50 <= case["duration_ms"] <= 120_000
            or not lower_sha256(case["intent_sha256"])
            or not isinstance(case["prompt_text"], str)
            or not 1 <= len(case["prompt_text"]) <= 1_200
        ):
            raise StageARunError(f"trial {index} identity or policy is invalid")
        prompt_hash = hashlib.sha256(canonical_json(case["prompt_text"])).hexdigest()
        if prompt_hash != case["prompt_sha256"]:
            raise StageARunError(f"trial {index} prompt hash does not bind its text")
        identity = (case["scenario_id"], case["prompt_strategy"], case["seed"])
        if identity in identities:
            raise StageARunError(f"trial {index} duplicates a scenario/strategy/seed identity")
        identities.add(identity)
        category_counts[case["category"]] += 1
        scenario_matrix.setdefault(case["scenario_id"], set()).add(
            (case["prompt_strategy"], case["seed"])
        )
    expected_matrix = {(strategy, seed) for strategy in FROZEN_STRATEGIES for seed in FROZEN_SEEDS}
    if category_counts != {category: 12 for category in FROZEN_CATEGORIES}:
        raise StageARunError("run plan must contain exactly 12 trials per category")
    if len(scenario_matrix) != 8 or any(matrix != expected_matrix for matrix in scenario_matrix.values()):
        raise StageARunError("run plan does not close the exact 8x2x3 Cartesian matrix")


def initialize_or_resume(output: Path, plan_file_sha256: str) -> dict[str, Any]:
    state_path = output / "run-state.json"
    if not output.exists():
        output.mkdir()
        for name in ("raw", "mastered", "audits"):
            (output / name).mkdir()
        state = {
            "schema_version": "1.0.0",
            "runner_version": RUNNER_VERSION,
            "run_id": "sfx-stage-a-sa3-v1",
            "plan_file_sha256": plan_file_sha256,
            "expected_trial_count": EXPECTED_TRIAL_COUNT,
            "terminal_trial_count": 0,
            "status": "running",
            "created_at_utc": utc_now(),
            "updated_at_utc": utc_now(),
            "items": {},
            "qualification_granted": False,
        }
        write_json_atomic(state_path, state)
        return state
    if not output.is_dir() or not state_path.is_file():
        raise StageARunError("existing output is not a resumable Stage A directory")
    state = json.loads(state_path.read_text(encoding="utf-8"))
    expected_state_keys = {
        "schema_version",
        "runner_version",
        "run_id",
        "plan_file_sha256",
        "expected_trial_count",
        "terminal_trial_count",
        "status",
        "created_at_utc",
        "updated_at_utc",
        "items",
        "qualification_granted",
    }
    if (
        not isinstance(state, dict)
        or set(state) != expected_state_keys
        or state["schema_version"] != "1.0.0"
        or state["runner_version"] != RUNNER_VERSION
        or state["run_id"] != "sfx-stage-a-sa3-v1"
        or state["plan_file_sha256"] != plan_file_sha256
        or state["expected_trial_count"] != EXPECTED_TRIAL_COUNT
        or state["qualification_granted"] is not False
        or not isinstance(state["items"], dict)
        or state["terminal_trial_count"] != len(state["items"])
    ):
        raise StageARunError("existing Stage A state failed resume validation")
    return state


def run_cases(
    model_root: Path,
    output: Path,
    plan: dict[str, Any],
    state: dict[str, Any],
    cases: list[dict[str, Any]],
) -> None:
    configure_offline_environment()
    os.environ.setdefault("CUBLAS_WORKSPACE_CONFIG", ":4096:8")
    with contextlib.redirect_stdout(sys.stderr):
        import soundfile as sf
        import torch
        import torchaudio.functional as audio_functional
        from stable_audio_3.loading_utils import load_diffusion_cond
        from stable_audio_3.model import StableAudioModel

    if not torch.cuda.is_available():
        raise StageARunError("CUDA is required for the authorized Stage A run")
    torch.backends.cudnn.benchmark = False
    torch.backends.cudnn.deterministic = True
    torch.use_deterministic_algorithms(True, warn_only=True)
    torch.cuda.empty_cache()

    config = copy.deepcopy(json.loads((model_root / "model_config.json").read_text(encoding="utf-8")))
    prompt_configs = [
        item
        for item in config["model"]["conditioning"]["configs"]
        if item.get("id") == "prompt" and item.get("type") == "t5gemma"
    ]
    if len(prompt_configs) != 1:
        raise StageARunError("expected exactly one local t5gemma prompt conditioner")
    conditioner = prompt_configs[0]["config"]
    conditioner.pop("repo_id", None)
    conditioner.pop("subfolder", None)
    conditioner["model_path"] = str((model_root / "t5gemma-b-b-ul2").resolve())

    print("[stage-a] loading pinned model once", flush=True)
    with contextlib.redirect_stdout(sys.stderr):
        model = load_diffusion_cond(
            config,
            str((model_root / "model.safetensors").resolve()),
            device="cuda",
            model_half=True,
        )
        wrapper = StableAudioModel(model, config, "cuda", True)
        torch.cuda.synchronize()
    source_sample_rate = int(wrapper.model.sample_rate)

    for case in cases:
        trial_id = case["trial_id"]
        human_review_required = case.get("human_review_required", True)
        print(
            f"[stage-a] {case['ordinal']}/{EXPECTED_TRIAL_COUNT} {case['scenario_id']} "
            f"{case['prompt_strategy']} seed {case['seed']}",
            flush=True,
        )
        torch.cuda.empty_cache()
        started = time.perf_counter()
        try:
            with torch.inference_mode(), contextlib.redirect_stdout(sys.stderr):
                generated = wrapper.generate(
                    prompt=case["prompt_text"],
                    negative_prompt=None,
                    duration=case["duration_ms"] / 1000.0,
                    seed=case["seed"],
                    steps=plan["steps"],
                    cfg_scale=plan["cfg_milli"] / 1000.0,
                    batch_size=1,
                    chunked_decode=True,
                )
            torch.cuda.synchronize()
            waveform = generated[0].detach().to(torch.float32).cpu()
            del generated
            if waveform.ndim != 2 or waveform.shape[0] not in (1, 2) or waveform.shape[1] < 2:
                raise StageARunError("unexpected waveform shape")
            if not bool(torch.isfinite(waveform).all()):
                raise StageARunError("non-finite waveform")
            if waveform.shape[0] == 1:
                waveform = waveform.repeat(2, 1)
            if source_sample_rate != 48_000:
                waveform = audio_functional.resample(waveform, source_sample_rate, 48_000)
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
            sf.write(mastered_path, mastered.waveform.T.cpu().numpy(), 48_000, format="WAV", subtype="PCM_24")
            raw = calibration._audio_artifact(output, raw_path)
            mastered_artifact = calibration._audio_artifact(output, mastered_path)
            audit = {
                "schema_version": "1.0.0",
                "audit_type": "stage_a_diagnostic_only",
                "trial_id": trial_id,
                "intent_sha256": case["intent_sha256"],
                "prompt_sha256": case["prompt_sha256"],
                "seed": case["seed"],
                "steps": plan["steps"],
                "cfg_milli": plan["cfg_milli"],
                "runtime_profile_id": plan["runtime_profile_id"],
                "runtime_profile_sha256": plan["runtime_profile_sha256"],
                "profile": mastered.profile_id,
                "profile_fingerprint": mastered.profile_fingerprint,
                "policy_version": mastered.policy_version,
                "engine": calibration.ENGINE,
                "runtime_revision": calibration.RUNTIME_REVISION,
                "model_revision": calibration.MODEL_REVISION,
                "raw": raw,
                "mastered": mastered_artifact,
                "raw_metrics": mastered.raw_metrics,
                "final_metrics": mastered.final_metrics,
                "actions": list(mastered.actions),
                "technical_passed": mastered.passed,
                "technical_failure_reasons": list(mastered.failure_reasons),
                "human_review_required": human_review_required,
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
                "audit": calibration._file_artifact(output, audit_path),
                "technical_passed": mastered.passed,
                "technical_failure_reasons": list(mastered.failure_reasons),
                "human_review_required": human_review_required,
                "qualification_granted": False,
            }
            del waveform
        except Exception as error:  # one frozen case reaches a terminal failure; no replacement
            print(f"[stage-a] terminal runtime failure {trial_id}: {type(error).__name__}: {error}", flush=True)
            record = {
                "trial_id": trial_id,
                "ordinal": case["ordinal"],
                "state": "runtime_failed",
                "generation_seconds": round(time.perf_counter() - started, 3),
                "failure_code": type(error).__name__,
                "failure_message": str(error)[:500],
                "technical_passed": False,
                "technical_failure_reasons": ["runtime_failed"],
                "human_review_required": human_review_required,
                "qualification_granted": False,
            }
        finally:
            torch.cuda.empty_cache()
        state["items"][trial_id] = record
        state["terminal_trial_count"] = len(state["items"])
        state["status"] = "running"
        state["updated_at_utc"] = utc_now()
        write_json_atomic(output / "run-state.json", state)


def write_generation_manifest(
    output: Path,
    plan: dict[str, Any],
    state: dict[str, Any],
    plan_file_sha256: str,
) -> None:
    ordered = [state["items"][f"stage-a-trial-{ordinal:02d}"] for ordinal in range(1, 49)]
    manifest = {
        "schema_version": "1.0.0",
        "runner_version": RUNNER_VERSION,
        "run_id": state["run_id"],
        "suite_sha256": SUITE_SHA256,
        "plan_sha256": PLAN_SHA256,
        "plan_file_sha256": plan_file_sha256,
        "model": {
            "engine": calibration.ENGINE,
            "model_revision": calibration.MODEL_REVISION,
            "runtime_revision": calibration.RUNTIME_REVISION,
            "model_sha256": calibration.MODEL_SHA256,
            "t5_sha256": calibration.T5_SHA256,
            "local_hashes_verified": True,
        },
        "generation": {
            "steps": plan["steps"],
            "cfg_milli": plan["cfg_milli"],
            "runtime_profile_id": plan["runtime_profile_id"],
            "runtime_profile_sha256": plan["runtime_profile_sha256"],
            "expected_trial_count": EXPECTED_TRIAL_COUNT,
            "terminal_trial_count": len(ordered),
            "allow_seed_extension": False,
        },
        "items": ordered,
        "profile_registry_sha256": sha256_file(PROFILE_REGISTRY_PATH),
        "human_review_required": True,
        "qualification_granted": False,
    }
    manifest["manifest_sha256"] = hashlib.sha256(canonical_json(manifest)).hexdigest()
    write_json_atomic(output / "generation-manifest.json", manifest)


def write_json_atomic(path: Path, value: Any) -> None:
    temporary = path.with_name(f".{path.name}.tmp")
    temporary.write_bytes(
        json.dumps(value, ensure_ascii=False, indent=2, sort_keys=True).encode("utf-8") + b"\n"
    )
    os.replace(temporary, path)


def lower_sha256(value: Any) -> bool:
    return (
        isinstance(value, str)
        and len(value) == 64
        and all(character in "0123456789abcdef" for character in value)
    )


def utc_now() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except StageARunError as error:
        print(f"STAGE_A_RUN_ERROR: {error}", file=sys.stderr)
        raise SystemExit(2) from error
