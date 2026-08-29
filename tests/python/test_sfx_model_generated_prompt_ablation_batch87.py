from __future__ import annotations

import hashlib
import importlib.util
import json
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
RUNNER = ROOT / "tools/sfx/run_model_generated_sfx_prompt_ablation_batch87.py"
OUTPUT = ROOT / "outputs/sfx-batch87/prompt-ablation-natural-v1"
CONTROL_MANIFEST = ROOT / "outputs/sfx-batch86/round-b-combined-execution-v1/execution-manifest.json"


def load_runner():
    spec = importlib.util.spec_from_file_location("batch87_prompt_ablation", RUNNER)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def strict_json(path: Path):
    return json.loads(path.read_text(encoding="utf-8"))


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def test_batch87_freezes_exactly_two_natural_prompt_slots() -> None:
    runner = load_runner()
    projection = runner.filtered_strict_json(runner.A1.PROJECTION_PATH)
    suite = runner.ORIGINAL_STRICT_JSON(runner.A1.SUITE_PATH)
    slots = runner.build_prompt_ablation_slots(projection, suite)
    assert [slot["benchmark"]["benchmarkId"] for slot in slots] == list(
        runner.BENCHMARK_IDS
    )
    assert [slot["seed"] for slot in slots] == [
        runner.EXPECTED_SEEDS[benchmark_id] for benchmark_id in runner.BENCHMARK_IDS
    ]
    assert [slot["prompt"]["durationSeconds"] for slot in slots] == [0.22, 2.4]
    assert {slot["provider"]["providerId"] for slot in slots} == {
        runner.MEDIUM_PROVIDER
    }
    assert len({slot["attemptId"] for slot in slots}) == 2
    assert all(slot["trialIndex"] == 3 for slot in slots)


def test_batch87_changes_prompt_text_only_against_structured_controls() -> None:
    runner = load_runner()
    original = runner.ORIGINAL_STRICT_JSON(runner.PROJECTION)
    filtered = runner.filtered_strict_json(runner.PROJECTION)
    original_prompts = {
        item["benchmarkId"]: item
        for item in original["compiledPrompts"]
        if item["providerId"] == runner.MEDIUM_PROVIDER
        and item["benchmarkId"] in runner.BENCHMARK_IDS
    }
    natural_prompts = {item["benchmarkId"]: item for item in filtered["compiledPrompts"]}
    for benchmark_id in runner.BENCHMARK_IDS:
        structured = original_prompts[benchmark_id]
        natural = natural_prompts[benchmark_id]
        assert natural["prompt"] == runner.NATURAL_PROMPTS[benchmark_id]
        assert natural["prompt"] != structured["prompt"]
        assert natural["promptUtf8Sha256"] == runner.A1.sha256_bytes(
            natural["prompt"].encode("utf-8")
        )
        for key in (
            "providerId",
            "benchmarkOrder",
            "benchmarkId",
            "soundDesignSpecSha256",
            "negativePrompt",
            "durationSeconds",
            "steps",
            "cfgScale",
        ):
            assert natural[key] == structured[key]


def test_batch87_metadata_is_two_slot_non_authoritative_diagnostic() -> None:
    runner = load_runner()
    value = {
        "contract": "timbre_model_generated_sfx_round_a1_run_plan_v1",
        "expectedSlotCount": 16,
        "runtime": {
            "runtimeId": "stable_audio_3_round_a1_adapter_v1",
            "authority": runner.A1.AUTHORITY,
        },
    }
    transformed = runner.transform_metadata(value)
    assert transformed["contract"] == (
        "timbre_model_generated_sfx_prompt_ablation_run_plan_v1"
    )
    assert transformed["expectedSlotCount"] == 2
    assert transformed["runtime"]["runtimeId"] == "stable_audio_3_round_a1_adapter_v1"
    assert transformed["runtime"]["authority"] == {
        "generationAuthorized": False,
        "trainingAuthorized": False,
        "qualificationGranted": False,
        "productionReachable": False,
        "productionReady": False,
    }


def test_batch87_real_outputs_are_one_attempt_prompt_only_controls() -> None:
    assert OUTPUT.is_dir()
    manifest = strict_json(OUTPUT / "execution-manifest.json")
    assert manifest["observedSlotCount"] == manifest["technicalCompleteCount"] == 2
    assert manifest["failedNonRetryableCount"] == 0
    assert manifest["hiddenRetryObserved"] is False
    assert manifest["semanticAndQualityNotMachineProven"] is True
    controls = {
        row["taskId"]: row
        for row in strict_json(CONTROL_MANIFEST)["slots"]
        if row["slotId"]
        in {
            "slot_round_b_medium_select_t3",
            "slot_round_b_medium_charge_release_impact_t3",
        }
    }
    assert set(controls) == {"select", "charge_release_impact"}
    for row in manifest["slots"]:
        slot = OUTPUT / row["slotDirectory"]
        request = strict_json(slot / "request.json")
        result = strict_json(slot / "result.json")
        control = controls[row["taskId"]]
        control_slot = Path(control["sourceRoot"]) / control["sourceSlotDirectory"]
        control_request = strict_json(control_slot / "request.json")
        control_result = strict_json(control_slot / "result.json")
        assert request["attemptOrdinal"] == 1
        assert request["retryAllowed"] is False
        assert request["parameters"]["prompt"] != control_request["parameters"]["prompt"]
        for key in (
            "negative_prompt",
            "duration_seconds",
            "seed",
            "steps",
            "cfg_scale",
            "mastering_profile",
        ):
            assert request["parameters"][key] == control_request["parameters"][key]
        for key in ("providerId", "modelRevision", "modelSha256", "textEncoderSha256"):
            assert request[key] == control_request[key]
        assert result["modelIdentity"] == control_result["modelIdentity"]
        assert result["seed"] == control_result["seed"]
        assert result["sampler"] == control_result["sampler"]
        assert result["technicalAudit"] == {"errorCodes": [], "passed": True}
        assert sha256(slot / "request.json") == row["requestRawSha256"]
        assert sha256(slot / "result.json") == row["resultRawSha256"]
        assert sha256(slot / "model-native-44100.wav") == row["modelNativeRawSha256"]
        assert sha256(slot / "delivery-final.wav") == row["deliveryFinalSha256"]
        assert (slot / "attempt.prepared.json").is_file()
        assert (slot / "attempt.inference-started.json").is_file()
        assert (slot / "attempt.succeeded.json").is_file()
        assert not (slot / "attempt.failed-nonretryable.json").exists()
