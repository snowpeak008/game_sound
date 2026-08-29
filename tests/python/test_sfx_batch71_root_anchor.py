from __future__ import annotations

import importlib.util
import hashlib
import json
from pathlib import Path

import pytest


ROOT = Path(__file__).resolve().parents[2]
OUTPUT = ROOT / "outputs/sfx-batch71/chip-retro-menu-select-root-anchor-v1"
HUMAN_RESPONSE_SHA256 = "7656171346d0ac157f4ae05c358f655a7fcee32dc94f45b7e8730fef2ca482ba"


def load_server():
    path = ROOT / "tools/sfx/serve_local_blind_review.py"
    spec = importlib.util.spec_from_file_location("batch71_review_server", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def reject_duplicate_keys(pairs: list[tuple[str, object]]) -> dict[str, object]:
    result: dict[str, object] = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON key: {key}")
        result[key] = value
    return result


def test_root_anchor_response_saves_only_exact_bound_human_judgment() -> None:
    server = load_server()
    manifest = json.loads((OUTPUT / "review-manifest.json").read_text(encoding="utf-8"))
    item = manifest["item"]
    response = {
        "contract": "timbre_system_interaction_root_anchor_human_review_v1",
        "reviewId": "root_review_01",
        "reviewerId": "human_reviewer",
        "reviewedAtUtc": "2026-08-23T00:00:00.000Z",
        "packageId": manifest["packageId"],
        "packageSha256": manifest["packageSha256"],
        "slotId": item["slotId"],
        "scoreSha256": item["scoreSha256"],
        "wavSha256": item["wavSha256"],
        "preflightReceiptSha256": item["preflightReceiptSha256"],
        "rootTarget": manifest["rootTarget"],
        "eventClarity": True,
        "causalCoherence": True,
        "themeIdentityClear": True,
        "comfort": True,
        "repetitionSuitable": True,
        "productionUsable": True,
        "qualityTier": "solid",
        "decisionConfidence": "high",
        "notes": "fixture",
        "humanReviewComplete": True,
        "productionQualificationGranted": False,
    }
    assert server.validate_response(response, manifest) is response
    response["wavSha256"] = "0" * 64
    with pytest.raises(ValueError, match="wavSha256 binding drift"):
        server.validate_response(response, manifest)


def test_saved_root_anchor_rejection_strictly_decodes_and_remains_exactly_bound() -> None:
    server = load_server()
    manifest = json.loads((OUTPUT / "review-manifest.json").read_text(encoding="utf-8"))
    raw = (OUTPUT / "human-response.json").read_bytes()
    assert hashlib.sha256(raw).hexdigest() == HUMAN_RESPONSE_SHA256
    response = json.loads(
        raw.decode("utf-8", errors="strict"),
        object_pairs_hook=reject_duplicate_keys,
    )
    assert server.validate_response(response, manifest) is response
    assert {
        "eventClarity": response["eventClarity"],
        "causalCoherence": response["causalCoherence"],
        "themeIdentityClear": response["themeIdentityClear"],
        "comfort": response["comfort"],
        "repetitionSuitable": response["repetitionSuitable"],
        "productionUsable": response["productionUsable"],
    } == {
        "eventClarity": False,
        "causalCoherence": True,
        "themeIdentityClear": False,
        "comfort": False,
        "repetitionSuitable": False,
        "productionUsable": False,
    }
    assert response["qualityTier"] == "reject"
    assert response["decisionConfidence"] == "high"
    assert response["notes"] == "质量非常差的一声电子音，"
    assert response["productionQualificationGranted"] is False
