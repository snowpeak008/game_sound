from __future__ import annotations

import importlib.util
import json
from pathlib import Path

import pytest


ROOT = Path(__file__).resolve().parents[2]
PLAN = ROOT / "schemas/sfx/qualification/system-interaction-style-anchors.v1.json"


def load_module():
    path = ROOT / "tools/sfx/render_system_interaction_style_anchors.py"
    spec = importlib.util.spec_from_file_location("system_style_anchors", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


RENDERER = load_module()


def test_anchor_plan_uses_one_identical_event_and_five_style_dimensions() -> None:
    plan = RENDERER.load_plan(PLAN)
    assert plan["expected_anchor_count"] == 3
    assert plan["allow_variants"] is False
    assert plan["common_event"]["pulses"] == [
        {"start_ms": 70, "frequency_hz": 523.25},
        {"start_ms": 300, "frequency_hz": 659.25},
    ]
    assert all(tuple(style["audible_dimensions"]) == RENDERER.EXPECTED_DIMENSIONS for style in plan["styles"])


def test_anchor_plan_rejects_pitch_or_style_token_drift(tmp_path: Path) -> None:
    plan = json.loads(PLAN.read_text(encoding="utf-8"))
    plan["common_event"]["pulses"][1]["frequency_hz"] = 700.0
    changed = tmp_path / "changed.json"
    changed.write_text(json.dumps(plan, ensure_ascii=False), encoding="utf-8")
    with pytest.raises(ValueError, match="pitch/time skeleton"):
        RENDERER.load_plan(changed)


def test_three_anchors_are_byte_stable_and_automatically_distinct(tmp_path: Path) -> None:
    first = RENDERER.render_anchors(PLAN, tmp_path / "first")
    second = RENDERER.render_anchors(PLAN, tmp_path / "second")
    evaluation = first["evaluation"]
    assert evaluation["technical_pass_count"] == 3
    assert evaluation["automatic_distinctness_passed"] is True
    assert evaluation["style_anchor_granted"] is False
    assert [item["audio"]["sha256"] for item in first["items"]] == [
        item["audio"]["sha256"] for item in second["items"]
    ]
    assert evaluation["brightness_values"] == sorted(evaluation["brightness_values"])
    assert evaluation["stereo_width_values_by_style_order"][1] < evaluation["stereo_width_values_by_style_order"][0] < evaluation["stereo_width_values_by_style_order"][2]
    assert evaluation["tail_energy_values_by_style_order"][1] < evaluation["tail_energy_values_by_style_order"][2] < evaluation["tail_energy_values_by_style_order"][0]
    assert all(abs(item["waveform_correlation"]) < 0.97 for item in evaluation["pairwise_waveform"])
