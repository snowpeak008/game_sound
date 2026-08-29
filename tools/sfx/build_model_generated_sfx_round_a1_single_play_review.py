from __future__ import annotations

import argparse
from copy import deepcopy
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import secrets
import shutil
from typing import Any

from jsonschema import Draft202012Validator


ROOT = Path(__file__).resolve().parents[2]
DEFAULT_SOURCE = ROOT / "outputs/sfx-batch84/round-a1-blind-review-v1"
DEFAULT_TARGET = ROOT / "outputs/sfx-batch84/round-a1-single-play-review-v2"
PAGE_TEMPLATE = ROOT / "tools/sfx/model_generated_sfx_round_a1_single_play_review.html"


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source-review-root", type=Path, default=DEFAULT_SOURCE)
    parser.add_argument("--target-review-root", type=Path, default=DEFAULT_TARGET)
    return parser.parse_args()


def load_base():
    path = ROOT / "tools/sfx/build_model_generated_sfx_round_a1_review.py"
    spec = importlib.util.spec_from_file_location("batch84_review_v1_builder", path)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot import Batch84 review builder")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


BASE = load_base()


def validate_schema(name: str, value: Any) -> None:
    schema = BASE.strict_json(ROOT / "schemas/sfx" / name)
    Draft202012Validator.check_schema(schema)
    errors = sorted(Draft202012Validator(schema).iter_errors(value), key=lambda error: list(error.path))
    if errors:
        raise ValueError(
            f"{name} validation failed: "
            + "; ".join(f"{list(error.path)} {error.message}" for error in errors)
        )


def build_scope(source: Path, target: Path, label: str) -> dict[str, Any]:
    source_public_path = source / f"public/{label}/public-listener-envelope.json"
    source_outer_path = source / f"public/{label}/outer-review-package.json"
    source_sealed_path = source / f"control/{label}/sealed-pre-review-control.json"
    source_balance_path = source / f"control/{label}/balance-plan.json"
    source_response_path = source / f"control/{label}/human-response.json"
    if source_response_path.exists():
        raise RuntimeError(f"cannot supersede a package with a saved response: {label}")
    old_public = BASE.strict_json(source_public_path)
    old_outer = BASE.strict_json(source_outer_path)
    old_sealed = BASE.strict_json(source_sealed_path)
    old_balance = BASE.strict_json(source_balance_path)
    if len(old_public["items"]) != 8 or len(old_sealed["items"]) != 8:
        raise RuntimeError(f"source denominator mismatch: {label}")

    session_id = f"review_a1_{label}_batch84_single_play_v2"
    nonce = secrets.token_urlsafe(32)
    balance = deepcopy(old_balance)
    balance["contract"] = "timbre_model_generated_sfx_round_a1_balance_plan_v2"
    balance["reviewSessionId"] = session_id
    balance["algorithmId"] = "preserve_superseded_blind_order_single_play_v1"
    balance_sha = BASE.sha256_bytes(BASE.canonical_bytes(balance))

    public = deepcopy(old_public)
    public["contract"] = "timbre_model_generated_sfx_review_public_envelope_v2"
    public["reviewSessionId"] = session_id
    public["publicEnvelopeId"] = f"public_a1_{label}_batch84_single_play_v2"
    public["orderPlanCommitmentSha256"] = balance_sha
    for item in public["items"]:
        item["playbackProtocol"] = {
            "protocolId": "single_play_only_v1",
            "singlePlayCount": 1,
            "digitalGain": 1,
        }

    sealed = deepcopy(old_sealed)
    sealed["reviewSessionId"] = session_id
    sealed["sealedControlId"] = f"sealed_a1_{label}_batch84_single_play_v2"
    sealed["balancePlan"] = {
        "algorithmId": "preserve_superseded_blind_order_single_play_v1",
        "planSha256": balance_sha,
        "fixedBeforeReview": True,
    }
    sealed_raw = BASE.pretty_bytes(sealed)
    outer = {
        "contract": "timbre_model_generated_sfx_review_outer_package_v1",
        "outerPackageId": f"outer_a1_{label}_batch84_single_play_v2",
        "reviewSessionId": session_id,
        "benchmarkManifestSha256": public["benchmarkManifestSha256"],
        "publicEnvelopeCanonicalSha256": BASE.sha256_bytes(BASE.canonical_bytes(public)),
        "sealedControlCanonicalSha256": BASE.sha256_bytes(BASE.canonical_bytes(sealed)),
        "sealedControlRawCommitmentSha256": BASE.sha256_bytes(sealed_raw),
        "reviewSessionNonceSha256": BASE.sha256_bytes(nonce.encode("utf-8")),
        "itemCount": 8,
        "pairCount": 0,
        "productionReachable": False,
        "productionReady": False,
    }
    validate_schema("model-generated-sfx-review-public-envelope.v2.schema.json", public)
    validate_schema("model-generated-sfx-review-sealed-control.v1.schema.json", sealed)
    validate_schema("model-generated-sfx-review-outer-package.v1.schema.json", outer)

    public_dir = target / f"public/{label}"
    control_dir = target / f"control/{label}"
    for item in public["items"]:
        blind_id = item["blindItemId"]
        source_audio = source / f"public/{label}/audio/{blind_id}.wav"
        if BASE.sha256_file(source_audio) != item["servedWavSha256"]:
            raise RuntimeError(f"source audio rebound: {label}/{blind_id}")
        target_audio = public_dir / f"audio/{blind_id}.wav"
        target_audio.parent.mkdir(parents=True, exist_ok=True)
        if target_audio.exists():
            raise FileExistsError(target_audio)
        shutil.copyfile(source_audio, target_audio)
        if BASE.sha256_file(target_audio) != item["servedWavSha256"]:
            raise RuntimeError(f"copied audio rebound: {label}/{blind_id}")

    public_sha = BASE.write_json_once(public_dir / "public-listener-envelope.json", public)
    outer_sha = BASE.write_json_once(public_dir / "outer-review-package.json", outer)
    sealed_sha = BASE.write_once(control_dir / "sealed-pre-review-control.json", sealed_raw)
    balance_raw_sha = BASE.write_json_once(control_dir / "balance-plan.json", balance)
    nonce_raw_sha = BASE.write_once(control_dir / "review-session-nonce.txt", nonce.encode("utf-8"))
    return {
        "scopeLabel": label,
        "scopeId": public["scopeId"],
        "reviewSessionId": session_id,
        "publicEnvelopeRawSha256": public_sha,
        "publicEnvelopeCanonicalSha256": outer["publicEnvelopeCanonicalSha256"],
        "outerPackageRawSha256": outer_sha,
        "outerPackageCanonicalSha256": BASE.sha256_bytes(BASE.canonical_bytes(outer)),
        "sealedControlRawSha256": sealed_sha,
        "balancePlanRawSha256": balance_raw_sha,
        "reviewSessionNonceRawSha256": nonce_raw_sha,
        "supersededPublicEnvelopeRawSha256": BASE.sha256_file(source_public_path),
        "supersededOuterPackageRawSha256": BASE.sha256_file(source_outer_path),
        "itemCount": 8,
        "requiredPlayCountPerItem": 1,
    }


