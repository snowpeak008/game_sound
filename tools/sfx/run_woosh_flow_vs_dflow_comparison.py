#!/usr/bin/env python3
"""Generate the frozen six Woosh-Flow sides for a bounded Flow/DFlow blind comparison."""

from __future__ import annotations

import argparse
import gc
import hashlib
import json
from pathlib import Path
import sys
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "sfx"))

import run_woosh_flow_smoke as flow  # noqa: E402


RUNNER_VERSION = "timbre-sfx-woosh-flow-vs-dflow-six-runner-v1"
COMPARISON_ID = "sfx-batch13-woosh-flow-vs-dflow-six-v1"
SOURCE_PLAN_ID = "sfx-woosh-dflow-basic-acceptance-v1"
SOURCE_PLAN_FILE_SHA256 = "c662885f66421da670fbb7faa825aad4aabf09f3b4d8c9619f0f99e442b0555f"
SOURCE_PLAN_PAYLOAD_SHA256 = "ce46244a75c2fd440d83a75e34400b7c43e015a803601a52a9258a7fcd5a8c17"
SELECTED_ORDINALS = (1, 3, 5, 7, 9, 11)
EXPECTED_TRIAL_COUNT = 6


def require(condition: bool, message: str) -> None:
    if not condition:
        raise flow.WooshFlowSmokeError(message)


def read_json(path: Path) -> dict[str, Any]:
    value = json.loads(path.read_text(encoding="utf-8"))
    require(isinstance(value, dict), f"JSON root must be an object: {path.name}")
    return value


def write_json(path: Path, value: dict[str, Any]) -> None:
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def validate_source_plan(path: Path) -> list[dict[str, Any]]:
    require(path.is_absolute() and path.is_file(), "source plan must be an existing absolute file")
    require(flow.sha256_file(path) == SOURCE_PLAN_FILE_SHA256, "source plan file SHA-256 drift")
    plan = read_json(path)
    require(plan.get("plan_id") == SOURCE_PLAN_ID, "source plan identity drift")
    require(plan.get("plan_payload_sha256") == SOURCE_PLAN_PAYLOAD_SHA256, "source plan payload drift")
    require(plan.get("source_revision") == flow.SOURCE_REVISION, "source revision drift")
    require(plan.get("model_release") == flow.MODEL_RELEASE, "source model release drift")
    require(plan.get("cfg_milli") == 4_500, "source CFG drift")
    require(plan.get("expected_trial_count") == 12, "source denominator drift")
    require(plan.get("allow_seed_extension") is False, "source plan allows seed extension")
    require(plan.get("qualification_granted") is False, "source plan cannot grant qualification")
    cases = plan.get("cases")
    require(isinstance(cases, list) and len(cases) == 12, "source case denominator drift")
    by_ordinal = {case.get("ordinal"): case for case in cases if isinstance(case, dict)}
    require(len(by_ordinal) == 12 and set(by_ordinal) == set(range(1, 13)), "source case ordinal drift")
    selected: list[dict[str, Any]] = []
    identities: set[tuple[str, int]] = set()
    for ordinal in SELECTED_ORDINALS:
        source = by_ordinal[ordinal]
        for key in ("trial_id", "group", "scenario_id", "prompt_text", "mastering_profile"):
            require(isinstance(source.get(key), str) and bool(source[key]), f"source case {ordinal} missing {key}")
        require(isinstance(source.get("seed"), int) and source["seed"] >= 0, f"source case {ordinal} missing seed")
        require(source.get("ordinal") == ordinal, f"source ordinal {ordinal} rebound")
        require(source.get("latent_frames") == 501, f"source latent frame drift at {ordinal}")
        require(source.get("duration_ms") == 5_000, f"source duration drift at {ordinal}")
        require(source.get("qualification_granted") is False, f"source case {ordinal} grants qualification")
        prompt_sha256 = hashlib.sha256(flow.canonical_json(source["prompt_text"])).hexdigest()
        require(source.get("prompt_sha256") == prompt_sha256, f"source prompt hash drift at {ordinal}")
        identity = (source["scenario_id"], source["seed"])
        require(identity not in identities, "selected scenario/seed identity duplicated")
        identities.add(identity)
        selected.append({
            "case_id": f"woosh-flow-vs-dflow-{ordinal:02d}",
            "scenario_id": source["scenario_id"],
            "prompt_text": source["prompt_text"],
            "seed": source["seed"],
            "latent_frames": source["latent_frames"],
            "duration_ms": source["duration_ms"],
            "cfg_milli": plan["cfg_milli"],
            "rtol_millionths": 1_000,
            "atol_millionths": 1_000,
            "ode_method": "dopri5",
            "mastering_profile": source["mastering_profile"],
            "source_ordinal": ordinal,
            "source_trial_id": source["trial_id"],
            "group": source["group"],
        })
    require(len(selected) == EXPECTED_TRIAL_COUNT, "comparison denominator drift")
    return selected


def validate_smoke_reproducibility_anchor(path: Path) -> dict[str, Any]:
    require(path.is_absolute() and path.is_file(), "smoke result must be an existing absolute file")
    result = read_json(path)
    case = result.get("case", {})
    expected_prompt_sha256 = hashlib.sha256(flow.canonical_json(flow.SMOKE_CASE["prompt_text"])).hexdigest()
    require(case.get("scenario_id") == "wood-fire-burning", "smoke anchor scenario drift")
    require(case.get("seed") == 304253, "smoke anchor seed drift")
    require(case.get("prompt_sha256") == expected_prompt_sha256, "smoke anchor prompt drift")
    require(result.get("technical_passed") is True, "smoke anchor did not pass technical QA")
    require(result.get("internal_stable_quality_granted") is False, "smoke anchor grants quality")
    for key in ("raw", "mastered"):
        require(isinstance(result.get(key), dict) and len(result[key].get("sha256", "")) == 64, f"smoke anchor {key} missing")
    return result


