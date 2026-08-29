#!/usr/bin/env python3
"""Score the 180-case Batch 6C prompt search with the frozen calibrated gate."""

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


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--prompt-manifest", type=Path, required=True)
    parser.add_argument("--generation-manifest", type=Path, required=True)
    parser.add_argument("--calibration-report", type=Path, required=True)
    parser.add_argument("--audio-root", type=Path, required=True)
    parser.add_argument("--clap-root", type=Path, required=True)
    parser.add_argument("--audiobox-root", type=Path, required=True)
    parser.add_argument("--python-packages", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    return parser.parse_args()


def build_rows(args: argparse.Namespace) -> list[dict[str, Any]]:
    prompts = gate.load_json(args.prompt_manifest)
    generation = gate.load_json(args.generation_manifest)
    by_scenario = {item["scenario_id"]: item for item in prompts["scenarios"]}
    candidate_by_key = {
        (scenario["scenario_id"], candidate["profile"]): candidate
        for scenario in prompts["scenarios"]
        for candidate in scenario["candidates"]
    }
    gate.require(len(generation["items"]) == 180, "generation manifest must contain 180 items")
    rows = []
    for item in generation["items"]:
        gate.require(item["state"] == "generated", f"runtime failure in {item['trial_id']}")
        scenario = by_scenario[item["scenario_id"]]
        candidate = candidate_by_key[(item["scenario_id"], item["prompt_profile"])]
        audio_path = args.audio_root / item["mastered"]["path"]
        gate.require(audio_path.is_file(), f"missing audio for {item['trial_id']}")
        actual_sha = gate.sha256_file(audio_path)
        gate.require(actual_sha == item["mastered"]["sha256"], f"audio hash drift in {item['trial_id']}")
        rows.append(
            {
                "trial_id": item["trial_id"],
                "scenario_id": item["scenario_id"],
                "category": item["category"],
                "prompt_profile": item["prompt_profile"],
                "prompt_sha256": item["prompt_sha256"],
                "seed": item["seed"],
                "duration_ms": item["duration_ms"],
                "artifact_sha256": actual_sha,
                "audio_path": str(audio_path.resolve()),
                "evaluation_positive_caption": candidate["evaluation_positive_caption"],
                "confuser_captions": candidate["confuser_captions"],
                "signal_qa_passed": item["technical_passed"],
                "signal_qa_failure_reasons": item["technical_failure_reasons"],
                "qualification_granted": False,
            }
        )
    return rows


def apply_threshold(rows: list[dict[str, Any]], threshold: dict[str, Any]) -> None:
    for row in rows:
        row["accepted_by_automatic_gate"] = bool(
            row["signal_qa_passed"]
            and row["clap_semantic_margin"] >= threshold["clap_semantic_margin_min"]
            and min(row["audiobox_pq"], row["audiobox_cu"])
            >= threshold["audiobox_min_pq_cu"]
            and (row["structural_check_passed"] or not threshold["structural_check_required"])
        )


def aggregate(rows: list[dict[str, Any]]) -> dict[str, Any]:
    profiles = ["metadata_sfx_tagged", "natural_sfx_caption", "concise_event_caption"]
    scenarios = sorted({row["scenario_id"] for row in rows})
    categories = ["ui", "impact", "foley", "ambience"]
    scenario_results = []
    scenario_profile_pass: dict[tuple[str, str], bool] = {}
    for scenario_id in scenarios:
        for profile in profiles:
            candidates = [
                row
                for row in rows
                if row["scenario_id"] == scenario_id and row["prompt_profile"] == profile
            ]
            duration_results = []
            for duration_ms in sorted({row["duration_ms"] for row in candidates}):
                duration_rows = [row for row in candidates if row["duration_ms"] == duration_ms]
                gate.require(len(duration_rows) == 3, "each scenario/profile/duration must have three seeds")
                duration_results.append(
                    {
                        "duration_ms": duration_ms,
                        "accepted_seed_count": sum(row["accepted_by_automatic_gate"] for row in duration_rows),
                        "all_seeds_passed": all(row["accepted_by_automatic_gate"] for row in duration_rows),
                        "worst_semantic_margin": min(row["clap_semantic_margin"] for row in duration_rows),
                        "worst_audiobox_pq_cu": min(
                            min(row["audiobox_pq"], row["audiobox_cu"]) for row in duration_rows
                        ),
                        "signal_qa_pass_count": sum(row["signal_qa_passed"] for row in duration_rows),
                    }
                )
            best = max(
                duration_results,
                key=lambda value: (
                    value["all_seeds_passed"],
                    value["accepted_seed_count"],
                    value["worst_semantic_margin"],
                    value["worst_audiobox_pq_cu"],
                    -value["duration_ms"],
                ),
            )
            scenario_profile_pass[(scenario_id, profile)] = best["all_seeds_passed"]
            scenario_results.append(
                {
                    "scenario_id": scenario_id,
                    "category": candidates[0]["category"],
                    "prompt_profile": profile,
                    "scenario_passed": best["all_seeds_passed"],
                    "selected_duration_ms": best["duration_ms"],
                    "duration_results": duration_results,
                }
            )
    category_results = []
    for category in categories:
        category_scenarios = sorted(
            {row["scenario_id"] for row in rows if row["category"] == category}
        )
        gate.require(len(category_scenarios) == 2, "each category must contain two scenarios")
        for profile in profiles:
            passed = all(scenario_profile_pass[(scenario, profile)] for scenario in category_scenarios)
            category_results.append(
                {
                    "category": category,
                    "prompt_profile": profile,
                    "passed": passed,
                    "passed_scenario_count": sum(
                        scenario_profile_pass[(scenario, profile)] for scenario in category_scenarios
                    ),
                    "scenario_count": 2,
                }
            )
    profile_results = []
    for profile in profiles:
        passed_categories = [
            item["category"]
            for item in category_results
            if item["prompt_profile"] == profile and item["passed"]
        ]
        profile_results.append(
            {
                "prompt_profile": profile,
                "passed_all_categories": len(passed_categories) == 4,
                "passed_categories": passed_categories,
                "passed_scenario_count": sum(
                    scenario_profile_pass[(scenario, profile)] for scenario in scenarios
                ),
                "scenario_count": 8,
            }
        )
    return {
        "scenario_results": scenario_results,
        "category_results": category_results,
        "profile_results": profile_results,
        "automatic_prompt_search_passed": any(
            item["passed_all_categories"] for item in profile_results
        ),
    }


def main() -> int:
    args = parse_args()
    calibration = gate.load_json(args.calibration_report)
    threshold = calibration["selected_threshold"]
    gate.require(threshold["calibration_gate_passed"], "calibration gate is not frozen-pass")
    rows = build_rows(args)
    gate.evaluate_clap(rows, args.clap_root)
    gate.evaluate_audiobox(rows, args.audiobox_root, args.python_packages)
    gate.add_structural_metrics(rows)
    apply_threshold(rows, threshold)
    summary = aggregate(rows)
    public_rows = []
    for row in rows:
        value = dict(row)
        value.pop("audio_path")
        public_rows.append(value)
    report = {
        "schema_version": "1.0.0",
        "report_id": "sfx-batch6c-native-prompt-search-score-v1",
        "calibration_report_sha256": gate.sha256_file(args.calibration_report),
        "generation_manifest_sha256": gate.sha256_file(args.generation_manifest),
        "prompt_manifest_sha256": gate.sha256_file(args.prompt_manifest),
        "selected_threshold": threshold,
        "trial_count": len(rows),
        "runtime_failure_count": 0,
        "signal_qa_pass_count": sum(row["signal_qa_passed"] for row in rows),
        "automatic_gate_accept_count": sum(row["accepted_by_automatic_gate"] for row in rows),
        **summary,
        "items": public_rows,
        "user_listening_required": summary["automatic_prompt_search_passed"],
        "maximum_future_human_pairs": 8 if summary["automatic_prompt_search_passed"] else 0,
        "qualification_granted": False,
    }
    report["report_payload_sha256"] = hashlib.sha256(
        gate.canonical_json(report).encode("utf-8")
    ).hexdigest()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(
        json.dumps(
            {
                "output": str(args.output),
                "signalQaPassCount": report["signal_qa_pass_count"],
                "automaticGateAcceptCount": report["automatic_gate_accept_count"],
                "profileResults": report["profile_results"],
                "automaticPromptSearchPassed": report["automatic_prompt_search_passed"],
                "userListeningRequired": report["user_listening_required"],
            },
            ensure_ascii=False,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
