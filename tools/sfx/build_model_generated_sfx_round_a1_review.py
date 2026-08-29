from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import secrets
import shutil
from typing import Any

from jsonschema import Draft202012Validator


ROOT = Path(__file__).resolve().parents[2]
DEFAULT_RUN = ROOT / "outputs/sfx-batch84/round-a1-sa3-existing-v1"
DEFAULT_REVIEW = ROOT / "outputs/sfx-batch84/round-a1-blind-review-v1"
SUITE_PATH = ROOT / "schemas/sfx/qualification/model-generated-sfx-round-ab-benchmark-suite.v1.json"
PAGE_TEMPLATE = ROOT / "tools/sfx/model_generated_sfx_round_a1_review.html"
AUTHORITY = {
    "generationAuthorized": False,
    "trainingAuthorized": False,
    "qualificationGranted": False,
    "productionReachable": False,
    "productionReady": False,
}
CONTROL_AUTHORITY = {
    "qualificationGranted": False,
    "productionReachable": False,
    "productionReady": False,
}


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run-root", type=Path, default=DEFAULT_RUN)
    parser.add_argument("--review-root", type=Path, default=DEFAULT_REVIEW)
    return parser.parse_args()


def reject_pairs(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
    value: dict[str, Any] = {}
    for key, item in pairs:
        if key in value:
            raise ValueError(f"duplicate JSON key: {key}")
        value[key] = item
    return value


def strict_json(path: Path) -> dict[str, Any]:
    text = path.read_bytes().decode("utf-8", errors="strict")
    if text.startswith("\ufeff"):
        raise ValueError(f"UTF-8 BOM forbidden: {path}")
    return json.loads(
        text,
        object_pairs_hook=reject_pairs,
        parse_constant=lambda token: (_ for _ in ()).throw(
            ValueError(f"non-finite JSON value: {token}")
        ),
    )


def canonical_bytes(value: Any) -> bytes:
    return json.dumps(
        value,
        ensure_ascii=False,
        sort_keys=True,
        separators=(",", ":"),
        allow_nan=False,
    ).encode("utf-8")


def pretty_bytes(value: Any) -> bytes:
    return (
        json.dumps(value, ensure_ascii=False, indent=2, sort_keys=True, allow_nan=False)
        + "\n"
    ).encode("utf-8")


def sha256_bytes(raw: bytes) -> str:
    return hashlib.sha256(raw).hexdigest()


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(4 * 1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def write_once(path: Path, raw: bytes) -> str:
    path.parent.mkdir(parents=True, exist_ok=True)
    flags = os.O_CREAT | os.O_EXCL | os.O_WRONLY | getattr(os, "O_BINARY", 0)
    descriptor = os.open(path, flags, 0o600)
    try:
        offset = 0
        while offset < len(raw):
            offset += os.write(descriptor, raw[offset:])
        os.fsync(descriptor)
    finally:
        os.close(descriptor)
    if path.read_bytes() != raw:
        raise OSError(f"write readback mismatch: {path}")
    return sha256_bytes(raw)


def write_json_once(path: Path, value: Any) -> str:
    return write_once(path, pretty_bytes(value))


def validate_schema(name: str, value: Any) -> None:
    schema = strict_json(ROOT / "schemas/sfx" / name)
    Draft202012Validator.check_schema(schema)
    errors = sorted(Draft202012Validator(schema).iter_errors(value), key=lambda error: list(error.path))
    if errors:
        raise ValueError(
            f"{name} validation failed: "
            + "; ".join(f"{list(error.path)} {error.message}" for error in errors)
        )


def playback_protocol(scope: str, duration_ms: int) -> dict[str, Any]:
    if scope == "ui_system_interaction":
        repeat_count = 8
        formula = "max_duration_plus_200_700"
        interval = max(duration_ms + 200, 700)
    else:
        repeat_count = 3
        formula = "max_duration_plus_500_2500"
        interval = max(duration_ms + 500, 2500)
    return {
        "singlePlayCount": 1,
        "requiredRepeatCount": repeat_count,
        "repeatIntervalFormula": formula,
        "repeatIntervalMs": interval,
        "onsetToleranceMs": 25,
        "extraDiagnosticRoundsMax": 2,
        "digitalGain": 1,
    }


def build_scope(
    scope: str,
    scope_label: str,
    run_root: Path,
    review_root: Path,
    manifest: dict[str, Any],
    suite: dict[str, Any],
) -> dict[str, Any]:
    scope_rows = [row for row in manifest["slots"] if row["scopeId"] == scope]
    if len(scope_rows) != 8:
        raise RuntimeError(f"{scope} must contain exactly eight technical-complete rows")
    benchmark_rows = {
        item["benchmarkId"]: item for item in suite["items"] if item["domainId"] == scope
    }
    if len(benchmark_rows) != 4:
        raise RuntimeError(f"{scope} benchmark denominator is not four")

    nonce = secrets.token_urlsafe(32)
    session_id = f"review_a1_{scope_label}_batch84_v1"
    by_task: dict[str, list[dict[str, Any]]] = {}
    for row in scope_rows:
        by_task.setdefault(row["taskId"], []).append(row)
    ordered_rows: list[dict[str, Any]] = []
    for benchmark in sorted(benchmark_rows.values(), key=lambda item: item["order"]):
        candidates = by_task.get(benchmark["taskId"], [])
        if len(candidates) != 2:
            raise RuntimeError(f"{benchmark['taskId']} does not have two candidates")
        candidates.sort(
            key=lambda row: hashlib.sha256(
                f"{nonce}\n{benchmark['taskId']}\n{row['providerId']}".encode("utf-8")
            ).hexdigest()
        )
        ordered_rows.extend(candidates)

    public_items = []
    sealed_items = []
    balance_entries = []
    public_audio = review_root / "public" / scope_label / "audio"
    for order, row in enumerate(ordered_rows, 1):
        blind_id = f"blind_{scope_label}_{order:02d}"
        slot_root = run_root / row["slotDirectory"]
        result_path = slot_root / "result.json"
        request_path = slot_root / "request.json"
        result = strict_json(result_path)
        request = strict_json(request_path)
        if row["status"] != "technical_complete":
            raise RuntimeError(f"non-complete row entered review: {row['slotId']}")
        if sha256_file(result_path) != row["resultRawSha256"]:
            raise RuntimeError(f"result rebound: {row['slotId']}")
        benchmark = benchmark_rows[row["benchmarkId"]]
        if request["benchmarkId"] != benchmark["benchmarkId"]:
            raise RuntimeError(f"benchmark rebound: {row['slotId']}")
        stages = {stage["stage"]: stage for stage in result["stages"]}
        final_path = slot_root / "delivery-final.wav"
        native_path = slot_root / "model-native-44100.wav"
        if sha256_file(final_path) != stages["delivery_final"]["sha256"]:
            raise RuntimeError(f"final WAV rebound: {row['slotId']}")
        if sha256_file(native_path) != stages["model_native_raw"]["sha256"]:
            raise RuntimeError(f"native WAV rebound: {row['slotId']}")
        served_path = public_audio / f"{blind_id}.wav"
        served_path.parent.mkdir(parents=True, exist_ok=True)
        if served_path.exists():
            raise FileExistsError(served_path)
        shutil.copyfile(final_path, served_path)
        if sha256_file(served_path) != stages["delivery_final"]["sha256"]:
            raise RuntimeError(f"served copy rebound: {blind_id}")

        duration_ms = result["durationMs"]
        public_items.append(
            {
                "order": order,
                "blindItemId": blind_id,
                "benchmarkId": benchmark["benchmarkId"],
                "taskId": benchmark["taskId"],
                "targetMaterialIds": benchmark["soundDesignSpec"]["materialIds"],
                "successCriteria": benchmark["soundDesignSpec"]["successCriteria"],
                "servedWavSha256": stages["delivery_final"]["sha256"],
                "auditionArtifactStage": "delivery_final",
                "audioDurationMs": duration_ms,
                "playbackProtocol": playback_protocol(scope, duration_ms),
            }
        )
        model_identity_sha = sha256_bytes(canonical_bytes(result["modelIdentity"]))
        denominator_sha = sha256_bytes(canonical_bytes(result["denominatorPosition"]))
        sealed_items.append(
            {
                "blindItemId": blind_id,
                "slotId": row["slotId"],
                "attemptId": row["attemptId"],
                "resultSha256": row["resultRawSha256"],
                "modelIdentitySha256": model_identity_sha,
                "trainingParentSha256": None,
                "inferenceHostSha256": model_identity_sha,
                "adapterSha256": None,
                "runtimeSha256": result["runtimeClosureSha256"],
                "datasetSha256": None,
                "trainingRunSha256": None,
                "promptSha256": sha256_bytes(request["parameters"]["prompt"].encode("utf-8")),
                "seed": result["seed"],
                "machineReceiptSha256": row["resultRawSha256"],
                "rawWavSha256": stages["model_native_raw"]["sha256"],
                "finalWavSha256": stages["delivery_final"]["sha256"],
                "denominatorPositionSha256": denominator_sha,
            }
        )
        balance_entries.append(
            {
                "order": order,
                "blindItemId": blind_id,
                "slotId": row["slotId"],
                "taskId": row["taskId"],
            }
        )

    balance_plan = {
        "contract": "timbre_model_generated_sfx_round_a1_balance_plan_v1",
        "reviewSessionId": session_id,
        "algorithmId": "task_pair_nonce_sha256_order_v1",
        "entries": balance_entries,
    }
    balance_sha = sha256_bytes(canonical_bytes(balance_plan))
    benchmark_manifest_sha = sha256_file(run_root / "execution-manifest.json")
    public = {
        "contract": "timbre_model_generated_sfx_review_public_envelope_v1",
        "reviewSessionId": session_id,
        "benchmarkManifestSha256": benchmark_manifest_sha,
        "scopeId": scope,
        "publicEnvelopeId": f"public_a1_{scope_label}_batch84_v1",
        "orderPlanCommitmentSha256": balance_sha,
        "items": public_items,
        "pairs": [],
        "humanReviewComplete": False,
        "authority": AUTHORITY,
    }
    sealed = {
        "contract": "timbre_model_generated_sfx_review_sealed_control_v1",
        "reviewSessionId": session_id,
        "benchmarkManifestSha256": benchmark_manifest_sha,
        "sealedControlId": f"sealed_a1_{scope_label}_batch84_v1",
        "balancePlan": {
            "algorithmId": "task_pair_nonce_sha256_order_v1",
            "planSha256": balance_sha,
            "fixedBeforeReview": True,
        },
        "fixedDenominator": {
            "roundId": "a1",
            "expectedSlotCount": 8,
            "slotIds": [item["slotId"] for item in sealed_items],
        },
        "items": sealed_items,
        "pairs": [],
        "containsHumanFields": False,
        "containsOuterPackageBinding": False,
        "authority": CONTROL_AUTHORITY,
    }
    validate_schema("model-generated-sfx-review-public-envelope.v1.schema.json", public)
    validate_schema("model-generated-sfx-review-sealed-control.v1.schema.json", sealed)
    sealed_raw = pretty_bytes(sealed)
    outer = {
        "contract": "timbre_model_generated_sfx_review_outer_package_v1",
        "outerPackageId": f"outer_a1_{scope_label}_batch84_v1",
        "reviewSessionId": session_id,
        "benchmarkManifestSha256": benchmark_manifest_sha,
        "publicEnvelopeCanonicalSha256": sha256_bytes(canonical_bytes(public)),
        "sealedControlCanonicalSha256": sha256_bytes(canonical_bytes(sealed)),
        "sealedControlRawCommitmentSha256": sha256_bytes(sealed_raw),
        "reviewSessionNonceSha256": sha256_bytes(nonce.encode("utf-8")),
        "itemCount": 8,
        "pairCount": 0,
        "productionReachable": False,
        "productionReady": False,
    }
    validate_schema("model-generated-sfx-review-outer-package.v1.schema.json", outer)

    public_dir = review_root / "public" / scope_label
    control_dir = review_root / "control" / scope_label
    public_sha = write_json_once(public_dir / "public-listener-envelope.json", public)
    outer_sha = write_json_once(public_dir / "outer-review-package.json", outer)
    sealed_sha = write_once(control_dir / "sealed-pre-review-control.json", sealed_raw)
    balance_raw_sha = write_json_once(control_dir / "balance-plan.json", balance_plan)
    nonce_raw_sha = write_once(control_dir / "review-session-nonce.txt", nonce.encode("utf-8"))
    return {
        "scopeId": scope,
        "scopeLabel": scope_label,
        "reviewSessionId": session_id,
        "publicEnvelopeRawSha256": public_sha,
        "publicEnvelopeCanonicalSha256": outer["publicEnvelopeCanonicalSha256"],
        "outerPackageRawSha256": outer_sha,
        "outerPackageCanonicalSha256": sha256_bytes(canonical_bytes(outer)),
        "sealedControlRawSha256": sealed_sha,
        "balancePlanRawSha256": balance_raw_sha,
        "reviewSessionNonceRawSha256": nonce_raw_sha,
        "itemCount": 8,
        "responsePath": (control_dir / "human-response.json").relative_to(review_root).as_posix(),
    }


def main() -> int:
    arguments = parse_args()
    run_root = arguments.run_root.resolve()
    review_root = arguments.review_root.resolve()
    if review_root.exists():
        raise FileExistsError(f"review package is write-once: {review_root}")
    if not PAGE_TEMPLATE.is_file():
        raise FileNotFoundError(PAGE_TEMPLATE)
    manifest = strict_json(run_root / "execution-manifest.json")
    suite = strict_json(SUITE_PATH)
    if (
        manifest["technicalCompleteCount"] != 16
        or manifest["failedNonRetryableCount"] != 0
        or len(manifest["slots"]) != 16
    ):
        raise RuntimeError("Round A1 execution denominator is not 16/16 technical complete")
    review_root.mkdir(parents=True, exist_ok=False)
    page_raw = PAGE_TEMPLATE.read_bytes()
    page_sha = write_once(review_root / "public" / "review.html", page_raw)
    scopes = [
        build_scope("ui_system_interaction", "ui", run_root, review_root, manifest, suite),
        build_scope("game_magic_skill", "magic", run_root, review_root, manifest, suite),
    ]
    package = {
        "contract": "timbre_model_generated_sfx_round_a1_blind_delivery_v1",
        "packageId": "model_generated_sfx_round_a1_blind_delivery_batch84_v1",
        "executionManifestRawSha256": sha256_file(run_root / "execution-manifest.json"),
        "benchmarkSuiteRawSha256": sha256_file(SUITE_PATH),
        "reviewPageRawSha256": page_sha,
        "scopes": scopes,
        "humanReviewComplete": False,
        "semanticAndQualityNotMachineProven": True,
        "trainingAuthorized": False,
        "qualificationGranted": False,
        "productionReachable": False,
    }
    package_sha = write_json_once(review_root / "control" / "delivery-manifest.json", package)
    print(
        json.dumps(
            {
                "reviewRoot": str(review_root),
                "deliveryManifestRawSha256": package_sha,
                "scopes": [{"scope": item["scopeLabel"], "items": item["itemCount"]} for item in scopes],
            },
            ensure_ascii=False,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
