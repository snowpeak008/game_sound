from __future__ import annotations

import argparse
from copy import deepcopy
import importlib.util
import json
from pathlib import Path
import secrets
import shutil
from typing import Any

from jsonschema import Draft202012Validator


ROOT = Path(__file__).resolve().parents[2]
DEFAULT_SOURCE = ROOT / "outputs/sfx-batch84/round-a1-single-play-review-v2"
DEFAULT_TARGET = ROOT / "outputs/sfx-batch84/round-a1-manual-replay-review-v3"
PAGE_TEMPLATE = ROOT / "tools/sfx/model_generated_sfx_round_a1_manual_replay_review.html"


def load_helpers():
    path = ROOT / "tools/sfx/build_model_generated_sfx_round_a1_review.py"
    spec = importlib.util.spec_from_file_location("batch84_review_helpers", path)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot import Batch84 review helpers")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


HELPERS = load_helpers()


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source-review-root", type=Path, default=DEFAULT_SOURCE)
    parser.add_argument("--target-review-root", type=Path, default=DEFAULT_TARGET)
    return parser.parse_args()


def validate_schema(name: str, value: Any) -> None:
    schema = HELPERS.strict_json(ROOT / "schemas/sfx" / name)
    Draft202012Validator.check_schema(schema)
    errors = sorted(Draft202012Validator(schema).iter_errors(value), key=lambda error: list(error.path))
    if errors:
        raise ValueError(
            f"{name} validation failed: "
            + "; ".join(f"{list(error.path)} {error.message}" for error in errors)
        )


def build_scope(source: Path, target: Path, label: str) -> dict[str, Any]:
    paths = {
        "public": source / f"public/{label}/public-listener-envelope.json",
        "outer": source / f"public/{label}/outer-review-package.json",
        "sealed": source / f"control/{label}/sealed-pre-review-control.json",
        "balance": source / f"control/{label}/balance-plan.json",
        "response": source / f"control/{label}/human-response.json",
    }
    if paths["response"].exists():
        raise RuntimeError(f"cannot supersede saved response: {label}")
    old_public = HELPERS.strict_json(paths["public"])
    old_sealed = HELPERS.strict_json(paths["sealed"])
    old_balance = HELPERS.strict_json(paths["balance"])
    if len(old_public["items"]) != 8 or len(old_sealed["items"]) != 8:
        raise RuntimeError(f"source denominator mismatch: {label}")

    session_id = f"review_a1_{label}_batch84_manual_replay_v3"
    nonce = secrets.token_urlsafe(32)
    balance = deepcopy(old_balance)
    balance["contract"] = "timbre_model_generated_sfx_round_a1_balance_plan_v3"
    balance["reviewSessionId"] = session_id
    balance["algorithmId"] = "preserve_superseded_blind_order_manual_replay_v1"
    balance_sha = HELPERS.sha256_bytes(HELPERS.canonical_bytes(balance))

    public = deepcopy(old_public)
    public["contract"] = "timbre_model_generated_sfx_review_public_envelope_v3"
    public["reviewSessionId"] = session_id
    public["publicEnvelopeId"] = f"public_a1_{label}_batch84_manual_replay_v3"
    public["orderPlanCommitmentSha256"] = balance_sha
    for item in public["items"]:
        item["playbackProtocol"] = {
            "protocolId": "manual_single_play_replay_unbounded_v1",
            "minimumCompletedPlayCount": 1,
            "manualReplayAllowed": True,
            "scheduledRepeatRequirement": False,
            "digitalGain": 1,
        }

    sealed = deepcopy(old_sealed)
    sealed["reviewSessionId"] = session_id
    sealed["sealedControlId"] = f"sealed_a1_{label}_batch84_manual_replay_v3"
    sealed["balancePlan"] = {
        "algorithmId": "preserve_superseded_blind_order_manual_replay_v1",
        "planSha256": balance_sha,
        "fixedBeforeReview": True,
    }
    sealed_raw = HELPERS.pretty_bytes(sealed)
    outer = {
        "contract": "timbre_model_generated_sfx_review_outer_package_v1",
        "outerPackageId": f"outer_a1_{label}_batch84_manual_replay_v3",
        "reviewSessionId": session_id,
        "benchmarkManifestSha256": public["benchmarkManifestSha256"],
        "publicEnvelopeCanonicalSha256": HELPERS.sha256_bytes(HELPERS.canonical_bytes(public)),
        "sealedControlCanonicalSha256": HELPERS.sha256_bytes(HELPERS.canonical_bytes(sealed)),
        "sealedControlRawCommitmentSha256": HELPERS.sha256_bytes(sealed_raw),
        "reviewSessionNonceSha256": HELPERS.sha256_bytes(nonce.encode("utf-8")),
        "itemCount": 8,
        "pairCount": 0,
        "productionReachable": False,
        "productionReady": False,
    }
    validate_schema("model-generated-sfx-review-public-envelope.v3.schema.json", public)
    validate_schema("model-generated-sfx-review-sealed-control.v1.schema.json", sealed)
    validate_schema("model-generated-sfx-review-outer-package.v1.schema.json", outer)

    public_dir = target / f"public/{label}"
    control_dir = target / f"control/{label}"
    for item in public["items"]:
        blind_id = item["blindItemId"]
        old_audio = source / f"public/{label}/audio/{blind_id}.wav"
        new_audio = public_dir / f"audio/{blind_id}.wav"
        if HELPERS.sha256_file(old_audio) != item["servedWavSha256"]:
            raise RuntimeError(f"source audio rebound: {label}/{blind_id}")
        new_audio.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(old_audio, new_audio)
        if HELPERS.sha256_file(new_audio) != item["servedWavSha256"]:
            raise RuntimeError(f"copied audio rebound: {label}/{blind_id}")

    public_sha = HELPERS.write_json_once(public_dir / "public-listener-envelope.json", public)
    outer_sha = HELPERS.write_json_once(public_dir / "outer-review-package.json", outer)
    sealed_sha = HELPERS.write_once(control_dir / "sealed-pre-review-control.json", sealed_raw)
    balance_raw_sha = HELPERS.write_json_once(control_dir / "balance-plan.json", balance)
    nonce_raw_sha = HELPERS.write_once(control_dir / "review-session-nonce.txt", nonce.encode("utf-8"))
    return {
        "scopeLabel": label,
        "scopeId": public["scopeId"],
        "reviewSessionId": session_id,
        "publicEnvelopeRawSha256": public_sha,
        "publicEnvelopeCanonicalSha256": outer["publicEnvelopeCanonicalSha256"],
        "outerPackageRawSha256": outer_sha,
        "outerPackageCanonicalSha256": HELPERS.sha256_bytes(HELPERS.canonical_bytes(outer)),
        "sealedControlRawSha256": sealed_sha,
        "balancePlanRawSha256": balance_raw_sha,
        "reviewSessionNonceRawSha256": nonce_raw_sha,
        "supersededPublicEnvelopeRawSha256": HELPERS.sha256_file(paths["public"]),
        "supersededOuterPackageRawSha256": HELPERS.sha256_file(paths["outer"]),
        "itemCount": 8,
        "minimumCompletedPlayCount": 1,
        "manualReplayAllowed": True,
        "scheduledRepeatRequirement": False,
    }


