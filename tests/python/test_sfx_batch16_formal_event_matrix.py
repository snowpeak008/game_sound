from __future__ import annotations

import importlib.util
import json
from pathlib import Path

import pytest


ROOT = Path(__file__).resolve().parents[2]
PLAN = ROOT / "schemas/sfx/qualification/system-interaction-formal-event-matrix.v1.json"


def load_module():
    path = ROOT / "tools/sfx/render_system_interaction_formal_matrix.py"
    spec = importlib.util.spec_from_file_location("formal_system_matrix", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


RENDERER = load_module()


def test_formal_plan_binds_human_approval_registry_and_event_grammar(tmp_path: Path) -> None:
    plan = RENDERER.load_plan(PLAN)
    assert plan["expected_trial_count"] == 64
    assert [event["event_id"] for event in plan["events"]] == list(RENDERER.EXPECTED_EVENT_IDS)
    changed = json.loads(PLAN.read_text(encoding="utf-8"))
    changed["registry_payload_sha256"] = "0" * 64
    changed_path = tmp_path / "changed.json"
    changed_path.write_text(json.dumps(changed, ensure_ascii=False), encoding="utf-8")
    with pytest.raises(ValueError, match="registry binding"):
        RENDERER.load_plan(changed_path)


def test_formal_matrix_qualifies_16_balanced_profiles_byte_stably(tmp_path: Path) -> None:
    first = RENDERER.render_matrix(PLAN, tmp_path / "first")
    second = RENDERER.render_matrix(PLAN, tmp_path / "second")
    evaluation = first["automatic_evaluation"]
    assert first["trial_count"] == 64
    assert evaluation["technical_pass_count"] == 64
    assert evaluation["unique_audio_count"] == 64
    assert evaluation["maximum_absolute_cross_style_correlation"] < 0.97
    assert evaluation["automatic_cross_event_qualification_passed"] is True
    assert first["balanced_profiles_production_ready"] is True
    assert first["production_ready_profile_count"] == 16
    assert first["full_128_profile_standard_granted"] is False
    assert [item["audio"]["sha256"] for item in first["items"]] == [
        item["audio"]["sha256"] for item in second["items"]
    ]
