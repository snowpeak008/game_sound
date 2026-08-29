#!/usr/bin/env python3
"""Score the frozen 24-case MOSS v2 pilot with the existing perceptual gate."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import sys
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "sfx"))

import calibrate_sfx_perceptual_gate as gate  # noqa: E402
import run_moss_v2_qualification as runner  # noqa: E402


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--plan", type=Path, required=True)
    parser.add_argument("--generation-manifest", type=Path, required=True)
    parser.add_argument("--calibration-report", type=Path, required=True)
    parser.add_argument("--audio-root", type=Path, required=True)
    parser.add_argument("--clap-root", type=Path, required=True)
    parser.add_argument("--audiobox-root", type=Path, required=True)
    parser.add_argument("--python-packages", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    return parser.parse_args()


def build_rows(args: argparse.Namespace) -> tuple[list[dict[str, Any]], list[dict[str, Any]]]:
    plan = runner.load_plan(args.plan.resolve())
    generation = gate.load_json(args.generation_manifest)
    gate.require(generation["runner_version"] == runner.RUNNER_VERSION, "runner identity drift")
    gate.require(generation["plan_file_sha256"] == gate.sha256_file(args.plan), "plan hash drift")
    gate.require(len(generation["items"]) == runner.EXPECTED_TRIAL_COUNT, "trial count drift")
    case_by_id = {case["trial_id"]: case for case in plan["cases"]}
    generated_rows: list[dict[str, Any]] = []
    terminal_rows: list[dict[str, Any]] = []
    for item in generation["items"]:
        case = case_by_id[item["trial_id"]]
        base = {
            "trial_id": item["trial_id"],
            "scenario_id": case["scenario_id"],
            "category": case["category"],
            "prompt_profile": case["prompt_profile"],
            "prompt_sha256": case["prompt_sha256"],
            "seed": case["seed"],
            "duration_ms": case["duration_ms"],
            "evaluation_positive_caption": case["evaluation_positive_caption"],
            "confuser_captions": case["confuser_captions"],
            "qualification_granted": False,
        }
        if item["state"] != "generated":
            terminal_rows.append(
                {
                    **base,
                    "state": "runtime_failed",
                    "signal_qa_passed": False,
                    "signal_qa_failure_reasons": ["runtime_failed"],
                    "clap_semantic_margin": None,
                    "audiobox_pq": None,
                    "audiobox_cu": None,
                    "structural_check_passed": False,
                    "accepted_by_automatic_gate": False,
                }
            )
            continue
        audio_path = args.audio_root / item["mastered"]["path"]
        gate.require(audio_path.is_file(), f"missing audio for {item['trial_id']}")
        actual_sha = gate.sha256_file(audio_path)
        gate.require(actual_sha == item["mastered"]["sha256"], "audio hash drift")
        generated_rows.append(
            {
                **base,
                "state": "generated",
                "artifact_sha256": actual_sha,
                "audio_path": str(audio_path.resolve()),
                "signal_qa_passed": item["technical_passed"],
                "signal_qa_failure_reasons": item["technical_failure_reasons"],
            }
        )
    return generated_rows, terminal_rows


def apply_threshold(rows: list[dict[str, Any]], threshold: dict[str, Any]) -> None:
    for row in rows:
        row["accepted_by_automatic_gate"] = bool(
            row["signal_qa_passed"]
            and row["clap_semantic_margin"] >= threshold["clap_semantic_margin_min"]
            and min(row["audiobox_pq"], row["audiobox_cu"])
            >= threshold["audiobox_min_pq_cu"]
            and (row["structural_check_passed"] or not threshold["structural_check_required"])
        )


def aggregate(rows: list[dict[str, Any]]) -> list[dict[str, Any]]:
    results = []
    for category in ("ui", "impact", "foley", "ambience"):
        category_rows = [row for row in rows if row["category"] == category]
        gate.require(len(category_rows) == 6, "each category must contain exactly six trials")
        scenarios = sorted({row["scenario_id"] for row in category_rows})
        gate.require(len(scenarios) == 2, "each category must contain exactly two scenarios")
        scenario_results = []
        for scenario_id in scenarios:
            scenario_rows = [row for row in category_rows if row["scenario_id"] == scenario_id]
            gate.require(len(scenario_rows) == 3, "each scenario must contain exactly three seeds")
            scenario_results.append(
                {
                    "scenario_id": scenario_id,
                    "accepted_seed_count": sum(
                        row["accepted_by_automatic_gate"] for row in scenario_rows
                    ),
                    "all_seeds_passed": all(
                        row["accepted_by_automatic_gate"] for row in scenario_rows
                    ),
                }
            )
        results.append(
            {
                "category": category,
                "passed": all(item["all_seeds_passed"] for item in scenario_results),
                "accepted_trial_count": sum(
                    row["accepted_by_automatic_gate"] for row in category_rows
                ),
                "trial_count": 6,
                "scenarios": scenario_results,
            }
        )
    return results


def main() -> int:
    args = parse_args()
    calibration = gate.load_json(args.calibration_report)
    threshold = calibration["selected_threshold"]
    gate.require(threshold["calibration_gate_passed"], "calibration gate is not frozen-pass")
    generated_rows, failed_rows = build_rows(args)
    if generated_rows:
        gate.evaluate_clap(generated_rows, args.clap_root)
        gate.evaluate_audiobox(generated_rows, args.audiobox_root, args.python_packages)
        gate.add_structural_metrics(generated_rows)
        apply_threshold(generated_rows, threshold)
    rows = generated_rows + failed_rows
    rows.sort(key=lambda row: row["trial_id"])
    category_results = aggregate(rows)
    passed_categories = [item["category"] for item in category_results if item["passed"]]
    public_rows = []
    for row in rows:
        value = dict(row)
        value.pop("audio_path", None)
        public_rows.append(value)
    report = {
        "schema_version": "1.0.0",
        "report_id": "sfx-moss-v2-qualification-score-v1",
        "calibration_report_sha256": gate.sha256_file(args.calibration_report),
        "generation_manifest_sha256": gate.sha256_file(args.generation_manifest),
        "plan_sha256": gate.sha256_file(args.plan),
        "selected_threshold": threshold,
        "trial_count": len(rows),
        "runtime_failure_count": len(failed_rows),
        "signal_qa_pass_count": sum(row["signal_qa_passed"] for row in rows),
        "automatic_gate_accept_count": sum(
            row["accepted_by_automatic_gate"] for row in rows
        ),
        "category_results": category_results,
        "passed_categories": passed_categories,
        "automatic_qualification_pilot_passed": bool(passed_categories),
        "items": public_rows,
        "user_listening_required": bool(passed_categories),
        "maximum_future_human_pairs": 6 if passed_categories else 0,
        "qualification_granted": False,
    }
    report["report_payload_sha256"] = hashlib.sha256(
        gate.canonical_json(report).encode("utf-8")
    ).hexdigest()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(
        json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(
        json.dumps(
            {
                "output": str(args.output),
                "automaticGateAcceptCount": report["automatic_gate_accept_count"],
                "passedCategories": passed_categories,
                "userListeningRequired": report["user_listening_required"],
                "qualificationGranted": False,
            },
            ensure_ascii=False,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