def comparison_case_for_generation(case: dict[str, Any]) -> dict[str, Any]:
    return {key: case[key] for key in (
        "case_id", "scenario_id", "prompt_text", "seed", "latent_frames", "duration_ms",
        "cfg_milli", "rtol_millionths", "atol_millionths", "ode_method", "mastering_profile",
    )}


def run_comparison(
    runtime_root: Path,
    archive: Path,
    source_plan: Path,
    smoke_result: Path,
    output: Path,
) -> dict[str, Any]:
    selected = validate_source_plan(source_plan)
    smoke_anchor = validate_smoke_reproducibility_anchor(smoke_result)
    provenance = flow.verify_runtime(runtime_root, archive)
    output.mkdir()
    items: list[dict[str, Any]] = []
    for index, case in enumerate(selected, start=1):
        print(
            f"[woosh-flow-comparison] {index}/{EXPECTED_TRIAL_COUNT} "
            f"{case['scenario_id']} seed {case['seed']}",
            flush=True,
        )
        trial_dir = output / f"trial-{case['source_ordinal']:02d}"
        trial_dir.mkdir()
        result = flow.run_smoke(
            runtime_root,
            trial_dir,
            provenance,
            comparison_case_for_generation(case),
            RUNNER_VERSION,
        )
        result["source_binding"] = {
            "source_plan_id": SOURCE_PLAN_ID,
            "source_plan_file_sha256": SOURCE_PLAN_FILE_SHA256,
            "source_plan_payload_sha256": SOURCE_PLAN_PAYLOAD_SHA256,
            "source_ordinal": case["source_ordinal"],
            "source_trial_id": case["source_trial_id"],
            "group": case["group"],
        }
        result["result_payload_sha256"] = hashlib.sha256(flow.canonical_json({
            key: value for key, value in result.items() if key != "result_payload_sha256"
        })).hexdigest()
        write_json(trial_dir / "result.json", result)
        if case["source_ordinal"] == 9:
            require(result["raw"]["sha256"] == smoke_anchor["raw"]["sha256"], "smoke raw reproducibility drift")
            require(
                result["mastered"]["sha256"] == smoke_anchor["mastered"]["sha256"],
                "smoke mastered reproducibility drift",
            )
        items.append({
            "comparison_trial_id": case["case_id"],
            "source_ordinal": case["source_ordinal"],
            "source_trial_id": case["source_trial_id"],
            "group": case["group"],
            "scenario_id": case["scenario_id"],
            "seed": case["seed"],
            "prompt_sha256": result["case"]["prompt_sha256"],
            "result": f"trial-{case['source_ordinal']:02d}/result.json",
            "raw": {**result["raw"], "path": f"trial-{case['source_ordinal']:02d}/{result['raw']['path']}"},
            "mastered": {
                **result["mastered"],
                "path": f"trial-{case['source_ordinal']:02d}/{result['mastered']['path']}",
            },
            "technical_passed": result["technical_passed"],
            "technical_failure_reasons": result["technical_failure_reasons"],
            "function_evaluations": result["generation"]["function_evaluations"],
            "generation_seconds": result["generation"]["generation_seconds"],
            "gpu_peak_reserved_bytes": result["generation"]["gpu_peak_reserved_bytes"],
        })
        gc.collect()
    all_technical = all(item["technical_passed"] for item in items)
    manifest = {
        "schema_version": "1.0.0",
        "comparison_id": COMPARISON_ID,
        "runner_version": RUNNER_VERSION,
        "purpose": "bounded_same_input_flow_vs_dflow_quality_comparison",
        "selection_rule": "canonical_ordinals_1_and_3_per_group",
        "selected_ordinals": list(SELECTED_ORDINALS),
        "expected_trial_count": EXPECTED_TRIAL_COUNT,
        "terminal_trial_count": len(items),
        "allow_seed_extension": False,
        "source_plan_file_sha256": SOURCE_PLAN_FILE_SHA256,
        "model": {"provider": "sony-woosh-flow-public", "release": flow.MODEL_RELEASE, **provenance},
        "items": items,
        "technical_passed": all_technical,
        "human_quality_reviewed": False,
        "internal_stable_quality_granted": False,
    }
    manifest["manifest_payload_sha256"] = hashlib.sha256(flow.canonical_json(manifest)).hexdigest()
    write_json(output / "generation-manifest.json", manifest)
    require(len(items) == EXPECTED_TRIAL_COUNT and all_technical, "comparison generation is not review-ready")
    return manifest


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runtime-root", type=Path, required=True)
    parser.add_argument("--archive", type=Path, required=True)
    parser.add_argument("--source-plan", type=Path, required=True)
    parser.add_argument("--smoke-result", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    runtime_root = args.runtime_root.resolve()
    archive = args.archive.resolve()
    source_plan = args.source_plan.resolve()
    smoke_result = args.smoke_result.resolve()
    output = args.output.resolve()
    require(args.output.is_absolute() and output.parent.is_dir(), "output must be absolute and parent must exist")
    require(not output.exists(), "comparison output already exists")
    manifest = run_comparison(runtime_root, archive, source_plan, smoke_result, output)
    print(json.dumps({
        "status": "ready_for_blind_package",
        "output": str(output),
        "terminalTrialCount": manifest["terminal_trial_count"],
        "technicalPassed": manifest["technical_passed"],
        "internalStableQualityGranted": False,
    }, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
