#!/usr/bin/env python3
"""Render the frozen six-case procedural UI qualification pilot."""

from __future__ import annotations

import argparse
import hashlib
import json
import math
from pathlib import Path
import random
import struct
import tempfile
import wave
from typing import Any


RENDERER_VERSION = "procedural-ui-renderer-v1"
EXPECTED_SEEDS = [104729, 130363, 155921]
EXPECTED_SCENARIOS = {
    "ui-confirm-rising-pair": 900,
    "ui-error-soft-double": 750,
}


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def canonical_json(value: Any) -> str:
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def load_plan(path: Path) -> dict[str, Any]:
    plan = json.loads(path.read_text(encoding="utf-8"))
    require(
        set(plan) == {
            "schema_version", "plan_id", "renderer_version", "sample_rate_hz",
            "channels", "sample_width_bits", "seeds", "expected_trial_count",
            "allow_seed_extension", "human_review_required", "qualification_granted",
            "scenarios",
        },
        "plan fields drift",
    )
    require(plan["schema_version"] == "1.0.0", "schema version drift")
    require(plan["plan_id"] == "sfx-procedural-ui-pilot-v1", "plan identity drift")
    require(plan["renderer_version"] == RENDERER_VERSION, "renderer identity drift")
    require(plan["sample_rate_hz"] == 48_000, "sample rate drift")
    require(plan["channels"] == 2, "channel count drift")
    require(plan["sample_width_bits"] == 24, "sample width drift")
    require(plan["seeds"] == EXPECTED_SEEDS, "seed set drift")
    require(len(set(plan["seeds"])) == 3, "duplicate seed")
    require(plan["expected_trial_count"] == 6, "trial denominator drift")
    require(plan["allow_seed_extension"] is False, "seed extension must remain disabled")
    require(plan["human_review_required"] is False, "pilot must not require listening")
    require(plan["qualification_granted"] is False, "pilot cannot grant qualification")
    require(len(plan["scenarios"]) == 2, "scenario count drift")
    seen: set[str] = set()
    for scenario in plan["scenarios"]:
        require(
            set(scenario) == {
                "scenario_id", "target_ms", "evaluation_positive_caption",
                "confuser_captions",
            },
            "scenario fields drift",
        )
        scenario_id = scenario["scenario_id"]
        require(scenario_id not in seen, "duplicate scenario")
        seen.add(scenario_id)
        require(EXPECTED_SCENARIOS.get(scenario_id) == scenario["target_ms"], "scenario drift")
        require(isinstance(scenario["evaluation_positive_caption"], str), "caption missing")
        require(len(scenario["evaluation_positive_caption"]) >= 32, "caption too short")
        require(len(scenario["confuser_captions"]) == 5, "confuser count drift")
        require(len(set(scenario["confuser_captions"])) == 5, "duplicate confuser")
    require(seen == set(EXPECTED_SCENARIOS), "scenario identity drift")
    return plan


def smooth_pulse(
    samples: list[float], sample_rate: int, start_s: float, duration_s: float,
    frequency_start: float, frequency_end: float, amplitude: float,
) -> None:
    start = round(start_s * sample_rate)
    length = round(duration_s * sample_rate)
    phase = 0.0
    for offset in range(length):
        position = offset / max(1, length - 1)
        frequency = frequency_start + (frequency_end - frequency_start) * position
        phase += 2.0 * math.pi * frequency / sample_rate
        attack = min(1.0, position / 0.08)
        release = math.exp(-4.8 * position)
        envelope = math.sin(0.5 * math.pi * attack) ** 2 * release
        tone = math.sin(phase) + 0.16 * math.sin(2.0 * phase + 0.2)
        index = start + offset
        if index < len(samples):
            samples[index] += amplitude * envelope * tone


def render_samples(scenario_id: str, seed: int, sample_rate: int, target_ms: int) -> list[float]:
    rng = random.Random(seed)
    samples = [0.0] * round(sample_rate * target_ms / 1000)
    detune = 2.0 ** (rng.uniform(-3.0, 3.0) / 1200.0)
    level = 0.96 + rng.uniform(-0.025, 0.025)
    timing = rng.uniform(-0.0025, 0.0025)
    if scenario_id == "ui-confirm-rising-pair":
        smooth_pulse(samples, sample_rate, 0.090 + timing, 0.220, 523.25 * detune, 523.25 * detune, 0.58 * level)
        smooth_pulse(samples, sample_rate, 0.305 - timing, 0.265, 659.25 * detune, 659.25 * detune, 0.56 * level)
    elif scenario_id == "ui-error-soft-double":
        smooth_pulse(samples, sample_rate, 0.080 + timing, 0.190, 440.00 * detune, 392.00 * detune, 0.57 * level)
        smooth_pulse(samples, sample_rate, 0.315 - timing, 0.210, 392.00 * detune, 329.63 * detune, 0.59 * level)
    else:
        raise ValueError("unsupported scenario")
    peak = max(abs(value) for value in samples)
    require(peak > 0.1, "renderer produced silence")
    target_peak = 10.0 ** (-4.0 / 20.0)
    gain = target_peak / peak
    return [max(-1.0, min(1.0, value * gain)) for value in samples]


