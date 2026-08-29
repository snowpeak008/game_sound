#!/usr/bin/env python3
"""Score the frozen nine-case MOSS v2 animal-vocalization pilot."""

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
from build_moss_v2_animal_pilot_plan import SCENARIOS  # noqa: E402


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


def main() -> int:
    args = parse_args()
    plan = runner.load_plan(args.plan.resolve())
    generation = gate.load_json(args.generation_manifest)
    calibration = gate.load_json(args.calibration_report)
    threshold = calibration["selected_threshold"]
    gate.require(plan["expected_trial_count"] == 9, "animal plan denominator drift")
    gate.require(generation["plan_id"] == plan["plan_id"], "manifest plan identity drift")
    gate.require(generation["plan_file_sha256"] == gate.sha256_file(args.plan), "plan hash drift")
    gate.require(generation["generation"]["terminal_trial_count"] == 9, "generation incomplete")
    case_by_id = {case["trial_id"]: case for case in plan["cases"]}
    rows: list[dict[str, Any]] = []
    runtime_failures = 0
    for item in generation["items"]:
        case = case_by_id[item["trial_id"]]
        base = {
            "trial_id": item["trial_id"], "scenario_id": case["scenario_id"],
            "category": "animal", "seed": case["seed"], "duration_ms": case["duration_ms"],
            "evaluation_positive_caption": case["evaluation_positive_caption"],
            "confuser_captions": case["confuser_captions"], "qualification_granted": False,
        }
        if item["state"] != "generated":
            runtime_failures += 1
            rows.append({**base, "state": "runtime_failed", "signal_qa_passed": False,
                         "clap_semantic_margin": None, "audiobox_pq": None, "audiobox_cu": None,
                         "structural_check_passed": False, "accepted_by_automatic_gate": False})
            continue
        audio_path = args.audio_root / item["mastered"]["path"]
        gate.require(audio_path.is_file(), "audio missing")
        gate.require(gate.sha256_file(audio_path) == item["mastered"]["sha256"], "audio hash drift")
        rows.append({**base, "state": "generated", "audio_path": str(audio_path.resolve()),
                     "artifact_sha256": item["mastered"]["sha256"],
                     "signal_qa_passed": item["technical_passed"]})
    generated_rows = [row for row in rows if row["state"] == "generated"]
    if generated_rows:
        gate.evaluate_clap(generated_rows, args.clap_root)
        gate.evaluate_audiobox(generated_rows, args.audiobox_root, args.python_packages)
        gate.add_structural_metrics(generated_rows)
        structure_by_scenario = {
            item["scenario_id"]: item["structure"] for item in SCENARIOS
        }
        for row in generated_rows:
            bounds = structure_by_scenario[row["scenario_id"]]
            row["structural_check_passed"] = (
                bounds["minimum_peaks"] <= row["structural_event_peak_count"] <= bounds["maximum_peaks"]
            )
            row["accepted_by_automatic_gate"] = bool(
                row["signal_qa_passed"]
                and row["clap_semantic_margin"] >= threshold["clap_semantic_margin_min"]
                and min(row["audiobox_pq"], row["audiobox_cu"]) >= threshold["audiobox_min_pq_cu"]
                and row["structural_check_passed"]
            )
    scenario_results = []
    for scenario in SCENARIOS:
        scenario_rows = [row for row in rows if row["scenario_id"] == scenario["scenario_id"]]
        gate.require(len(scenario_rows) == 3, "scenario denominator drift")
        scenario_results.append({
            "scenario_id": scenario["scenario_id"],
            "accepted_seed_count": sum(row["accepted_by_automatic_gate"] for row in scenario_rows),
            "all_seeds_passed": all(row["accepted_by_automatic_gate"] for row in scenario_rows),
        })
    pilot_passed = all(item["all_seeds_passed"] for item in scenario_results)
    public_rows = []
    for row in rows:
        value = dict(row)
        value.pop("audio_path", None)
        public_rows.append(value)
    report = {
        "schema_version": "1.0.0", "report_id": "sfx-moss-v2-animal-vocalization-score-v1",
        "plan_sha256": gate.sha256_file(args.plan),
        "generation_manifest_sha256": gate.sha256_file(args.generation_manifest),
        "calibration_report_sha256": gate.sha256_file(args.calibration_report),
        "selected_threshold": threshold, "trial_count": 9,
        "runtime_failure_count": runtime_failures,
        "signal_qa_pass_count": sum(row["signal_qa_passed"] for row in rows),
        "automatic_gate_accept_count": sum(row["accepted_by_automatic_gate"] for row in rows),
        "scenario_results": scenario_results,
        "automatic_qualification_pilot_passed": pilot_passed,
        "items": public_rows, "user_listening_required": pilot_passed,
        "maximum_future_human_items": 3 if pilot_passed else 0,
        "qualification_granted": False,
    }
    report["report_payload_sha256"] = hashlib.sha256(
        json.dumps(report, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")
    ).hexdigest()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"output": str(args.output.resolve()), "automaticGateAcceptCount": report["automatic_gate_accept_count"], "pilotPassed": pilot_passed, "userListeningRequired": pilot_passed, "qualificationGranted": False}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

