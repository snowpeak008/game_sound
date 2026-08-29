from __future__ import annotations

import importlib.util
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
RUNNER = ROOT / "tools/sfx/run_model_generated_sfx_round_a2.py"


def load_runner():
    spec = importlib.util.spec_from_file_location("batch85_round_a2", RUNNER)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_batch85_round_a2_freezes_only_medium_trial_two_slots() -> None:
    runner = load_runner()
    projection = runner.filtered_strict_json(runner.A1.PROJECTION_PATH)
    suite = runner.ORIGINAL_STRICT_JSON(runner.A1.SUITE_PATH)
    slots = runner.build_a2_slots(projection, suite)
    expected_seeds = {
        item["benchmarkId"]: item["seed"]
        for item in projection["seedMappings"]
        if item["round"] == "A2" and item["trialIndex"] == 2
    }
    assert len(slots) == len({slot["slotId"] for slot in slots}) == 8
    assert {slot["provider"]["providerId"] for slot in slots} == {
        "sa3_medium_post_trained"
    }
    assert all(slot["slotId"].startswith("slot_a2_medium_") for slot in slots)
    assert [slot["seed"] for slot in slots] == [
        expected_seeds[slot["benchmark"]["benchmarkId"]] for slot in slots
    ]
    assert [slot["prompt"]["prompt"] for slot in slots] == [
        item["prompt"] for item in projection["compiledPrompts"]
    ]


def test_batch85_round_a2_metadata_transform_does_not_change_prompt_or_authority() -> None:
    runner = load_runner()
    value = {
        "contract": "timbre_model_generated_sfx_round_a1_request_v1",
        "benchmarkRunId": "model_generated_sfx_round_a1_batch85_v1",
        "expectedSlotCount": 16,
        "prompt": "TrackType: SFX, a restrained porcelain mechanism.",
        "authority": runner.A1.AUTHORITY,
    }
    transformed = runner.transform_metadata(value)
    assert transformed["contract"] == "timbre_model_generated_sfx_round_a2_request_v1"
    assert transformed["benchmarkRunId"] == "model_generated_sfx_round_a2_batch85_v1"
    assert transformed["expectedSlotCount"] == 8
    assert transformed["prompt"] == value["prompt"]
    assert transformed["authority"] == {
        "generationAuthorized": False,
        "trainingAuthorized": False,
        "qualificationGranted": False,
        "productionReachable": False,
        "productionReady": False,
    }
