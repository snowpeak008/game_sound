#!/usr/bin/env python3
"""Verify Batch 30 gain-only notification cell promotion."""

from __future__ import annotations

import hashlib
import importlib.util
import json
from pathlib import Path
from typing import Any

import numpy as np


ROOT = Path(__file__).resolve().parents[2]
RUN_A = ROOT / "outputs/sfx-batch30/production-route-run-a"
RUN_B = ROOT / "outputs/sfx-batch30/production-route-run-b"
BASELINE = ROOT / "outputs/sfx-batch28/production-route-run-a"
REVIEWED = ROOT / "outputs/sfx-batch29/notification-run-a/02-notification-B.wav"
REPORT = ROOT / "outputs/sfx-batch30/automatic-verification.json"
EXPECTED_NOTIFICATION_SHA256 = "d04e09108279f3571695a101280b879c13f38f954a46b7259cff7b1214df343b"
EXPECTED_OVERRIDE_SHA256 = "d7ef910bfa296f237fd92b1abca9f703cc07f548044494a60d1fb92aec2ffa2a"


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    require(spec is not None and spec.loader is not None, f"cannot load {name}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def verify(run_a: Path = RUN_A, run_b: Path = RUN_B) -> dict[str, Any]:
    index_a = json.loads((run_a / "rust-index.json").read_text(encoding="utf-8"))
    index_b = json.loads((run_b / "rust-index.json").read_text(encoding="utf-8"))
    require(index_a == index_b, "production index is not deterministic")
    require(index_a["item_count"] == 4 and len(index_a["items"]) == 4, "item closure drift")
    require(index_a["machine_scores_can_promote"] is False, "machine promotion authority drift")
    require(index_a["gain_db_milli"] == 1_500, "gain policy drift")
    require(index_a["event_style_override_sha256"] == EXPECTED_OVERRIDE_SHA256, "override binding drift")

    old_event_hashes: dict[str, str] = {}
    for filename in ("01-confirm.wav", "02-error.wav", "03-warning.wav"):
        old_hash = sha256_file(BASELINE / filename)
        require(sha256_file(run_a / filename) == old_hash, f"{filename} changed from Batch 28")
        require(sha256_file(run_b / filename) == old_hash, f"{filename} is not byte-stable")
        old_event_hashes[filename] = old_hash

    production = run_a / "04-notification.wav"
    require(sha256_file(production) == EXPECTED_NOTIFICATION_SHA256, "notification production hash drift")
    require(sha256_file(run_b / "04-notification.wav") == EXPECTED_NOTIFICATION_SHA256, "notification is not byte-stable")

    metrics_helper = load_module(
        "batch30_metrics", ROOT / "tools/sfx/build_system_interaction_non_regression_review.py"
    )
    timing_helper = load_module(
        "batch30_timing", ROOT / "tools/sfx/build_system_interaction_notification_crispness_review.py"
    )
    reviewed_samples, _ = metrics_helper.read_samples(REVIEWED)
    production_samples, _ = metrics_helper.read_samples(production)
    require(reviewed_samples.shape == production_samples.shape, "gain-only promotion changed sample geometry")
    gain = 10.0 ** (1.5 / 20.0)
    gain_mapping_error = float(np.max(np.abs(production_samples - reviewed_samples * gain)))
    pcm24_lsb = 1.0 / 8_388_607.0
    require(gain_mapping_error <= 2.0 * pcm24_lsb, "gain-only mapping exceeds two PCM24 LSB")
    correlation = float(np.corrcoef(reviewed_samples.ravel(), production_samples.ravel())[0, 1])
    require(correlation >= 0.999999999, "waveform shape drift")

    reviewed_metrics = metrics_helper.metrics(REVIEWED)
    production_metrics = metrics_helper.metrics(production)
    require(abs(production_metrics["peak_dbfs"] - -8.0) <= 0.01, "production peak drift")
    require(abs((production_metrics["active_rms_dbfs"] - reviewed_metrics["active_rms_dbfs"]) - 1.5) <= 0.001, "active RMS is not gain-only")
    require(production_metrics["clip_sample_count"] == 0, "production output clipped")
    reviewed_timing = timing_helper.perceptual_timing(reviewed_samples)
    production_timing = timing_helper.perceptual_timing(production_samples)
    require(
        reviewed_timing["onset_ms"] == production_timing["onset_ms"]
        and reviewed_timing["energy_95_ms"] == production_timing["energy_95_ms"]
        and reviewed_timing["onset_count"] == production_timing["onset_count"],
        "gain-only promotion changed event timing",
    )
    require(
        abs(reviewed_timing["spectral_centroid_hz"] - production_timing["spectral_centroid_hz"])
        <= 0.001,
        "gain-only promotion changed spectral shape",
    )

    return {
        "schema_version": "1.0.0",
        "status": "passed",
        "qualified_cell": {
            "event_id": "notification",
            "style_id": "neutral_clear--balanced",
            "production_sha256": EXPECTED_NOTIFICATION_SHA256,
            "reviewed_candidate_sha256": sha256_file(REVIEWED),
            "gain_db": 1.5,
        },
        "production_metrics": production_metrics,
        "reviewed_metrics": reviewed_metrics,
        "perceptual_timing": production_timing,
        "gain_mapping_max_error": gain_mapping_error,
        "gain_mapping_max_error_pcm24_lsb": gain_mapping_error / pcm24_lsb,
        "waveform_correlation": correlation,
        "old_event_hashes_unchanged": old_event_hashes,
        "byte_stable": True,
        "unreviewed_notification_styles_qualified": False,
        "machine_scores_can_promote": False,
    }


def main() -> int:
    report = verify()
    temporary = REPORT.with_suffix(".json.tmp")
    temporary.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    temporary.replace(REPORT)
    print(json.dumps({"status": report["status"], "qualifiedCell": report["qualified_cell"], "byteStable": True}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
