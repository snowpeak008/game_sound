from __future__ import annotations

import importlib.util
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
PACKAGE = ROOT / "outputs/sfx-batch25/non-regression-run-e"


def load_module():
    path = ROOT / "tools/sfx/analyze_system_interaction_non_regression_review.py"
    spec = importlib.util.spec_from_file_location("batch25_non_regression_analysis", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ANALYZER = load_module()


def test_real_batch25_response_supports_direction_but_blocks_strict_promotion() -> None:
    report = ANALYZER.analyze(PACKAGE)
    summary = report["summary"]
    assert summary["b_semantic_pass_event_ids"] == ["hover", "select", "progress_increment", "workflow_step_advanced"]
    assert summary["b_structure_pass_event_ids"] == ["hover", "select", "progress_increment", "workflow_step_advanced"]
    assert summary["b_production_usable_event_ids"] == ["hover", "select", "progress_increment", "workflow_step_advanced"]
    assert summary["b_comfort_at_least_three_event_ids"] == ["hover", "progress_increment", "workflow_step_advanced"]
    assert summary["b_low_comfort_event_ids"] == ["select"]
    assert summary["b_only_preferred_pair_count"] == 2
    assert summary["b_or_both_acceptable_pair_count"] == 4
    assert summary["a_mean_timbre_comfort"] == 2.0
    assert summary["b_mean_timbre_comfort"] == 3.25
    assert summary["b_no_comfort_regression"] is True
    assert summary["preference_usability_conflict_pair_ids"] == ["select-non-regression"]
    assert summary["architecture_direction_supported"] is True
    assert summary["strict_all_event_quality_passed"] is False
    assert report["non_regression_repair_granted"] is False
    assert report["formal_v3_promotion_allowed"] is False
    assert report["additional_human_review_allowed_under_batch25"] is False
    assert report["disposition"] == "direction_supported_select_timbre_quality_remains_blocked"
