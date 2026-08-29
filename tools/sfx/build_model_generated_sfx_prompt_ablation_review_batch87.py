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
NATURAL_RUN = ROOT / "outputs/sfx-batch87/prompt-ablation-natural-v1"
CONTROL_MANIFEST = ROOT / "outputs/sfx-batch86/round-b-combined-execution-v1/execution-manifest.json"
DEFAULT_REVIEW = ROOT / "outputs/sfx-batch87/prompt-ablation-blind-review-v1"
SUITE_PATH = ROOT / "schemas/sfx/qualification/model-generated-sfx-round-ab-benchmark-suite.v1.json"
PAGE_TEMPLATE = ROOT / "tools/sfx/model_generated_sfx_round_a1_manual_replay_review.html"
TASKS = {
    "ui": ("ui_system_interaction", "select"),
    "magic": ("game_magic_skill", "charge_release_impact"),
}
PROTOCOL = {
    "protocolId": "manual_single_play_replay_unbounded_v1",
    "minimumCompletedPlayCount": 1,
    "manualReplayAllowed": True,
    "scheduledRepeatRequirement": False,
    "digitalGain": 1,
}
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


def load_helpers():
    path = ROOT / "tools/sfx/build_model_generated_sfx_round_a1_review.py"
    spec = importlib.util.spec_from_file_location("batch87_review_helpers", path)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot import review helpers")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


HELPERS = load_helpers()


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--natural-run", type=Path, default=NATURAL_RUN)
    parser.add_argument("--control-manifest", type=Path, default=CONTROL_MANIFEST)
    parser.add_argument("--review-root", type=Path, default=DEFAULT_REVIEW)
    return parser.parse_args()


def nonce_rank(nonce: str, slot_id: str) -> str:
    return hashlib.sha256(f"{nonce}\0{slot_id}".encode("utf-8")).hexdigest()


def source_candidate(
    variant_id: str,
    row: dict[str, Any],
    slot_root: Path,
) -> dict[str, Any]:
    request_path = slot_root / "request.json"
    result_path = slot_root / "result.json"
    final_path = slot_root / "delivery-final.wav"
    native_path = slot_root / "model-native-44100.wav"
    request = HELPERS.strict_json(request_path)
    result = HELPERS.strict_json(result_path)
    stages = {stage["stage"]: stage for stage in result["stages"]}
    expected = {
        request_path: row["requestRawSha256"],
        result_path: row["resultRawSha256"],
        final_path: row["deliveryFinalSha256"],
        native_path: row["modelNativeRawSha256"],
    }
    for path, expected_sha in expected.items():
        if HELPERS.sha256_file(path) != expected_sha:
            raise RuntimeError(f"{variant_id}/{row['slotId']} file rebound: {path.name}")
    if stages["delivery_final"]["sha256"] != row["deliveryFinalSha256"]:
        raise RuntimeError(f"{variant_id}/{row['slotId']} final stage rebound")
    if stages["model_native_raw"]["sha256"] != row["modelNativeRawSha256"]:
        raise RuntimeError(f"{variant_id}/{row['slotId']} native stage rebound")
    return {
        "variantId": variant_id,
        "row": row,
        "slotRoot": slot_root,
        "request": request,
        "result": result,
        "requestPath": request_path,
        "resultPath": result_path,
        "finalPath": final_path,
        "nativePath": native_path,
    }


def assert_prompt_only_pair(structured: dict[str, Any], natural: dict[str, Any]) -> None:
    left_request = structured["request"]
    right_request = natural["request"]
    if left_request["parameters"]["prompt"] == right_request["parameters"]["prompt"]:
        raise RuntimeError("prompt-ablation pair has identical prompts")
    for key in (
        "negative_prompt",
        "duration_seconds",
        "seed",
        "steps",
        "cfg_scale",
        "mastering_profile",
    ):
        if left_request["parameters"][key] != right_request["parameters"][key]:
            raise RuntimeError(f"prompt-ablation inference parameter drift: {key}")
    for key in ("providerId", "modelRevision", "modelSha256", "textEncoderSha256"):
        if left_request[key] != right_request[key]:
            raise RuntimeError(f"prompt-ablation model identity drift: {key}")
    if structured["result"]["modelIdentity"] != natural["result"]["modelIdentity"]:
        raise RuntimeError("prompt-ablation model identity rebound")
    if structured["result"]["sampler"] != natural["result"]["sampler"]:
        raise RuntimeError("prompt-ablation sampler drift")


