from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import secrets
import shutil
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
DEFAULT_RUN = ROOT / "outputs/sfx-batch86/round-b-combined-execution-v1"
DEFAULT_REVIEW = ROOT / "outputs/sfx-batch86/round-b-manual-replay-review-v1"
SUITE_PATH = (
    ROOT
    / "schemas/sfx/qualification/model-generated-sfx-round-ab-benchmark-suite.v1.json"
)
PAGE_TEMPLATE = (
    ROOT / "tools/sfx/model_generated_sfx_round_a1_manual_replay_review.html"
)
ROUND_A2_ADJUDICATION = (
    ROOT
    / "outputs/sfx-batch85/round-a2-manual-replay-review-v1/control/post-review-adjudication.json"
)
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
PROTOCOL = {
    "protocolId": "manual_single_play_replay_unbounded_v1",
    "minimumCompletedPlayCount": 1,
    "manualReplayAllowed": True,
    "scheduledRepeatRequirement": False,
    "digitalGain": 1,
}


def load_helpers():
    path = ROOT / "tools/sfx/build_model_generated_sfx_round_a1_review.py"
    spec = importlib.util.spec_from_file_location("batch86_review_helpers", path)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot import review helpers")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


HELPERS = load_helpers()


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run-root", type=Path, default=DEFAULT_RUN)
    parser.add_argument("--review-root", type=Path, default=DEFAULT_REVIEW)
    return parser.parse_args()


def nonce_rank(nonce: str, slot_id: str) -> str:
    return hashlib.sha256(f"{nonce}\0{slot_id}".encode("utf-8")).hexdigest()


def source_slot(row: dict[str, Any]) -> Path:
    return Path(row["sourceRoot"]) / row["sourceSlotDirectory"]


