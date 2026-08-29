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
DEFAULT_RUN = ROOT / "outputs/sfx-batch85/round-a2-sa3-medium-v1"
DEFAULT_REVIEW = ROOT / "outputs/sfx-batch85/round-a2-manual-replay-review-v1"
SUITE_PATH = ROOT / "schemas/sfx/qualification/model-generated-sfx-round-ab-benchmark-suite.v1.json"
PAGE_TEMPLATE = ROOT / "tools/sfx/model_generated_sfx_round_a1_manual_replay_review.html"
A1_ADJUDICATION = (
    ROOT
    / "outputs/sfx-batch84/round-a1-manual-replay-review-v3/control/post-review-adjudication.json"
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
    spec = importlib.util.spec_from_file_location("batch85_review_helpers", path)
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


def build_scope(
    scope: str,
    label: str,
    run_root: Path,
    review_root: Path,
    manifest: dict[str, Any],
    suite: dict[str, Any],
) -> dict[str, Any]:
    rows = [row for row in manifest["slots"] if row["scopeId"] == scope]
    benchmarks = {
        item["taskId"]: item for item in suite["items"] if item["domainId"] == scope
    }
    if len(rows) != 4 or len(benchmarks) != 4:
        raise RuntimeError(f"{scope} A2 denominator is not four")
    if len({row["taskId"] for row in rows}) != 4:
        raise RuntimeError(f"{scope} A2 task denominator is not unique")
    ordered_rows = sorted(rows, key=lambda row: benchmarks[row["taskId"]]["order"])
    session_id = f"review_a2_{label}_batch85_manual_replay_v1"
    nonce = secrets.token_urlsafe(32)
    benchmark_manifest_sha = HELPERS.sha256_file(run_root / "execution-manifest.json")
    public_items: list[dict[str, Any]] = []
    sealed_items: list[dict[str, Any]] = []
    balance_entries: list[dict[str, Any]] = []
    public_audio = review_root / f"public/{label}/audio"

    for order, row in enumerate(ordered_rows, 1):
        if row["status"] != "technical_complete":
            raise RuntimeError(f"non-complete row entered A2 review: {row['slotId']}")
        if row["providerId"] != "sa3_medium_post_trained":
            raise RuntimeError(f"non-advancing provider entered A2 review: {row['slotId']}")
        benchmark = benchmarks[row["taskId"]]
        slot_root = run_root / row["slotDirectory"]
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
        if HELPERS.sha256_file(final_path) != stages["delivery_final"]["sha256"]:
            raise RuntimeError(f"final WAV rebound: {row['slotId']}")
        if HELPERS.sha256_file(native_path) != stages["model_native_raw"]["sha256"]:
            raise RuntimeError(f"native WAV rebound: {row['slotId']}")

        blind_id = f"blind_{label}_{order:02d}"
        served_path = public_audio / f"{blind_id}.wav"
        served_path.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(final_path, served_path)
        if HELPERS.sha256_file(served_path) != stages["delivery_final"]["sha256"]:
            raise RuntimeError(f"served WAV rebound: {blind_id}")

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
                "rawWavSha256": stages["model_native_raw"]["sha256"],
                "finalWavSha256": stages["delivery_final"]["sha256"],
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
        "contract": "timbre_model_generated_sfx_round_a2_balance_plan_v1",
        "reviewSessionId": session_id,
        "algorithmId": "benchmark_order_single_candidate_v1",
        "entries": balance_entries,
    }
    balance_sha = HELPERS.sha256_bytes(HELPERS.canonical_bytes(balance))
    public = {
        "contract": "timbre_model_generated_sfx_review_public_envelope_v3",
        "reviewSessionId": session_id,
        "benchmarkManifestSha256": benchmark_manifest_sha,
        "scopeId": scope,
        "publicEnvelopeId": f"public_a2_{label}_batch85_manual_replay_v1",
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
        "sealedControlId": f"sealed_a2_{label}_batch85_manual_replay_v1",
        "balancePlan": {
            "algorithmId": "benchmark_order_single_candidate_v1",
            "planSha256": balance_sha,
            "fixedBeforeReview": True,
        },
        "fixedDenominator": {
            "roundId": "a2",
            "expectedSlotCount": 4,
            "slotIds": [item["slotId"] for item in sealed_items],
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
        "outerPackageId": f"outer_a2_{label}_batch85_manual_replay_v1",
        "reviewSessionId": session_id,
        "benchmarkManifestSha256": benchmark_manifest_sha,
        "publicEnvelopeCanonicalSha256": HELPERS.sha256_bytes(
            HELPERS.canonical_bytes(public)
        ),
        "sealedControlCanonicalSha256": HELPERS.sha256_bytes(
            HELPERS.canonical_bytes(sealed)
        ),
        "sealedControlRawCommitmentSha256": HELPERS.sha256_bytes(sealed_raw),
        "reviewSessionNonceSha256": HELPERS.sha256_bytes(nonce.encode("utf-8")),
        "itemCount": 4,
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
        "outerPackageCanonicalSha256": HELPERS.sha256_bytes(
            HELPERS.canonical_bytes(outer)
        ),
        "sealedControlRawSha256": sealed_sha,
        "balancePlanRawSha256": balance_raw_sha,
        "reviewSessionNonceRawSha256": nonce_raw_sha,
        "itemCount": 4,
        "minimumCompletedPlayCount": 1,
        "manualReplayAllowed": True,
        "scheduledRepeatRequirement": False,
    }


def main() -> int:
    arguments = parse_args()
    run_root = arguments.run_root.resolve()
    review_root = arguments.review_root.resolve()
    if review_root.exists():
        raise FileExistsError(f"A2 review package is write-once: {review_root}")
    manifest = HELPERS.strict_json(run_root / "execution-manifest.json")
    suite = HELPERS.strict_json(SUITE_PATH)
    adjudication = HELPERS.strict_json(A1_ADJUDICATION)
    if (
        manifest["technicalCompleteCount"] != 8
        or manifest["failedNonRetryableCount"] != 0
        or len(manifest["slots"]) != 8
    ):
        raise RuntimeError("Round A2 execution denominator is not 8/8 technical complete")
    advancing = {
        (row["providerId"], row["scopeId"])
        for row in adjudication["a2ProviderScopes"]
    }
    expected = {
        ("sa3_medium_post_trained", "ui_system_interaction"),
        ("sa3_medium_post_trained", "game_magic_skill"),
    }
    if advancing != expected:
        raise RuntimeError("A1 adjudication does not authorize the frozen A2 projection")
    review_root.mkdir(parents=True, exist_ok=False)
    page_sha = HELPERS.write_once(
        review_root / "public/review.html", PAGE_TEMPLATE.read_bytes()
    )
    scopes = [
        build_scope("ui_system_interaction", "ui", run_root, review_root, manifest, suite),
        build_scope("game_magic_skill", "magic", run_root, review_root, manifest, suite),
    ]
    delivery = {
        "contract": "timbre_model_generated_sfx_round_a2_manual_replay_blind_delivery_v1",
        "packageId": "model_generated_sfx_round_a2_manual_replay_blind_delivery_batch85_v1",
        "a1PostReviewAdjudicationRawSha256": HELPERS.sha256_file(A1_ADJUDICATION),
        "executionManifestRawSha256": HELPERS.sha256_file(
            run_root / "execution-manifest.json"
        ),
        "benchmarkSuiteRawSha256": HELPERS.sha256_file(SUITE_PATH),
        "reviewPageRawSha256": page_sha,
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
                "scopes": [
                    {"scope": item["scopeLabel"], "items": item["itemCount"]}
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
