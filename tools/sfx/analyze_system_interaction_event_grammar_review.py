#!/usr/bin/env python3
"""Validate and analyze the fixed Batch 21 human event-grammar review."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
DEFAULT_ROOT = ROOT / "outputs/sfx-batch21/system-interaction-event-grammar-v1"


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


def analyze(package_root: Path) -> dict[str, Any]:
    generation_path = package_root / "generation-manifest.json"
    public_path = package_root / "review/review-manifest.json"
    response_path = package_root / "review/human-response.json"
    generation = json.loads(generation_path.read_text(encoding="utf-8"))
    public = json.loads(public_path.read_text(encoding="utf-8"))
    response = json.loads(response_path.read_text(encoding="utf-8"))

    require(generation["package_id"] == public["package_id"] == response["package_id"], "package binding drift")
    require(generation["purpose"] == public["purpose"] == response["purpose"], "purpose binding drift")
    require(public["generation_manifest_sha256"] == sha256_file(generation_path), "generation hash binding drift")
    require(generation["expected_event_count"] == 12 and len(generation["items"]) == 12, "event denominator drift")
    require(generation["automatic_evaluation"]["automatic_gate_passed"] is True, "automatic gate not passed")
    require(generation["automatic_evaluation"]["technical_pass_count"] == 12, "technical denominator drift")
    require(public["pair_count"] == 6 and len(public["pairs"]) == 6, "pair denominator drift")
    require(response["human_review_complete"] is True, "human review incomplete")
    require(response["qualification_granted"] is False, "human response cannot grant qualification")
    require(response["reviewer"]["kind"] == "human", "reviewer must be human")
    expected_pair_ids = [pair["pair_id"] for pair in public["pairs"]]
    require([decision["pair_id"] for decision in response["decisions"]] == expected_pair_ids, "decision identity/order drift")

    items_by_pair_side = {(item["pair_id"], item["side"]): item for item in generation["items"]}
    event_results = []
    for decision in response["decisions"]:
        pair_id = decision["pair_id"]
        for side in ("A", "B"):
            rating = decision["variants"][side]
            item = items_by_pair_side[(pair_id, side)]
            semantic_passed = rating["semantic_identity"] == "pass"
            structure_passed = rating["event_structure"] == "pass"
            comfort = rating["timbre_comfort"]
            usable = rating["production_usable"]
            grammar_accepted = semantic_passed and structure_passed and usable
            production_quality_candidate = grammar_accepted and comfort >= 3
            event_results.append(
                {
                    "pair_id": pair_id,
                    "side": side,
                    "event_id": item["event_id"],
                    "label_zh": item["label_zh"],
                    "semantic_passed": semantic_passed,
                    "structure_passed": structure_passed,
                    "timbre_comfort": comfort,
                    "human_marked_production_usable": usable,
                    "grammar_accepted": grammar_accepted,
                    "production_quality_candidate": production_quality_candidate,
                    "audio_sha256": item["audio"]["sha256"],
                }
            )

    semantic_pass_count = sum(item["semantic_passed"] for item in event_results)
    structure_pass_count = sum(item["structure_passed"] for item in event_results)
    usable_count = sum(item["human_marked_production_usable"] for item in event_results)
    grammar_accepted_count = sum(item["grammar_accepted"] for item in event_results)
    quality_candidate_count = sum(item["production_quality_candidate"] for item in event_results)
    mean_comfort = sum(item["timbre_comfort"] for item in event_results) / len(event_results)
    failed_event_ids = [item["event_id"] for item in event_results if not item["grammar_accepted"]]
    low_comfort_accepted_event_ids = [
        item["event_id"]
        for item in event_results
        if item["grammar_accepted"] and item["timbre_comfort"] < 3
    ]
    production_candidate_event_ids = [
        item["event_id"] for item in event_results if item["production_quality_candidate"]
    ]
    report = {
        "schema_version": "1.0.0",
        "package_id": generation["package_id"],
        "purpose": generation["purpose"],
        "generation_manifest_sha256": sha256_file(generation_path),
        "review_manifest_sha256": sha256_file(public_path),
        "human_response_sha256": sha256_file(response_path),
        "reviewed_at_utc": response["reviewer"]["reviewed_at_utc"],
        "fixed_event_count": 12,
        "event_results": event_results,
        "summary": {
            "semantic_pass_count": semantic_pass_count,
            "structure_pass_count": structure_pass_count,
            "human_marked_production_usable_count": usable_count,
            "grammar_accepted_count": grammar_accepted_count,
            "production_quality_candidate_count": quality_candidate_count,
            "mean_timbre_comfort": round(mean_comfort, 6),
            "failed_event_ids": failed_event_ids,
            "low_comfort_accepted_event_ids": low_comfort_accepted_event_ids,
            "production_quality_candidate_event_ids": production_candidate_event_ids,
        },
        "event_grammar_expansion_granted": False,
        "system_interaction_stable_quality_granted": False,
        "qualification_granted": False,
        "disposition": "partial_grammar_acceptance_requires_bounded_redesign_and_quality_lift",
    }
    return report


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=DEFAULT_ROOT)
    args = parser.parse_args()
    package_root = args.root.resolve()
    report = analyze(package_root)
    write_json_atomic(package_root / "human-analysis.json", report)
    print(json.dumps(report["summary"], ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
