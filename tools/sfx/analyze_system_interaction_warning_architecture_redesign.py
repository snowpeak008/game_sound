#!/usr/bin/env python3
"""Gate Batch 37 on material architecture differences before human review."""

from __future__ import annotations

import json
from pathlib import Path
import sys
from typing import Any

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

from tools.sfx.build_system_interaction_warning_semantic_review import (  # noqa: E402
    dbfs,
    read_pcm24,
    sha256_file,
    write_json_atomic,
)


RUN_A = ROOT / "outputs/sfx-batch37/warning-redesign-run-a"
RUN_B = ROOT / "outputs/sfx-batch37/warning-redesign-run-b"
GUARDRAILS = ROOT / "plan/sfx-production-platform/BATCH37-warning-semantic-redesign-guardrails.json"
HISTORICAL_RUNS = (
    ROOT / "outputs/sfx-batch35/warning-semantic-run-a",
    ROOT / "outputs/sfx-batch36/warning-timbre-run-a",
)
DIMENSIONS = (
    "event_grouping",
    "onset_count",
    "source_layer_topology",
    "pitch_contour_topology",
    "envelope_topology",
    "closure_behavior",
)
FAILED_BATCH36_SIGNATURE = {
    "event_grouping": "short_short_long",
    "onset_count": 3,
    "source_layer_topology": "primary_tone_plus_octave_body_plus_harmonic",
    "pitch_contour_topology": "same_same_descending_final",
    "envelope_topology": "three_soft_tonal_pulses",
    "closure_behavior": "descending_tonal_release",
}


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def signature_distance(first: dict[str, Any], second: dict[str, Any]) -> int:
    return sum(first[key] != second[key] for key in DIMENSIONS)


def mono(samples: np.ndarray) -> np.ndarray:
    return np.mean(samples, axis=1)


def correlation(first: np.ndarray, second: np.ndarray) -> float:
    length = min(len(first), len(second))
    require(length > 1, "audio too short for correlation")
    value = float(np.corrcoef(first[:length], second[:length])[0, 1])
    require(np.isfinite(value), "audio correlation is not finite")
    return abs(value)


def active_region_count(samples: np.ndarray) -> int:
    block = 480
    envelope = np.array([
        float(np.sqrt(np.mean(samples[index : index + block] ** 2)))
        for index in range(0, len(samples), block)
    ])
    active = envelope > 10.0 ** (-36.0 / 20.0)
    for index in range(1, len(active) - 1):
        if not active[index] and active[index - 1] and active[index + 1]:
            active[index] = True
    return int(active[0]) + int(np.sum(active[1:] & ~active[:-1]))


