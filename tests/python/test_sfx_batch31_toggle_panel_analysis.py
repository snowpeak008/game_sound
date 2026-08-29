import importlib.util
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]


def load_analyzer():
    path = ROOT / "tools/sfx/analyze_system_interaction_toggle_panel_review.py"
    spec = importlib.util.spec_from_file_location("batch31_analyzer", path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_batch31_promotes_only_strict_b_results_and_records_preference_conflict():
    report = load_analyzer().analyze()
    assert report["pair_count"] == 3
    assert report["all_b_strict_passed"] is True
    assert report["promotable_event_ids"] == ["toggle_on", "toggle_off", "panel_open"]
    assert report["failed_event_ids"] == []
    assert report["decision"] == "all_three_candidates_passed"
    assert report["pair_results"][2]["preference_strictness_conflict"] is True
    assert report["qualification_granted"] is False
