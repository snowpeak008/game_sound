#!/usr/bin/env python3
"""Verify Batch 40 production bytes exactly match the Batch 39 reviewed select."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
RUN_A = ROOT / "outputs/sfx-batch40/select-production-run-a"
RUN_B = ROOT / "outputs/sfx-batch40/select-production-run-b"
REVIEWED = ROOT / "outputs/sfx-batch39/select-designed-run-a/01-select-candidate-a.wav"
REPORT = ROOT / "outputs/sfx-batch40/production-verification.json"
EXPECTED_AUDIO = "81d185083ca248848a74e1d7412e5e822a2882ddef9418de721f551a4d635d1f"
EXPECTED_AUTHORITY = "d2e9fbfa3b65b46622c7690ff9b21c70e2bd1ce091ccaf5fa52d4c115158e3fb"


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def verify(run_a: Path = RUN_A, run_b: Path = RUN_B) -> dict[str, Any]:
    first = json.loads((run_a / "rust-index.json").read_text(encoding="utf-8"))
    second = json.loads((run_b / "rust-index.json").read_text(encoding="utf-8"))
    if first != second:
        raise ValueError("production index is not deterministic")
    expected = {
        "event_id":"select", "style_id":"neutral_clear--balanced",
        "renderer_version":"select-designed-earcon-dsp-v1",
        "reviewed_candidate_sha256":EXPECTED_AUDIO,
        "human_response_sha256":"b4fc746b301aec68b783b3814142d3a180e636e8701cd4aa7a34ba6ca9602007",
        "human_analysis_sha256":"58f235a96398bc6dd05420969b89ce644829c72fa9953b66d7c11fdc2f05dfe6",
        "sound_expression_authority_payload_sha256":EXPECTED_AUTHORITY,
        "qualified_style_count":1, "unlisted_select_styles_qualified":False,
        "ai_role":"classification_only", "machine_scores_can_promote":False,
        "qualification_granted":True,
    }
    for key, value in expected.items():
        if first.get(key) != value:
            raise ValueError(f"promotion identity drift: {key}")
    hashes = [sha256_file(path) for path in (REVIEWED, run_a / first["relative_path"], run_b / first["relative_path"])]
    if hashes != [EXPECTED_AUDIO] * 3:
        raise ValueError("production bytes differ from reviewed select")
    return {"schema_version":"1.0.0","status":"passed","event_id":"select","style_id":"neutral_clear--balanced","audio_sha256":EXPECTED_AUDIO,"sound_expression_authority_payload_sha256":EXPECTED_AUTHORITY,"byte_stable":True,"reviewed_candidate_exact":True,"qualified_style_count":1,"unlisted_select_styles_qualified":False,"ai_role":"classification_only","machine_scores_can_promote":False,"qualification_granted":True}


def main() -> int:
    report = verify()
    REPORT.parent.mkdir(parents=True, exist_ok=True)
    temporary = REPORT.with_suffix(".json.tmp")
    temporary.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    temporary.replace(REPORT)
    print(json.dumps({"status":"passed","reviewedCandidateExact":True}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
