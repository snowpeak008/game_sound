import importlib.util
import json
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]


def load_builder():
    path = ROOT / "tools/sfx/build_system_interaction_notification_crispness_review.py"
    spec = importlib.util.spec_from_file_location("batch29_builder", path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_batch29_candidate_passes_bounded_crispness_gate_without_brightness_tradeoff():
    report = load_builder().analyze()
    assert report["pair_count"] == 1 and report["item_count"] == 2
    assert report["comparison"]["onset_advance_ms"] >= 45
    assert report["comparison"]["energy_95_advance_ms"] >= 55
    assert report["comparison"]["spectral_centroid_ratio"] <= 1.15
    assert report["comparison"]["single_gesture_preserved"] is True
    assert report["comparison"]["automatic_gate_passed"] is True
    assert report["qualification_granted"] is False


def test_batch29_review_is_one_pair_and_cannot_grant_qualification():
    output = ROOT / "outputs/sfx-batch29/notification-run-a"
    manifest = json.loads((output / "review-manifest.json").read_text(encoding="utf-8"))
    assert manifest["pair_count"] == 1 and manifest["item_count"] == 2
    assert [pair["pair_id"] for pair in manifest["pairs"]] == ["notification-crispness-repair"]
    assert manifest["qualification_granted"] is False
    assert "确认、错误或警告" in (output / "review.html").read_text(encoding="utf-8")
