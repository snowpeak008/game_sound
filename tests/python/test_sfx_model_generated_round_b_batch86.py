from __future__ import annotations

import importlib.util
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
RUNNER = ROOT / "tools/sfx/run_model_generated_sfx_round_b.py"


def load_runner():
    spec = importlib.util.spec_from_file_location("batch86_round_b", RUNNER)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_batch86_round_b_freezes_medium_three_seed_task_denominator() -> None:
    runner = load_runner()
    projection = runner.filtered_strict_json(runner.A1.PROJECTION_PATH)
    suite = runner.ORIGINAL_STRICT_JSON(runner.A1.SUITE_PATH)
    slots = runner.build_round_b_slots(projection, suite)
    expected_seeds = {
        (item["benchmarkId"], item["trialIndex"]): item["seed"]
        for item in projection["seedMappings"]
        if item["round"] == "B"
    }
    assert len(slots) == len({slot["slotId"] for slot in slots}) == 24
    assert {slot["provider"]["providerId"] for slot in slots} == {
        "sa3_medium_post_trained"
    }
    assert {slot["trialIndex"] for slot in slots} == {3, 4, 5}
    assert all(slot["slotId"].startswith("slot_round_b_medium_") for slot in slots)
    assert [slot["seed"] for slot in slots] == [
        expected_seeds[(slot["benchmark"]["benchmarkId"], slot["trialIndex"])]
        for slot in slots
    ]
    assert len({(slot["benchmark"]["taskId"], slot["trialIndex"]) for slot in slots}) == 24


def test_batch86_round_b_metadata_preserves_prompt_and_false_authority() -> None:
    runner = load_runner()
    value = {
        "contract": "timbre_model_generated_sfx_round_a1_request_v1",
        "benchmarkRunId": "model_generated_sfx_round_a1_batch84_v1",
        "expectedSlotCount": 16,
        "prompt": "TrackType: SFX, a restrained porcelain mechanism.",
        "authority": runner.A1.AUTHORITY,
    }
    transformed = runner.transform_metadata(value)
    assert transformed["contract"] == "timbre_model_generated_sfx_round_b_request_v1"
    assert transformed["benchmarkRunId"] == "model_generated_sfx_round_b_batch84_v1"
    assert transformed["expectedSlotCount"] == 24
    assert transformed["prompt"] == value["prompt"]
    assert transformed["authority"] == {
        "generationAuthorized": False,
        "trainingAuthorized": False,
        "qualificationGranted": False,
        "productionReachable": False,
        "productionReady": False,
    }
