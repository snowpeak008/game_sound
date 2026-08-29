from __future__ import annotations

from datetime import datetime, timezone
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[2]
RUN = ROOT / "outputs/sfx-batch86/round-b-combined-execution-v1"
BUILDER = ROOT / "tools/sfx/build_model_generated_sfx_round_b_manual_replay_review.py"
SERVER = ROOT / "tools/sfx/serve_model_generated_sfx_round_b_manual_replay_review.py"
FAILED_SLOT = "slot_round_b_medium_dismiss_t4"
PROTOCOL = {
    "digitalGain": 1,
    "manualReplayAllowed": True,
    "minimumCompletedPlayCount": 1,
    "protocolId": "manual_single_play_replay_unbounded_v1",
    "scheduledRepeatRequirement": False,
}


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
    target = tmp_path / "round-b-review"
    result = subprocess.run(
        [
            sys.executable,
            "-B",
            str(BUILDER),
            "--run-root",
            str(RUN),
            "--review-root",
            str(target),
        ],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode == 0, result.stderr
    return target


def response(authority, label: str, play_count: int) -> dict:
    record = authority.scopes[label]
    context = authority.context(label)
    item_reviews = []
    for item in record["public"]["items"]:
        domain_fields = (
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
        item_reviews.append(
            {
                "order": item["order"],
                "blindItemId": item["blindItemId"],
                "servedWavSha256": item["servedWavSha256"],
                "scopeId": record["scope"],
                "playbackEvidence": {
                    "firstOnsetMs": float(item["order"] * 1000),
                    "atLeastOnePlayCompleted": True,
                    "observedCompletedPlayCount": play_count,
                },
                "eventClarity": False,
                "causalCoherence": False,
                "themeIdentityClear": False,
                "comfort": False,
                "repetitionSuitable": False,
                "productionUsable": False,
                "domainFields": domain_fields,
                "qualityTier": "reject",
                "decisionConfidence": "high",
                "notes": "人工原始文字",
            }
        )
    return {
        "contract": "timbre_model_generated_sfx_review_human_response_v3",
        "reviewId": context["expectedReviewId"],
        "reviewSessionId": context["reviewSessionId"],
        "outerPackageCanonicalSha256": context["outerPackageCanonicalSha256"],
        "publicEnvelopeCanonicalSha256": context["publicEnvelopeCanonicalSha256"],
        "sealedControlRawCommitmentSha256": context[
            "sealedControlRawCommitmentSha256"
        ],
        "reviewer": {
            "kind": "human",
            "reviewerId": "human_reviewer",
            "reviewedAtUtc": datetime.now(timezone.utc)
            .isoformat(timespec="milliseconds")
            .replace("+00:00", "Z"),
        },
        "reviewSessionNonce": context["reviewSessionNonce"],
        "submittedVia": "local_human_review_page",
        "humanAttestation": True,
        "itemReviews": item_reviews,
        "pairDecisions": [],
        "humanReviewComplete": True,
        "writeOnce": True,
        "productionQualificationGranted": False,
    }


def test_batch86_round_b_review_preserves_24_slot_denominator_without_fake_audio(
    tmp_path: Path,
) -> None:
    target = build(tmp_path)
    execution = strict_json(RUN / "execution-manifest.json")
    rows = {row["slotId"]: row for row in execution["slots"]}
    delivery = strict_json(target / "control/delivery-manifest.json")
    assert delivery["fixedRoundDenominator"] == {
        "expectedSlotCount": 24,
        "technicalCompleteCount": 23,
        "failedNonRetryableCount": 1,
        "failedNonRetryableSlotIds": [FAILED_SLOT],
    }
    assert delivery["minimumCompletedPlayCount"] == 1
    assert delivery["manualReplayAllowed"] is True
    assert delivery["scheduledRepeatRequirement"] is False
    assert [scope["reviewItemCount"] for scope in delivery["scopes"]] == [11, 12]

    for label, expected_items in (("ui", 11), ("magic", 12)):
        public = strict_json(target / f"public/{label}/public-listener-envelope.json")
        sealed = strict_json(target / f"control/{label}/sealed-pre-review-control.json")
        outer = strict_json(target / f"public/{label}/outer-review-package.json")
        assert len(public["items"]) == len(sealed["items"]) == outer["itemCount"] == expected_items
        assert sealed["fixedDenominator"]["roundId"] == "round_b"
        assert sealed["fixedDenominator"]["expectedSlotCount"] == 12
        assert len(sealed["fixedDenominator"]["slotIds"]) == 12
        assert FAILED_SLOT not in {item["slotId"] for item in sealed["items"]}
        for public_item, sealed_item in zip(public["items"], sealed["items"], strict=True):
            assert public_item["playbackProtocol"] == PROTOCOL
            assert public_item["servedWavSha256"] == sealed_item["finalWavSha256"]
            assert public_item["servedWavSha256"] == rows[sealed_item["slotId"]][
                "deliveryFinalSha256"
            ]
            assert sha(
                target / f"public/{label}/audio/{public_item['blindItemId']}.wav"
            ) == public_item["servedWavSha256"]
        assert len(list((target / f"public/{label}/audio").glob("*.wav"))) == expected_items
        public_text = (target / f"public/{label}/public-listener-envelope.json").read_text(
            encoding="utf-8"
        )
        assert "sa3_medium" not in public_text
        assert "prompt" not in public_text
        assert "seed" not in public_text


def test_batch86_round_b_server_accepts_one_or_unbounded_manual_replays(
    tmp_path: Path,
) -> None:
    target = build(tmp_path)
    server = load_module("batch86_round_b_review_server", SERVER)
    authority = server.RoundBAuthority(target)
    for label, expected in (("ui", 11), ("magic", 12)):
        context = authority.context(label)
        assert context["expectedItemCount"] == expected
        assert context["expectedReviewId"] == (
            f"human_round_b_{label}_batch86_manual_replay_v1"
        )
        assert authority.validate_response(label, response(authority, label, 1)) == []
        assert authority.validate_response(label, response(authority, label, 10001)) == []
        missing = response(authority, label, 1)
        missing["itemReviews"][0]["playbackEvidence"][
            "atLeastOnePlayCompleted"
        ] = False
        assert authority.validate_response(label, missing)

