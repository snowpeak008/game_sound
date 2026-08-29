from __future__ import annotations

import importlib.util
import json
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]


def load(name: str, relative: str):
    path = ROOT / relative
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ANALYZER = load("batch22_analysis", "tools/sfx/analyze_system_interaction_v2_matrix.py")
BUILDER = load("batch22_review", "tools/sfx/build_system_interaction_v2_final_review.py")


def test_batch22_two_rust_matrices_pass_the_fixed_224_gate() -> None:
    report = ANALYZER.analyze(ANALYZER.DEFAULT_A, ANALYZER.DEFAULT_B)
    summary = report["summary"]
    assert summary["technical_pass_count"] == 224
    assert summary["byte_stable_count"] == 224
    assert summary["unique_audio_count"] == 224
    assert summary["onset_pass_count"] == 224
    assert summary["direction_pass_count"] == 224
    assert summary["alias_pass_count"] == 224
    assert summary["maximum_absolute_cross_style_correlation"] < 0.97
    assert summary["maximum_absolute_key_event_correlation"] < 0.97
    assert summary["automatic_gate_passed"] is True
    assert report["qualification_granted"] is False


def test_batch22_final_review_is_exactly_eight_items_and_cannot_pregrant(tmp_path: Path) -> None:
    public = BUILDER.build(tmp_path / "review")
    assert public["pair_count"] == 4
    assert public["item_count"] == 8
    assert len(public["pairs"]) == 4
    assert sum(len(pair["variants"]) for pair in public["pairs"]) == 8
    assert public["human_review_complete"] is False
    assert public["qualification_granted"] is False
    private = json.loads((tmp_path / "review/private-answer-key.json").read_text(encoding="utf-8"))
    assert private["qualification_granted"] is False
