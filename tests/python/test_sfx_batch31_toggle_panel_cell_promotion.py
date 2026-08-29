import importlib.util
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]


def load_verifier():
    path = ROOT / "tools/sfx/verify_system_interaction_toggle_panel_cell_promotion.py"
    spec = importlib.util.spec_from_file_location("batch31_cell_verifier", path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_batch31_production_is_exactly_the_three_reviewed_candidates():
    report = load_verifier().verify()
    assert report["status"] == "passed"
    assert report["item_count"] == 3
    assert all(item["byte_exact_to_reviewed_candidate"] for item in report["items"])
    assert report["byte_stable"] is True
    assert report["reviewed_candidate_exact"] is True
    assert report["unlisted_cells_qualified"] is False
    assert report["machine_scores_can_promote"] is False
