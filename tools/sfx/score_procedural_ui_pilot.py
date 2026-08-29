#!/usr/bin/env python3
"""Score the frozen procedural UI pilot with the existing perceptual gate."""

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
import render_procedural_ui_pilot as renderer  # noqa: E402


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


def build_rows(plan_path: Path, manifest_path: Path, audio_root: Path) -> list[dict[str, Any]]:
    plan = renderer.load_plan(plan_path)
    manifest = gate.load_json(manifest_path)
    gate.require(manifest["renderer_version"] == renderer.RENDERER_VERSION, "renderer drift")
    gate.require(manifest["plan_file_sha256"] == gate.sha256_file(plan_path), "plan hash drift")
    gate.require(manifest["terminal_trial_count"] == 6, "terminal denominator drift")
    gate.require(manifest["runtime_failure_count"] == 0, "runtime failures present")
    gate.require(len(manifest["items"]) == 6, "item denominator drift")
    expected_pairs = [
        (scenario["scenario_id"], seed)
        for scenario in plan["scenarios"]
        for seed in plan["seeds"]
    ]
    rows: list[dict[str, Any]] = []
    for item, expected in zip(manifest["items"], expected_pairs, strict=True):
        gate.require((item["scenario_id"], item["seed"]) == expected, "case order drift")
        gate.require(item["state"] == "generated", "non-generated trial")
        audio_path = audio_root / item["audio"]["path"]
        gate.require(audio_path.is_file(), "audio missing")
        gate.require(gate.sha256_file(audio_path) == item["audio"]["sha256"], "audio hash drift")
        rows.append({
            "trial_id": item["trial_id"],
            "scenario_id": item["scenario_id"],
            "category": "ui",
            "seed": item["seed"],
            "duration_ms": item["duration_ms"],
            "evaluation_positive_caption": item["evaluation_positive_caption"],
            "confuser_captions": item["confuser_captions"],
            "audio_path": str(audio_path.resolve()),
            "artifact_sha256": item["audio"]["sha256"],
            "signal_qa_passed": item["technical_passed"],
            "qualification_granted": False,
        })
    return rows


def main() -> int:
    args = parse_args()
    calibration = gate.load_json(args.calibration_report)
    threshold = calibration["selected_threshold"]
    gate.require(threshold["calibration_gate_passed"], "calibration gate is not frozen-pass")
    rows = build_rows(args.plan.resolve(), args.generation_manifest.resolve(), args.audio_root.resolve())
    gate.evaluate_clap(rows, args.clap_root)
    gate.evaluate_audiobox(rows, args.audiobox_root, args.python_packages)
    gate.add_structural_metrics(rows)
    for row in rows:
        row["accepted_by_automatic_gate"] = bool(
            row["signal_qa_passed"]
            and row["clap_semantic_margin"] >= threshold["clap_semantic_margin_min"]
            and min(row["audiobox_pq"], row["audiobox_cu"])
            >= threshold["audiobox_min_pq_cu"]
            and (row["structural_check_passed"] or not threshold["structural_check_required"])
        )
    scenario_results = []
    for scenario_id in renderer.EXPECTED_SCENARIOS:
        scenario_rows = [row for row in rows if row["scenario_id"] == scenario_id]
        gate.require(len(scenario_rows) == 3, "scenario denominator drift")
        scenario_results.append({
            "scenario_id": scenario_id,
            "accepted_seed_count": sum(row["accepted_by_automatic_gate"] for row in scenario_rows),
            "all_seeds_passed": all(row["accepted_by_automatic_gate"] for row in scenario_rows),
        })
    pilot_passed = all(item["all_seeds_passed"] for item in scenario_results)
    public_rows = []
    for row in rows:
        value = dict(row)
        value.pop("audio_path")
        public_rows.append(value)
    report = {
        "schema_version": "1.0.0",
        "report_id": "sfx-procedural-ui-qualification-score-v1",
        "calibration_report_sha256": gate.sha256_file(args.calibration_report),
        "generation_manifest_sha256": gate.sha256_file(args.generation_manifest),
        "plan_sha256": gate.sha256_file(args.plan),
        "selected_threshold": threshold,
        "trial_count": 6,
        "runtime_failure_count": 0,
        "signal_qa_pass_count": sum(row["signal_qa_passed"] for row in rows),
        "automatic_gate_accept_count": sum(row["accepted_by_automatic_gate"] for row in rows),
        "scenario_results": scenario_results,
        "category": "ui",
        "category_passed": pilot_passed,
        "automatic_qualification_pilot_passed": pilot_passed,
        "items": public_rows,
        "user_listening_required": pilot_passed,
        "maximum_future_human_pairs": 2 if pilot_passed else 0,
        "qualification_granted": False,
    }
    report["report_payload_sha256"] = hashlib.sha256(
        renderer.canonical_json(report).encode("utf-8")
    ).hexdigest()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({
        "output": str(args.output.resolve()),
        "automaticGateAcceptCount": report["automatic_gate_accept_count"],
        "categoryPassed": pilot_passed,
        "userListeningRequired": pilot_passed,
        "qualificationGranted": False,
    }))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

