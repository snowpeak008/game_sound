from __future__ import annotations

from datetime import datetime, timezone
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[2]
RUN = ROOT / "outputs/sfx-batch84/round-a1-sa3-existing-v1"
BUILDER = ROOT / "tools/sfx/build_model_generated_sfx_round_a1_review.py"
SERVER = ROOT / "tools/sfx/serve_model_generated_sfx_round_a1_review.py"


def load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def strict_json(path: Path) -> dict:
    def reject_duplicates(pairs):
        value = {}
        for key, item in pairs:
            if key in value:
                raise ValueError(key)
            value[key] = item
        return value

    return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=reject_duplicates)


def sha(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def build_review(tmp_path: Path) -> Path:
    target = tmp_path / "review"
    completed = subprocess.run(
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
        check=False,
        capture_output=True,
        text=True,
    )
    assert completed.returncode == 0, completed.stderr
    return target


def valid_response(authority, label: str) -> dict:
    record = authority.scopes[label]
    context = authority.context(label)
    reviews = []
    for item in record["public"]["items"]:
        single = float(item["order"] * 100_000)
        first = single + item["audioDurationMs"] + 30
        interval = item["playbackProtocol"]["repeatIntervalMs"]
        onsets = [
            first + index * interval
            for index in range(item["playbackProtocol"]["requiredRepeatCount"])
        ]
        common = {
            "eventClarity": False,
            "causalCoherence": False,
            "themeIdentityClear": False,
            "comfort": False,
            "repetitionSuitable": False,
            "productionUsable": False,
        }
        if label == "ui":
            domain = {
                "kind": "ui",
                "uiEventLogicClear": False,
                "singleContinuousObject": False,
                "endingBoundaryClear": False,
                "repeatProtocolSuitable": False,
            }
        else:
            domain = {
                "kind": "magic",
                "phaseOrderClear": False,
                "energyArcClear": False,
                "skillIdentityClear": False,
                "terminalTransitionCoherent": False,
            }
        reviews.append(
            {
                "order": item["order"],
                "blindItemId": item["blindItemId"],
                "servedWavSha256": item["servedWavSha256"],
                "scopeId": record["scope"],
                "playbackEvidence": {
                    "singleOnsetMs": single,
                    "requiredSequenceOnsetsMs": onsets,
                    "requiredSequenceCompleted": True,
                    "extraDiagnosticRounds": 0,
                },
                **common,
                "domainFields": domain,
                "qualityTier": "reject",
                "decisionConfidence": "high",
                "notes": "人工原始评价",
            }
        )
    return {
        "contract": "timbre_model_generated_sfx_review_human_response_v1",
        "reviewId": f"human_a1_{label}_batch84_v1",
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


def test_batch84_review_builder_closes_two_blind_scope_denominators(tmp_path: Path) -> None:
    target = build_review(tmp_path)
    delivery = strict_json(target / "control/delivery-manifest.json")
    assert [(item["scopeLabel"], item["itemCount"]) for item in delivery["scopes"]] == [
        ("ui", 8),
        ("magic", 8),
    ]
    for label in ("ui", "magic"):
        public = strict_json(target / f"public/{label}/public-listener-envelope.json")
        sealed = strict_json(target / f"control/{label}/sealed-pre-review-control.json")
        assert len(public["items"]) == len(sealed["items"]) == 8
        assert [item["blindItemId"] for item in public["items"]] == [
            item["blindItemId"] for item in sealed["items"]
        ]
        assert len({item["taskId"] for item in public["items"]}) == 4
        assert all(
            sha(target / f"public/{label}/audio/{item['blindItemId']}.wav")
            == item["servedWavSha256"]
            for item in public["items"]
        )
        public_text = json.dumps(public, ensure_ascii=False)
        for forbidden in ("providerId", "modelIdentity", "prompt", "seed", "slotId"):
            assert forbidden not in public_text


def test_batch84_server_accepts_only_exact_complete_bound_responses(tmp_path: Path) -> None:
    target = build_review(tmp_path)
    server = load_module("batch84_review_server", SERVER)
    authority = server.ReviewAuthority(target)
    for label in ("ui", "magic"):
        response = valid_response(authority, label)
        assert authority.validate_response(label, response) == []

        rebound = json.loads(json.dumps(response))
        rebound["itemReviews"][0]["servedWavSha256"] = "f" * 64
        assert any("rebound" in error for error in authority.validate_response(label, rebound))

        incomplete = json.loads(json.dumps(response))
        incomplete["itemReviews"][0]["playbackEvidence"]["requiredSequenceOnsetsMs"].pop()
        assert authority.validate_response(label, incomplete)


def test_batch84_review_builder_is_write_once(tmp_path: Path) -> None:
    target = build_review(tmp_path)
    repeated = subprocess.run(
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
        check=False,
        capture_output=True,
        text=True,
    )
    assert repeated.returncode != 0
    assert "write-once" in repeated.stderr

