from __future__ import annotations

import importlib.util
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
PACKAGE = ROOT / "outputs/sfx-batch23/system-interaction-material-first-diagnostic-v1"


def load_module():
    path = ROOT / "tools/sfx/analyze_system_interaction_material_first_diagnostic.py"
    spec = importlib.util.spec_from_file_location("batch23_material_first_analysis", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ANALYZER = load_module()


def test_real_batch23_response_rejects_material_first_route() -> None:
    report = ANALYZER.analyze(PACKAGE)
    summary = report["summary"]
    assert report["fixed_pair_count"] == 5
    assert report["fixed_item_count"] == 10
    assert summary["b_selected_count"] == 0
    assert summary["b_or_both_acceptable_preference_count"] == 1
    assert summary["critical_b_semantic_pass_count"] == 0
    assert summary["a_mean_timbre_comfort"] == 2.8
    assert summary["b_mean_timbre_comfort"] == 2.6
    assert summary["b_comfort_improved"] is False
    assert summary["new_b_structure_error_event_ids"] == ["toggle_on"]
    assert summary["b_semantic_pass_event_ids"] == ["notification"]
    assert summary["b_production_usable_event_ids"] == ["notification"]
    assert summary["material_first_diagnostic_passed"] is False
    assert report["material_first_route_granted"] is False
    assert report["qualification_granted"] is False
    assert report["additional_human_review_allowed_under_batch23"] is False
    assert report["disposition"] == "material_first_rejected_evaluate_hybrid_or_asset_backed_architecture"
