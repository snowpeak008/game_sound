import importlib.util
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]


def load_verifier():
    path = ROOT / "tools/sfx/verify_system_interaction_notification_cell_promotion.py"
    spec = importlib.util.spec_from_file_location("batch30_verifier", path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_batch30_is_gain_only_byte_stable_and_preserves_old_production_events():
    report = load_verifier().verify()
    assert report["status"] == "passed"
    assert report["qualified_cell"]["event_id"] == "notification"
    assert report["qualified_cell"]["style_id"] == "neutral_clear--balanced"
    assert report["qualified_cell"]["gain_db"] == 1.5
    assert report["gain_mapping_max_error_pcm24_lsb"] <= 2.0
    assert report["waveform_correlation"] >= 0.999999999
    assert report["production_metrics"]["peak_dbfs"] == -8.0
    assert report["production_metrics"]["clip_sample_count"] == 0
    assert len(report["old_event_hashes_unchanged"]) == 3
    assert report["byte_stable"] is True
    assert report["unreviewed_notification_styles_qualified"] is False
    assert report["machine_scores_can_promote"] is False
