from __future__ import annotations

import argparse
from copy import deepcopy
import importlib.util
import json
from pathlib import Path
import sys
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
A1_RUNNER = ROOT / "tools/sfx/run_model_generated_sfx_round_a1.py"
PROJECTION = ROOT / "outputs/sfx-batch82/model-generated-sfx-phase-c-v1/provider-projection.json"
A2_ADJUDICATION = ROOT / "outputs/sfx-batch85/round-a2-manual-replay-review-v1/control/post-review-adjudication.json"
MEDIUM_PROVIDER = "sa3_medium_post_trained"


def load_a1_runner():
    spec = importlib.util.spec_from_file_location("timbre_round_b_execution_base", A1_RUNNER)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot import the frozen Round A execution base")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


A1 = load_a1_runner()
ORIGINAL_STRICT_JSON = A1.strict_json
ORIGINAL_RAW_JSON = A1.raw_json
ORIGINAL_SHA256_FILE = A1.sha256_file


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output-root", required=True, type=Path)
    parser.add_argument("--medium-root", required=True, type=Path)
    return parser.parse_args()


def transform_metadata(value: Any, key: str | None = None) -> Any:
    if isinstance(value, list):
        return [transform_metadata(item) for item in value]
    if isinstance(value, dict):
        return {name: transform_metadata(item, name) for name, item in value.items()}
    if key == "expectedSlotCount" and value == 16:
        return 24
    if isinstance(value, str):
        return value.replace("round_a1", "round_b").replace("_a1_", "_round_b_")
    return value


def filtered_strict_json(path: Path) -> dict[str, Any]:
    value = ORIGINAL_STRICT_JSON(path)
    if path.resolve() != PROJECTION.resolve():
        return value
    filtered = deepcopy(value)
    filtered["providers"] = [
        provider for provider in filtered["providers"] if provider["providerId"] == MEDIUM_PROVIDER
    ]
    filtered["compiledPrompts"] = [
        prompt for prompt in filtered["compiledPrompts"] if prompt["providerId"] == MEDIUM_PROVIDER
    ]
    filtered["seedMappings"] = [
        seed for seed in filtered["seedMappings"] if seed["providerId"] == MEDIUM_PROVIDER
    ]
    if len(filtered["providers"]) != 1 or len(filtered["compiledPrompts"]) != 8:
        raise RuntimeError("Round B Medium projection denominator mismatch")
    return filtered


def round_b_raw_json(value: Any) -> bytes:
    return ORIGINAL_RAW_JSON(transform_metadata(value))


def round_b_sha256_file(path: Path) -> str:
    if path.resolve() == A1_RUNNER.resolve():
        return ORIGINAL_SHA256_FILE(Path(__file__).resolve())
    return ORIGINAL_SHA256_FILE(path)


def build_round_b_slots(projection: dict[str, Any], suite: dict[str, Any]) -> list[dict[str, Any]]:
    prompts = {
        (item["providerId"], item["benchmarkId"]): item for item in projection["compiledPrompts"]
    }
    seeds = {
        (item["providerId"], item["benchmarkId"], item["trialIndex"]): item
        for item in projection["seedMappings"]
        if item["round"] == "B"
    }
    provider = projection["providers"][0]
    slots = []
    for benchmark in suite["items"]:
        prompt = prompts[(provider["providerId"], benchmark["benchmarkId"])]
        task = benchmark["taskId"]
        for trial_index in (3, 4, 5):
            seed = seeds[(provider["providerId"], benchmark["benchmarkId"], trial_index)]
            slots.append(
                {
                    "slotId": f"slot_round_b_medium_{task}_t{trial_index}",
                    "attemptId": f"attempt_round_b_medium_{task}_t{trial_index}",
                    "outputDirectoryId": f"output_round_b_medium_{task}_t{trial_index}",
                    "provider": provider,
                    "benchmark": benchmark,
                    "prompt": prompt,
                    "seed": seed["seed"],
                    "trialIndex": trial_index,
                }
            )
    if len(slots) != 24 or len({item["slotId"] for item in slots}) != 24:
        raise RuntimeError("Round B denominator must be exactly 24 unique Medium slots")
    return slots


def main() -> int:
    arguments = parse_args()
    adjudication = ORIGINAL_STRICT_JSON(A2_ADJUDICATION)
    expected = [
        {"providerId": MEDIUM_PROVIDER, "scopeId": "ui_system_interaction"},
        {"providerId": MEDIUM_PROVIDER, "scopeId": "game_magic_skill"},
    ]
    if adjudication.get("roundBProviderScopes") != expected:
        raise RuntimeError("A2 adjudication does not authorize the frozen Round B projection")
    A1.ROUND_ID = "round_b"
    A1.TRIAL_INDEX = 3
    A1.BENCHMARK_RUN_ID = "model_generated_sfx_round_b_batch86_v1"
    A1.strict_json = filtered_strict_json
    A1.raw_json = round_b_raw_json
    A1.sha256_file = round_b_sha256_file
    A1.build_slots = build_round_b_slots
    sys.argv = [
        str(A1_RUNNER),
        "--output-root",
        str(arguments.output_root),
        "--medium-root",
        str(arguments.medium_root),
        "--small-root",
        str(arguments.medium_root),
    ]
    exit_code = A1.main()
    manifest_path = arguments.output_root.resolve() / "execution-manifest.json"
    if exit_code == 4 and manifest_path.is_file():
        manifest = ORIGINAL_STRICT_JSON(manifest_path)
        if (
            manifest.get("contract") == "timbre_model_generated_sfx_round_b_execution_manifest_v1"
            and manifest.get("expectedSlotCount") == 24
            and manifest.get("technicalCompleteCount") == 24
            and manifest.get("failedNonRetryableCount") == 0
        ):
            return 0
    return exit_code


if __name__ == "__main__":
    raise SystemExit(main())
