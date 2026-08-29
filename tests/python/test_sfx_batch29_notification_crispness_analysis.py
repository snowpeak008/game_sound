import importlib.util
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]


def load_analyzer():
    path = ROOT / "tools/sfx/analyze_system_interaction_notification_crispness_review.py"
    spec = importlib.util.spec_from_file_location("batch29_analyzer", path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_batch29_human_result_accepts_but_requires_gain_only_balance():
    report = load_analyzer().analyze()
    assert report["strict_pass"] == {"A": False, "B": True}
    assert report["preference"] == "both"
    assert report["preference_strictness_conflict"] is True
    assert report["candidate_crispness_confirmed"] is True
    assert report["gain_balance_required"] is True
    assert report["decision"] == "candidate_passed_gain_balance_required"
    assert report["qualification_granted"] is False
