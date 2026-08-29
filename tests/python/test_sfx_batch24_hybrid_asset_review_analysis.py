from __future__ import annotations

import importlib.util
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
PACKAGE = ROOT / "outputs/sfx-batch24/hybrid-asset-diagnostic-run-a"


def load_module():
    path = ROOT / "tools/sfx/analyze_system_interaction_hybrid_asset_review.py"
    spec = importlib.util.spec_from_file_location("batch24_hybrid_asset_analysis", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ANALYZER = load_module()


def test_real_batch24_response_rejects_generic_asset_hybrid_route() -> None:
    report = ANALYZER.analyze(PACKAGE)
    summary = report["summary"]
    assert report["fixed_pair_count"] == 4
    assert report["fixed_item_count"] == 8
    assert summary["a_mean_timbre_comfort"] == 1.5
    assert summary["b_mean_timbre_comfort"] == 1.25
    assert summary["b_comfort_improved"] is False
    assert summary["hybrid_only_preferred_pair_count"] == 0
    assert summary["hybrid_or_both_acceptable_pair_count"] == 1
    assert summary["neither_preferred_pair_count"] == 3
    assert summary["hybrid_semantic_pass_event_ids"] == ["hover"]
    assert summary["hybrid_production_usable_event_ids"] == ["hover"]
    assert summary["progress_context_pass_event_ids"] == []
    assert summary["hover_or_select_hybrid_semantic_passed"] is True
    assert summary["hybrid_route_passed"] is False
    assert summary["automatic_gate_was_not_a_perceptual_quality_gate"] is True
    assert report["hybrid_route_granted"] is False
    assert report["qualification_granted"] is False
    assert report["additional_human_review_allowed_under_batch24"] is False
    assert report["disposition"] == "generic_ui_asset_pack_rejected_require_curated_or_recorded_event_specific_sources"
