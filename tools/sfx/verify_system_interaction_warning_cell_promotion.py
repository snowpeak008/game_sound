#!/usr/bin/env python3
"""Verify Batch 38 production bytes exactly match the Batch 37 reviewed warning."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
RUN_A = ROOT / "outputs/sfx-batch38/warning-production-run-a"
RUN_B = ROOT / "outputs/sfx-batch38/warning-production-run-b"
REVIEWED = ROOT / "outputs/sfx-batch37/warning-redesign-run-a/01-warning-redesign-a.wav"
REPORT = ROOT / "outputs/sfx-batch38/production-verification.json"
EXPECTED_AUDIO_SHA256 = "ddad4b42a74822622f12bfd96218d40ad175a23d17babe9c7734d247790f3038"
EXPECTED_SCOPE_SHA256 = "3b78529f36dcf0ff20de7f305d20d8d6e81958c870891c8e2dbc622111f49661"


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def verify(run_a: Path = RUN_A, run_b: Path = RUN_B) -> dict[str, Any]:
    index_a = json.loads((run_a / "rust-index.json").read_text(encoding="utf-8"))
    index_b = json.loads((run_b / "rust-index.json").read_text(encoding="utf-8"))
    if index_a != index_b:
        raise ValueError("production index is not deterministic")
    expected_identity = {
        "event_id": "warning",
        "style_id": "neutral_clear--balanced",
        "renderer_version": "warning-semantic-architecture-redesign-dsp-v1",
        "reviewed_candidate_sha256": EXPECTED_AUDIO_SHA256,
        "human_response_sha256": "36261fb7483b03db8c533ef57f4bdb8ee35cd2bdffa49fe7deea7f56b0960d0e",
        "human_analysis_sha256": "6fd2e6cb2d3adca020657ba569ae7d2ebe89c3f3feb2a6f2b59276df28d349c1",
        "cross_style_semantic_scope_payload_sha256": EXPECTED_SCOPE_SHA256,
    }
    for key, value in expected_identity.items():
        if index_a.get(key) != value:
            raise ValueError(f"promotion identity drift: {key}")
    if (
        index_a.get("qualified_style_count") != 1
        or index_a.get("unlisted_warning_styles_qualified") is not False
        or index_a.get("machine_scores_can_promote") is not False
        or index_a.get("qualification_granted") is not True
    ):
        raise ValueError("promotion authority flags drift")
    production_a = run_a / index_a["relative_path"]
    production_b = run_b / index_a["relative_path"]
    hashes = [sha256_file(path) for path in (REVIEWED, production_a, production_b)]
    if hashes != [EXPECTED_AUDIO_SHA256] * 3:
        raise ValueError("production bytes differ from reviewed warning candidate")
    return {
        "schema_version": "1.0.0",
        "status": "passed",
        "event_id": "warning",
        "style_id": "neutral_clear--balanced",
        "audio_sha256": EXPECTED_AUDIO_SHA256,
        "cross_style_semantic_scope_payload_sha256": EXPECTED_SCOPE_SHA256,
        "byte_stable": True,
        "reviewed_candidate_exact": True,
        "qualified_style_count": 1,
        "unlisted_warning_styles_qualified": False,
        "machine_scores_can_promote": False,
        "qualification_granted": True,
    }


def main() -> int:
    report = verify()
    REPORT.parent.mkdir(parents=True, exist_ok=True)
    temporary = REPORT.with_suffix(".json.tmp")
    temporary.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    temporary.replace(REPORT)
    print(json.dumps({"status": report["status"], "reviewedCandidateExact": True}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
