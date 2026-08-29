from __future__ import annotations

import json
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
PACKAGE = ROOT / "outputs/sfx-batch26/select-timbre-run-a"
PROTOCOL = ROOT / "schemas/sfx/qualification/system-interaction-select-timbre-repair.v1.json"


def test_batch26_protocol_is_select_only_and_non_extensible() -> None:
    protocol = json.loads(PROTOCOL.read_text(encoding="utf-8"))
    assert protocol["event_id"] == "select"
    assert protocol["generation_backend"] == "deterministic_rust_dsp"
    assert protocol["model_generation_allowed"] is False
    assert protocol["external_asset_allowed"] is False
    assert protocol["candidate_count"] == 1
    assert protocol["human_review_pair_count"] == 1
    assert protocol["allow_extension"] is False
    assert set(protocol["frozen_unmodified_anchor_sha256"]) == {"hover", "progress_increment", "workflow_step_advanced"}


def test_batch26_automatic_gate_is_truthful_and_review_is_one_pair() -> None:
    analysis = json.loads((PACKAGE / "automatic-analysis.json").read_text(encoding="utf-8"))
    assert analysis["pair_count"] == 1 and analysis["item_count"] == 2
    assert analysis["summary"]["internal_prefilter_passed"] is True
    assert analysis["summary"]["perceptual_quality_gate_passed"] is False
    assert analysis["summary"]["single_human_review_ready"] is True
    manifest = json.loads((PACKAGE / "review-manifest.json").read_text(encoding="utf-8"))
    assert manifest["pair_count"] == 1 and manifest["item_count"] == 2
    assert [pair["pair_id"] for pair in manifest["pairs"]] == ["select-timbre-repair"]
    assert all("architecture" not in value for value in manifest["pairs"][0]["variants"].values())
    assert (PACKAGE / "review.html").read_text(encoding="utf-8").count("<audio ") == 2
    assert manifest["qualification_granted"] is False
