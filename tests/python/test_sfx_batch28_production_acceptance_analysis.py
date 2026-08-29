import importlib.util
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]


def load_analyzer():
    path = ROOT / "tools/sfx/analyze_system_interaction_production_acceptance.py"
    spec = importlib.util.spec_from_file_location("batch28_analyzer", path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_batch28_human_result_fails_closed_on_notification_comfort():
    report = load_analyzer().analyze()
    assert report["summary"]["strict_pass_count"] == 3
    assert report["summary"]["strict_pass_item_ids"] == [
        "production-confirm",
        "production-error",
        "production-warning",
    ]
    assert report["summary"]["blocked_item_ids"] == ["production-notification"]
    assert report["summary"]["all_four_production_events_stable"] is False
    assert report["summary"]["warning_tempo_advisory"] is True
    assert report["summary"]["notification_quality_blocked"] is True
    assert report["decision"] == "partial_pass_notification_quality_blocked"
    assert report["qualification_granted"] is False
