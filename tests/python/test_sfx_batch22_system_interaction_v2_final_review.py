from __future__ import annotations

import importlib.util
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
PACKAGE = ROOT / "outputs/sfx-batch22/system-interaction-v2-final-review-v1"


def load_module():
    path = ROOT / "tools/sfx/analyze_system_interaction_v2_final_review.py"
    spec = importlib.util.spec_from_file_location("batch22_system_interaction_final", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ANALYZER = load_module()


def test_real_terminal_review_fails_without_changing_the_frozen_denominator() -> None:
    report = ANALYZER.analyze(PACKAGE)
    summary = report["summary"]
    assert report["fixed_item_count"] == 8
    assert summary["semantic_pass_count"] == 5
    assert summary["structure_pass_count"] == 8
    assert summary["production_usable_count"] == 6
    assert summary["comfort_at_least_three_count"] == 5
    assert summary["minimum_timbre_comfort"] == 2
    assert summary["mean_timbre_comfort"] == 3.125
    assert summary["failed_semantic_event_ids"] == ["hover", "select", "progress_tick"]
    assert summary["not_production_usable_event_ids"] == ["hover", "progress_tick"]
    assert summary["comfort_below_three_event_ids"] == ["hover", "toggle_on", "notification"]
    assert report["qualification_granted"] is False
    assert report["additional_human_review_allowed_under_batch22"] is False
    assert report["disposition"] == "terminal_fail_no_third_human_package"


def test_truth_table_requires_every_gate_and_mean_threshold() -> None:
    passing = [
        {
            "semantic_passed": True,
            "structure_passed": True,
            "production_usable": True,
            "timbre_comfort": 4,
        }
        for _ in range(8)
    ]
    assert ANALYZER.qualification_truth(passing)["all_terminal_gates_passed"] is True
    passing[0]["semantic_passed"] = False
    assert ANALYZER.qualification_truth(passing)["all_terminal_gates_passed"] is False
    passing[0]["semantic_passed"] = True
    passing[0]["timbre_comfort"] = 2
    assert ANALYZER.qualification_truth(passing)["all_terminal_gates_passed"] is False
