#!/usr/bin/env python3
"""Verify two 128-profile Rust palette matrices and rank a bounded human calibration set."""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import statistics
import wave
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
REGISTRY_PATH = ROOT / "outputs/sfx-batch16/system-interaction-style-registry-v1.json"
CANDIDATE_RUNTIME_PATH = ROOT / "schemas/sfx/qualification/system-interaction-style-candidate-runtime.v1.json"
BALANCED_QUALIFICATION_PATH = ROOT / "outputs/sfx-batch16/system-interaction-style-qualification-v1.json"
EVENT_REGISTRY_PATH = ROOT / "schemas/sfx/qualification/system-interaction-event-registry.v2.json"
PROTOCOL_PATH = ROOT / "schemas/sfx/qualification/system-interaction-palette-qualification.v1.json"

CONTROL_DIRECTIONS = {
    "soft_color": {"brightness_milli": -1, "transient_hardness_milli": -1, "attack_ms": 1, "decay_ms": 1, "tail_ms": 1, "saturation_milli": -1},
    "bright_color": {"brightness_milli": 1, "transient_hardness_milli": 1, "attack_ms": -1, "modulation_depth_milli": 1, "texture_milli": 1},
    "dark_color": {"brightness_milli": -1, "decay_ms": 1, "modulation_depth_milli": -1, "tail_ms": 1, "saturation_milli": 1},
    "compact": {"transient_hardness_milli": 1, "attack_ms": -1, "decay_ms": -1, "stereo_width_milli": -1, "tail_ms": -1, "texture_milli": -1},
    "spacious": {"decay_ms": 1, "modulation_depth_milli": 1, "stereo_width_milli": 1, "tail_ms": 1, "texture_milli": 1},
    "restrained": {"transient_hardness_milli": -1, "decay_ms": -1, "modulation_depth_milli": -1, "stereo_width_milli": -1, "saturation_milli": -1, "texture_milli": -1},
    "expressive": {"brightness_milli": 1, "transient_hardness_milli": 1, "modulation_depth_milli": 1, "stereo_width_milli": 1, "saturation_milli": 1, "texture_milli": 1},
}


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def load_authorities() -> tuple[dict[str, Any], dict[str, Any], dict[str, Any]]:
    protocol = json.loads(PROTOCOL_PATH.read_text(encoding="utf-8"))
    registry = json.loads(REGISTRY_PATH.read_text(encoding="utf-8"))
    events = json.loads(EVENT_REGISTRY_PATH.read_text(encoding="utf-8"))
    require(protocol["machine_scores_can_promote"] is False, "protocol permits machine promotion")
    require(protocol["production_exposure_allowed"] is False, "protocol exposes candidates")
    require(registry["registry_payload_sha256"] == protocol["source_registry_payload_sha256"], "registry binding drift")
    require(sha256_file(CANDIDATE_RUNTIME_PATH) == protocol["candidate_runtime_file_sha256"], "candidate runtime binding drift")
    require(sha256_file(BALANCED_QUALIFICATION_PATH) == protocol["balanced_qualification_file_sha256"], "balanced qualification binding drift")
    require(sha256_file(EVENT_REGISTRY_PATH) == protocol["event_registry_file_sha256"], "event registry binding drift")
    require(registry["style_profile_count"] == protocol["expected_profile_count"], "profile denominator drift")
    require([value["archetype_id"] for value in registry["profiles"][::8]] == protocol["archetype_ids"], "archetype order drift")
    require([value["palette_id"] for value in registry["profiles"][:8]] == protocol["palette_ids"], "palette order drift")
    event_map = {event["event_id"]: event for event in events["events"]}
    require(all(event_id in event_map for event_id in protocol["event_ids"]), "event binding drift")
    return protocol, registry, event_map


