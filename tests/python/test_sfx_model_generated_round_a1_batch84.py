from __future__ import annotations

import hashlib
import importlib.util
import json
from pathlib import Path
import wave

from jsonschema import Draft202012Validator
import pytest


ROOT = Path(__file__).resolve().parents[2]
RUNNER_PATH = ROOT / "tools/sfx/run_model_generated_sfx_round_a1.py"
OUTPUT = ROOT / "outputs/sfx-batch84/round-a1-sa3-existing-v1"


def load_runner():
    spec = importlib.util.spec_from_file_location("batch84_round_a1_runner", RUNNER_PATH)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def strict_json(path: Path) -> dict:
    def reject_duplicates(pairs):
        value = {}
        for key, item in pairs:
            if key in value:
                raise ValueError(f"duplicate JSON key: {key}")
            value[key] = item
        return value

    return json.loads(
        path.read_bytes().decode("utf-8", errors="strict"),
        object_pairs_hook=reject_duplicates,
        parse_constant=lambda value: (_ for _ in ()).throw(
            ValueError(f"non-finite JSON value: {value}")
        ),
    )


def raw_sha(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def validator(schema_name: str) -> Draft202012Validator:
    schema = strict_json(ROOT / "schemas/sfx" / schema_name)
    Draft202012Validator.check_schema(schema)
    return Draft202012Validator(schema)


def test_batch84_runner_closes_the_frozen_a1_denominator() -> None:
    runner = load_runner()
    assert raw_sha(runner.PROJECTION_PATH) == runner.EXPECTED_PROJECTION_SHA256
    assert raw_sha(runner.SUITE_PATH) == runner.EXPECTED_SUITE_SHA256
    assert raw_sha(ROOT / "workers/sfx/worker.py") == runner.EXPECTED_WORKER_SHA256

    projection = strict_json(runner.PROJECTION_PATH)
    suite = strict_json(runner.SUITE_PATH)
    slots = runner.build_slots(projection, suite)
    assert len(slots) == 16
    assert len({slot["slotId"] for slot in slots}) == 16
    assert len({slot["attemptId"] for slot in slots}) == 16
    assert {slot["provider"]["providerId"] for slot in slots} == {
        "sa3_medium_post_trained",
        "sa3_small_sfx_post_trained",
    }
    assert {slot["benchmark"]["domainId"] for slot in slots} == {
        "ui_system_interaction",
        "game_magic_skill",
    }
    assert all(slot["seed"] > 0 for slot in slots)
    assert all(slot["prompt"]["prompt"] for slot in slots)


def test_batch84_durable_write_is_write_once(tmp_path: Path) -> None:
    runner = load_runner()
    target = tmp_path / "write-ahead.json"
    runner.durable_write_once(target, b'{"state":"inference_started"}\n')
    assert target.read_bytes() == b'{"state":"inference_started"}\n'
    with pytest.raises(FileExistsError):
        runner.durable_write_once(target, b"replacement")
    assert target.read_bytes() == b'{"state":"inference_started"}\n'


def test_batch84_pcm24_identity_is_strict(tmp_path: Path) -> None:
    runner = load_runner()
    target = tmp_path / "one-frame.wav"
    with wave.open(str(target), "wb") as handle:
        handle.setnchannels(2)
        handle.setsampwidth(3)
        handle.setframerate(44_100)
        handle.writeframes(b"\x01\x00\x00\xff\xff\xff")
    identity = runner.inspect_pcm24(target, 44_100, 1)
    assert identity["frames"] == 1
    assert identity["channels"] == 2
    assert identity["bitsPerSample"] == 24
    with pytest.raises(RuntimeError):
        runner.inspect_pcm24(target, 48_000, 1)


def test_batch84_real_outputs_close_all_attempts_when_present() -> None:
    if not OUTPUT.exists():
        pytest.skip("Round A1 one-shot execution has not started yet")

    manifest = strict_json(OUTPUT / "execution-manifest.json")
    plan = strict_json(OUTPUT / "run-plan.json")
    assert manifest["expectedSlotCount"] == 16
    assert manifest["observedSlotCount"] == 16
    assert manifest["technicalCompleteCount"] == 16
    assert manifest["failedNonRetryableCount"] == 0
    assert manifest["hiddenRetryObserved"] is False
    assert plan["singleAttemptPerSlot"] is True
    assert plan["hiddenRetryAllowed"] is False
    assert len(plan["slotIds"]) == len(set(plan["slotIds"])) == 16

    attempt_validator = validator("model-generated-sfx-attempt-ledger.v1.schema.json")
    start_validator = validator("model-generated-sfx-inference-start-record.v1.schema.json")
    result_validator = validator("model-generated-sfx-result.v1.schema.json")
    for row in manifest["slots"]:
        slot = OUTPUT / row["slotDirectory"]
        assert sorted(path.name for path in slot.glob("attempt.*.json")) == [
            "attempt.inference-started.json",
            "attempt.prepared.json",
            "attempt.succeeded.json",
        ]
        for name in (
            "attempt.prepared.json",
            "attempt.inference-started.json",
            "attempt.succeeded.json",
        ):
            assert not list(attempt_validator.iter_errors(strict_json(slot / name)))
        assert not list(
            start_validator.iter_errors(strict_json(slot / "inference-start-record.json"))
        )
        result = strict_json(slot / "result.json")
        assert not list(result_validator.iter_errors(result))
        assert result["requestClosureSha256"] == raw_sha(slot / "request.json")
        assert result["stages"][0]["sha256"] == raw_sha(slot / "model-native-44100.wav")
        assert result["stages"][1]["sha256"] == raw_sha(slot / "delivery-final.raw.wav")
        assert result["stages"][2]["sha256"] == raw_sha(slot / "delivery-final.wav")
        assert result["semanticAndQualityNotMachineProven"] is True
        assert result["authority"] == {
            "productionReachable": False,
            "productionReady": False,
            "qualificationGranted": False,
        }
        assert not (slot / "error.json").exists()

