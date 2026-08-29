#!/usr/bin/env python3
"""Validate and analyze the fixed Batch 36 human warning timbre review."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
import sys
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

from tools.sfx.build_system_interaction_warning_timbre_review import (  # noqa: E402
    RUN_A,
    RUN_B,
    analyze as analyze_automatic,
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
    temporary.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    temporary.replace(path)


def analyze(run: Path = RUN_A, run_b: Path = RUN_B) -> dict[str, Any]:
    manifest_path = run / "review-manifest.json"
    response_path = run / "human-response.json"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    response = json.loads(response_path.read_text(encoding="utf-8"))
    automatic = analyze_automatic(run, run_b)

    require(manifest["package_id"] == "sfx-batch36-warning-anchor-timbre-polish-v1", "manifest identity drift")
    require(manifest["purpose"] == "single_bounded_warning_anchor_timbre_polish_review", "manifest purpose drift")
    require(manifest["item_count"] == 3 and len(manifest["items"]) == 3, "manifest denominator drift")
    require(
        manifest["source_human_analysis_sha256"]
        == "963aa98f75a9426e4a376364403aa145eae3c9e260b20f597450aa6d7a63c301",
        "source human analysis binding drift",
    )
    require(
        manifest["automatic_analysis_sha256"] == sha256_file(run / "automatic-analysis.json"),
        "automatic analysis binding drift",
    )
    require(response["schema_version"] == "1.0.0", "response version drift")
    require(
        response["package_id"] == manifest["package_id"] and response["purpose"] == manifest["purpose"],
        "response identity drift",
    )
    require(
        response["reviewer"]["kind"] == "human" and bool(response["reviewer"]["reviewed_at_utc"]),
        "reviewer invalid",
    )
    require(
        response["human_review_complete"] is True and response["qualification_granted"] is False,
        "review authority drift",
    )
    require(len(response["decisions"]) == 3, "human denominator drift")
    require(
        [decision["item_id"] for decision in response["decisions"]]
        == [item["item_id"] for item in manifest["items"]],
        "human item identity/order drift",
    )

    dispositions = {
        "warning-timbre-a": "rejected_for_warning_off_target_operation_stop_reference_only",
        "warning-timbre-b": "rejected_pitch_shift_only_without_warning_semantic_improvement",
        "warning-timbre-c": "rejected_tempo_shift_only_without_warning_semantic_improvement",
    }
    expected_keys = {
        "item_id",
        "semantic_identity",
        "event_structure",
        "timbre_comfort",
        "production_usable",
        "notes",
    }
    results = []
    for index, decision in enumerate(response["decisions"]):
        require(set(decision) == expected_keys, "human decision shape drift")
        require(decision["semantic_identity"] == "fail", "Batch 36 no longer has an all-semantic-fail result")
        require(decision["event_structure"] == "pass", "Batch 36 structure observation drift")
        require(decision["timbre_comfort"] == 2, "Batch 36 comfort observation drift")
        require(type(decision["production_usable"]) is bool, "usable invalid")
        require(isinstance(decision["notes"], str) and 0 < len(decision["notes"]) <= 500, "notes invalid")
        automatic_item = automatic["items"][index]
        require(automatic_item["candidate_id"] == decision["item_id"], "automatic item binding drift")
        require(
            automatic_item["audio_sha256"] == manifest["items"][index]["audio_sha256"],
            "manifest audio binding drift",
        )
        results.append({
            "item_id": decision["item_id"],
            "audio_sha256": automatic_item["audio_sha256"],
            "decision": decision,
            "disposition": dispositions[decision["item_id"]],
            "warning_production_qualified": False,
        })

    require(response["decisions"][0]["production_usable"] is True, "candidate A off-target reuse observation drift")
    require(
        response["decisions"][1]["production_usable"] is False
        and response["decisions"][2]["production_usable"] is False,
        "candidate B/C usability observation drift",
    )
    return {
        "schema_version": "1.0.0",
        "analysis_id": "sfx-batch36-warning-anchor-timbre-human-analysis-v1",
        "package_id": manifest["package_id"],
        "review_manifest_sha256": sha256_file(manifest_path),
        "human_response_sha256": sha256_file(response_path),
        "results": results,
        "summary": {
            "reviewed_count": 3,
            "warning_semantic_pass_count": 0,
            "event_structure_pass_count": 3,
            "comfort_at_least_three_count": 0,
            "human_production_usable_observation_count": 1,
            "warning_production_qualified_count": 0,
            "all_timbre_variants_failed_warning_semantics": True,
            "batch36_stop_rule_triggered": True,
            "further_automatic_human_pack_allowed": False,
            "batch35_audio_example_remains_a_reference_only": True,
            "short_short_long_rhythm_alone_is_not_a_proven_semantic_authority": True,
            "warning_production_qualified": False,
            "warning_cross_style_qualified": False,
            "stop_reason": "batch36_all_timbre_variants_failed_semantic_identity",
        },
        "machine_scores_can_override": False,
        "qualification_granted": False,
    }


def main() -> int:
    report = analyze()
    write_json_atomic(RUN_A / "human-analysis.json", report)
    print(json.dumps({"status": "warning_timbre_review_failed_stop_rule_triggered", **report["summary"]}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
