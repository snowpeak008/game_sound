from __future__ import annotations

import importlib.util
import json
from pathlib import Path

import pytest


ROOT = Path(__file__).resolve().parents[2]


def load_module(name: str, relative_path: str):
    path = ROOT / relative_path
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


BUILDER = load_module("build_moss_v2_animal_pilot_plan", "tools/sfx/build_moss_v2_animal_pilot_plan.py")
RUNNER = load_module("run_moss_v2_qualification_batch10", "tools/sfx/run_moss_v2_qualification.py")


def test_animal_pilot_freezes_three_species_by_three_shared_seeds(tmp_path: Path) -> None:
    plan = BUILDER.build_plan()
    path = tmp_path / "plan.json"
    path.write_text(json.dumps(plan), encoding="utf-8")
    decoded = RUNNER.load_plan(path)
    assert decoded["plan_id"] == "sfx-moss-v2-animal-vocalization-pilot-v1"
    assert decoded["expected_trial_count"] == 9
    assert decoded["allow_seed_extension"] is False
    assert decoded["human_review_required"] is False
    assert decoded["qualification_granted"] is False
    assert {case["scenario_id"] for case in decoded["cases"]} == {
        "animal-rooster-single-crow",
        "animal-dog-single-bark",
        "animal-cow-single-moo",
    }
    assert {case["seed"] for case in decoded["cases"]} == set(BUILDER.SEEDS)
    assert all(len(case["confuser_captions"]) == 7 for case in decoded["cases"])


def test_animal_pilot_rejects_seed_extension(tmp_path: Path) -> None:
    plan = BUILDER.build_plan()
    plan["allow_seed_extension"] = True
    path = tmp_path / "tampered.json"
    path.write_text(json.dumps(plan), encoding="utf-8")
    with pytest.raises(RUNNER.QualificationRunError, match="identity or authority"):
        RUNNER.load_plan(path)

