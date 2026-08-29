from __future__ import annotations

import importlib.util
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
PACKAGE = ROOT / "outputs/sfx-batch21/system-interaction-event-grammar-v1"


def load_module():
    path = ROOT / "tools/sfx/analyze_system_interaction_event_grammar_review.py"
    spec = importlib.util.spec_from_file_location("batch21_system_event_analysis", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ANALYZER = load_module()


def test_batch21_human_review_is_bound_and_partial_not_qualified() -> None:
    report = ANALYZER.analyze(PACKAGE)
    summary = report["summary"]
    assert summary["semantic_pass_count"] == 8
    assert summary["structure_pass_count"] == 10
    assert summary["human_marked_production_usable_count"] == 8
    assert summary["grammar_accepted_count"] == 8
    assert summary["production_quality_candidate_count"] == 3
    assert summary["mean_timbre_comfort"] == 2.416667
    assert summary["failed_event_ids"] == ["hover", "select", "progress_tick", "delete_commit"]
    assert summary["low_comfort_accepted_event_ids"] == [
        "toggle_on",
        "toggle_off",
        "panel_open",
        "panel_close",
        "notification",
    ]
    assert summary["production_quality_candidate_event_ids"] == ["confirm", "denied", "achievement"]
    assert report["event_grammar_expansion_granted"] is False
    assert report["system_interaction_stable_quality_granted"] is False
    assert report["qualification_granted"] is False
