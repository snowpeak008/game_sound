from __future__ import annotations

import argparse
from datetime import datetime, timezone
import importlib.util
import json
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
DEFAULT_PARTIAL = ROOT / "outputs/sfx-batch86/round-b-sa3-medium-v1"
DEFAULT_CONTINUATION = ROOT / "outputs/sfx-batch86/round-b-sa3-medium-continuation-v1"
DEFAULT_OUTPUT = ROOT / "outputs/sfx-batch86/round-b-combined-execution-v1"


def load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot import {path}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ROUND_B = load_module("batch86_round_b_finalize", ROOT / "tools/sfx/run_model_generated_sfx_round_b.py")
A1 = ROUND_B.A1


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--partial-root", type=Path, default=DEFAULT_PARTIAL)
    parser.add_argument("--continuation-root", type=Path, default=DEFAULT_CONTINUATION)
    parser.add_argument("--output-root", type=Path, default=DEFAULT_OUTPUT)
    return parser.parse_args()


def now_utc() -> str:
    return datetime.now(timezone.utc).isoformat(timespec="milliseconds").replace("+00:00", "Z")


def relative_or_absolute(path: Path) -> str:
    try:
        return path.relative_to(ROOT).as_posix()
    except ValueError:
        return path.as_posix()


def completed_row(slot: dict[str, Any], position: int, root: Path, directory: Path) -> dict[str, Any]:
    request_path = directory / "request.json"
    result_path = directory / "result.json"
    success_path = directory / "attempt.succeeded.json"
    request = A1.strict_json(request_path)
    result = A1.strict_json(result_path)
    succeeded = A1.strict_json(success_path)
    stages = {stage["stage"]: stage for stage in result["stages"]}
    final_path = directory / "delivery-final.wav"
    native_path = directory / "model-native-44100.wav"
    if (
        request["slotId"] != slot["slotId"]
        or request["attemptId"] != slot["attemptId"]
        or request["parameters"]["seed"] != slot["seed"]
        or request["denominatorPosition"]["trialIndex"] != slot["trialIndex"]
        or result["attemptId"] != slot["attemptId"]
        or result["seed"] != slot["seed"]
        or succeeded["state"] != "succeeded"
        or A1.sha256_file(final_path) != stages["delivery_final"]["sha256"]
        or A1.sha256_file(native_path) != stages["model_native_raw"]["sha256"]
    ):
        raise ValueError(f"completed Round B slot rebound: {slot['slotId']}")
    return {
        "position": position,
        "slotId": slot["slotId"],
        "attemptId": slot["attemptId"],
        "providerId": slot["provider"]["providerId"],
        "scopeId": slot["benchmark"]["domainId"],
        "benchmarkId": slot["benchmark"]["benchmarkId"],
        "taskId": slot["benchmark"]["taskId"],
        "trialIndex": slot["trialIndex"],
        "seed": slot["seed"],
        "status": "technical_complete",
        "sourceRoot": relative_or_absolute(root),
        "sourceSlotDirectory": directory.relative_to(root).as_posix(),
        "requestRawSha256": A1.sha256_file(request_path),
        "resultRawSha256": A1.sha256_file(result_path),
        "modelNativeRawSha256": stages["model_native_raw"]["sha256"],
        "deliveryInputSha256": stages["delivery_input_48000"]["sha256"],
        "deliveryFinalSha256": stages["delivery_final"]["sha256"],
    }


