from __future__ import annotations

import argparse
import importlib.util
import json
from pathlib import Path
import sys
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
ROUND_B_RUNNER = ROOT / "tools/sfx/run_model_generated_sfx_round_b.py"
DEFAULT_PARTIAL = ROOT / "outputs/sfx-batch86/round-b-sa3-medium-v1"


def load_round_b():
    spec = importlib.util.spec_from_file_location("timbre_round_b_continuation_base", ROUND_B_RUNNER)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot import Round B execution base")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ROUND_B = load_round_b()
A1 = ROUND_B.A1
ORIGINAL_STRICT_JSON = ROUND_B.ORIGINAL_STRICT_JSON
ORIGINAL_RAW_JSON = ROUND_B.ORIGINAL_RAW_JSON
ORIGINAL_SHA256_FILE = ROUND_B.ORIGINAL_SHA256_FILE


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output-root", required=True, type=Path)
    parser.add_argument("--partial-root", type=Path, default=DEFAULT_PARTIAL)
    parser.add_argument("--medium-root", required=True, type=Path)
    return parser.parse_args()


def transform_metadata(value: Any, key: str | None = None) -> Any:
    if isinstance(value, list):
        return [transform_metadata(item) for item in value]
    if isinstance(value, dict):
        return {name: transform_metadata(item, name) for name, item in value.items()}
    if key == "expectedSlotCount" and value == 16:
        return 19
    if isinstance(value, str):
        return value.replace("round_a1", "round_b").replace("_a1_", "_round_b_")
    return value


def continuation_raw_json(value: Any) -> bytes:
    return ORIGINAL_RAW_JSON(transform_metadata(value))


def continuation_sha256_file(path: Path) -> str:
    if path.resolve() == (ROOT / "tools/sfx/run_model_generated_sfx_round_a1.py").resolve():
        return ORIGINAL_SHA256_FILE(Path(__file__).resolve())
    return ORIGINAL_SHA256_FILE(path)


def build_continuation_slots(projection: dict[str, Any], suite: dict[str, Any]) -> list[dict[str, Any]]:
    full = ROUND_B.build_round_b_slots(projection, suite)
    remaining = full[5:]
    if len(remaining) != 19 or remaining[0]["slotId"] != "slot_round_b_medium_dismiss_t5":
        raise RuntimeError("Round B continuation denominator mismatch")
    return remaining


def evidence_path(path: Path) -> str:
    try:
        return path.relative_to(ROOT).as_posix()
    except ValueError:
        return path.as_posix()


def verify_and_record_pre_inference_boundary(partial_root: Path, continuation_root: Path) -> None:
    slots_root = partial_root / "slots"
    expected_succeeded = [
        "01_slot_round_b_medium_select_t3",
        "02_slot_round_b_medium_select_t4",
        "03_slot_round_b_medium_select_t5",
        "04_slot_round_b_medium_dismiss_t3",
    ]
    for name in expected_succeeded:
        root = slots_root / name
        if not (root / "attempt.succeeded.json").is_file() or not (root / "result.json").is_file():
            raise RuntimeError(f"completed prefix drifted: {name}")
    failed = slots_root / "05_slot_round_b_medium_dismiss_t4"
    failed_value = ORIGINAL_STRICT_JSON(failed / "attempt.failed-nonretryable.json")
    if (
        failed_value["state"] != "failed_non_retryable"
        or failed_value["inferenceStartedDurable"] is not True
        or failed_value["failure"]["retryable"] is not False
    ):
        raise RuntimeError("failed slot is not durably non-retryable")
    pre = slots_root / "06_slot_round_b_medium_dismiss_t5"
    request_path = pre / "request.json"
    if not request_path.is_file() or request_path.stat().st_size != 0:
        raise RuntimeError("pre-inference interrupted request evidence drifted")
    forbidden = [
        pre / "attempt.prepared.json",
        pre / "inference-start-record.json",
        pre / "attempt.inference-started.json",
        pre / "attempt.failed-nonretryable.json",
        pre / "delivery-final.wav",
    ]
    if any(path.exists() for path in forbidden):
        raise RuntimeError("dismiss/t5 was not stopped before inference")
    receipt = {
        "contract": "timbre_model_generated_sfx_pre_inference_continuation_receipt_v1",
        "slotId": "slot_round_b_medium_dismiss_t5",
        "attemptId": "attempt_round_b_medium_dismiss_t5",
        "interruptedRequestPath": evidence_path(request_path),
        "interruptedRequestBytes": 0,
        "interruptedRequestRawSha256": ORIGINAL_SHA256_FILE(request_path),
        "failureCode": "storage_exhaustion_before_attempt_prepared",
        "inferenceStartedDurable": False,
        "audioBytesObserved": False,
        "continuationRoot": evidence_path(continuation_root),
        "sameFrozenSeedRequired": True,
        "retryAuthorized": True,
        "authority": {
            "trainingAuthorized": False,
            "qualificationGranted": False,
            "productionReachable": False,
        },
    }
    receipt_path = pre / "pre-inference-continuation-receipt.json"
    if receipt_path.exists():
        raise FileExistsError(f"continuation receipt already exists: {receipt_path}")
    A1.durable_write_once(receipt_path, ORIGINAL_RAW_JSON(receipt))


def main() -> int:
    arguments = parse_args()
    partial_root = arguments.partial_root.resolve()
    output_root = arguments.output_root.resolve()
    if output_root.exists():
        raise FileExistsError(f"Round B continuation output exists: {output_root}")
    adjudication = ORIGINAL_STRICT_JSON(ROUND_B.A2_ADJUDICATION)
    expected = [
        {"providerId": ROUND_B.MEDIUM_PROVIDER, "scopeId": "ui_system_interaction"},
        {"providerId": ROUND_B.MEDIUM_PROVIDER, "scopeId": "game_magic_skill"},
    ]
    if adjudication.get("roundBProviderScopes") != expected:
        raise RuntimeError("A2 adjudication does not authorize continuation")
    verify_and_record_pre_inference_boundary(partial_root, output_root)
    A1.ROUND_ID = "round_b"
    A1.TRIAL_INDEX = 3
    A1.BENCHMARK_RUN_ID = "model_generated_sfx_round_b_continuation_batch86_v1"
    A1.strict_json = ROUND_B.filtered_strict_json
    A1.raw_json = continuation_raw_json
    A1.sha256_file = continuation_sha256_file
    A1.build_slots = build_continuation_slots
    sys.argv = [
        str(ROUND_B_RUNNER),
        "--output-root",
        str(output_root),
        "--medium-root",
        str(arguments.medium_root),
        "--small-root",
        str(arguments.medium_root),
    ]
    exit_code = A1.main()
    manifest_path = output_root / "execution-manifest.json"
    if exit_code == 4 and manifest_path.is_file():
        manifest = ORIGINAL_STRICT_JSON(manifest_path)
        if (
            manifest.get("contract") == "timbre_model_generated_sfx_round_b_execution_manifest_v1"
            and manifest.get("expectedSlotCount") == 19
            and manifest.get("technicalCompleteCount") == 19
            and manifest.get("failedNonRetryableCount") == 0
        ):
            return 0
    return exit_code


if __name__ == "__main__":
    raise SystemExit(main())
