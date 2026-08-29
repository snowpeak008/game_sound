#!/usr/bin/env python3
"""Validate and analyze the fixed Batch 25 non-regression review."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
DEFAULT_ROOT = ROOT / "outputs/sfx-batch25/non-regression-run-e"


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def canonical_bytes(value: Any) -> bytes:
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")


def write_json_atomic(path: Path, value: Any) -> None:
    temporary = path.with_suffix(path.suffix + ".tmp")
    temporary.write_bytes(json.dumps(value, ensure_ascii=False, indent=2).encode("utf-8") + b"\n")
    temporary.replace(path)


def analyze(package_root: Path) -> dict[str, Any]:
    automatic_path = package_root / "automatic-analysis.json"
    manifest_path = package_root / "review-manifest.json"
    answer_path = package_root / "private-answer-key.json"
    response_path = package_root / "human-response.json"
    automatic = json.loads(automatic_path.read_text(encoding="utf-8"))
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    answer = json.loads(answer_path.read_text(encoding="utf-8"))
    response = json.loads(response_path.read_text(encoding="utf-8"))

    identities = {(value["package_id"], value["purpose"]) for value in (automatic, manifest, answer, response)}
    require(len(identities) == 1, "package or purpose binding drift")
    require(manifest["automatic_analysis_sha256"] == sha256_file(automatic_path), "automatic binding drift")
    require(automatic["summary"]["technical_gate_passed"] is True, "technical gate did not pass")
    require(automatic["summary"]["perceptual_quality_gate_passed"] is False, "machine cannot grant perceptual quality")
    require(automatic["pair_count"] == 4 and automatic["item_count"] == 8, "automatic denominator drift")
    require(manifest["pair_count"] == 4 and manifest["item_count"] == 8 and len(manifest["pairs"]) == 4, "review denominator drift")
    require(response["reviewer"]["kind"] == "human", "reviewer must be human")
    require(response["human_review_complete"] is True and response["qualification_granted"] is False, "response authority drift")
    require(len(response["decisions"]) == 4, "decision denominator drift")
    expected_ids = [pair["pair_id"] for pair in manifest["pairs"]]
    require([decision["pair_id"] for decision in response["decisions"]] == expected_ids, "decision identity/order drift")
    require(answer["public_manifest_payload_sha256"] == hashlib.sha256(canonical_bytes(manifest)).hexdigest(), "public/private binding drift")
    answer_without_hash = dict(answer)
    answer_hash = answer_without_hash.pop("answer_key_payload_sha256")
    require(answer_hash == hashlib.sha256(canonical_bytes(answer_without_hash)).hexdigest(), "answer payload hash drift")

    public_pairs = {pair["pair_id"]: pair for pair in manifest["pairs"]}
    private_pairs = {pair["pair_id"]: pair for pair in answer["pairs"]}
    decisions = {decision["pair_id"]: decision for decision in response["decisions"]}
    pair_results = []
    for pair_id in expected_ids:
        variants = {}
        for side in ("A", "B"):
            public = public_pairs[pair_id]["variants"][side]
            private = private_pairs[pair_id]["variants"][side]
            rating = decisions[pair_id]["variants"][side]
            require(public["audio_sha256"] == private["audio_sha256"], "public/private audio drift")
            require(public["audio_sha256"] == sha256_file(package_root / public["audio_path"]), "audio hash drift")
            require(rating["semantic_identity"] in {"pass", "fail"}, "semantic rating invalid")
            require(rating["event_structure"] in {"pass", "fail"}, "structure rating invalid")
            require(type(rating["timbre_comfort"]) is int and 1 <= rating["timbre_comfort"] <= 5, "comfort invalid")
            require(type(rating["production_usable"]) is bool, "usability invalid")
            variants[side] = {
                "architecture": private["architecture"],
                "source_identity": private["source_identity"],
                "semantic_passed": rating["semantic_identity"] == "pass",
                "structure_passed": rating["event_structure"] == "pass",
                "timbre_comfort": rating["timbre_comfort"],
                "production_usable": rating["production_usable"],
                "audio_sha256": private["audio_sha256"],
            }
        pair_results.append(
            {
                "pair_id": pair_id,
                "event_id": private_pairs[pair_id]["variants"]["B"]["event_id"],
                "preference": decisions[pair_id]["preference"],
                "notes": decisions[pair_id]["notes"],
                "variants": variants,
            }
        )

    b_semantic = [pair["event_id"] for pair in pair_results if pair["variants"]["B"]["semantic_passed"]]
    b_structure = [pair["event_id"] for pair in pair_results if pair["variants"]["B"]["structure_passed"]]
    b_usable = [pair["event_id"] for pair in pair_results if pair["variants"]["B"]["production_usable"]]
    b_quality = [pair["event_id"] for pair in pair_results if pair["variants"]["B"]["timbre_comfort"] >= 3]
    b_no_comfort_regression = all(pair["variants"]["B"]["timbre_comfort"] >= pair["variants"]["A"]["timbre_comfort"] for pair in pair_results)
    a_mean = sum(pair["variants"]["A"]["timbre_comfort"] for pair in pair_results) / 4
    b_mean = sum(pair["variants"]["B"]["timbre_comfort"] for pair in pair_results) / 4
    preference_usability_conflicts = []
    for pair in pair_results:
        usable_a = pair["variants"]["A"]["production_usable"]
        usable_b = pair["variants"]["B"]["production_usable"]
        expected_preference = (
            "both" if usable_a and usable_b else "A" if usable_a else "B" if usable_b else "neither"
        )
        if pair["preference"] != expected_preference:
            preference_usability_conflicts.append(pair["pair_id"])
    strict_pass = len(b_semantic) == len(b_structure) == len(b_usable) == len(b_quality) == 4 and b_no_comfort_regression
    summary = {
        "b_semantic_pass_event_ids": b_semantic,
        "b_structure_pass_event_ids": b_structure,
        "b_production_usable_event_ids": b_usable,
        "b_comfort_at_least_three_event_ids": b_quality,
        "b_low_comfort_event_ids": [pair["event_id"] for pair in pair_results if pair["variants"]["B"]["timbre_comfort"] < 3],
        "b_only_preferred_pair_count": sum(pair["preference"] == "B" for pair in pair_results),
        "b_or_both_acceptable_pair_count": sum(pair["preference"] in {"B", "both"} for pair in pair_results),
        "a_mean_timbre_comfort": round(a_mean, 6),
        "b_mean_timbre_comfort": round(b_mean, 6),
        "b_no_comfort_regression": b_no_comfort_regression,
        "preference_usability_conflict_pair_ids": preference_usability_conflicts,
        "architecture_direction_supported": len(b_semantic) == len(b_structure) == len(b_usable) == 4 and b_no_comfort_regression,
        "strict_all_event_quality_passed": strict_pass,
    }
    return {
        "schema_version": "1.0.0",
        "package_id": manifest["package_id"],
        "purpose": manifest["purpose"],
        "automatic_analysis_sha256": sha256_file(automatic_path),
        "review_manifest_sha256": sha256_file(manifest_path),
        "private_answer_key_sha256": sha256_file(answer_path),
        "human_response_sha256": sha256_file(response_path),
        "reviewed_at_utc": response["reviewer"]["reviewed_at_utc"],
        "fixed_pair_count": 4,
        "fixed_item_count": 8,
        "pair_results": pair_results,
        "summary": summary,
        "non_regression_repair_granted": strict_pass,
        "formal_v3_promotion_allowed": strict_pass,
        "qualification_granted": False,
        "additional_human_review_allowed_under_batch25": False,
        "disposition": "strict_pass_ready_for_formal_v3_promotion_plan" if strict_pass else "direction_supported_select_timbre_quality_remains_blocked",
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=DEFAULT_ROOT)
    args = parser.parse_args()
    root = args.root.resolve()
    report = analyze(root)
    write_json_atomic(root / "human-analysis.json", report)
    print(json.dumps(report["summary"], ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
