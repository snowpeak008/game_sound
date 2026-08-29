#!/usr/bin/env python3
"""Run the frozen Batch 25 advisory perceptual screen over Rust DSP candidates."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import sys


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "sfx"))

import calibrate_sfx_perceptual_gate as gate  # noqa: E402


CASES = [
    (
        "hover",
        "02-hover-B.wav",
        180,
        "A subtle neutral interface hover cue: one very light air-edge touch, short and quiet, with no confirmation melody.",
        [
            "An interface confirmation chime.",
            "A descending interface error tone.",
            "A sharp metal snap or spring.",
            "A musical note or phrase.",
            "Random noise with no recognizable event.",
        ],
    ),
    (
        "select",
        "04-select-B.wav",
        280,
        "A compact interface selection press: one muted tactile button contact and damped landing, with no rejection tone.",
        [
            "A descending rejection or error tone.",
            "A musical instrument strike.",
            "A resonant drum hit.",
            "Two separate mouse clicks.",
            "An explosion or heavy impact.",
        ],
    ),
    (
        "progress_increment",
        "06-progress_increment-B.wav",
        360,
        "A compact interface progress increment: one restrained forward step with brief motion and a single landing, not a completion sound.",
        [
            "A completion or success chime.",
            "A continuous loading loop.",
            "An isolated meaningless click.",
            "An interface error tone.",
            "Random noise with no recognizable event.",
        ],
    ),
    (
        "workflow_step_advanced",
        "08-workflow_step_advanced-B.wav",
        720,
        "A compact workflow step advance: one short forward motion followed by one damped landing, with no reward melody.",
        [
            "Continuous scrolling or rolling noise.",
            "Chaotic repeated clicks.",
            "A completion reward chime.",
            "A steady ambience or loop.",
            "A musical phrase.",
        ],
    ),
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
    audio_root = args.audio_root.resolve()
    rows = []
    for ordinal, (event_id, filename, duration_ms, positive, confusers) in enumerate(CASES, 1):
        path = audio_root / filename
        gate.require(path.is_file(), f"candidate missing: {filename}")
        rows.append(
            {
                "trial_id": f"batch25-candidate-{ordinal}",
                "scenario_id": event_id,
                "category": "ui",
                "seed": 0,
                "duration_ms": duration_ms,
                "evaluation_positive_caption": positive,
                "confuser_captions": confusers,
                "audio_path": str(path),
                "artifact_sha256": gate.sha256_file(path),
                "signal_qa_passed": True,
                "qualification_granted": False,
            }
        )
    gate.evaluate_clap(rows, args.clap_root.resolve())
    gate.evaluate_audiobox(rows, args.audiobox_root.resolve(), args.python_packages.resolve())
    gate.add_structural_metrics(rows)
    calibration_threshold = 0.09302336931228637
    for row in rows:
        row["calibrated_clap_threshold"] = calibration_threshold
        row["calibrated_clap_passed"] = row["clap_semantic_margin"] >= calibration_threshold
        row["audiobox_prefilter_passed"] = min(row["audiobox_pq"], row["audiobox_cu"]) >= 6.0
        row.pop("audio_path")
    report = {
        "schema_version": "1.0.0",
        "report_id": "batch25-system-interaction-advisory-perceptual-screen-v1",
        "evaluator_profile": "sfx-perceptual-gate-calibration-v1-advisory-outside-calibrated-scenario-set",
        "item_count": 4,
        "items": rows,
        "structural_pass_count": sum(row["structural_check_passed"] for row in rows),
        "audiobox_prefilter_pass_count": sum(row["audiobox_prefilter_passed"] for row in rows),
        "calibrated_clap_pass_count": sum(row["calibrated_clap_passed"] for row in rows),
        "semantic_prefilter_inconclusive": True,
        "reason": "hover_select_progress_workflow_were_not_in_the_frozen_clap_human_calibration_set",
        "user_review_allowed_only_by_explicit_bounded_request": True,
        "perceptual_quality_granted": False,
        "qualification_granted": False,
    }
    report["report_payload_sha256"] = hashlib.sha256(canonical_bytes(report)).hexdigest()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(
        json.dumps(
            {
                "structuralPassCount": report["structural_pass_count"],
                "audioboxPrefilterPassCount": report["audiobox_prefilter_pass_count"],
                "calibratedClapPassCount": report["calibrated_clap_pass_count"],
                "semanticPrefilterInconclusive": True,
                "qualificationGranted": False,
            }
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
