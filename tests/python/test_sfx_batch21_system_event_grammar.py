from __future__ import annotations

import importlib.util
import json
from pathlib import Path

import pytest


ROOT = Path(__file__).resolve().parents[2]
PLAN = ROOT / "schemas/sfx/qualification/system-interaction-event-grammar-expansion.v1.json"


def load_module():
    path = ROOT / "tools/sfx/render_system_interaction_event_grammar_sampler.py"
    spec = importlib.util.spec_from_file_location("batch21_system_event_grammar", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


RENDERER = load_module()


def test_batch21_plan_freezes_six_pairs_twelve_events_and_anchor_identity(tmp_path: Path) -> None:
    plan = RENDERER.load_plan(PLAN)
    assert [pair["pair_id"] for pair in plan["pairs"]] == list(RENDERER.EXPECTED_PAIR_IDS)
    assert [
        variant["event_id"] for pair in plan["pairs"] for variant in pair["variants"]
    ] == list(RENDERER.EXPECTED_EVENT_IDS)
    peaks = {
        variant["event_id"]: variant["render_peak_dbfs"]
        for pair in plan["pairs"]
        for variant in pair["variants"]
    }
    assert peaks["hover"] < peaks["select"]
    assert peaks["progress_tick"] < peaks["confirm"]
    assert RENDERER.formal_anchor_hashes().keys() == set(RENDERER.ANCHOR_EVENT_IDS)

    changed = json.loads(PLAN.read_text(encoding="utf-8"))
    changed["pairs"][0]["variants"][0]["event_id"] = "future_hover"
    changed_path = tmp_path / "changed.json"
    changed_path.write_text(json.dumps(changed, ensure_ascii=False), encoding="utf-8")
    with pytest.raises(ValueError, match="event identity/order drift"):
        RENDERER.load_plan(changed_path)


def test_batch21_renders_twelve_unique_technical_pass_events_byte_stably(tmp_path: Path) -> None:
    first = RENDERER.render_package(PLAN, tmp_path / "first")
    second = RENDERER.render_package(PLAN, tmp_path / "second")
    evaluation = first["automatic_evaluation"]
    assert len(first["items"]) == 12
    assert evaluation["technical_pass_count"] == 12
    assert evaluation["unique_audio_count"] == 12
    assert evaluation["anchor_match_count"] == 2
    assert evaluation["maximum_absolute_pair_correlation"] < 0.97
    assert evaluation["automatic_gate_passed"] is True
    assert first["qualification_granted"] is False
    assert [item["audio"]["sha256"] for item in first["items"]] == [
        item["audio"]["sha256"] for item in second["items"]
    ]
    public = json.loads(
        (tmp_path / "first" / "review" / "review-manifest.json").read_text(encoding="utf-8")
    )
    assert public["pair_count"] == 6
    assert len(public["pairs"]) == 6
    assert public["human_review_complete"] is False
    assert public["qualification_granted"] is False