def build_scope(
    scope: str,
    label: str,
    review_root: Path,
    manifest_path: Path,
    manifest: dict[str, Any],
    suite: dict[str, Any],
) -> dict[str, Any]:
    denominator_rows = [row for row in manifest["slots"] if row["scopeId"] == scope]
    complete_rows = [row for row in denominator_rows if row["status"] == "technical_complete"]
    failed_rows = [row for row in denominator_rows if row["status"] == "failed_non_retryable"]
    benchmarks = {
        item["taskId"]: item for item in suite["items"] if item["domainId"] == scope
    }
    expected_complete = 11 if label == "ui" else 12
    expected_failed = 1 if label == "ui" else 0
    if (
        len(denominator_rows) != 12
        or len(complete_rows) != expected_complete
        or len(failed_rows) != expected_failed
        or len(benchmarks) != 4
    ):
        raise RuntimeError(f"{scope} Round B denominator mismatch")
    if any(row["providerId"] != "sa3_medium_post_trained" for row in denominator_rows):
        raise RuntimeError(f"{scope} contains an unauthorized provider")

    session_id = f"review_round_b_{label}_batch86_manual_replay_v1"
    nonce = secrets.token_urlsafe(32)
    benchmark_manifest_sha = HELPERS.sha256_file(manifest_path)
    ordered_rows: list[dict[str, Any]] = []
    for task_id in sorted(benchmarks, key=lambda task: benchmarks[task]["order"]):
        task_rows = [row for row in complete_rows if row["taskId"] == task_id]
        task_rows.sort(key=lambda row: nonce_rank(nonce, row["slotId"]))
        ordered_rows.extend(task_rows)

    public_items: list[dict[str, Any]] = []
    sealed_items: list[dict[str, Any]] = []
    balance_entries: list[dict[str, Any]] = []
    public_audio = review_root / f"public/{label}/audio"
    for order, row in enumerate(ordered_rows, 1):
        benchmark = benchmarks[row["taskId"]]
        slot_root = source_slot(row)
        result_path = slot_root / "result.json"
        request_path = slot_root / "request.json"
        result = HELPERS.strict_json(result_path)
        request = HELPERS.strict_json(request_path)
        if HELPERS.sha256_file(result_path) != row["resultRawSha256"]:
            raise RuntimeError(f"result rebound: {row['slotId']}")
        if HELPERS.sha256_file(request_path) != row["requestRawSha256"]:
            raise RuntimeError(f"request rebound: {row['slotId']}")
        if request["benchmarkId"] != benchmark["benchmarkId"]:
            raise RuntimeError(f"benchmark rebound: {row['slotId']}")
        if result["seed"] != row["seed"]:
            raise RuntimeError(f"seed rebound: {row['slotId']}")
        stages = {stage["stage"]: stage for stage in result["stages"]}
        final_path = slot_root / "delivery-final.wav"
        native_path = slot_root / "model-native-44100.wav"
        if (
            HELPERS.sha256_file(final_path) != row["deliveryFinalSha256"]
            or row["deliveryFinalSha256"] != stages["delivery_final"]["sha256"]
        ):
            raise RuntimeError(f"final WAV rebound: {row['slotId']}")
        if (
            HELPERS.sha256_file(native_path) != row["modelNativeRawSha256"]
            or row["modelNativeRawSha256"] != stages["model_native_raw"]["sha256"]
        ):
            raise RuntimeError(f"native WAV rebound: {row['slotId']}")

        blind_id = f"blind_{label}_{order:02d}"
        served_path = public_audio / f"{blind_id}.wav"
        served_path.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(final_path, served_path)
        if HELPERS.sha256_file(served_path) != row["deliveryFinalSha256"]:
            raise RuntimeError(f"served WAV rebound: {blind_id}")

        public_items.append(
            {
                "order": order,
                "blindItemId": blind_id,
                "benchmarkId": benchmark["benchmarkId"],
                "taskId": benchmark["taskId"],
                "targetMaterialIds": benchmark["soundDesignSpec"]["materialIds"],
                "successCriteria": benchmark["soundDesignSpec"]["successCriteria"],
                "servedWavSha256": row["deliveryFinalSha256"],
                "auditionArtifactStage": "delivery_final",
                "audioDurationMs": result["durationMs"],
                "playbackProtocol": PROTOCOL,
            }
        )
        model_identity_sha = HELPERS.sha256_bytes(
            HELPERS.canonical_bytes(result["modelIdentity"])
        )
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
                "promptSha256": HELPERS.sha256_bytes(
                    request["parameters"]["prompt"].encode("utf-8")
                ),
                "seed": result["seed"],
                "machineReceiptSha256": row["resultRawSha256"],
                "rawWavSha256": row["modelNativeRawSha256"],
                "finalWavSha256": row["deliveryFinalSha256"],
                "denominatorPositionSha256": HELPERS.sha256_bytes(
                    HELPERS.canonical_bytes(result["denominatorPosition"])
                ),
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

    balance = {
        "contract": "timbre_model_generated_sfx_round_b_balance_plan_v1",
        "reviewSessionId": session_id,
        "algorithmId": "task_order_nonce_trial_order_v1",
        "entries": balance_entries,
    }
    balance_sha = HELPERS.sha256_bytes(HELPERS.canonical_bytes(balance))
    public = {
        "contract": "timbre_model_generated_sfx_review_public_envelope_v3",
        "reviewSessionId": session_id,
        "benchmarkManifestSha256": benchmark_manifest_sha,
        "scopeId": scope,
        "publicEnvelopeId": f"public_round_b_{label}_batch86_manual_replay_v1",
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
        "sealedControlId": f"sealed_round_b_{label}_batch86_manual_replay_v1",
        "balancePlan": {
            "algorithmId": "task_order_nonce_trial_order_v1",
            "planSha256": balance_sha,
            "fixedBeforeReview": True,
        },
        "fixedDenominator": {
            "roundId": "round_b",
            "expectedSlotCount": 12,
            "slotIds": [row["slotId"] for row in denominator_rows],
        },
        "items": sealed_items,
        "pairs": [],
        "containsHumanFields": False,
        "containsOuterPackageBinding": False,
        "authority": CONTROL_AUTHORITY,
    }
    HELPERS.validate_schema("model-generated-sfx-review-public-envelope.v3.schema.json", public)
    HELPERS.validate_schema("model-generated-sfx-review-sealed-control.v1.schema.json", sealed)
    sealed_raw = HELPERS.pretty_bytes(sealed)
    outer = {
        "contract": "timbre_model_generated_sfx_review_outer_package_v1",
        "outerPackageId": f"outer_round_b_{label}_batch86_manual_replay_v1",
        "reviewSessionId": session_id,
        "benchmarkManifestSha256": benchmark_manifest_sha,
        "publicEnvelopeCanonicalSha256": HELPERS.sha256_bytes(HELPERS.canonical_bytes(public)),
        "sealedControlCanonicalSha256": HELPERS.sha256_bytes(HELPERS.canonical_bytes(sealed)),
        "sealedControlRawCommitmentSha256": HELPERS.sha256_bytes(sealed_raw),
        "reviewSessionNonceSha256": HELPERS.sha256_bytes(nonce.encode("utf-8")),
        "itemCount": len(public_items),
        "pairCount": 0,
        "productionReachable": False,
        "productionReady": False,
    }
    HELPERS.validate_schema("model-generated-sfx-review-outer-package.v1.schema.json", outer)

    public_dir = review_root / f"public/{label}"
    control_dir = review_root / f"control/{label}"
    public_sha = HELPERS.write_json_once(public_dir / "public-listener-envelope.json", public)
    outer_sha = HELPERS.write_json_once(public_dir / "outer-review-package.json", outer)
    sealed_sha = HELPERS.write_once(control_dir / "sealed-pre-review-control.json", sealed_raw)
    balance_raw_sha = HELPERS.write_json_once(control_dir / "balance-plan.json", balance)
    nonce_raw_sha = HELPERS.write_once(
        control_dir / "review-session-nonce.txt", nonce.encode("utf-8")
    )
    return {
        "scopeId": scope,
        "scopeLabel": label,
        "reviewSessionId": session_id,
        "publicEnvelopeRawSha256": public_sha,
        "publicEnvelopeCanonicalSha256": outer["publicEnvelopeCanonicalSha256"],
        "outerPackageRawSha256": outer_sha,
        "outerPackageCanonicalSha256": HELPERS.sha256_bytes(HELPERS.canonical_bytes(outer)),
        "sealedControlRawSha256": sealed_sha,
        "balancePlanRawSha256": balance_raw_sha,
        "reviewSessionNonceRawSha256": nonce_raw_sha,
        "reviewItemCount": len(public_items),
        "fixedRoundSlotCount": 12,
        "failedNonRetryableSlotIds": [row["slotId"] for row in failed_rows],
        "minimumCompletedPlayCount": 1,
        "manualReplayAllowed": True,
        "scheduledRepeatRequirement": False,
    }


