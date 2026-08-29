import importlib.util
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]


def load_builder():
    path = ROOT / "tools/sfx/build_system_interaction_toggle_panel_review.py"
    spec = importlib.util.spec_from_file_location("batch31_builder", path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_batch31_is_fixed_byte_stable_safe_and_machine_cannot_promote():
    report = load_builder().analyze()
    assert report["pair_count"] == 3
    assert report["item_count"] == 6
    assert report["summary"]["technical_pass_count"] == 6
    assert report["summary"]["byte_stable_count"] == 6
    assert report["summary"]["candidate_gate_pass_count"] == 3
    assert report["summary"]["human_review_extension_allowed"] is False
    assert report["summary"]["technical_gate_passed"] is True
    assert report["qualification_granted"] is False