def main() -> int:
    arguments = parse_args()
    source = arguments.source_review_root.resolve()
    target = arguments.target_review_root.resolve()
    if target.exists():
        raise FileExistsError(f"manual-replay review package is write-once: {target}")
    if not PAGE_TEMPLATE.is_file():
        raise FileNotFoundError(PAGE_TEMPLATE)
    source_delivery = source / "control/delivery-manifest.json"
    source_delivery_sha = HELPERS.sha256_file(source_delivery)
    if HELPERS.strict_json(source_delivery)["humanReviewComplete"] is not False:
        raise RuntimeError("source review package is not pending")
    target.mkdir(parents=True, exist_ok=False)
    page_sha = HELPERS.write_once(target / "public/review.html", PAGE_TEMPLATE.read_bytes())
    scopes = [build_scope(source, target, label) for label in ("ui", "magic")]
    supersession = {
        "contract": "timbre_model_generated_sfx_review_supersession_v2",
        "reason": "user_authorized_manual_replay_without_n_play_requirement",
        "supersededDeliveryManifestRawSha256": source_delivery_sha,
        "supersededResponseCount": 0,
        "audioRegenerated": False,
        "blindOrderChanged": False,
        "replacementProtocolId": "manual_single_play_replay_unbounded_v1",
        "minimumCompletedPlayCount": 1,
        "manualReplayAllowed": True,
        "scheduledRepeatRequirement": False,
    }
    supersession_sha = HELPERS.write_json_once(target / "control/supersession-receipt.json", supersession)
    delivery = {
        "contract": "timbre_model_generated_sfx_round_a1_manual_replay_blind_delivery_v3",
        "packageId": "model_generated_sfx_round_a1_manual_replay_blind_delivery_batch84_v3",
        "supersessionReceiptRawSha256": supersession_sha,
        "supersededDeliveryManifestRawSha256": source_delivery_sha,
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
    delivery_sha = HELPERS.write_json_once(target / "control/delivery-manifest.json", delivery)
    print(
        json.dumps(
            {
                "reviewRoot": str(target),
                "deliveryManifestRawSha256": delivery_sha,
                "minimumCompletedPlayCount": 1,
                "manualReplayAllowed": True,
                "scheduledRepeatRequirement": False,
                "audioRegenerated": False,
            },
            ensure_ascii=False,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
