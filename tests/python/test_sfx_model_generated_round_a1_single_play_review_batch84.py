from __future__ import annotations

from datetime import datetime, timezone
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import sys

from jsonschema import Draft202012Validator


ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "outputs/sfx-batch84/round-a1-blind-review-v1"
BUILDER = ROOT / "tools/sfx/build_model_generated_sfx_round_a1_single_play_review.py"
SERVER = ROOT / "tools/sfx/serve_model_generated_sfx_round_a1_single_play_review.py"


def strict_json(path: Path) -> dict:
    def pairs(rows):
        value = {}
        for key, item in rows:
            if key in value:
                raise ValueError(key)
            value[key] = item
        return value

    return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=pairs)


def sha(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def build(tmp_path: Path) -> Path:
    target = tmp_path / "single-play"
    result = subprocess.run(
        [
            sys.executable,
            "-B",
            str(BUILDER),
            "--source-review-root",
            str(SOURCE),
            "--target-review-root",
            str(target),
        ],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode == 0, result.stderr
    return target


def response(authority, label: str) -> dict:
    record = authority.scopes[label]
    context = authority.context(label)
    reviews = []
    for item in record["public"]["items"]:
        domain = (
            {
                "kind": "ui",
                "uiEventLogicClear": False,
                "singleContinuousObject": False,
                "endingBoundaryClear": False,
                "repeatProtocolSuitable": False,
            }
            if label == "ui"
            else {
                "kind": "magic",
                "phaseOrderClear": False,
                "energyArcClear": False,
                "skillIdentityClear": False,
                "terminalTransitionCoherent": False,
            }
        )
        reviews.append(
            {
                "order": item["order"],
                "blindItemId": item["blindItemId"],
                "servedWavSha256": item["servedWavSha256"],
                "scopeId": record["scope"],
                "playbackEvidence": {
                    "singleOnsetMs": float(item["order"] * 1000),
                    "singlePlayCompleted": True,
                    "observedPlayCount": 1,
                },
                "eventClarity": False,
                "causalCoherence": False,
                "themeIdentityClear": False,
                "comfort": False,
                "repetitionSuitable": False,
                "productionUsable": False,
                "domainFields": domain,
                "qualityTier": "reject",
                "decisionConfidence": "high",
                "notes": "人工原始文字",
            }
        )
    return {
        "contract": "timbre_model_generated_sfx_review_human_response_v2",
        "reviewId": f"human_a1_{label}_batch84_single_play_v2",
        "reviewSessionId": context["reviewSessionId"],
        "outerPackageCanonicalSha256": context["outerPackageCanonicalSha256"],
        "publicEnvelopeCanonicalSha256": context["publicEnvelopeCanonicalSha256"],
        "sealedControlRawCommitmentSha256": context["sealedControlRawCommitmentSha256"],
        "reviewer": {
            "kind": "human",
            "reviewerId": "human_reviewer",
            "reviewedAtUtc": datetime.now(timezone.utc).isoformat(timespec="milliseconds").replace(
                "+00:00", "Z"
            ),
        },
        "reviewSessionNonce": context["reviewSessionNonce"],
        "submittedVia": "local_human_review_page",
        "humanAttestation": True,
        "itemReviews": reviews,
        "pairDecisions": [],
        "humanReviewComplete": True,
        "writeOnce": True,
        "productionQualificationGranted": False,
    }


def test_batch84_single_play_schemas_are_strict() -> None:
    for name in (
        "model-generated-sfx-review-public-envelope.v2.schema.json",
        "model-generated-sfx-review-human-response.v2.schema.json",
    ):
        schema = strict_json(ROOT / "schemas/sfx" / name)
        Draft202012Validator.check_schema(schema)
        assert schema["additionalProperties"] is False


def test_batch84_single_play_package_preserves_audio_and_blind_order(tmp_path: Path) -> None:
    target = build(tmp_path)
    delivery = strict_json(target / "control/delivery-manifest.json")
    assert delivery["requiredPlayCountPerItem"] == 1
    assert strict_json(target / "control/supersession-receipt.json") == {
        "audioRegenerated": False,
        "blindOrderChanged": False,
        "contract": "timbre_model_generated_sfx_review_supersession_v1",
        "reason": "user_authorized_single_play_only",
        "replacementProtocolId": "single_play_only_v1",
        "replacementRequiredPlayCountPerItem": 1,
        "supersededDeliveryManifestRawSha256": sha(SOURCE / "control/delivery-manifest.json"),
        "supersededResponseCount": 0,
    }
    for label in ("ui", "magic"):
        old = strict_json(SOURCE / f"public/{label}/public-listener-envelope.json")
        new = strict_json(target / f"public/{label}/public-listener-envelope.json")
        assert [item["blindItemId"] for item in new["items"]] == [
            item["blindItemId"] for item in old["items"]
        ]
        for old_item, new_item in zip(old["items"], new["items"], strict=True):
            assert new_item["servedWavSha256"] == old_item["servedWavSha256"]
            assert new_item["playbackProtocol"] == {
                "digitalGain": 1,
                "protocolId": "single_play_only_v1",
                "singlePlayCount": 1,
            }


def test_batch84_single_play_server_requires_exactly_one_completed_play(tmp_path: Path) -> None:
    target = build(tmp_path)
    server = load_module("batch84_single_play_server", SERVER)
    authority = server.SinglePlayAuthority(target)
    for label in ("ui", "magic"):
        value = response(authority, label)
        assert authority.validate_response(label, value) == []
        wrong = json.loads(json.dumps(value))
        wrong["itemReviews"][0]["playbackEvidence"]["observedPlayCount"] = 2
        assert authority.validate_response(label, wrong)
        rebound = json.loads(json.dumps(value))
        rebound["itemReviews"][0]["servedWavSha256"] = "f" * 64
        assert any("rebound" in error for error in authority.validate_response(label, rebound))

