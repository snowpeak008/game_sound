#!/usr/bin/env python3
"""Validate and analyze the fixed Batch 24 hybrid asset-backed review."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
DEFAULT_ROOT = ROOT / "outputs/sfx-batch24/hybrid-asset-diagnostic-run-a"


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
    require(manifest["automatic_analysis_sha256"] == sha256_file(automatic_path), "automatic hash binding drift")
    require(automatic["summary"]["automatic_gate_passed"] is True, "automatic gate did not pass")
    require(automatic["pair_count"] == 4 and automatic["item_count"] == 8, "automatic denominator drift")
    require(manifest["pair_count"] == 4 and manifest["item_count"] == 8, "review denominator drift")
    require(len(manifest["pairs"]) == 4, "review pair denominator drift")
    require(response["reviewer"]["kind"] == "human", "reviewer must be human")
    require(response["human_review_complete"] is True, "human review incomplete")
    require(response["qualification_granted"] is False, "human response cannot grant qualification")
    require(len(response["decisions"]) == 4, "decision denominator drift")
    expected_pair_ids = [pair["pair_id"] for pair in manifest["pairs"]]
    require([decision["pair_id"] for decision in response["decisions"]] == expected_pair_ids, "decision identity/order drift")

    require(
        answer["public_manifest_payload_sha256"] == hashlib.sha256(canonical_bytes(manifest)).hexdigest(),
        "private/public binding drift",
    )
    answer_without_hash = dict(answer)
    expected_answer_hash = answer_without_hash.pop("answer_key_payload_sha256")
    require(
        expected_answer_hash == hashlib.sha256(canonical_bytes(answer_without_hash)).hexdigest(),
        "answer key payload hash drift",
    )

    public_pairs = {pair["pair_id"]: pair for pair in manifest["pairs"]}
    private_pairs = {pair["pair_id"]: pair for pair in answer["pairs"]}
    decisions = {decision["pair_id"]: decision for decision in response["decisions"]}
    pair_results: list[dict[str, Any]] = []
    for pair_id in expected_pair_ids:
        variants: dict[str, Any] = {}
        for side in ("A", "B"):
            public = public_pairs[pair_id]["variants"][side]
            private = private_pairs[pair_id]["variants"][side]
            rating = decisions[pair_id]["variants"][side]
            require(
                set(rating) == {"semantic_identity", "event_structure", "timbre_comfort", "production_usable"},
                "rating field drift",
            )
            require(rating["semantic_identity"] in {"pass", "fail"}, "invalid semantic rating")
            require(rating["event_structure"] in {"pass", "fail"}, "invalid structure rating")
            require(type(rating["timbre_comfort"]) is int and 1 <= rating["timbre_comfort"] <= 5, "invalid comfort rating")
            require(type(rating["production_usable"]) is bool, "invalid usability rating")
            require(public["audio_sha256"] == private["audio_sha256"], "public/private audio binding drift")
            require(public["audio_sha256"] == sha256_file(package_root / public["audio_path"]), "audio hash drift")
            variants[side] = {
                "event_id": private["event_id"],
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
                "event_id": variants["A"]["event_id"],
                "preference": decisions[pair_id]["preference"],
                "notes": decisions[pair_id]["notes"],
                "variants": variants,
            }
        )

    a_mean = sum(pair["variants"]["A"]["timbre_comfort"] for pair in pair_results) / 4
    b_mean = sum(pair["variants"]["B"]["timbre_comfort"] for pair in pair_results) / 4
    hybrid_variants = [
        variant
        for pair in pair_results
        for variant in pair["variants"].values()
        if variant["architecture"] == "asset_backed_hybrid_v1"
    ]
    hybrid_semantic_pass_events = sorted({variant["event_id"] for variant in hybrid_variants if variant["semantic_passed"]})
    hybrid_usable_events = sorted({variant["event_id"] for variant in hybrid_variants if variant["production_usable"]})
    progress_contexts = {"progress_increment", "workflow_step_advanced"}
    progress_context_pass_events = sorted(
        {
            variant["event_id"]
            for variant in hybrid_variants
            if variant["event_id"] in progress_contexts and variant["semantic_passed"] and variant["structure_passed"]
        }
    )
    hover_or_select_hybrid_passed = bool({"hover", "select"}.intersection(hybrid_semantic_pass_events))
    route_passed = hover_or_select_hybrid_passed and bool(progress_context_pass_events)
    summary = {
        "a_mean_timbre_comfort": round(a_mean, 6),
        "b_mean_timbre_comfort": round(b_mean, 6),
        "b_comfort_improved": b_mean > a_mean,
        "hybrid_only_preferred_pair_count": sum(pair["preference"] == "B" for pair in pair_results),
        "hybrid_or_both_acceptable_pair_count": sum(pair["preference"] in {"B", "both"} for pair in pair_results),
        "neither_preferred_pair_count": sum(pair["preference"] == "neither" for pair in pair_results),
        "hybrid_semantic_pass_event_ids": hybrid_semantic_pass_events,
        "hybrid_production_usable_event_ids": hybrid_usable_events,
        "progress_context_pass_event_ids": progress_context_pass_events,
        "hover_or_select_hybrid_semantic_passed": hover_or_select_hybrid_passed,
        "hybrid_route_passed": route_passed,
        "automatic_gate_was_not_a_perceptual_quality_gate": True,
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
        "hybrid_route_granted": route_passed,
        "qualification_granted": False,
        "additional_human_review_allowed_under_batch24": False,
        "disposition": (
            "hybrid_supported_for_formal_runtime_planning"
            if route_passed
            else "generic_ui_asset_pack_rejected_require_curated_or_recorded_event_specific_sources"
        ),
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
