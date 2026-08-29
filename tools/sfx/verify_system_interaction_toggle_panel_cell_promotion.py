#!/usr/bin/env python3
"""Verify production bytes exactly match the three Batch 31 human-reviewed B files."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
RUN_A = ROOT / "outputs/sfx-batch31/production-route-run-a"
RUN_B = ROOT / "outputs/sfx-batch31/production-route-run-b"
REVIEW = ROOT / "outputs/sfx-batch31/toggle-panel-run-a"
REPORT = ROOT / "outputs/sfx-batch31/production-verification.json"
EXPECTED = {
    "toggle_on": ("02-toggle_on-B.wav", "01-toggle_on.wav", "8ee8be902aeadb7ef9cd85741907dbd2f9120f3b3f6a8b674034555b7af10d6e"),
    "toggle_off": ("04-toggle_off-B.wav", "02-toggle_off.wav", "1537ae91c5a2295a0cb4f885e70a6e37d247d3081804d5d9673b2e598698c6e4"),
    "panel_open": ("06-panel_open-B.wav", "03-panel_open.wav", "bdf8dfec326010434d2406d7e73d5ec165d76f5b5d0728c0aa6973a274f95a32"),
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
    if index_a != index_b or index_a["item_count"] != 3:
        raise ValueError("production index is not deterministic or exact")
    if index_a["machine_scores_can_promote"] is not False:
        raise ValueError("machine promotion authority drift")
    results = []
    for event_id, (review_name, production_name, expected_sha) in EXPECTED.items():
        review_sha = sha256_file(REVIEW / review_name)
        production_sha = sha256_file(run_a / production_name)
        mirror_sha = sha256_file(run_b / production_name)
        if review_sha != expected_sha or production_sha != expected_sha or mirror_sha != expected_sha:
            raise ValueError(f"{event_id} production bytes differ from reviewed candidate")
        results.append({"event_id": event_id, "style_id": "neutral_clear--balanced", "audio_sha256": expected_sha, "byte_exact_to_reviewed_candidate": True})
    return {
        "schema_version": "1.0.0",
        "status": "passed",
        "item_count": 3,
        "items": results,
        "byte_stable": True,
        "reviewed_candidate_exact": True,
        "unlisted_cells_qualified": False,
        "machine_scores_can_promote": False,
    }


def main() -> int:
    report = verify()
    temporary = REPORT.with_suffix(".json.tmp")
    temporary.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    temporary.replace(REPORT)
    print(json.dumps({"status": report["status"], "itemCount": 3, "reviewedCandidateExact": True}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