def build_scope(
    label: str,
    scope: str,
    task_id: str,
    benchmark: dict[str, Any],
    candidates: list[dict[str, Any]],
    review_root: Path,
    source_closure_sha: str,
) -> dict[str, Any]:
    nonce = secrets.token_urlsafe(32)
    session_id = f"review_prompt_ablation_{label}_batch87_v1"
    ordered = sorted(candidates, key=lambda item: nonce_rank(nonce, item["row"]["slotId"]))
    public_items: list[dict[str, Any]] = []
    sealed_items: list[dict[str, Any]] = []
    balance_entries: list[dict[str, Any]] = []
    public_audio = review_root / f"public/{label}/audio"
    for order, candidate in enumerate(ordered, 1):
        row = candidate["row"]
        result = candidate["result"]
        request = candidate["request"]
        blind_id = f"blind_{label}_{order:02d}"
        served_path = public_audio / f"{blind_id}.wav"
        served_path.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(candidate["finalPath"], served_path)
        if HELPERS.sha256_file(served_path) != row["deliveryFinalSha256"]:
            raise RuntimeError(f"served WAV rebound: {blind_id}")
        public_items.append(
            {
                "order": order,
                "blindItemId": blind_id,
                "benchmarkId": benchmark["benchmarkId"],
                "taskId": task_id,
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
                "taskId": task_id,
            }
        )
    balance = {
        "contract": "timbre_model_generated_sfx_prompt_ablation_balance_plan_v1",
        "reviewSessionId": session_id,
        "algorithmId": "nonce_sha256_slot_order_v1",
        "entries": balance_entries,
    }
    balance_sha = HELPERS.sha256_bytes(HELPERS.canonical_bytes(balance))
    public = {
        "contract": "timbre_model_generated_sfx_review_public_envelope_v3",
        "reviewSessionId": session_id,
        "benchmarkManifestSha256": source_closure_sha,
        "scopeId": scope,
        "publicEnvelopeId": f"public_prompt_ablation_{label}_batch87_v1",
        "orderPlanCommitmentSha256": balance_sha,
        "items": public_items,
        "pairs": [],
        "humanReviewComplete": False,
        "authority": AUTHORITY,
    }
    sealed = {
        "contract": "timbre_model_generated_sfx_review_sealed_control_v1",
        "reviewSessionId": session_id,
        "benchmarkManifestSha256": source_closure_sha,
        "sealedControlId": f"sealed_prompt_ablation_{label}_batch87_v1",
        "balancePlan": {
            "algorithmId": "nonce_sha256_slot_order_v1",
            "planSha256": balance_sha,
            "fixedBeforeReview": True,
        },
        "fixedDenominator": {
            "roundId": "round_b",
            "expectedSlotCount": 2,
            "slotIds": [candidate["row"]["slotId"] for candidate in candidates],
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
        "outerPackageId": f"outer_prompt_ablation_{label}_batch87_v1",
        "reviewSessionId": session_id,
        "benchmarkManifestSha256": source_closure_sha,
        "publicEnvelopeCanonicalSha256": HELPERS.sha256_bytes(
            HELPERS.canonical_bytes(public)
        ),
        "sealedControlCanonicalSha256": HELPERS.sha256_bytes(
            HELPERS.canonical_bytes(sealed)
        ),
        "sealedControlRawCommitmentSha256": HELPERS.sha256_bytes(sealed_raw),
        "reviewSessionNonceSha256": HELPERS.sha256_bytes(nonce.encode("utf-8")),
        "itemCount": 2,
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
        "taskId": task_id,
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
        "reviewItemCount": 2,
        "minimumCompletedPlayCount": 1,
        "manualReplayAllowed": True,
        "scheduledRepeatRequirement": False,
    }


def main() -> int:
    arguments = parse_args()
    natural_root = arguments.natural_run.resolve()
    control_manifest_path = arguments.control_manifest.resolve()
    review_root = arguments.review_root.resolve()
    if review_root.exists():
        raise FileExistsError(f"Batch87 review package is write-once: {review_root}")
    natural_manifest_path = natural_root / "execution-manifest.json"
    natural_manifest = HELPERS.strict_json(natural_manifest_path)
    control_manifest = HELPERS.strict_json(control_manifest_path)
    suite = HELPERS.strict_json(SUITE_PATH)
    if (
        natural_manifest["observedSlotCount"] != 2
        or natural_manifest["technicalCompleteCount"] != 2
        or natural_manifest["failedNonRetryableCount"] != 0
        or len(natural_manifest["slots"]) != 2
    ):
        raise RuntimeError("Batch87 natural denominator is not exactly two successful slots")
    benchmark_by_task = {item["taskId"]: item for item in suite["items"]}
    natural_rows = {row["taskId"]: row for row in natural_manifest["slots"]}
    control_rows = {
        row["taskId"]: row
        for row in control_manifest["slots"]
        if row["slotId"]
        in {
            "slot_round_b_medium_select_t3",
            "slot_round_b_medium_charge_release_impact_t3",
        }
    }
    candidate_pairs: dict[str, list[dict[str, Any]]] = {}
    closure_tasks = []
    for label, (scope, task_id) in TASKS.items():
        natural_row = natural_rows[task_id]
        control_row = control_rows[task_id]
        structured = source_candidate(
            "structured",
            control_row,
            Path(control_row["sourceRoot"]) / control_row["sourceSlotDirectory"],
        )
        natural = source_candidate(
            "natural",
            natural_row,
            natural_root / natural_row["slotDirectory"],
        )
        assert_prompt_only_pair(structured, natural)
        if structured["row"]["scopeId"] != scope or natural["row"]["scopeId"] != scope:
            raise RuntimeError(f"{label} scope rebound")
        candidate_pairs[label] = [structured, natural]
        closure_tasks.append(
            {
                "scopeId": scope,
                "taskId": task_id,
                "benchmarkId": benchmark_by_task[task_id]["benchmarkId"],
                "structuredSlotId": structured["row"]["slotId"],
                "structuredRequestRawSha256": structured["row"]["requestRawSha256"],
                "structuredResultRawSha256": structured["row"]["resultRawSha256"],
                "structuredFinalWavSha256": structured["row"]["deliveryFinalSha256"],
                "naturalSlotId": natural["row"]["slotId"],
                "naturalRequestRawSha256": natural["row"]["requestRawSha256"],
                "naturalResultRawSha256": natural["row"]["resultRawSha256"],
                "naturalFinalWavSha256": natural["row"]["deliveryFinalSha256"],
                "fixedSeed": natural["request"]["parameters"]["seed"],
                "fixedDurationSeconds": natural["request"]["parameters"]["duration_seconds"],
                "onlyInferenceParameterDifference": ["prompt"],
            }
        )
    review_root.mkdir(parents=True, exist_ok=False)
    source_closure = {
        "contract": "timbre_model_generated_sfx_prompt_ablation_source_closure_v1",
        "experimentId": "prompt_ablation_batch87_v1",
        "naturalExecutionManifestRawSha256": HELPERS.sha256_file(natural_manifest_path),
        "structuredExecutionManifestRawSha256": HELPERS.sha256_file(
            control_manifest_path
        ),
        "benchmarkSuiteRawSha256": HELPERS.sha256_file(SUITE_PATH),
        "tasks": closure_tasks,
        "promptIsOnlyInferenceParameterDifference": True,
        "singleAttemptPerNaturalSlot": True,
        "semanticAndQualityNotMachineProven": True,
        "qualificationGranted": False,
        "productionReachable": False,
    }
    source_closure_sha = HELPERS.write_json_once(
        review_root / "control/source-closure.json", source_closure
    )
    page_sha = HELPERS.write_once(
        review_root / "public/review.html", PAGE_TEMPLATE.read_bytes()
    )
    scopes = []
    for label, (scope, task_id) in TASKS.items():
        scopes.append(
            build_scope(
                label,
                scope,
                task_id,
                benchmark_by_task[task_id],
                candidate_pairs[label],
                review_root,
                source_closure_sha,
            )
        )
    delivery = {
        "contract": "timbre_model_generated_sfx_prompt_ablation_blind_delivery_v1",
        "packageId": "model_generated_sfx_prompt_ablation_blind_delivery_batch87_v1",
        "sourceClosureRawSha256": source_closure_sha,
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
                "sourceClosureRawSha256": source_closure_sha,
                "reviewItemCount": 4,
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
