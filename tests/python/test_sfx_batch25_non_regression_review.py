from __future__ import annotations

import json
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
PACKAGE = ROOT / "outputs/sfx-batch25/non-regression-run-e"
PROTOCOL = ROOT / "schemas/sfx/qualification/system-interaction-non-regression-protocol.v1.json"


def test_batch25_protocol_forbids_model_asset_and_review_extension() -> None:
    protocol = json.loads(PROTOCOL.read_text(encoding="utf-8"))
    assert protocol["generation_backend"] == "deterministic_rust_dsp"
    assert protocol["model_generation_allowed"] is False
    assert protocol["external_asset_allowed"] is False
    assert protocol["candidate_count_per_event"] == 1
    assert protocol["human_review_pair_count"] == 4
    assert protocol["allow_human_review_extension"] is False
    assert len(protocol["events"]) == 4
    assert protocol["qualification_granted"] is False


def test_batch25_automatic_report_is_truthful_about_semantic_inconclusion() -> None:
    analysis = json.loads((PACKAGE / "automatic-analysis.json").read_text(encoding="utf-8"))
    assert analysis["pair_count"] == 4
    assert analysis["item_count"] == 8
    assert analysis["summary"] == {
        "technical_pass_count": 8,
        "byte_stable_count": 8,
        "baseline_binding_pass_count": 4,
        "candidate_active_loudness_pass_count": 4,
        "candidate_structural_pass_count": 4,
        "candidate_audiobox_prefilter_pass_count": 4,
        "candidate_calibrated_clap_pass_count": 1,
        "semantic_prefilter_inconclusive": True,
        "technical_gate_passed": True,
        "perceptual_quality_gate_passed": False,
        "bounded_human_review_ready_by_explicit_request": True,
    }
    assert analysis["qualification_granted"] is False


def test_batch25_review_is_exactly_four_blind_pairs() -> None:
    manifest = json.loads((PACKAGE / "review-manifest.json").read_text(encoding="utf-8"))
    assert manifest["pair_count"] == 4
    assert manifest["item_count"] == 8
    assert [pair["pair_id"] for pair in manifest["pairs"]] == [
        "hover-non-regression",
        "select-non-regression",
        "progress-increment-non-regression",
        "workflow-step-non-regression",
    ]
    assert all(
        "architecture" not in variant and "source_identity" not in variant
        for pair in manifest["pairs"]
        for variant in pair["variants"].values()
    )
    assert (PACKAGE / "review.html").read_text(encoding="utf-8").count("<audio ") == 8
    assert manifest["qualification_granted"] is False
