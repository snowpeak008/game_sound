from __future__ import annotations

import argparse
from copy import deepcopy
import importlib.util
from pathlib import Path
import sys
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
A1_RUNNER = ROOT / "tools/sfx/run_model_generated_sfx_round_a1.py"
PROJECTION = ROOT / "outputs/sfx-batch82/model-generated-sfx-phase-c-v1/provider-projection.json"
MEDIUM_PROVIDER = "sa3_medium_post_trained"
BENCHMARK_IDS = (
    "ui_select_porcelain_v1",
    "magic_arcane_crystal_charge_release_impact_v1",
)
NATURAL_PROMPTS = {
    "ui_select_porcelain_v1": (
        "TrackType: SFX, A close, dry recording of a small glazed porcelain button being "
        "pressed once, with a crisp click followed by a very short, soft ceramic release."
    ),
    "magic_arcane_crystal_charge_release_impact_v1": (
        "TrackType: SFX, A crystalline magic spell charges with a rising shimmer, releases "
        "in one burst, strikes a target once, and fades away."
    ),
}
EXPECTED_SEEDS = {
    "ui_select_porcelain_v1": 1236338336,
    "magic_arcane_crystal_charge_release_impact_v1": 663869671,
}
EXPECTED_DURATIONS = {
    "ui_select_porcelain_v1": 0.22,
    "magic_arcane_crystal_charge_release_impact_v1": 2.4,
}


def load_a1_runner():
    spec = importlib.util.spec_from_file_location("timbre_prompt_ablation_base", A1_RUNNER)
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
        return 2
    if key == "contract" and isinstance(value, str):
        return value.replace("round_a1", "prompt_ablation")
    return value


def filtered_strict_json(path: Path) -> dict[str, Any]:
    value = ORIGINAL_STRICT_JSON(path)
    if path.resolve() != PROJECTION.resolve():
        return value
    filtered = deepcopy(value)
    filtered["providers"] = [
        provider for provider in filtered["providers"] if provider["providerId"] == MEDIUM_PROVIDER
    ]
    prompts = []
    for prompt in filtered["compiledPrompts"]:
        if (
            prompt["providerId"] == MEDIUM_PROVIDER
            and prompt["benchmarkId"] in BENCHMARK_IDS
        ):
            updated = deepcopy(prompt)
            updated["prompt"] = NATURAL_PROMPTS[prompt["benchmarkId"]]
            updated["promptUtf8Sha256"] = A1.sha256_bytes(updated["prompt"].encode("utf-8"))
            prompts.append(updated)
    filtered["compiledPrompts"] = prompts
    filtered["seedMappings"] = [
        seed
        for seed in filtered["seedMappings"]
        if seed["providerId"] == MEDIUM_PROVIDER
        and seed["benchmarkId"] in BENCHMARK_IDS
        and seed["round"] == "B"
        and seed["trialIndex"] == 3
    ]
    if (
        len(filtered["providers"]) != 1
        or len(filtered["compiledPrompts"]) != 2
        or len(filtered["seedMappings"]) != 2
    ):
        raise RuntimeError("Batch87 prompt-ablation projection denominator mismatch")
    return filtered


def prompt_ablation_raw_json(value: Any) -> bytes:
    return ORIGINAL_RAW_JSON(transform_metadata(value))


def prompt_ablation_sha256_file(path: Path) -> str:
    if path.resolve() == A1_RUNNER.resolve():
        return ORIGINAL_SHA256_FILE(Path(__file__).resolve())
    return ORIGINAL_SHA256_FILE(path)


def build_prompt_ablation_slots(
    projection: dict[str, Any], suite: dict[str, Any]
) -> list[dict[str, Any]]:
    provider = projection["providers"][0]
    prompts = {item["benchmarkId"]: item for item in projection["compiledPrompts"]}
    seeds = {item["benchmarkId"]: item for item in projection["seedMappings"]}
    benchmarks = {item["benchmarkId"]: item for item in suite["items"]}
    slots = []
    for benchmark_id in BENCHMARK_IDS:
        prompt = prompts[benchmark_id]
        seed = seeds[benchmark_id]
        if prompt["durationSeconds"] != EXPECTED_DURATIONS[benchmark_id]:
            raise RuntimeError(f"duration drift for {benchmark_id}")
        if seed["seed"] != EXPECTED_SEEDS[benchmark_id]:
            raise RuntimeError(f"seed drift for {benchmark_id}")
        task = benchmarks[benchmark_id]["taskId"]
        slots.append(
            {
                "slotId": f"slot_prompt_ablation_natural_{task}",
                "attemptId": f"attempt_prompt_ablation_natural_{task}",
                "outputDirectoryId": f"output_prompt_ablation_natural_{task}",
                "provider": provider,
                "benchmark": benchmarks[benchmark_id],
                "prompt": prompt,
                "seed": seed["seed"],
                "trialIndex": 3,
            }
        )
    if len(slots) != 2 or len({item["slotId"] for item in slots}) != 2:
        raise RuntimeError("Batch87 denominator must be exactly two unique slots")
    return slots


def main() -> int:
    arguments = parse_args()
    A1.ROUND_ID = "round_b"
    A1.TRIAL_INDEX = 3
    A1.BENCHMARK_RUN_ID = "model_generated_sfx_prompt_ablation_batch87_v1"
    A1.strict_json = filtered_strict_json
    A1.raw_json = prompt_ablation_raw_json
    A1.sha256_file = prompt_ablation_sha256_file
    A1.build_slots = build_prompt_ablation_slots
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
            manifest.get("contract")
            == "timbre_model_generated_sfx_prompt_ablation_execution_manifest_v1"
            and manifest.get("expectedSlotCount") == 2
            and manifest.get("observedSlotCount") == 2
            and manifest.get("technicalCompleteCount") == 2
            and manifest.get("failedNonRetryableCount") == 0
        ):
            return 0
    return exit_code


if __name__ == "__main__":
    raise SystemExit(main())