def main() -> int:
    arguments = parse_args()
    source = arguments.source_review_root.resolve()
    target = arguments.target_review_root.resolve()
    if target.exists():
        raise FileExistsError(f"single-play review package is write-once: {target}")
    if not PAGE_TEMPLATE.is_file():
        raise FileNotFoundError(PAGE_TEMPLATE)
    source_delivery = source / "control/delivery-manifest.json"
    source_delivery_sha = BASE.sha256_file(source_delivery)
    source_manifest = BASE.strict_json(source_delivery)
    if source_manifest["humanReviewComplete"] is not False:
        raise RuntimeError("source review package is not pending")
    target.mkdir(parents=True, exist_ok=False)
    page_sha = BASE.write_once(target / "public/review.html", PAGE_TEMPLATE.read_bytes())
    scopes = [build_scope(source, target, label) for label in ("ui", "magic")]
    supersession = {
        "contract": "timbre_model_generated_sfx_review_supersession_v1",
        "reason": "user_authorized_single_play_only",
        "supersededDeliveryManifestRawSha256": source_delivery_sha,
        "supersededResponseCount": 0,
        "audioRegenerated": False,
        "blindOrderChanged": False,
        "replacementProtocolId": "single_play_only_v1",
        "replacementRequiredPlayCountPerItem": 1,
    }
    supersession_sha = BASE.write_json_once(target / "control/supersession-receipt.json", supersession)
    delivery = {
        "contract": "timbre_model_generated_sfx_round_a1_single_play_blind_delivery_v2",
        "packageId": "model_generated_sfx_round_a1_single_play_blind_delivery_batch84_v2",
        "supersessionReceiptRawSha256": supersession_sha,
        "supersededDeliveryManifestRawSha256": source_delivery_sha,
        "reviewPageRawSha256": page_sha,
        "scopes": scopes,
        "humanReviewComplete": False,
        "requiredPlayCountPerItem": 1,
        "semanticAndQualityNotMachineProven": True,
        "trainingAuthorized": False,
        "qualificationGranted": False,
        "productionReachable": False,
    }
    delivery_sha = BASE.write_json_once(target / "control/delivery-manifest.json", delivery)
    print(
        json.dumps(
            {
                "reviewRoot": str(target),
                "deliveryManifestRawSha256": delivery_sha,
                "requiredPlayCountPerItem": 1,
                "audioRegenerated": False,
            },
            ensure_ascii=False,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
