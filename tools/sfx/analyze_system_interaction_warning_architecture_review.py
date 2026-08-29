#!/usr/bin/env python3
"""Validate and analyze the fixed Batch 37 human warning architecture review."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
import sys
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

from tools.sfx.analyze_system_interaction_warning_architecture_redesign import (  # noqa: E402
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

    require(manifest["package_id"] == "sfx-batch37-warning-semantic-architecture-review-v1", "manifest identity drift")
    require(
        manifest["purpose"] == "single_bounded_warning_architecture_review_after_material_difference_gate",
        "manifest purpose drift",
    )
    require(manifest["item_count"] == 3 and len(manifest["items"]) == 3, "manifest denominator drift")
    require(manifest["automatic_retry_allowed"] is False, "retry authority drift")
    require(
        manifest["source_batch36_human_analysis_sha256"]
        == "f035c527b2031cc6f39dc5c920802509b54ae458ad153b0788a990d971eb8b1a",
        "Batch 36 human analysis binding drift",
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

    expected_keys = {
        "item_id",
        "semantic_identity",
        "event_structure",
        "timbre_comfort",
        "production_usable",
        "notes",
    }
    dispositions = {
        "warning-redesign-a": "selected_neutral_warning_candidate_pending_single_candidate_promotion",
        "warning-redesign-b": "rejected_two_rising_triplet_groups_read_as_notification",
        "warning-redesign-c": "rejected_complete_but_unrecognized_non_warning_event",
    }
    results = []
    for index, decision in enumerate(response["decisions"]):
        require(set(decision) == expected_keys, "human decision shape drift")
        require(decision["semantic_identity"] in {"pass", "fail"}, "semantic decision invalid")
        require(decision["event_structure"] in {"pass", "fail"}, "structure decision invalid")
        require(type(decision["timbre_comfort"]) is int and 1 <= decision["timbre_comfort"] <= 5, "comfort invalid")
        require(type(decision["production_usable"]) is bool, "usable invalid")
        require(isinstance(decision["notes"], str) and len(decision["notes"]) <= 500, "notes invalid")
        automatic_item = automatic["items"][index]
        manifest_item = manifest["items"][index]
        require(automatic_item["candidate_id"] == decision["item_id"], "automatic item binding drift")
        require(automatic_item["audio_sha256"] == manifest_item["audio_sha256"], "manifest audio binding drift")
        promotion_eligible = (
            decision["semantic_identity"] == "pass"
            and decision["event_structure"] == "pass"
            and decision["timbre_comfort"] >= 3
            and decision["production_usable"] is True
        )
        results.append({
            "item_id": decision["item_id"],
            "audio_sha256": automatic_item["audio_sha256"],
            "architecture_family": automatic_item["architecture_family"],
            "decision": decision,
            "disposition": dispositions[decision["item_id"]],
            "single_candidate_promotion_eligible": promotion_eligible,
            "warning_production_qualified": False,
        })

    first, second, third = response["decisions"]
    require(
        first["semantic_identity"] == "pass"
        and first["event_structure"] == "pass"
        and first["timbre_comfort"] == 3
        and first["production_usable"] is True,
        "candidate A selection drift",
    )
    require(
        second["semantic_identity"] == "fail"
        and second["event_structure"] == "pass"
        and second["timbre_comfort"] == 2
        and second["production_usable"] is False
        and bool(second["notes"]),
        "candidate B rejection drift",
    )
    require(
        third["semantic_identity"] == "fail"
        and third["event_structure"] == "pass"
        and third["timbre_comfort"] == 3
        and third["production_usable"] is False
        and bool(third["notes"]),
        "candidate C rejection drift",
    )
    selected = results[0]
    return {
        "schema_version": "1.0.0",
        "analysis_id": "sfx-batch37-warning-semantic-architecture-human-analysis-v1",
        "package_id": manifest["package_id"],
        "review_manifest_sha256": sha256_file(manifest_path),
        "human_response_sha256": sha256_file(response_path),
        "results": results,
        "summary": {
            "reviewed_count": 3,
            "warning_semantic_pass_count": 1,
            "event_structure_pass_count": 3,
            "comfort_at_least_three_count": 2,
            "human_production_usable_count": 1,
            "single_candidate_promotion_eligible_count": 1,
            "selected_candidate_id": selected["item_id"],
            "selected_audio_sha256": selected["audio_sha256"],
            "selected_architecture_family": selected["architecture_family"],
            "new_architecture_change_was_human_perceptible": True,
            "further_batch37_human_review_allowed": False,
            "single_candidate_promotion_required": True,
            "warning_production_qualified": False,
            "warning_cross_style_qualified": False,
        },
        "machine_scores_can_override": False,
        "qualification_granted": False,
    }


def main() -> int:
    report = analyze()
    write_json_atomic(RUN_A / "human-analysis.json", report)
    print(json.dumps({"status": "warning_candidate_selected_pending_promotion", **report["summary"]}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