def main() -> int:
    arguments = parse_args()
    run_root = arguments.run_root.resolve()
    review_root = arguments.review_root.resolve()
    if review_root.exists():
        raise FileExistsError(f"Round B review package is write-once: {review_root}")
    manifest_path = run_root / "execution-manifest.json"
    manifest = HELPERS.strict_json(manifest_path)
    suite = HELPERS.strict_json(SUITE_PATH)
    adjudication = HELPERS.strict_json(ROUND_A2_ADJUDICATION)
    if (
        manifest["expectedSlotCount"] != 24
        or manifest["observedSlotCount"] != 24
        or manifest["technicalCompleteCount"] != 23
        or manifest["failedNonRetryableCount"] != 1
        or len(manifest["slots"]) != 24
    ):
        raise RuntimeError("Round B combined denominator is not 23 complete plus one fixed failure")
    expected_scopes = {
        ("sa3_medium_post_trained", "ui_system_interaction"),
        ("sa3_medium_post_trained", "game_magic_skill"),
    }
    authorized_scopes = {
        (row["providerId"], row["scopeId"])
        for row in adjudication["roundBProviderScopes"]
    }
    if authorized_scopes != expected_scopes:
        raise RuntimeError("A2 adjudication does not authorize the frozen Round B projection")

    review_root.mkdir(parents=True, exist_ok=False)
    page_sha = HELPERS.write_once(review_root / "public/review.html", PAGE_TEMPLATE.read_bytes())
    scopes = [
        build_scope(
            "ui_system_interaction", "ui", review_root, manifest_path, manifest, suite
        ),
        build_scope(
            "game_magic_skill", "magic", review_root, manifest_path, manifest, suite
        ),
    ]
    delivery = {
        "contract": "timbre_model_generated_sfx_round_b_manual_replay_blind_delivery_v1",
        "packageId": "model_generated_sfx_round_b_manual_replay_blind_delivery_batch86_v1",
        "roundA2PostReviewAdjudicationRawSha256": HELPERS.sha256_file(
            ROUND_A2_ADJUDICATION
        ),
        "executionManifestRawSha256": HELPERS.sha256_file(manifest_path),
        "benchmarkSuiteRawSha256": HELPERS.sha256_file(SUITE_PATH),
        "reviewPageRawSha256": page_sha,
        "fixedRoundDenominator": {
            "expectedSlotCount": 24,
            "technicalCompleteCount": 23,
            "failedNonRetryableCount": 1,
            "failedNonRetryableSlotIds": [
                "slot_round_b_medium_dismiss_t4"
            ],
        },
        "scopes": scopes,
        "humanReviewComplete": False,
        "minimumCompletedPlayCount": 1,
        "manualReplayAllowed": True,
        "scheduledRepeatRequirement": False,
        "semanticAndQualityNotMachineProven": True,
        "trainingAuthorized": False,
        "qualificationGranted": False,
        "productionReachable": False,
    }
    delivery_sha = HELPERS.write_json_once(
        review_root / "control/delivery-manifest.json", delivery
    )
    print(
        json.dumps(
            {
                "reviewRoot": str(review_root),
                "deliveryManifestRawSha256": delivery_sha,
                "fixedRoundSlotCount": 24,
                "reviewItemCount": 23,
                "scopes": [
                    {"scope": item["scopeLabel"], "items": item["reviewItemCount"]}
                    for item in scopes
                ],
                "minimumCompletedPlayCount": 1,
                "manualReplayAllowed": True,
                "scheduledRepeatRequirement": False,
            },
            ensure_ascii=False,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
