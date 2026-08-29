#!/usr/bin/env python3
"""Validate and freeze the Batch 39 human review without extrapolating it."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
RUN = ROOT / "outputs/sfx-batch39/select-designed-run-a"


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
    automatic_path = run / "automatic-analysis.json"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    response = json.loads(response_path.read_text(encoding="utf-8"))
    automatic = json.loads(automatic_path.read_text(encoding="utf-8"))
    require(manifest["package_id"] == "sfx-batch39-select-designed-earcon-reopening-v1", "manifest identity drift")
    require(response["package_id"] == manifest["package_id"] and response["purpose"] == manifest["purpose"], "response binding drift")
    require(manifest["automatic_analysis_sha256"] == sha256_file(automatic_path), "automatic binding drift")
    require(response["reviewer"]["kind"] == "human" and bool(response["reviewer"]["reviewed_at_utc"]), "reviewer invalid")
    require(response["human_review_complete"] is True and response["qualification_granted"] is False, "review authority drift")
    require(len(response["decisions"]) == 3, "human denominator drift")
    require([row["item_id"] for row in response["decisions"]] == [row["item_id"] for row in manifest["items"]], "decision order drift")
    expected = {"item_id", "semantic_identity", "event_structure", "timbre_comfort", "production_usable", "notes"}
    results = []
    for decision, item in zip(response["decisions"], automatic["items"]):
        require(set(decision) == expected, "decision shape drift")
        require(decision["semantic_identity"] in {"pass", "fail"}, "semantic value invalid")
        require(decision["event_structure"] in {"pass", "fail"}, "structure value invalid")
        require(type(decision["timbre_comfort"]) is int and 1 <= decision["timbre_comfort"] <= 5, "comfort invalid")
        require(type(decision["production_usable"]) is bool, "usable invalid")
        require(isinstance(decision["notes"], str) and len(decision["notes"]) <= 500, "notes invalid")
        passed = decision["semantic_identity"] == "pass" and decision["event_structure"] == "pass" and decision["timbre_comfort"] >= 3 and decision["production_usable"] is True
        results.append({"item_id":decision["item_id"], "architecture":item["architecture"], "audio_sha256":item["audio_sha256"], "decision":decision, "strict_human_gate_passed":passed, "production_qualified":False})
    require([row["strict_human_gate_passed"] for row in results] == [True, False, False], "review disposition drift")
    return {
        "schema_version":"1.0.0",
        "analysis_id":"sfx-batch39-select-designed-earcon-human-analysis-v1",
        "package_id":manifest["package_id"],
        "review_manifest_sha256":sha256_file(manifest_path),
        "human_response_sha256":sha256_file(response_path),
        "results":results,
        "summary":{
            "reviewed_count":3,
            "semantic_pass_count":2,
            "strict_human_gate_pass_count":1,
            "selected_candidate_id":"select-candidate-a",
            "selected_candidate_audio_sha256":results[0]["audio_sha256"],
            "selected_architecture":"rounded_upward_focus",
            "rejected_noisy_architecture":"converging_soft_focus",
            "retired_semantic_mismatch_architecture":"pressed_release_curve",
            "freehand_sound_expression_hit_rate":"1_of_3",
            "generalization_proven":False,
            "exact_cell_promotion_permitted":True,
            "additional_human_candidates_permitted":False,
        },
        "root_cause":"The deterministic renderer was technically stable, but freehand translation from abstract design words to perceived interaction meaning was unreliable. Only the exact rounded-upward-focus waveform passed; the result cannot be generalized to a design family.",
        "machine_scores_can_override":False,
        "qualification_granted":False,
    }


def main() -> int:
    report = analyze()
    write_json_atomic(RUN / "human-analysis.json", report)
    print(json.dumps({"status":"one_exact_select_candidate_passed_no_generalization", **report["summary"]}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
