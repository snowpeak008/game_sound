#!/usr/bin/env python3
"""Run the frozen Batch 6C prompt/profile/duration search without human review."""

from __future__ import annotations

import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import sys
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "sfx"))
sys.path.insert(0, str(ROOT / "workers" / "shared"))

from engine_protocol import configure_offline_environment, sha256_file  # noqa: E402
from sfx_mastering import PROFILE_REGISTRY_PATH, canonical_json  # noqa: E402
import run_sfx_mastering_calibration as calibration  # noqa: E402
import run_sfx_stage_a_qualification as stage_a  # noqa: E402

RUNNER_VERSION = "timbre-sfx-batch6c-prompt-search-runner-v1"
RUN_ID = "sfx-batch6c-native-prompt-search-v1"
EXPECTED_TRIAL_COUNT = 180
FROZEN_SEEDS = (104729, 130363, 155921)
FROZEN_PROFILES = (
    "metadata_sfx_tagged",
    "natural_sfx_caption",
    "concise_event_caption",
)


class PromptSearchError(RuntimeError):
    """Fail-closed Batch 6C prompt-search input, resume, or output error."""


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--prompt-manifest", required=True, type=Path)
    parser.add_argument("--suite", required=True, type=Path)
    parser.add_argument("--model-root", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--max-new-cases", type=int, default=None)
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    prompt_path = require_absolute_file(args.prompt_manifest, "prompt manifest")
    suite_path = require_absolute_file(args.suite, "suite")
    model_root = args.model_root.resolve()
    output = args.output.resolve()
    if not args.model_root.is_absolute() or not model_root.is_dir():
        raise PromptSearchError("model root must be an existing absolute directory")
    if not args.output.is_absolute() or not output.parent.is_dir():
        raise PromptSearchError("output must be absolute and its parent must already exist")
    if args.max_new_cases is not None and not 1 <= args.max_new_cases <= EXPECTED_TRIAL_COUNT:
        raise PromptSearchError("max-new-cases must be between 1 and 180")

    configure_offline_environment()
    prompt_manifest = load_json(prompt_path)
    suite = load_json(suite_path)
    cases = compile_cases(prompt_manifest, suite, model_root)
    plan = {
        "steps": 8,
        "cfg_milli": 1000,
        "runtime_profile_id": "sa3-small-sfx-posttrained-standard-8step",
        "runtime_profile_sha256": "04e5e1a89c40d304ec65b37548d81e38c57a1cccf624c92f71073325dae354f2",
        "cases": cases,
    }
    identity = {
        "runner_version": RUNNER_VERSION,
        "prompt_manifest_sha256": sha256_file(prompt_path),
        "suite_sha256": sha256_file(suite_path),
        "model_sha256": calibration.MODEL_SHA256,
        "t5_sha256": calibration.T5_SHA256,
        "profile_registry_sha256": sha256_file(PROFILE_REGISTRY_PATH),
        "steps": 8,
        "cfg_milli": 1000,
        "seeds": list(FROZEN_SEEDS),
        "expected_trial_count": EXPECTED_TRIAL_COUNT,
    }
    plan_sha256 = hashlib.sha256(canonical_json(identity)).hexdigest()
    state = initialize_or_resume(output, plan_sha256)
    pending = [case for case in cases if case["trial_id"] not in state["items"]]
    limit = len(pending) if args.max_new_cases is None else min(args.max_new_cases, len(pending))
    if limit:
        stage_a.EXPECTED_TRIAL_COUNT = EXPECTED_TRIAL_COUNT
        stage_a.RUNNER_VERSION = RUNNER_VERSION
        stage_a.run_cases(model_root, output, plan, state, pending[:limit])
    state["terminal_trial_count"] = len(state["items"])
    state["status"] = (
        "generation_complete"
        if state["terminal_trial_count"] == EXPECTED_TRIAL_COUNT
        else "paused"
    )
    state["updated_at_utc"] = utc_now()
    stage_a.write_json_atomic(output / "run-state.json", state)
    if state["status"] == "generation_complete":
        write_manifest(output, identity, plan_sha256, cases, state)
    print(
        json.dumps(
            {
                "status": state["status"],
                "terminalTrialCount": state["terminal_trial_count"],
                "expectedTrialCount": EXPECTED_TRIAL_COUNT,
                "output": str(output),
                "qualificationGranted": False,
            },
            ensure_ascii=False,
        )
    )
    return 0


def compile_cases(
    prompt_manifest: dict[str, Any], suite: dict[str, Any], model_root: Path
) -> list[dict[str, Any]]:
    if (
        set(prompt_manifest)
        != {
            "schema_version",
            "compiler_version",
            "duration_policy_version",
            "suite_sha256",
            "scenarios",
            "qualification_granted",
        }
        or prompt_manifest["schema_version"] != "1.0.0"
        or prompt_manifest["compiler_version"] != "sfx-native-caption-compiler-v1"
        or prompt_manifest["duration_policy_version"] != "sfx-native-duration-policy-v1"
        or prompt_manifest["qualification_granted"] is not False
    ):
        raise PromptSearchError("prompt manifest identity or authority is invalid")
    suite_scenarios = {
        scenario["scenario_id"]: scenario
        for category in suite["categories"]
        for scenario in category["scenarios"]
    }
    if len(suite_scenarios) != 8 or len(prompt_manifest["scenarios"]) != 8:
        raise PromptSearchError("prompt search requires exactly eight scenarios")

    os.environ.setdefault("HF_HUB_OFFLINE", "1")
    os.environ.setdefault("TRANSFORMERS_OFFLINE", "1")
    from transformers import AutoTokenizer

    tokenizer = AutoTokenizer.from_pretrained(
        model_root / "t5gemma-b-b-ul2", local_files_only=True
    )
    cases = []
    for scenario in prompt_manifest["scenarios"]:
        source = suite_scenarios.get(scenario["scenario_id"])
        if source is None or source["intent"]["category"] != scenario["category"]:
            raise PromptSearchError("prompt scenario is not bound to the frozen suite")
        candidates = scenario["candidates"]
        if [item["profile"] for item in candidates] != list(FROZEN_PROFILES):
            raise PromptSearchError("prompt profiles are not in frozen canonical order")
        for candidate in candidates:
            caption = candidate["generation_caption"]
            prompt_sha256 = hashlib.sha256(canonical_json(caption)).hexdigest()
            if prompt_sha256 != candidate["generation_caption_sha256"]:
                raise PromptSearchError("generation caption hash mismatch")
            token_count = len(tokenizer(caption, add_special_tokens=True)["input_ids"])
            if not 24 <= token_count <= 64:
                raise PromptSearchError("generation caption violates local T5 token budget")
            windows = candidate["duration_policy"]["render_windows_ms"]
            expected_windows = (
                [10_000]
                if scenario["category"] == "ambience"
                else [source["intent"]["design"]["temporal"]["target_ms"], 1_500, 3_000]
            )
            if windows != expected_windows:
                raise PromptSearchError("duration policy does not match frozen scenario windows")
            for seed in FROZEN_SEEDS:
                for duration_ms in windows:
                    ordinal = len(cases) + 1
                    cases.append(
                        {
                            "trial_id": f"batch6c-trial-{ordinal:03d}",
                            "ordinal": ordinal,
                            "category": scenario["category"],
                            "scenario_id": scenario["scenario_id"],
                            "intent_sha256": scenario["intent_sha256"],
                            "prompt_strategy": candidate["profile"],
                            "prompt_text": caption,
                            "prompt_sha256": prompt_sha256,
                            "negative_prompt": None,
                            "seed": seed,
                            "duration_ms": duration_ms,
                            "duration_policy_version": candidate["duration_policy"]["policy_version"],
                            "t5_token_count": token_count,
                            "mastering_profile": source["intent"]["mastering_profile"],
                            "human_review_required": False,
                            "qualification_granted": False,
                        }
                    )
    if len(cases) != EXPECTED_TRIAL_COUNT:
        raise PromptSearchError(f"prompt search compiled {len(cases)} cases instead of 180")
    return cases


def initialize_or_resume(output: Path, plan_sha256: str) -> dict[str, Any]:
    state_path = output / "run-state.json"
    if not output.exists():
        output.mkdir()
        for name in ("raw", "mastered", "audits"):
            (output / name).mkdir()
        state = {
            "schema_version": "1.0.0",
            "runner_version": RUNNER_VERSION,
            "run_id": RUN_ID,
            "plan_file_sha256": plan_sha256,
            "expected_trial_count": EXPECTED_TRIAL_COUNT,
            "terminal_trial_count": 0,
            "status": "running",
            "created_at_utc": utc_now(),
            "updated_at_utc": utc_now(),
            "items": {},
            "qualification_granted": False,
        }
        stage_a.write_json_atomic(state_path, state)
        return state
    if not output.is_dir() or not state_path.is_file():
        raise PromptSearchError("existing output is not a resumable Batch 6C directory")
    state = load_json(state_path)
    if (
        state.get("runner_version") != RUNNER_VERSION
        or state.get("run_id") != RUN_ID
        or state.get("plan_file_sha256") != plan_sha256
        or state.get("expected_trial_count") != EXPECTED_TRIAL_COUNT
        or state.get("qualification_granted") is not False
        or not isinstance(state.get("items"), dict)
        or state.get("terminal_trial_count") != len(state["items"])
    ):
        raise PromptSearchError("existing Batch 6C state failed resume validation")
    return state


def write_manifest(
    output: Path,
    identity: dict[str, Any],
    plan_sha256: str,
    cases: list[dict[str, Any]],
    state: dict[str, Any],
) -> None:
    case_by_id = {case["trial_id"]: case for case in cases}
    items = []
    for ordinal in range(1, EXPECTED_TRIAL_COUNT + 1):
        trial_id = f"batch6c-trial-{ordinal:03d}"
        item = dict(state["items"][trial_id])
        case = case_by_id[trial_id]
        item["scenario_id"] = case["scenario_id"]
        item["category"] = case["category"]
        item["prompt_profile"] = case["prompt_strategy"]
        item["prompt_sha256"] = case["prompt_sha256"]
        item["seed"] = case["seed"]
        item["duration_ms"] = case["duration_ms"]
        item["duration_policy_version"] = case["duration_policy_version"]
        item["t5_token_count"] = case["t5_token_count"]
        items.append(item)
    manifest = {
        "schema_version": "1.0.0",
        "runner_version": RUNNER_VERSION,
        "run_id": RUN_ID,
        "plan_sha256": plan_sha256,
        "identity": identity,
        "model": {
            "engine": calibration.ENGINE,
            "model_revision": calibration.MODEL_REVISION,
            "runtime_revision": calibration.RUNTIME_REVISION,
            "model_sha256": calibration.MODEL_SHA256,
            "t5_sha256": calibration.T5_SHA256,
            "local_hashes_verified": True,
        },
        "generation": {
            "steps": 8,
            "cfg_milli": 1000,
            "expected_trial_count": EXPECTED_TRIAL_COUNT,
            "terminal_trial_count": len(items),
            "allow_seed_extension": False,
        },
        "items": items,
        "human_review_required": False,
        "qualification_granted": False,
    }
    manifest["manifest_sha256"] = hashlib.sha256(canonical_json(manifest)).hexdigest()
    stage_a.write_json_atomic(output / "generation-manifest.json", manifest)


def require_absolute_file(path: Path, label: str) -> Path:
    resolved = path.resolve()
    if not path.is_absolute() or not resolved.is_file():
        raise PromptSearchError(f"{label} must be an existing absolute file")
    return resolved


def load_json(path: Path) -> Any:
    return json.loads(path.read_text(encoding="utf-8"))


def utc_now() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except PromptSearchError as error:
        print(f"BATCH6C_PROMPT_SEARCH_ERROR: {error}", file=sys.stderr)
        raise SystemExit(2) from error
