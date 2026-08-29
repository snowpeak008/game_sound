#!/usr/bin/env python3
"""Validate and analyze the single terminal Batch 22 human review."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
DEFAULT_ROOT = ROOT / "outputs/sfx-batch22/system-interaction-v2-final-review-v1"
AUTOMATIC_REPORT = ROOT / "outputs/sfx-batch22/system-interaction-v2-automatic-analysis.json"
EXPECTED_EVENTS = (
    ("pointer-feedback-repair", "A", "hover"),
    ("pointer-feedback-repair", "B", "select"),
    ("progress-delete-repair", "A", "progress_tick"),
    ("progress-delete-repair", "B", "delete_commit"),
    ("low-comfort-repair", "A", "toggle_on"),
    ("low-comfort-repair", "B", "panel_close"),
    ("cross-style-stress", "A", "notification"),
    ("cross-style-stress", "B", "achievement"),
)


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def write_json_atomic(path: Path, value: Any) -> None:
    temporary = path.with_suffix(path.suffix + ".tmp")
    temporary.write_bytes(json.dumps(value, ensure_ascii=False, indent=2).encode("utf-8") + b"\n")
    temporary.replace(path)


def qualification_truth(event_results: list[dict[str, Any]]) -> dict[str, Any]:
    require(len(event_results) == 8, "qualification denominator must remain exactly eight")
    semantic_pass_count = sum(item["semantic_passed"] for item in event_results)
    structure_pass_count = sum(item["structure_passed"] for item in event_results)
    usable_count = sum(item["production_usable"] for item in event_results)
    comfort_values = [item["timbre_comfort"] for item in event_results]
    mean_comfort = sum(comfort_values) / 8
    all_comfort_at_least_three = all(value >= 3 for value in comfort_values)
    granted = (
        semantic_pass_count == 8
        and structure_pass_count == 8
        and usable_count == 8
        and all_comfort_at_least_three
        and mean_comfort >= 3.5
    )
    return {
        "semantic_pass_count": semantic_pass_count,
        "structure_pass_count": structure_pass_count,
        "production_usable_count": usable_count,
        "comfort_at_least_three_count": sum(value >= 3 for value in comfort_values),
        "minimum_timbre_comfort": min(comfort_values),
        "mean_timbre_comfort": round(mean_comfort, 6),
        "all_comfort_at_least_three": all_comfort_at_least_three,
        "all_terminal_gates_passed": granted,
    }


def analyze(package_root: Path, automatic_report_path: Path = AUTOMATIC_REPORT) -> dict[str, Any]:
    manifest_path = package_root / "review-manifest.json"
    response_path = package_root / "human-response.json"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    response = json.loads(response_path.read_text(encoding="utf-8"))
    automatic = json.loads(automatic_report_path.read_text(encoding="utf-8"))

    require(manifest["package_id"] == response["package_id"], "package binding drift")
    require(manifest["purpose"] == response["purpose"], "purpose binding drift")
    require(manifest["pair_count"] == 4 and len(manifest["pairs"]) == 4, "pair denominator drift")
    require(manifest["item_count"] == 8, "item denominator drift")
    require(manifest["automatic_analysis_sha256"] == sha256_file(automatic_report_path), "automatic report binding drift")
    require(automatic["summary"]["automatic_gate_passed"] is True, "automatic gate did not pass")
    require(automatic["expected_item_count"] == 224, "automatic denominator drift")
    require(automatic["human_review_complete"] is False, "automatic report cannot claim human completion")
    require(automatic["qualification_granted"] is False, "automatic report cannot grant qualification")
    require(response["reviewer"]["kind"] == "human", "reviewer must be human")
    require(response["human_review_complete"] is True, "human review incomplete")
    require(response["qualification_granted"] is False, "human response cannot grant qualification")
    require(len(response["decisions"]) == 4, "decision denominator drift")
    expected_pair_ids = [pair["pair_id"] for pair in manifest["pairs"]]
    require([decision["pair_id"] for decision in response["decisions"]] == expected_pair_ids, "decision identity/order drift")

    manifest_pairs = {pair["pair_id"]: pair for pair in manifest["pairs"]}
    decisions = {decision["pair_id"]: decision for decision in response["decisions"]}
    event_results: list[dict[str, Any]] = []
    for pair_id, side, event_id in EXPECTED_EVENTS:
        variant = manifest_pairs[pair_id]["variants"][side]
        rating = decisions[pair_id]["variants"][side]
        require(set(rating) == {"semantic_identity", "event_structure", "timbre_comfort", "production_usable"}, "rating field drift")
        require(rating["semantic_identity"] in {"pass", "fail"}, "invalid semantic value")
        require(rating["event_structure"] in {"pass", "fail"}, "invalid structure value")
        require(type(rating["timbre_comfort"]) is int and 1 <= rating["timbre_comfort"] <= 5, "invalid comfort value")
        require(type(rating["production_usable"]) is bool, "invalid production usable value")
        audio_path = package_root / variant["audio_path"]
        require(audio_path.is_file(), "review audio missing")
        require(variant["audio_sha256"] == sha256_file(audio_path), "review audio hash drift")
        event_results.append(
            {
                "pair_id": pair_id,
                "side": side,
                "event_id": event_id,
                "token": variant["token"],
                "audio_sha256": variant["audio_sha256"],
                "semantic_passed": rating["semantic_identity"] == "pass",
                "structure_passed": rating["event_structure"] == "pass",
                "timbre_comfort": rating["timbre_comfort"],
                "production_usable": rating["production_usable"],
            }
        )

    summary = qualification_truth(event_results)
    summary["failed_semantic_event_ids"] = [item["event_id"] for item in event_results if not item["semantic_passed"]]
    summary["failed_structure_event_ids"] = [item["event_id"] for item in event_results if not item["structure_passed"]]
    summary["not_production_usable_event_ids"] = [item["event_id"] for item in event_results if not item["production_usable"]]
    summary["comfort_below_three_event_ids"] = [item["event_id"] for item in event_results if item["timbre_comfort"] < 3]
    granted = summary["all_terminal_gates_passed"]
    return {
        "schema_version": "1.0.0",
        "package_id": manifest["package_id"],
        "purpose": manifest["purpose"],
        "automatic_analysis_sha256": sha256_file(automatic_report_path),
        "review_manifest_sha256": sha256_file(manifest_path),
        "human_response_sha256": sha256_file(response_path),
        "reviewed_at_utc": response["reviewer"]["reviewed_at_utc"],
        "fixed_item_count": 8,
        "event_results": event_results,
        "summary": summary,
        "event_grammar_expansion_granted": granted,
        "system_interaction_stable_quality_granted": granted,
        "qualification_granted": granted,
        "additional_human_review_allowed_under_batch22": False,
        "disposition": "qualified_for_v2_promotion" if granted else "terminal_fail_no_third_human_package",
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=DEFAULT_ROOT)
    parser.add_argument("--automatic-report", type=Path, default=AUTOMATIC_REPORT)
    args = parser.parse_args()
    report = analyze(args.root.resolve(), args.automatic_report.resolve())
    write_json_atomic(args.root.resolve() / "human-analysis.json", report)
    print(json.dumps(report["summary"], ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
