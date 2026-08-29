#!/usr/bin/env python3
"""Validate and analyze the fixed Batch 35 human warning review."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
import sys
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

from tools.sfx.build_system_interaction_warning_semantic_review import analyze as analyze_automatic  # noqa: E402


RUN = ROOT / "outputs/sfx-batch35/warning-semantic-run-a"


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


def analyze(run: Path = RUN) -> dict[str, Any]:
    manifest_path = run / "review-manifest.json"
    response_path = run / "human-response.json"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    response = json.loads(response_path.read_text(encoding="utf-8"))
    automatic = analyze_automatic(run, ROOT / "outputs/sfx-batch35/warning-semantic-run-b")

    require(manifest["package_id"] == "sfx-batch35-warning-semantic-anchor-repair-v1", "manifest identity drift")
    require(manifest["purpose"] == "single_bounded_neutral_warning_semantic_anchor_review", "manifest purpose drift")
    require(manifest["automatic_analysis_sha256"] == sha256_file(run / "automatic-analysis.json"), "automatic analysis binding drift")
    require(response["schema_version"] == "1.0.0", "response version drift")
    require(response["package_id"] == manifest["package_id"] and response["purpose"] == manifest["purpose"], "response identity drift")
    require(response["reviewer"]["kind"] == "human" and bool(response["reviewer"]["reviewed_at_utc"]), "reviewer invalid")
    require(response["human_review_complete"] is True and response["qualification_granted"] is False, "review authority drift")
    require(len(response["decisions"]) == 3, "human denominator drift")
    require(
        [decision["item_id"] for decision in response["decisions"]]
        == [item["item_id"] for item in manifest["items"]],
        "human item identity/order drift",
    )

    expected_keys = {"item_id", "semantic_identity", "event_structure", "timbre_comfort", "production_usable", "notes"}
    results = []
    for index, decision in enumerate(response["decisions"]):
        require(set(decision) == expected_keys, "human decision shape drift")
        require(decision["semantic_identity"] in {"pass", "fail"}, "semantic decision invalid")
        require(decision["event_structure"] in {"pass", "fail"}, "structure decision invalid")
        require(type(decision["timbre_comfort"]) is int and 1 <= decision["timbre_comfort"] <= 5, "comfort invalid")
        require(type(decision["production_usable"]) is bool, "usable invalid")
        require(isinstance(decision["notes"], str) and len(decision["notes"]) <= 500, "notes invalid")
        automatic_item = automatic["items"][index]
        require(automatic_item["candidate_id"] == decision["item_id"], "automatic item binding drift")
        if decision["item_id"] == "warning-candidate-a":
            disposition = "rejected_warning_semantics_off_target_message_notification_reference_only"
        elif decision["item_id"] == "warning-candidate-b":
            disposition = "rejected_warning_semantics_final_stop_breaks_partial_risk_signal"
        else:
            require(
                decision["semantic_identity"] == "pass"
                and decision["event_structure"] == "pass"
                and decision["production_usable"] is True,
                "candidate C no longer establishes the reviewed semantic anchor",
            )
            disposition = "semantic_anchor_passed_timbre_polish_required"
        results.append({
            "item_id": decision["item_id"],
            "audio_sha256": automatic_item["audio_sha256"],
            "decision": decision,
            "disposition": disposition,
            "production_qualified": False,
        })

    require(response["decisions"][0]["semantic_identity"] == "fail", "candidate A disposition drift")
    require(response["decisions"][1]["semantic_identity"] == "fail", "candidate B disposition drift")
    require(response["decisions"][2]["timbre_comfort"] <= 2, "candidate C no longer needs timbre polish")
    return {
        "schema_version": "1.0.0",
        "analysis_id": "sfx-batch35-warning-semantic-anchor-human-analysis-v1",
        "package_id": manifest["package_id"],
        "review_manifest_sha256": sha256_file(manifest_path),
        "human_response_sha256": sha256_file(response_path),
        "results": results,
        "summary": {
            "reviewed_count": 3,
            "warning_semantic_pass_count": 1,
            "production_usable_human_count": 1,
            "production_qualified_count": 0,
            "selected_semantic_anchor_item_id": "warning-candidate-c",
            "selected_semantic_anchor_audio_sha256": automatic["items"][2]["audio_sha256"],
            "frozen_rhythm_grammar": "short_short_long_attention_rhythm",
            "timbre_polish_required": True,
            "can_continue_to_single_bounded_timbre_polish": True,
            "warning_production_qualified": False,
            "warning_cross_style_qualified": False,
        },
        "machine_scores_can_override": False,
        "qualification_granted": False,
    }


def main() -> int:
    report = analyze()
    write_json_atomic(RUN / "human-analysis.json", report)
    print(json.dumps({"status": "warning_semantic_anchor_selected_timbre_polish_required", **report["summary"]}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
