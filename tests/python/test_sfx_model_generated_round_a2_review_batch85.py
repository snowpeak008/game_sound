from __future__ import annotations

from datetime import datetime, timezone
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[2]
RUN = ROOT / "outputs/sfx-batch85/round-a2-sa3-medium-v1"
BUILDER = ROOT / "tools/sfx/build_model_generated_sfx_round_a2_manual_replay_review.py"
SERVER = ROOT / "tools/sfx/serve_model_generated_sfx_round_a2_manual_replay_review.py"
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
    target = tmp_path / "round-a2-review"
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
                "domainFields": domain,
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
        "itemReviews": reviews,
        "pairDecisions": [],
        "humanReviewComplete": True,
        "writeOnce": True,
        "productionQualificationGranted": False,
    }


def test_batch85_round_a2_review_binds_exact_four_item_scope_denominators(
    tmp_path: Path,
) -> None:
    target = build(tmp_path)
    manifest = strict_json(RUN / "execution-manifest.json")
    rows = {row["slotId"]: row for row in manifest["slots"]}
    delivery = strict_json(target / "control/delivery-manifest.json")
    assert delivery["humanReviewComplete"] is False
    assert delivery["minimumCompletedPlayCount"] == 1
    assert delivery["manualReplayAllowed"] is True
    assert delivery["scheduledRepeatRequirement"] is False
    assert sum(scope["itemCount"] for scope in delivery["scopes"]) == 8

    for label in ("ui", "magic"):
        public = strict_json(target / f"public/{label}/public-listener-envelope.json")
        sealed = strict_json(target / f"control/{label}/sealed-pre-review-control.json")
        outer = strict_json(target / f"public/{label}/outer-review-package.json")
        assert len(public["items"]) == len(sealed["items"]) == outer["itemCount"] == 4
        assert sealed["fixedDenominator"]["roundId"] == "a2"
        assert sealed["fixedDenominator"]["expectedSlotCount"] == 4
        assert len({item["taskId"] for item in public["items"]}) == 4
        for public_item, sealed_item in zip(public["items"], sealed["items"], strict=True):
            assert public_item["playbackProtocol"] == PROTOCOL
            assert public_item["servedWavSha256"] == sealed_item["finalWavSha256"]
            assert public_item["servedWavSha256"] == rows[sealed_item["slotId"]][
                "deliveryFinalSha256"
            ]
            assert sha(
                target / f"public/{label}/audio/{public_item['blindItemId']}.wav"
            ) == public_item["servedWavSha256"]
        public_text = (target / f"public/{label}/public-listener-envelope.json").read_text(
            encoding="utf-8"
        )
        assert "sa3_medium" not in public_text
        assert "prompt" not in public_text
        assert "seed" not in public_text


def test_batch85_round_a2_server_accepts_one_or_unbounded_manual_replays(
    tmp_path: Path,
) -> None:
    target = build(tmp_path)
    server = load_module("batch85_round_a2_review_server", SERVER)
    authority = server.RoundA2Authority(target)
    for label in ("ui", "magic"):
        context = authority.context(label)
        assert context["expectedItemCount"] == 4
        assert context["expectedReviewId"] == (
            f"human_a2_{label}_batch85_manual_replay_v1"
        )
        assert authority.validate_response(label, response(authority, label, 1)) == []
        assert authority.validate_response(label, response(authority, label, 10001)) == []
        missing = response(authority, label, 1)
        missing["itemReviews"][0]["playbackEvidence"][
            "atLeastOnePlayCompleted"
        ] = False
        assert authority.validate_response(label, missing)
        rebound = response(authority, label, 1)
        rebound["reviewSessionId"] = "review_a2_ui_batch85_rebound_v1"
        assert any(
            "rebound" in error for error in authority.validate_response(label, rebound)
        )
