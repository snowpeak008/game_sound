#!/usr/bin/env python3
"""Verify Batch 32 production bytes exactly match seven frozen human-reviewed anchors."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
RUN_A = ROOT / "outputs/sfx-batch32/production-route-run-a"
RUN_B = ROOT / "outputs/sfx-batch32/production-route-run-b"
REPORT = ROOT / "outputs/sfx-batch32/production-verification.json"
AUTHORITY_SHA256 = "addef019a02a524c28d8f44ba74328ca1301bc583e87c50f2afb88a28567b804"
EXPECTED = {
    "hover": (ROOT / "outputs/sfx-batch25/non-regression-run-e/02-hover-B.wav", "01-hover.wav", "7fa68ef164a8d74bb4c323824a43c06b2075ea6d4a28f77186d13d8035223080"),
    "progress_increment": (ROOT / "outputs/sfx-batch25/non-regression-run-e/06-progress_increment-B.wav", "02-progress_increment.wav", "778cefb3d4efb6e95b254bda9b5c9d8ebced3afa49fe6bffea73b32868ad9d88"),
    "workflow_step_advanced": (ROOT / "outputs/sfx-batch25/non-regression-run-e/08-workflow_step_advanced-B.wav", "03-workflow_step_advanced.wav", "72e3a374202c662660051b36dcd0c036d4a9df6a10ec4a1fbce4a2165a35fddb"),
    "delete_commit": (ROOT / "outputs/sfx-batch22/system-interaction-v2-final-review-v1/04-delete_commit.wav", "04-delete_commit.wav", "4c9db776954138a893d9d3a7dbc13c8f75641bb5dd516f9d2541b43dd950fcae"),
    "panel_close": (ROOT / "outputs/sfx-batch22/system-interaction-v2-final-review-v1/06-panel_close.wav", "05-panel_close.wav", "61132a5f03a0264a4fa57ca8e76c906e4ea4b5273cdb55cb0c01cf3043fed1eb"),
    "denied": (ROOT / "outputs/sfx-batch21/system-interaction-event-grammar-v1/review/10-denied.wav", "06-denied.wav", "1378ad230182849112b264dabf3a98eff9c530efd41843f908fcb242e4719c20"),
    "achievement": (ROOT / "outputs/sfx-batch21/system-interaction-event-grammar-v1/review/11-achievement.wav", "07-achievement.wav", "448f1e3334ee2c6ca837b633ee93d418e089c6f197e89ca97fb7d59fef43b047"),
}


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def verify(run_a: Path = RUN_A, run_b: Path = RUN_B) -> dict[str, Any]:
    index_a = json.loads((run_a / "rust-index.json").read_text(encoding="utf-8"))
    index_b = json.loads((run_b / "rust-index.json").read_text(encoding="utf-8"))
    if index_a != index_b or index_a["item_count"] != 7:
        raise ValueError("production index is not deterministic or exact")
    if index_a["reviewed_anchor_expansion_payload_sha256"] != AUTHORITY_SHA256:
        raise ValueError("reviewed anchor authority hash drift")
    if index_a["machine_scores_can_promote"] is not False or index_a["qualification_granted_for_unlisted_cells"] is not False:
        raise ValueError("promotion authority drift")
    results = []
    for event_id, (review_path, production_name, expected_sha) in EXPECTED.items():
        review_sha = sha256_file(review_path)
        production_sha = sha256_file(run_a / production_name)
        mirror_sha = sha256_file(run_b / production_name)
        if review_sha != expected_sha or production_sha != expected_sha or mirror_sha != expected_sha:
            raise ValueError(f"{event_id} production bytes differ from reviewed candidate")
        results.append({
            "event_id": event_id,
            "style_id": "neutral_clear--balanced",
            "audio_sha256": expected_sha,
            "byte_exact_to_reviewed_candidate": True,
        })
    return {
        "schema_version": "1.0.0",
        "status": "passed",
        "item_count": 7,
        "items": results,
        "byte_stable": True,
        "reviewed_candidate_exact": True,
        "unlisted_cells_qualified": False,
        "machine_scores_can_promote": False,
    }


def main() -> int:
    report = verify()
    REPORT.parent.mkdir(parents=True, exist_ok=True)
    temporary = REPORT.with_suffix(".json.tmp")
    temporary.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    temporary.replace(REPORT)
    print(json.dumps({"status": report["status"], "itemCount": 7, "reviewedCandidateExact": True}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
