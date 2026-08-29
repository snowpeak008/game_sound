from __future__ import annotations

import importlib.util
from pathlib import Path
import json

import pytest


ROOT = Path(__file__).resolve().parents[2]


def load_module():
    path = ROOT / "tools/sfx/render_system_interaction_style_matrix.py"
    spec = importlib.util.spec_from_file_location("system_interaction_styles", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


RENDERER = load_module()
PLAN = ROOT / "schemas/sfx/qualification/system-interaction-style-matrix.v1.json"


def test_style_matrix_plan_freezes_four_events_and_three_styles() -> None:
    plan = RENDERER.load_plan(PLAN)
    assert [style["style_id"] for style in plan["styles"]] == list(RENDERER.EXPECTED_STYLE_IDS)
    assert [event["event_id"] for event in plan["events"]] == list(RENDERER.EXPECTED_EVENT_IDS)
    assert plan["expected_trial_count"] == 12
    assert plan["allow_variants"] is False


def test_style_matrix_rejects_semantic_or_loudness_drift(tmp_path: Path) -> None:
    plan = RENDERER.load_plan(PLAN)
    changed = dict(plan)
    changed["target_peak_dbfs"] = -2.0
    path = tmp_path / "changed.json"
    path.write_text(json.dumps(changed, ensure_ascii=False), encoding="utf-8")
    with pytest.raises(ValueError, match="peak standard"):
        RENDERER.load_plan(path)


def test_style_matrix_renders_byte_stable_and_passes_automatic_consistency(tmp_path: Path) -> None:
    first = tmp_path / "first"
    second = tmp_path / "second"
    manifest_a = RENDERER.render_matrix(PLAN, first)
    manifest_b = RENDERER.render_matrix(PLAN, second)
    assert manifest_a["evaluation"]["trial_pass_count"] == 12
    assert manifest_a["evaluation"]["automatic_matrix_passed"] is True
    assert manifest_a["evaluation"]["style_standard_granted"] is False
    assert [item["audio"]["sha256"] for item in manifest_a["items"]] == [
        item["audio"]["sha256"] for item in manifest_b["items"]
    ]
    assert [item["mean_brightness_proxy"] for item in manifest_a["evaluation"]["style_brightness"]] == sorted(
        item["mean_brightness_proxy"] for item in manifest_a["evaluation"]["style_brightness"]
    )