def analyze(run_a: Path = RUN_A, run_b: Path = RUN_B) -> dict[str, Any]:
    guardrails = json.loads(GUARDRAILS.read_text(encoding="utf-8"))
    require(guardrails["minimum_dimensions_changed_from_failed_family"] == 4, "guardrail threshold drift")
    require(guardrails["minimum_pairwise_dimensions_changed"] == 2, "pairwise threshold drift")
    require(guardrails["maximum_next_human_candidates"] == 3, "human budget drift")
    require(guardrails["automatic_retry_after_human_failure"] is False, "retry authority drift")
    require(guardrails["machine_can_grant_semantic_qualification"] is False, "machine authority drift")

    index_a_path = run_a / "rust-index.json"
    index_b_path = run_b / "rust-index.json"
    index = json.loads(index_a_path.read_text(encoding="utf-8"))
    require(index == json.loads(index_b_path.read_text(encoding="utf-8")), "Rust index is not deterministic")
    require(index["package_id"] == "sfx-batch37-warning-semantic-architecture-redesign-v1", "package drift")
    require(index["renderer_version"] == "warning-semantic-architecture-redesign-dsp-v1", "renderer drift")
    require(index["retired_renderer_version"] in guardrails["retired_renderer_versions"], "retired renderer drift")
    require(index["revoked_isolated_authority"] in guardrails["revoked_isolated_authorities"], "revoked authority drift")
    require(index["candidate_count"] == 3 and len(index["items"]) == 3, "candidate denominator drift")
    require(index["model_generation_used"] is False and index["external_asset_used"] is False, "generation boundary drift")
    require(index["human_review_package_created"] is False, "human review was created before the difference gate")
    require(index["machine_scores_can_promote"] is False and index["qualification_granted"] is False, "authority drift")

    historical_paths = [path for root in HISTORICAL_RUNS for path in sorted(root.glob("*.wav"))]
    require(len(historical_paths) == 6, "historical warning denominator drift")
    historical_hashes = {sha256_file(path) for path in historical_paths}
    historical_audio = [(path.name, mono(read_pcm24(path)[0])) for path in historical_paths]

    signatures: list[dict[str, Any]] = []
    current_audio: list[tuple[str, np.ndarray]] = []
    current_hashes: set[str] = set()
    items = []
    for item in index["items"]:
        signature = item["architecture_signature"]
        require(set(signature) == set(DIMENSIONS), "architecture signature shape drift")
        changed = [key for key in DIMENSIONS if signature[key] != FAILED_BATCH36_SIGNATURE[key]]
        require(changed == item["changed_dimensions_from_failed_batch36"], "declared architecture changes drift")
        require(
            len(changed) >= guardrails["minimum_dimensions_changed_from_failed_family"],
            "candidate remains a parameter-only Batch 36 variant",
        )
        path_a = run_a / item["relative_path"]
        path_b = run_b / item["relative_path"]
        audio_hash = sha256_file(path_a)
        require(audio_hash == sha256_file(path_b), "candidate is not byte-stable")
        require(audio_hash not in historical_hashes, "candidate repeats historical warning audio")
        require(audio_hash not in current_hashes, "candidate duplicates another redesign audio")
        current_hashes.add(audio_hash)
        samples, contract = read_pcm24(path_a)
        require(contract["sample_rate_hz"] == 48_000, "sample rate drift")
        require(contract["channels"] == 2 and contract["sample_width_bits"] == 24, "PCM contract drift")
        require(contract["duration_ms"] == float(item["target_ms"]), "duration drift")
        peak = float(np.max(np.abs(samples)))
        rms = float(np.sqrt(np.mean(samples * samples)))
        require(peak < 1.0 and -30.0 <= dbfs(rms) <= -16.0, "signal safety drift")
        mono_audio = mono(samples)
        historical_correlations = [correlation(mono_audio, audio) for _, audio in historical_audio]
        max_historical_correlation = max(historical_correlations)
        require(max_historical_correlation < 0.20, "candidate remains too correlated with a failed historical waveform")
        regions = active_region_count(mono_audio)
        require(regions >= 2, "candidate has no material temporal architecture")
        signatures.append(signature)
        current_audio.append((item["candidate_id"], mono_audio))
        items.append({
            **item,
            "audio_sha256": audio_hash,
            "audio_contract": contract,
            "peak_dbfs": dbfs(peak),
            "whole_file_rms_dbfs": dbfs(rms),
            "active_region_count": regions,
            "architecture_dimensions_changed_from_batch36": changed,
            "architecture_dimension_change_count": len(changed),
            "max_absolute_waveform_correlation_to_batch35_36": max_historical_correlation,
            "byte_stable": True,
            "technical_passed": True,
            "architecture_difference_gate_passed": True,
        })

    pairwise = []
    for first_index in range(len(signatures)):
        for second_index in range(first_index + 1, len(signatures)):
            distance = signature_distance(signatures[first_index], signatures[second_index])
            audio_correlation = correlation(current_audio[first_index][1], current_audio[second_index][1])
            require(distance >= guardrails["minimum_pairwise_dimensions_changed"], "redesign candidates share one architecture")
            require(audio_correlation < 0.20, "redesign candidates are waveform-near-duplicates")
            pairwise.append({
                "first_candidate_id": current_audio[first_index][0],
                "second_candidate_id": current_audio[second_index][0],
                "architecture_dimension_distance": distance,
                "absolute_waveform_correlation": audio_correlation,
                "passed": True,
            })

    return {
        "schema_version": "1.0.0",
        "analysis_id": "sfx-batch37-warning-semantic-architecture-difference-gate-v1",
        "package_id": index["package_id"],
        "guardrail_sha256": sha256_file(GUARDRAILS),
        "run_a_index_sha256": sha256_file(index_a_path),
        "run_b_index_sha256": sha256_file(index_b_path),
        "historical_warning_audio_count": len(historical_hashes),
        "items": items,
        "pairwise": pairwise,
        "summary": {
            "candidate_count": 3,
            "byte_stable_count": 3,
            "historical_audio_non_repeat_count": 3,
            "technical_pass_count": 3,
            "architecture_difference_pass_count": 3,
            "pairwise_material_difference_pass_count": 3,
            "retired_renderer_reused": False,
            "parameter_only_candidate_count": 0,
            "architecture_difference_gate_passed": True,
            "eligible_for_at_most_one_bounded_human_review": True,
            "semantic_identity_machine_proven": False,
        },
        "human_review_package_created": False,
        "machine_scores_can_promote": False,
        "qualification_granted": False,
    }


def main() -> int:
    report = analyze()
    write_json_atomic(RUN_A / "automatic-analysis.json", report)
    print(json.dumps({"status": "warning_architecture_difference_gate_passed", **report["summary"]}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
