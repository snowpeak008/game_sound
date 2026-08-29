#!/usr/bin/env python3
"""Run the frozen advisory A/B screen for Batch 26 select timbre repair."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import sys


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "sfx"))

import calibrate_sfx_perceptual_gate as gate  # noqa: E402


POSITIVE = "A compact interface selection press: one muted tactile button contact and damped landing, with no rejection tone."
CONFUSERS = [
    "A descending rejection or error tone.",
    "A musical instrument strike.",
    "A resonant drum hit.",
    "Two separate mouse clicks.",
    "An explosion or heavy impact.",
]


def canonical_bytes(value: object) -> bytes:
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--audio-root", type=Path, required=True)
    parser.add_argument("--clap-root", type=Path, required=True)
    parser.add_argument("--audiobox-root", type=Path, required=True)
    parser.add_argument("--python-packages", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    root = args.audio_root.resolve()
    rows = []
    for side, filename, duration_ms in (("A", "01-select-A.wav", 280), ("B", "02-select-B.wav", 240)):
        path = root / filename
        gate.require(path.is_file(), f"missing {side} audio")
        rows.append(
            {
                "trial_id": f"batch26-select-{side.lower()}",
                "side": side,
                "scenario_id": "select",
                "category": "ui",
                "seed": 0,
                "duration_ms": duration_ms,
                "evaluation_positive_caption": POSITIVE,
                "confuser_captions": CONFUSERS,
                "audio_path": str(path),
                "artifact_sha256": gate.sha256_file(path),
                "signal_qa_passed": True,
                "qualification_granted": False,
            }
        )
    gate.evaluate_clap(rows, args.clap_root.resolve())
    gate.evaluate_audiobox(rows, args.audiobox_root.resolve(), args.python_packages.resolve())
    gate.add_structural_metrics(rows)
    a, b = rows
    for row in rows:
        row.pop("audio_path")
    summary = {
        "candidate_clap_margin_improved": b["clap_semantic_margin"] > a["clap_semantic_margin"],
        "candidate_audiobox_pq_not_lower": b["audiobox_pq"] >= a["audiobox_pq"],
        "candidate_audiobox_cu_drop": a["audiobox_cu"] - b["audiobox_cu"],
        "candidate_audiobox_cu_drop_within_tolerance": a["audiobox_cu"] - b["audiobox_cu"] <= 0.25,
        "both_structural_passed": a["structural_check_passed"] and b["structural_check_passed"],
    }
    summary["internal_prefilter_passed"] = all(
        (
            summary["candidate_clap_margin_improved"],
            summary["candidate_audiobox_pq_not_lower"],
            summary["candidate_audiobox_cu_drop_within_tolerance"],
            summary["both_structural_passed"],
        )
    )
    report = {
        "schema_version": "1.0.0",
        "report_id": "batch26-select-timbre-advisory-comparison-v1",
        "item_count": 2,
        "items": rows,
        "summary": summary,
        "perceptual_quality_granted": False,
        "qualification_granted": False,
    }
    report["report_payload_sha256"] = hashlib.sha256(canonical_bytes(report)).hexdigest()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(summary))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