def validate_index(path: Path, protocol: dict[str, Any], profiles: dict[str, Any]) -> dict[str, Any]:
    index = json.loads((path / "rust-index.json").read_text(encoding="utf-8"))
    require(set(index) == {
        "schema_version", "renderer_version", "source_registry_payload_sha256",
        "event_ids", "event_count", "style_count", "candidate_style_count",
        "expected_item_count", "items", "qualification_granted", "production_exposure_allowed",
    }, "Rust index fields drift")
    require(index["schema_version"] == "1.0.0", "Rust index schema drift")
    require(index["renderer_version"] == protocol["renderer_version"], "renderer version drift")
    require(index["source_registry_payload_sha256"] == protocol["source_registry_payload_sha256"], "index registry binding drift")
    require(index["event_ids"] == protocol["event_ids"], "index events drift")
    require(index["event_count"] == 3 and index["style_count"] == 128, "index denominator drift")
    require(index["candidate_style_count"] == 112, "candidate denominator drift")
    require(index["expected_item_count"] == protocol["expected_trial_count_per_run"], "trial denominator drift")
    require(len(index["items"]) == protocol["expected_trial_count_per_run"], "item denominator drift")
    require(index["qualification_granted"] is False and index["production_exposure_allowed"] is False, "index pre-grants qualification")
    expected_pairs = {(event_id, style_id) for event_id in protocol["event_ids"] for style_id in profiles}
    actual_pairs = {(item.get("event_id"), item.get("style_id")) for item in index["items"]}
    require(actual_pairs == expected_pairs and len(actual_pairs) == len(index["items"]), "index pair closure drift")
    for item in index["items"]:
        require(set(item) == {
            "event_id", "style_id", "label_zh", "target_peak_dbfs", "expected_onset_count",
            "direction", "style_fingerprint", "relative_path", "frames",
        }, "index item fields drift")
        profile = profiles[item["style_id"]]
        require(item["style_fingerprint"] == profile["profile_fingerprint"], "profile fingerprint rebinding")
        relative = Path(item["relative_path"])
        require(not relative.is_absolute() and ".." not in relative.parts and relative.suffix == ".wav", "unsafe audio path")
        require((path / relative).is_file(), "audio file missing")
    return index


def decode_wav(path: Path) -> tuple[list[float], list[float], dict[str, Any]]:
    with wave.open(str(path), "rb") as handle:
        channels = handle.getnchannels()
        sample_width = handle.getsampwidth()
        sample_rate = handle.getframerate()
        frames = handle.getnframes()
        compression = handle.getcomptype()
        raw = handle.readframes(frames)
    require((channels, sample_width, sample_rate, compression) == (2, 3, 48_000, "NONE"), "WAV contract drift")
    require(len(raw) == frames * 6, "WAV byte denominator drift")
    samples: list[float] = []
    clip_count = 0
    for index in range(0, len(raw), 3):
        value = raw[index] | raw[index + 1] << 8 | raw[index + 2] << 16
        if value & 0x800000:
            value -= 1 << 24
        clip_count += abs(value) >= 8_388_607
        samples.append(value / 8_388_608.0)
    left = samples[0::2]
    right = samples[1::2]
    peak = max(abs(value) for value in samples)
    dc = max(abs(sum(left) / len(left)), abs(sum(right) / len(right)))
    return left, right, {
        "sample_rate_hz": sample_rate,
        "channels": channels,
        "sample_width_bits": sample_width * 8,
        "frames": frames,
        "peak_dbfs": 20.0 * math.log10(peak),
        "clip_sample_count": clip_count,
        "dc_offset_max": dc,
    }


def acoustic_features(left: list[float], right: list[float]) -> tuple[list[float], dict[str, float]]:
    mono = [(a + b) * 0.5 for a, b in zip(left, right, strict=True)]
    mono_rms = math.sqrt(sum(value * value for value in mono) / len(mono))
    first_difference_rms = math.sqrt(
        sum((mono[index] - mono[index - 1]) ** 2 for index in range(1, len(mono)))
        / (len(mono) - 1)
    )
    mid_rms = math.sqrt(sum((a + b) ** 2 for a, b in zip(left, right, strict=True)) / len(left))
    side_rms = math.sqrt(sum((a - b) ** 2 for a, b in zip(left, right, strict=True)) / len(left))
    return mono, {
        "brightness_proxy": first_difference_rms / max(mono_rms, 1e-12),
        "stereo_width_proxy": side_rms / max(mid_rms, 1e-12),
    }


def correlation_and_delta(left: list[float], right: list[float]) -> tuple[float, float]:
    require(len(left) == len(right), "comparison frame drift")
    left_energy = sum(value * value for value in left)
    right_energy = sum(value * value for value in right)
    correlation = sum(a * b for a, b in zip(left, right, strict=True)) / math.sqrt(left_energy * right_energy)
    delta_rms = math.sqrt(sum((a - b) ** 2 for a, b in zip(left, right, strict=True)) / len(left))
    baseline_rms = math.sqrt(right_energy / len(right))
    return correlation, delta_rms / max(baseline_rms, 1e-12)


def controls_pass(profile: dict[str, Any], balanced: dict[str, Any], minimum_changed: int) -> bool:
    palette = profile["palette_id"]
    directions = CONTROL_DIRECTIONS[palette]
    controls = profile["resolved_controls"]
    base = balanced["resolved_controls"]
    if len(profile["changed_controls_from_balanced"]) < minimum_changed:
        return False
    for key, direction in directions.items():
        difference = controls[key] - base[key]
        if difference != 0 and (difference > 0) != (direction > 0):
            return False
    return True


