from __future__ import annotations

import importlib.util
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
PACKAGE = ROOT / "outputs/sfx-batch23/system-interaction-material-first-diagnostic-v1"


def load_module():
    path = ROOT / "tools/sfx/build_system_interaction_material_first_diagnostic.py"
    spec = importlib.util.spec_from_file_location("batch23_material_first_builder", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


BUILDER = load_module()


def test_batch23_automatic_gate_is_complete_and_unqualified() -> None:
    analysis = __import__("json").loads((PACKAGE / "automatic-analysis.json").read_text(encoding="utf-8"))
    assert analysis["pair_count"] == 5
    assert analysis["item_count"] == 10
    assert analysis["summary"] == {
        "technical_pass_count": 10,
        "byte_stable_count": 10,
        "baseline_binding_pass_count": 5,
        "unique_audio_count": 10,
        "automatic_gate_passed": True,
    }
    assert analysis["human_review_complete"] is False
    assert analysis["qualification_granted"] is False


def test_batch23_review_manifest_freezes_five_pairs_without_architecture_identity() -> None:
    manifest = __import__("json").loads((PACKAGE / "review-manifest.json").read_text(encoding="utf-8"))
    assert manifest["pair_count"] == 5
    assert manifest["item_count"] == 10
    assert [pair["pair_id"] for pair in manifest["pairs"]] == [
        "hover-architecture",
        "select-architecture",
        "progress_tick-architecture",
        "toggle_on-architecture",
        "notification-architecture",
    ]
    assert all(
        "architecture" not in variant
        for pair in manifest["pairs"]
        for variant in pair["variants"].values()
    )
    assert manifest["qualification_granted"] is False
