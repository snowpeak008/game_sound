from __future__ import annotations

import importlib.util
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]


def load_module():
    path = ROOT / "tools/sfx/render_system_interaction_archetype_sampler.py"
    spec = importlib.util.spec_from_file_location("system_archetype_sampler", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


SAMPLER = load_module()


def test_sampler_keeps_event_pitch_skeleton_and_does_not_pregrant_quality() -> None:
    plan = SAMPLER.BASE_RENDERER.load_plan(SAMPLER.PLAN_PATH)
    assert plan["common_event"]["pulses"] == [
        {"start_ms": 70, "frequency_hz": 523.25},
        {"start_ms": 300, "frequency_hz": 659.25},
    ]
    registry = SAMPLER.REGISTRY.build_registry()
    assert registry["semantic_pitch_owned_by_event_grammar"] is True
    assert registry["style_standard_granted"] is False


def test_sampler_renders_16_unique_technical_anchors_byte_stably(tmp_path: Path) -> None:
    first = SAMPLER.render_sampler(tmp_path / "first")
    second = SAMPLER.render_sampler(tmp_path / "second")
    evaluation = first["automatic_evaluation"]
    assert first["archetype_count"] == 16
    assert evaluation["technical_pass_count"] == 16
    assert evaluation["unique_audio_count"] == 16
    assert evaluation["duplicate_audio_detected"] is False
    assert evaluation["maximum_absolute_waveform_correlation"] < 0.97
    assert first["human_review_complete"] is False
    assert first["human_approved_archetype_count"] == 3
    assert first["style_standard_granted"] is False
    assert [item["audio"]["sha256"] for item in first["items"]] == [
        item["audio"]["sha256"] for item in second["items"]
    ]
    assert (tmp_path / "first/review.html").is_file()
