from __future__ import annotations

from hashlib import sha256
import importlib.util
import json
from pathlib import Path

import pytest


WORKSPACE = Path(__file__).resolve().parents[2]
MODULE_PATH = WORKSPACE / "tools" / "sfx" / "serve_local_blind_review.py"
SPEC = importlib.util.spec_from_file_location("serve_local_blind_review", MODULE_PATH)
assert SPEC is not None and SPEC.loader is not None
review_server = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(review_server)


def manifest() -> dict[str, object]:
    item = {
        "slotId": "candidate_01",
        "candidateEventId": "menu_selected_candidate",
        "candidateScoreSha256": "1" * 64,
        "candidateWavSha256": "2" * 64,
        "preflightReceiptSha256": "3" * 64,
    }
    content = {
        "contract": review_server.PACK_CONTRACT,
        "themeId": "clean_digital",
        "anchorEventId": "menu_selected",
        "productionTarget": {"eventId": "menu_selected", "styleId": "clean_digital"},
        "productionReachable": False,
        "items": [item],
    }
    package_hash = sha256(review_server.canonical_json_bytes(content)).hexdigest()
    return {
        "contract": content["contract"],
        "packageId": f"system_review_{package_hash[:16]}",
        "packageSha256": package_hash,
        "themeId": content["themeId"],
        "anchorEventId": content["anchorEventId"],
        "productionTarget": content["productionTarget"],
        "productionReachable": False,
        "items": [item],
    }


def response(package: dict[str, object]) -> dict[str, object]:
    item = package["items"][0]
    assert isinstance(item, dict)
    return {
        "contract": review_server.REVIEW_CONTRACT,
        "reviewId": "human_review_1",
        "reviewerId": "human_reviewer",
        "packageId": package["packageId"],
        "packageSha256": package["packageSha256"],
        "slotId": item["slotId"],
        "candidateScoreSha256": item["candidateScoreSha256"],
        "candidateWavSha256": item["candidateWavSha256"],
        "preflightReceiptSha256": item["preflightReceiptSha256"],
        "productionTarget": package["productionTarget"],
        "eventClarity": False,
        "causalCoherence": True,
        "comfort": False,
        "repetitionSuitable": False,
        "productionUsable": False,
        "themeCohesive": False,
        "qualityTier": "reject",
        "decisionConfidence": "high",
        "notes": "原始人工文字，",
    }


def test_current_review_contract_accepts_exact_negative_human_truth() -> None:
    package, _ = review_server.validate_manifest(manifest())
    payload = response(package)
    assert review_server.validate_response(payload, package) == payload


def test_manifest_response_and_json_boundaries_fail_closed() -> None:
    package = manifest()
    package["packageSha256"] = "f" * 64
    with pytest.raises(ValueError, match="package hash drift"):
        review_server.validate_manifest(package)

    package, _ = review_server.validate_manifest(manifest())
    rebound = response(package)
    rebound["candidateWavSha256"] = "f" * 64
    with pytest.raises(ValueError, match="candidateWavSha256 rebound"):
        review_server.validate_response(rebound, package)

    with pytest.raises(ValueError, match="duplicate JSON key"):
        review_server.load_strict_json_bytes(b'{"a":1,"a":2}', "fixture")


def test_response_persistence_is_write_once_and_preserves_notes(tmp_path: Path) -> None:
    package, _ = review_server.validate_manifest(manifest())
    payload = response(package)
    destination = tmp_path / "human-response.json"
    review_server.persist_response_write_once(destination, payload)
    assert json.loads(destination.read_text(encoding="utf-8"))["notes"] == payload["notes"]
    with pytest.raises(review_server.ResponseAlreadyExistsError):
        review_server.persist_response_write_once(destination, payload)