def pcm24_bytes(samples: list[float], channels: int) -> bytes:
    output = bytearray()
    for sample in samples:
        integer = max(-8_388_608, min(8_388_607, round(sample * 8_388_607)))
        packed = struct.pack("<i", integer)
        for _ in range(channels):
            output.extend(packed[:3])
    return bytes(output)


def write_wav_atomic(path: Path, samples: list[float], sample_rate: int, channels: int) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    payload = pcm24_bytes(samples, channels)
    with tempfile.NamedTemporaryFile(dir=path.parent, suffix=".wav.tmp", delete=False) as temporary:
        temporary_path = Path(temporary.name)
    try:
        with wave.open(str(temporary_path), "wb") as writer:
            writer.setnchannels(channels)
            writer.setsampwidth(3)
            writer.setframerate(sample_rate)
            writer.writeframes(payload)
        temporary_path.replace(path)
    finally:
        temporary_path.unlink(missing_ok=True)


def signal_audit(samples: list[float]) -> dict[str, Any]:
    peak = max(abs(value) for value in samples)
    rms = math.sqrt(sum(value * value for value in samples) / len(samples))
    dc = abs(sum(samples) / len(samples))
    clipping = sum(abs(value) >= 0.999 for value in samples)
    passed = 0.25 <= peak <= 0.90 and rms >= 0.015 and dc <= 0.002 and clipping == 0
    return {
        "peak": peak,
        "rms": rms,
        "dc_offset": dc,
        "clip_sample_count": clipping,
        "passed": passed,
    }


def render_plan(plan_path: Path, output_root: Path) -> dict[str, Any]:
    plan = load_plan(plan_path)
    items: list[dict[str, Any]] = []
    ordinal = 0
    for scenario in plan["scenarios"]:
        for seed in plan["seeds"]:
            ordinal += 1
            trial_id = f"procedural-ui-trial-{ordinal:02d}"
            samples = render_samples(
                scenario["scenario_id"], seed, plan["sample_rate_hz"], scenario["target_ms"]
            )
            relative_path = Path("audio") / f"{trial_id}.wav"
            output_path = output_root / relative_path
            write_wav_atomic(output_path, samples, plan["sample_rate_hz"], plan["channels"])
            audit = signal_audit(samples)
            items.append({
                "trial_id": trial_id,
                "ordinal": ordinal,
                "scenario_id": scenario["scenario_id"],
                "category": "ui",
                "seed": seed,
                "duration_ms": scenario["target_ms"],
                "evaluation_positive_caption": scenario["evaluation_positive_caption"],
                "confuser_captions": scenario["confuser_captions"],
                "state": "generated",
                "audio": {
                    "path": relative_path.as_posix(),
                    "sha256": sha256_file(output_path),
                    "bytes": output_path.stat().st_size,
                    "sample_rate_hz": plan["sample_rate_hz"],
                    "channels": plan["channels"],
                    "sample_width_bits": plan["sample_width_bits"],
                    "frames": len(samples),
                },
                "signal_audit": audit,
                "technical_passed": audit["passed"],
                "human_review_required": False,
                "qualification_granted": False,
            })
    require(len(items) == plan["expected_trial_count"], "rendered denominator drift")
    manifest = {
        "schema_version": "1.0.0",
        "manifest_id": "sfx-procedural-ui-generation-v1",
        "renderer_version": RENDERER_VERSION,
        "plan_file_sha256": sha256_file(plan_path),
        "expected_trial_count": 6,
        "terminal_trial_count": len(items),
        "runtime_failure_count": 0,
        "allow_seed_extension": False,
        "human_review_required": False,
        "qualification_granted": False,
        "items": items,
    }
    manifest["manifest_payload_sha256"] = hashlib.sha256(
        canonical_json(manifest).encode("utf-8")
    ).hexdigest()
    output_root.mkdir(parents=True, exist_ok=True)
    manifest_path = output_root / "generation-manifest.json"
    temporary_path = output_root / "generation-manifest.json.tmp"
    temporary_path.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    temporary_path.replace(manifest_path)
    return manifest


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--plan", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    manifest = render_plan(args.plan.resolve(), args.output.resolve())
    print(json.dumps({
        "output": str((args.output / "generation-manifest.json").resolve()),
        "trialCount": manifest["terminal_trial_count"],
        "runtimeFailureCount": manifest["runtime_failure_count"],
        "qualificationGranted": False,
    }))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

