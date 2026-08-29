#!/usr/bin/env python3
"""Render the formal 16-archetype x 4-event deterministic system SFX matrix."""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import math
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
SAMPLER_PATH = ROOT / "tools/sfx/render_system_interaction_archetype_sampler.py"
PLAN_ID = "sfx-system-interaction-formal-event-matrix-v1"
RENDERER_VERSION = "system-interaction-formal-matrix-renderer-v1"
EXPECTED_EVENT_IDS = ("confirm", "error", "warning", "notification")
EXPECTED_PATTERNS = {
    "confirm": ("rising_pair", 2, 900),
    "error": ("falling_pair", 2, 900),
    "warning": ("even_triple_warning", 3, 1100),
    "notification": ("single_gentle_chime", 1, 800),
}


def load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    if not spec or not spec.loader:
        raise ValueError(f"cannot load module: {name}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


SAMPLER = load_module("batch16_archetype_sampler", SAMPLER_PATH)


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def canonical_json(value: Any) -> bytes:
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def load_plan(path: Path) -> dict[str, Any]:
    plan = json.loads(path.read_text(encoding="utf-8"))
    require(set(plan) == {
        "schema_version", "plan_id", "renderer_version", "registry_payload_sha256",
        "human_observation_file_sha256", "sample_rate_hz", "channels",
        "sample_width_bits", "target_peak_dbfs", "style_axis",
        "expected_archetype_count", "expected_event_count", "expected_trial_count",
        "events", "automatic_cross_event_qualification_complete",
        "balanced_profiles_production_ready",
    }, "formal matrix plan fields drift")
    require(plan["schema_version"] == "1.0.0" and plan["plan_id"] == PLAN_ID, "plan identity drift")
    require(plan["renderer_version"] == RENDERER_VERSION, "renderer identity drift")
    registry = SAMPLER.REGISTRY.build_registry()
    require(plan["registry_payload_sha256"] == registry["registry_payload_sha256"], "registry binding drift")
    observation_path = ROOT / "outputs/sfx-batch16/system-interaction-archetype-sampler-v2/human-archetype-observation.json"
    require(plan["human_observation_file_sha256"] == sha256_file(observation_path), "human observation binding drift")
    observation = json.loads(observation_path.read_text(encoding="utf-8"))
    require(observation["approved_archetype_count"] == 16, "human approval denominator drift")
    require(observation["archetype_style_standard_granted"] is True, "human approval not granted")
    require(plan["sample_rate_hz"] == 48_000 and plan["channels"] == 2, "WAV format drift")
    require(plan["sample_width_bits"] == 24 and plan["target_peak_dbfs"] == -8.0, "WAV mastering drift")
    require(plan["style_axis"] == "balanced", "formal matrix must qualify balanced profiles first")
    require(plan["expected_archetype_count"] == 16, "archetype denominator drift")
    require(plan["expected_event_count"] == 4 and plan["expected_trial_count"] == 64, "matrix denominator drift")
    require(plan["automatic_cross_event_qualification_complete"] is False, "plan pre-grants automatic qualification")
    require(plan["balanced_profiles_production_ready"] is False, "plan pre-grants production readiness")
    require([event.get("event_id") for event in plan["events"]] == list(EXPECTED_EVENT_IDS), "event identity/order drift")
    for event in plan["events"]:
        require(set(event) == {"event_id", "label_zh", "semantic_pattern", "target_ms", "pulses"}, "event fields drift")
        pattern, pulse_count, target_ms = EXPECTED_PATTERNS[event["event_id"]]
        require(event["semantic_pattern"] == pattern, "event semantic pattern drift")
        require(event["target_ms"] == target_ms and len(event["pulses"]) == pulse_count, "event denominator drift")
        previous_start = -1
        for pulse in event["pulses"]:
            require(set(pulse) == {
                "start_ms", "duration_ms", "frequency_start_hz", "frequency_end_hz", "amplitude_milli",
            }, "pulse fields drift")
            require(
                previous_start < 0 or pulse["start_ms"] > previous_start + 120,
                "pulse separation drift",
            )
            require(120 <= pulse["duration_ms"] <= 320, "pulse duration drift")
            require(250.0 <= pulse["frequency_start_hz"] <= 800.0, "pulse frequency unsafe")
            require(250.0 <= pulse["frequency_end_hz"] <= 800.0, "pulse frequency unsafe")
            require(450 <= pulse["amplitude_milli"] <= 650, "pulse amplitude drift")
            require(pulse["start_ms"] + pulse["duration_ms"] <= event["target_ms"] - 100, "tail margin drift")
            previous_start = pulse["start_ms"]
    return plan


def render_event_style(
    plan: dict[str, Any], event: dict[str, Any], style_id: str,
    controls: dict[str, int], ordinal: int,
) -> tuple[list[float], list[float]]:
    sample_rate = plan["sample_rate_hz"]
    length = round(event["target_ms"] * sample_rate / 1000)
    left = [0.0] * length
    right = [0.0] * length
    attack_s = controls["attack_ms"] / 1000.0
    decay_s = max(0.040, controls["decay_ms"] / 1000.0 * 0.58)
    width = controls["stereo_width_milli"] / 1000.0
    modulation = controls["modulation_depth_milli"] / 1000.0
    saturation = controls["saturation_milli"] / 1000.0
    for pulse_index, pulse in enumerate(event["pulses"]):
        start = round(pulse["start_ms"] * sample_rate / 1000)
        duration_s = pulse["duration_ms"] / 1000.0
        render_s = min(
            (length - start) / sample_rate,
            duration_s + controls["tail_ms"] / 1000.0 + 0.08,
        )
        render_samples = round(render_s * sample_rate)
        phase = 0.0
        for offset in range(render_samples):
            time_s = offset / sample_rate
            position = min(1.0, time_s / duration_s)
            frequency = pulse["frequency_start_hz"] + (
                pulse["frequency_end_hz"] - pulse["frequency_start_hz"]
            ) * position
            motion = 1.0
            if style_id == "playful_bubble":
                motion += 0.085 * math.exp(-time_s / 0.055)
            elif style_id == "bio_organic":
                motion += 0.018 * math.sin(2.0 * math.pi * 7.0 * time_s)
            elif style_id == "cyber_glitch":
                motion += 0.012 * (1.0 if int(time_s * 35.0) % 2 == 0 else -1.0)
            elif style_id == "holographic_air":
                motion += 0.008 * modulation * math.sin(2.0 * math.pi * 11.0 * time_s)
            phase += 2.0 * math.pi * frequency * motion / sample_rate
            attack = math.sin(0.5 * math.pi * min(1.0, time_s / max(attack_s, 1.0 / sample_rate))) ** 2
            envelope = attack * math.exp(-time_s / decay_s)
            if time_s > duration_s:
                envelope *= math.exp(-(time_s - duration_s) / max(0.025, controls["tail_ms"] / 2600.0))
            noise = SAMPLER.deterministic_noise(offset, ordinal * 19 + pulse_index * 37)
            value = envelope * SAMPLER.source_sample(style_id, phase, time_s, noise, pulse_index)
            if style_id == "minimal_zen":
                value *= math.exp(-time_s / 0.065)
            value += SAMPLER.add_transient(style_id, time_s, noise, phase)
            value *= pulse["amplitude_milli"] / 560.0
            if saturation > 0.0:
                drive = 1.0 + 2.2 * saturation
                value = math.tanh(value * drive) / math.tanh(drive)
            pan_motion = 0.0
            if style_id in {"holographic_air", "fantasy_rune"}:
                pan_motion = 0.32 * math.sin(2.0 * math.pi * (1.8 + pulse_index) * time_s)
            elif style_id == "cyber_glitch":
                pan_motion = 0.48 * (1.0 if int(time_s * 24.0) % 2 == 0 else -1.0)
            base_pan = (-0.24 if pulse_index % 2 == 0 else 0.24) * width + pan_motion * width
            pan = max(-0.82, min(0.82, base_pan))
            index = start + offset
            left[index] += value * math.sqrt((1.0 - pan) * 0.5)
            right[index] += value * math.sqrt((1.0 + pan) * 0.5)
    delay_samples = round((17 + round(36 * width)) * sample_rate / 1000)
    tail_gain = min(0.28, controls["tail_ms"] / 1800.0)
    if tail_gain > 0.015:
        dry_left = list(left)
        dry_right = list(right)
        for index in range(delay_samples, length):
            left[index] += dry_right[index - delay_samples] * tail_gain
            right[index] += dry_left[index - delay_samples] * tail_gain * 0.91
    for channel in (left, right):
        mean = sum(channel) / len(channel)
        for index in range(len(channel)):
            channel[index] -= mean
    peak = max(max(abs(value) for value in left), max(abs(value) for value in right))
    require(peak > 0.05, "formal renderer produced silence")
    gain = 10.0 ** (plan["target_peak_dbfs"] / 20.0) / peak
    return [value * gain for value in left], [value * gain for value in right]


def onset_windows_pass(
    left: list[float], right: list[float], event: dict[str, Any], sample_rate: int,
) -> bool:
    mono = [(a + b) * 0.5 for a, b in zip(left, right, strict=True)]
    for pulse in event["pulses"]:
        start = round(pulse["start_ms"] * sample_rate / 1000)
        end = min(len(mono), start + round(0.035 * sample_rate))
        rms = math.sqrt(sum(value * value for value in mono[start:end]) / max(1, end - start))
        if rms < 0.006:
            return False
    return True


def render_matrix(plan_path: Path, output: Path) -> dict[str, Any]:
    require(not output.exists(), "formal matrix output already exists")
    plan = load_plan(plan_path)
    registry = SAMPLER.REGISTRY.build_registry()
    balanced = [profile for profile in registry["profiles"] if profile["palette_id"] == "balanced"]
    require(len(balanced) == 16, "balanced profile denominator drift")
    output.mkdir()
    waveforms: dict[tuple[str, str], tuple[list[float], list[float]]] = {}
    items = []
    for event_index, event in enumerate(plan["events"], start=1):
        for style_index, profile in enumerate(balanced, start=1):
            style_id = profile["archetype_id"]
            left, right = render_event_style(
                plan, event, style_id, profile["resolved_controls"],
                event_index * 100 + style_index,
            )
            waveforms[(event["event_id"], style_id)] = (left, right)
            relative_path = Path("audio") / f"{event['event_id']}--{style_id}.wav"
            audio_path = output / relative_path
            SAMPLER.BASE_RENDERER.write_wav_atomic(audio_path, left, right, plan["sample_rate_hz"])
            item_metrics = SAMPLER.BASE_RENDERER.metrics(left, right, plan["sample_rate_hz"])
            technical_passed = bool(
                abs(item_metrics["peak_dbfs"] + 8.0) <= 0.01
                and item_metrics["clip_sample_count"] == 0
                and item_metrics["dc_offset_max"] <= 0.00001
                and onset_windows_pass(left, right, event, plan["sample_rate_hz"])
            )
            items.append({
                "trial_id": f"formal-{event_index:02d}-{style_index:02d}",
                "event_id": event["event_id"],
                "semantic_pattern": event["semantic_pattern"],
                "style_id": profile["style_id"],
                "archetype_id": style_id,
                "effective_design_fingerprint": profile["effective_design_fingerprint"],
                "audio": {
                    "path": relative_path.as_posix(),
                    "sha256": sha256_file(audio_path),
                    "frames": len(left),
                    "sample_rate_hz": plan["sample_rate_hz"],
                    "channels": plan["channels"],
                    "sample_width_bits": plan["sample_width_bits"],
                },
                "metrics": item_metrics,
                "technical_passed": technical_passed,
            })
    correlations = []
    for event in plan["events"]:
        event_id = event["event_id"]
        for left_index, left_profile in enumerate(balanced):
            left_style = left_profile["archetype_id"]
            left_channels = waveforms[(event_id, left_style)]
            left_mono = [(a + b) * 0.5 for a, b in zip(*left_channels, strict=True)][::4]
            for right_profile in balanced[left_index + 1:]:
                right_style = right_profile["archetype_id"]
                right_channels = waveforms[(event_id, right_style)]
                right_mono = [(a + b) * 0.5 for a, b in zip(*right_channels, strict=True)][::4]
                correlations.append({
                    "event_id": event_id,
                    "left_archetype": left_style,
                    "right_archetype": right_style,
                    "correlation": SAMPLER.normalized_correlation(left_mono, right_mono),
                })
    technical_pass_count = sum(item["technical_passed"] for item in items)
    unique_audio_count = len({item["audio"]["sha256"] for item in items})
    maximum_correlation = max(abs(item["correlation"]) for item in correlations)
    qualified = technical_pass_count == 64 and unique_audio_count == 64 and maximum_correlation < 0.97
    manifest = {
        "schema_version": "1.0.0",
        "manifest_id": "sfx-system-interaction-formal-event-matrix-generation-v1",
        "renderer_version": RENDERER_VERSION,
        "plan_file_sha256": sha256_file(plan_path),
        "registry_payload_sha256": plan["registry_payload_sha256"],
        "human_observation_file_sha256": plan["human_observation_file_sha256"],
        "trial_count": len(items),
        "items": items,
        "automatic_evaluation": {
            "technical_pass_count": technical_pass_count,
            "unique_audio_count": unique_audio_count,
            "maximum_absolute_cross_style_correlation": maximum_correlation,
            "cross_style_correlations": correlations,
            "automatic_cross_event_qualification_passed": qualified,
        },
        "balanced_profiles_production_ready": qualified,
        "production_ready_profile_count": 16 if qualified else 0,
        "full_128_profile_standard_granted": False,
    }
    manifest["manifest_payload_sha256"] = hashlib.sha256(canonical_json(manifest)).hexdigest()
    (output / "generation-manifest.json").write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    return manifest


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--plan", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    output = args.output.resolve()
    require(args.plan.is_absolute() and args.output.is_absolute(), "plan/output must be absolute")
    require(output.parent.is_dir(), "output parent must exist")
    manifest = render_matrix(args.plan.resolve(), output)
    evaluation = manifest["automatic_evaluation"]
    print(json.dumps({
        "status": "formal_balanced_profiles_qualified" if evaluation["automatic_cross_event_qualification_passed"] else "formal_matrix_failed",
        "output": str(output),
        "trialCount": manifest["trial_count"],
        "technicalPassCount": evaluation["technical_pass_count"],
        "uniqueAudioCount": evaluation["unique_audio_count"],
        "maximumAbsoluteCrossStyleCorrelation": evaluation["maximum_absolute_cross_style_correlation"],
        "productionReadyProfileCount": manifest["production_ready_profile_count"],
    }, ensure_ascii=False))
    return 0 if evaluation["automatic_cross_event_qualification_passed"] else 2


if __name__ == "__main__":
    raise SystemExit(main())