def analyze(run_a: Path, run_b: Path) -> dict[str, Any]:
    protocol, registry, events = load_authorities()
    profiles = {profile["style_id"]: profile for profile in registry["profiles"]}
    index_a = validate_index(run_a, protocol, profiles)
    index_b = validate_index(run_b, protocol, profiles)
    items_a = {(item["event_id"], item["style_id"]): item for item in index_a["items"]}
    items_b = {(item["event_id"], item["style_id"]): item for item in index_b["items"]}
    thresholds = protocol["automatic_thresholds"]
    decoded: dict[tuple[str, str], tuple[list[float], dict[str, float]]] = {}
    technical_pass_count = 0
    deterministic_match_count = 0
    audio_hashes = set()
    per_item = []
    for key, item in items_a.items():
        audio_a = run_a / item["relative_path"]
        audio_b = run_b / items_b[key]["relative_path"]
        hash_a = sha256_file(audio_a)
        hash_b = sha256_file(audio_b)
        deterministic_match_count += hash_a == hash_b
        audio_hashes.add(hash_a)
        left, right, wav_metrics = decode_wav(audio_a)
        require(wav_metrics["frames"] == item["frames"], "index/WAV frame drift")
        event = events[item["event_id"]]
        onset_rms = []
        mono, features = acoustic_features(left, right)
        for pulse in event["pulses"]:
            start = round(pulse["start_ms"] * 48_000 / 1_000)
            end = min(len(mono), start + round(0.035 * 48_000))
            onset_rms.append(math.sqrt(sum(value * value for value in mono[start:end]) / max(1, end - start)))
        technical_passed = (
            abs(wav_metrics["peak_dbfs"] - item["target_peak_dbfs"]) <= thresholds["target_peak_tolerance_db"]
            and wav_metrics["clip_sample_count"] == 0
            and wav_metrics["dc_offset_max"] <= thresholds["maximum_dc_offset"]
            and len(onset_rms) == item["expected_onset_count"] == event["expected_onset_count"]
            and min(onset_rms) >= thresholds["minimum_onset_window_rms"]
            and item["direction"] == event["direction"]
        )
        technical_pass_count += technical_passed
        decoded[key] = (mono, features)
        per_item.append({
            "event_id": key[0], "style_id": key[1], "audio_sha256": hash_a,
            "technical_passed": technical_passed, "metrics": wav_metrics,
            "minimum_onset_window_rms": min(onset_rms), "features": features,
        })

    candidate_results = []
    direction_values: dict[tuple[str, str], list[float]] = {}
    for profile in registry["profiles"]:
        if profile["palette_id"] == "balanced":
            continue
        style_id = profile["style_id"]
        baseline_id = f"{profile['archetype_id']}--balanced"
        balanced = profiles[baseline_id]
        comparisons = []
        for event_id in protocol["event_ids"]:
            candidate_mono, candidate_features = decoded[(event_id, style_id)]
            baseline_mono, baseline_features = decoded[(event_id, baseline_id)]
            correlation, relative_delta = correlation_and_delta(candidate_mono, baseline_mono)
            direction_spec = protocol["primary_acoustic_direction"][profile["palette_id"]]
            feature_delta = candidate_features[direction_spec["feature"]] - baseline_features[direction_spec["feature"]]
            direction_values.setdefault((profile["palette_id"], profile["archetype_id"]), []).append(feature_delta)
            comparisons.append({
                "event_id": event_id,
                "candidate_audio_sha256": next(value["audio_sha256"] for value in per_item if value["event_id"] == event_id and value["style_id"] == style_id),
                "balanced_audio_sha256": next(value["audio_sha256"] for value in per_item if value["event_id"] == event_id and value["style_id"] == baseline_id),
                "absolute_correlation": abs(correlation),
                "relative_rms_delta": relative_delta,
                "primary_feature_delta": feature_delta,
            })
        core_passed = (
            controls_pass(profile, balanced, thresholds["minimum_changed_controls_from_balanced"])
            and all(value["candidate_audio_sha256"] != value["balanced_audio_sha256"] for value in comparisons)
            and all(value["relative_rms_delta"] >= thresholds["minimum_relative_rms_delta_from_balanced"] for value in comparisons)
            and all(value["absolute_correlation"] <= thresholds["maximum_absolute_correlation_with_balanced"] for value in comparisons)
            and all(next(value["technical_passed"] for value in per_item if value["event_id"] == comparison["event_id"] and value["style_id"] == style_id) for comparison in comparisons)
        )
        candidate_results.append({
            "style_id": style_id,
            "archetype_id": profile["archetype_id"],
            "palette_id": profile["palette_id"],
            "profile_fingerprint": profile["profile_fingerprint"],
            "changed_control_count": len(profile["changed_controls_from_balanced"]),
            "control_direction_passed": controls_pass(profile, balanced, thresholds["minimum_changed_controls_from_balanced"]),
            "comparisons": comparisons,
            "automatic_core_passed": core_passed,
        })

    palette_results = []
    calibration_selection = []
    for palette_id in protocol["palette_ids"][1:]:
        direction_spec = protocol["primary_acoustic_direction"][palette_id]
        direction_passed = []
        for archetype_id in protocol["archetype_ids"]:
            median_delta = statistics.median(direction_values[(palette_id, archetype_id)])
            passes = median_delta > 0 if direction_spec["direction"] == "higher" else median_delta < 0 if direction_spec["direction"] == "lower" else median_delta <= 0
            direction_passed.append({"archetype_id": archetype_id, "median_primary_feature_delta": median_delta, "passed": passes})
        members = [value for value in candidate_results if value["palette_id"] == palette_id]
        palette_passed = (
            all(value["automatic_core_passed"] for value in members)
            and sum(value["passed"] for value in direction_passed) >= thresholds["minimum_direction_passing_archetypes_per_palette"]
        )
        risk = max(
            (
                comparison["absolute_correlation"],
                -comparison["relative_rms_delta"],
                member["style_id"],
                comparison["event_id"],
                comparison,
            )
            for member in members
            for comparison in member["comparisons"]
        )
        selected_style_id = risk[2]
        selected_event_id = risk[3]
        selected_profile = profiles[selected_style_id]
        calibration_selection.append({
            "palette_id": palette_id,
            "event_id": selected_event_id,
            "archetype_id": selected_profile["archetype_id"],
            "balanced_style_id": f"{selected_profile['archetype_id']}--balanced",
            "candidate_style_id": selected_style_id,
            "risk_absolute_correlation": risk[4]["absolute_correlation"],
            "risk_relative_rms_delta": risk[4]["relative_rms_delta"],
        })
        palette_results.append({
            "palette_id": palette_id,
            "profile_count": len(members),
            "automatic_core_pass_count": sum(value["automatic_core_passed"] for value in members),
            "direction_passing_archetype_count": sum(value["passed"] for value in direction_passed),
            "direction_results": direction_passed,
            "automatic_palette_gate_passed": palette_passed,
        })

    automatic_gate_passed = (
        technical_pass_count == protocol["expected_trial_count_per_run"]
        and deterministic_match_count == protocol["expected_trial_count_per_run"]
        and len(audio_hashes) == protocol["expected_trial_count_per_run"]
        and sum(value["automatic_core_passed"] for value in candidate_results) == protocol["expected_candidate_profile_count"]
        and all(value["automatic_palette_gate_passed"] for value in palette_results)
    )
    report = {
        "schema_version": "1.0.0",
        "report_id": "system-interaction-palette-qualification-analysis-v1",
        "protocol_file_sha256": sha256_file(PROTOCOL_PATH),
        "source_registry_payload_sha256": protocol["source_registry_payload_sha256"],
        "run_a_index_sha256": sha256_file(run_a / "rust-index.json"),
        "run_b_index_sha256": sha256_file(run_b / "rust-index.json"),
        "automatic_summary": {
            "trial_count_per_run": len(index_a["items"]),
            "technical_pass_count": technical_pass_count,
            "deterministic_audio_match_count": deterministic_match_count,
            "unique_audio_count": len(audio_hashes),
            "candidate_profile_count": len(candidate_results),
            "candidate_core_pass_count": sum(value["automatic_core_passed"] for value in candidate_results),
            "palette_gate_pass_count": sum(value["automatic_palette_gate_passed"] for value in palette_results),
            "automatic_gate_passed": automatic_gate_passed,
        },
        "palette_results": palette_results,
        "candidate_results": candidate_results,
        "calibration_selection": calibration_selection if automatic_gate_passed else [],
        "bounded_human_calibration_allowed": automatic_gate_passed,
        "machine_scores_can_promote": False,
        "production_ready_profile_count_before_human_calibration": 16,
        "registered_unqualified_profile_count": 112,
        "production_exposure_allowed": False,
    }
    return report


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run-a", type=Path, required=True)
    parser.add_argument("--run-b", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    run_a, run_b, output = args.run_a.resolve(), args.run_b.resolve(), args.output.resolve()
    require(args.run_a.is_absolute() and args.run_b.is_absolute() and args.output.is_absolute(), "paths must be absolute")
    require(run_a.is_dir() and run_b.is_dir() and output.parent.is_dir(), "input/output parent missing")
    report = analyze(run_a, run_b)
    output.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    summary = report["automatic_summary"]
    print(json.dumps({
        "status": "ready_for_bounded_human_calibration" if summary["automatic_gate_passed"] else "automatic_palette_gate_failed",
        "output": str(output),
        **summary,
        "machineScoresCanPromote": False,
    }, ensure_ascii=False))
    return 0 if summary["automatic_gate_passed"] else 2


if __name__ == "__main__":
    raise SystemExit(main())