def failed_row(slot: dict[str, Any], position: int, root: Path, directory: Path) -> dict[str, Any]:
    request_path = directory / "request.json"
    failed_path = directory / "attempt.failed-nonretryable.json"
    error_path = directory / "error.json"
    request = A1.strict_json(request_path)
    failed = A1.strict_json(failed_path)
    error = A1.strict_json(error_path)
    if (
        request["slotId"] != slot["slotId"]
        or request["parameters"]["seed"] != slot["seed"]
        or failed["state"] != "failed_non_retryable"
        or failed["inferenceStartedDurable"] is not True
        or failed["failure"]["retryable"] is not False
        or error["retryAllowed"] is not False
    ):
        raise ValueError(f"failed Round B slot rebound: {slot['slotId']}")
    return {
        "position": position,
        "slotId": slot["slotId"],
        "attemptId": slot["attemptId"],
        "providerId": slot["provider"]["providerId"],
        "scopeId": slot["benchmark"]["domainId"],
        "benchmarkId": slot["benchmark"]["benchmarkId"],
        "taskId": slot["benchmark"]["taskId"],
        "trialIndex": slot["trialIndex"],
        "seed": slot["seed"],
        "status": "failed_non_retryable",
        "failureClass": "infrastructure_storage_exhaustion",
        "humanHighQualityPass": False,
        "sourceRoot": relative_or_absolute(root),
        "sourceSlotDirectory": directory.relative_to(root).as_posix(),
        "requestRawSha256": A1.sha256_file(request_path),
        "failedLedgerRawSha256": A1.sha256_file(failed_path),
        "errorRawSha256": A1.sha256_file(error_path),
        "retryAllowed": False,
    }


def main() -> int:
    arguments = parse_args()
    partial = arguments.partial_root.resolve()
    continuation = arguments.continuation_root.resolve()
    output = arguments.output_root.resolve()
    if output.exists():
        raise FileExistsError(f"combined Round B closure is write-once: {output}")
    projection = ROUND_B.filtered_strict_json(A1.PROJECTION_PATH)
    suite = A1.strict_json(A1.SUITE_PATH)
    slots = ROUND_B.build_round_b_slots(projection, suite)
    continuation_manifest_path = continuation / "execution-manifest.json"
    continuation_manifest = A1.strict_json(continuation_manifest_path)
    if (
        continuation_manifest["expectedSlotCount"] != 19
        or continuation_manifest["technicalCompleteCount"] != 19
        or continuation_manifest["failedNonRetryableCount"] != 0
    ):
        raise ValueError("Round B continuation denominator is not 19/19")
    continuation_by_id = {row["slotId"]: row for row in continuation_manifest["slots"]}
    rows = []
    for position, slot in enumerate(slots, 1):
        if position <= 4:
            directory = partial / "slots" / f"{position:02d}_{slot['slotId']}"
            rows.append(completed_row(slot, position, partial, directory))
        elif position == 5:
            directory = partial / "slots" / f"{position:02d}_{slot['slotId']}"
            rows.append(failed_row(slot, position, partial, directory))
        else:
            source = continuation_by_id.get(slot["slotId"])
            if source is None or source["status"] != "technical_complete":
                raise ValueError(f"missing continuation slot: {slot['slotId']}")
            directory = continuation / source["slotDirectory"]
            rows.append(completed_row(slot, position, continuation, directory))
    if len(rows) != 24 or sum(row["status"] == "technical_complete" for row in rows) != 23:
        raise ValueError("combined Round B denominator is not 23 complete + 1 failed")
    receipt_path = partial / "slots/06_slot_round_b_medium_dismiss_t5/pre-inference-continuation-receipt.json"
    value = {
        "contract": "timbre_model_generated_sfx_round_b_combined_execution_v1",
        "executionId": "model_generated_sfx_round_b_batch86_combined_v1",
        "completedAtUtc": now_utc(),
        "expectedSlotCount": 24,
        "observedSlotCount": 24,
        "technicalCompleteCount": 23,
        "failedNonRetryableCount": 1,
        "hiddenRetryObserved": False,
        "partialRunPlanRawSha256": A1.sha256_file(partial / "run-plan.json"),
        "continuationManifestRawSha256": A1.sha256_file(continuation_manifest_path),
        "preInferenceContinuationReceiptRawSha256": A1.sha256_file(receipt_path),
        "slots": rows,
        "semanticAndQualityNotMachineProven": True,
        "trainingAuthorized": False,
        "qualificationGranted": False,
        "productionReachable": False,
    }
    output.mkdir(parents=True, exist_ok=False)
    raw = A1.raw_json(value)
    A1.durable_write_once(output / "execution-manifest.json", raw)
    print(
        json.dumps(
            {
                "executionManifest": str(output / "execution-manifest.json"),
                "rawSha256": A1.sha256_file(output / "execution-manifest.json"),
                "technicalCompleteCount": 23,
                "failedNonRetryableCount": 1,
            },
            ensure_ascii=False,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
