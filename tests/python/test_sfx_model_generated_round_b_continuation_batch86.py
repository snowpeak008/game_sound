from __future__ import annotations

import importlib.util
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
RUNNER = ROOT / "tools/sfx/run_model_generated_sfx_round_b_continuation.py"


def load_runner():
    spec = importlib.util.spec_from_file_location("batch86_round_b_continuation", RUNNER)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_batch86_continuation_starts_after_durable_failure_without_replacement() -> None:
    runner = load_runner()
    projection = runner.ROUND_B.filtered_strict_json(runner.A1.PROJECTION_PATH)
    suite = runner.ORIGINAL_STRICT_JSON(runner.A1.SUITE_PATH)
    slots = runner.build_continuation_slots(projection, suite)
    assert len(slots) == 19
    assert slots[0]["slotId"] == "slot_round_b_medium_dismiss_t5"
    assert slots[-1]["slotId"] == "slot_round_b_medium_summon_materialize_decay_t5"
    assert "slot_round_b_medium_dismiss_t4" not in {slot["slotId"] for slot in slots}
    assert len({slot["slotId"] for slot in slots}) == 19


def test_batch86_continuation_metadata_keeps_round_b_and_19_slot_scope() -> None:
    runner = load_runner()
    value = {
        "contract": "timbre_model_generated_sfx_round_a1_execution_manifest_v1",
        "expectedSlotCount": 16,
        "semanticAndQualityNotMachineProven": True,
    }
    transformed = runner.transform_metadata(value)
    assert transformed == {
        "contract": "timbre_model_generated_sfx_round_b_execution_manifest_v1",
        "expectedSlotCount": 19,
        "semanticAndQualityNotMachineProven": True,
    }
