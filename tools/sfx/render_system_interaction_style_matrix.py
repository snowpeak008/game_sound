#!/usr/bin/env python3
"""Render and audit the frozen system-interaction event/style matrix."""

from __future__ import annotations

import argparse
import hashlib
import html
import json
import math
from pathlib import Path
import struct
import tempfile
from typing import Any
import wave


RENDERER_VERSION = "procedural-system-interaction-renderer-v2"
PLAN_ID = "sfx-system-interaction-style-matrix-v1"
EXPECTED_STYLE_IDS = ("soft_round", "neutral_clear", "crystal_tech")
EXPECTED_EVENT_IDS = ("confirm", "error", "warning", "notification")
EXPECTED_PATTERNS = {
    "confirm": ("rising_pair", 2, 650),
    "error": ("falling_pair", 2, 700),
    "warning": ("even_triple_warning", 3, 900),
    "notification": ("single_gentle_chime", 1, 600),
}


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
        "schema_version", "plan_id", "renderer_version", "sample_rate_hz", "channels",
        "sample_width_bits", "target_peak_dbfs", "expected_trial_count", "allow_variants",
        "styles", "events", "human_review_complete", "style_standard_granted",
    }, "plan fields drift")
    require(plan["schema_version"] == "1.0.0" and plan["plan_id"] == PLAN_ID, "plan identity drift")
    require(plan["renderer_version"] == RENDERER_VERSION, "renderer identity drift")
    require(plan["sample_rate_hz"] == 48_000, "sample rate drift")
    require(plan["channels"] == 2 and plan["sample_width_bits"] == 24, "WAV contract drift")
    require(plan["target_peak_dbfs"] == -8.0, "peak standard drift")
    require(plan["expected_trial_count"] == 12 and plan["allow_variants"] is False, "matrix budget drift")
    require(plan["human_review_complete"] is False and plan["style_standard_granted"] is False, "plan pre-grants review")
    styles = plan["styles"]
    require([style.get("style_id") for style in styles] == list(EXPECTED_STYLE_IDS), "style order/identity drift")
    brightness_controls = []
    for style in styles:
        require(set(style) == {
            "style_id", "label_zh", "pitch_scale_milli", "second_harmonic_milli", "third_harmonic_milli",
        }, "style fields drift")
        require(isinstance(style["label_zh"], str) and style["label_zh"], "style label missing")
        require(900 <= style["pitch_scale_milli"] <= 1_100, "style pitch scale unsafe")
        require(0 <= style["second_harmonic_milli"] <= 300, "second harmonic unsafe")
        require(0 <= style["third_harmonic_milli"] <= 100, "third harmonic unsafe")
        brightness_controls.append(
            style["pitch_scale_milli"] + style["second_harmonic_milli"] + style["third_harmonic_milli"]
        )
    require(brightness_controls == sorted(brightness_controls), "style brightness control order drift")
    events = plan["events"]
    require([event.get("event_id") for event in events] == list(EXPECTED_EVENT_IDS), "event order/identity drift")
    for event in events:
        require(set(event) == {"event_id", "label_zh", "semantic_pattern", "target_ms", "pulses"}, "event fields drift")
        expected_pattern, expected_count, expected_duration = EXPECTED_PATTERNS[event["event_id"]]
        require(event["semantic_pattern"] == expected_pattern, "semantic pattern drift")
        require(event["target_ms"] == expected_duration, "event duration drift")
        require(len(event["pulses"]) == expected_count, "event pulse count drift")
        previous_end = 0
        for pulse in event["pulses"]:
            require(set(pulse) == {
                "start_ms", "duration_ms", "frequency_start_hz", "frequency_end_hz", "amplitude_milli",
            }, "pulse fields drift")
            require(pulse["start_ms"] >= previous_end + 40 or previous_end == 0, "pulse separation drift")
            require(pulse["duration_ms"] >= 100, "pulse too short")
            require(250 <= pulse["frequency_start_hz"] <= 800, "pulse frequency unsafe")
            require(250 <= pulse["frequency_end_hz"] <= 800, "pulse frequency unsafe")
            require(400 <= pulse["amplitude_milli"] <= 650, "pulse amplitude drift")
            previous_end = pulse["start_ms"] + pulse["duration_ms"]
        require(previous_end <= event["target_ms"] - 120, "tail safety margin drift")
    return plan


def add_pulse(
    samples: list[float],
    sample_rate: int,
    pulse: dict[str, Any],
    style: dict[str, Any],
) -> None:
    start = round(pulse["start_ms"] * sample_rate / 1000)
    length = round(pulse["duration_ms"] * sample_rate / 1000)
    pitch_scale = style["pitch_scale_milli"] / 1_000.0
    harmonic_2 = style["second_harmonic_milli"] / 1_000.0
    harmonic_3 = style["third_harmonic_milli"] / 1_000.0
    phase = 0.0
    for offset in range(length):
        position = offset / max(1, length - 1)
        frequency = (
            pulse["frequency_start_hz"]
            + (pulse["frequency_end_hz"] - pulse["frequency_start_hz"]) * position
        ) * pitch_scale
        phase += 2.0 * math.pi * frequency / sample_rate
        attack = min(1.0, position / 0.075)
        envelope = math.sin(0.5 * math.pi * attack) ** 2 * math.exp(-4.7 * position)
        tone = (
            math.sin(phase)
            + harmonic_2 * math.sin(2.0 * phase + 0.17)
            + harmonic_3 * math.sin(3.0 * phase + 0.31)
        )
        samples[start + offset] += pulse["amplitude_milli"] / 1_000.0 * envelope * tone


def render_samples(plan: dict[str, Any], event: dict[str, Any], style: dict[str, Any]) -> list[float]:
    sample_rate = plan["sample_rate_hz"]
    samples = [0.0] * round(event["target_ms"] * sample_rate / 1000)
    for pulse in event["pulses"]:
        add_pulse(samples, sample_rate, pulse, style)
    peak = max(abs(value) for value in samples)
    require(peak > 0.1, "renderer produced silence")
    target_peak = 10.0 ** (plan["target_peak_dbfs"] / 20.0)
    return [value * target_peak / peak for value in samples]


def pcm24_bytes(samples: list[float], channels: int) -> bytes:
    output = bytearray()
    for sample in samples:
        integer = max(-8_388_608, min(8_388_607, round(sample * 8_388_607)))
        packed = struct.pack("<i", integer)[:3]
        for _ in range(channels):
            output.extend(packed)
    return bytes(output)


def write_wav_atomic(path: Path, samples: list[float], sample_rate: int, channels: int) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=path.parent, suffix=".wav.tmp", delete=False) as temporary:
        temporary_path = Path(temporary.name)
    try:
        with wave.open(str(temporary_path), "wb") as writer:
            writer.setnchannels(channels)
            writer.setsampwidth(3)
            writer.setframerate(sample_rate)
            writer.writeframes(pcm24_bytes(samples, channels))
        temporary_path.replace(path)
    finally:
        temporary_path.unlink(missing_ok=True)


def active_regions(samples: list[float], sample_rate: int) -> list[tuple[int, int]]:
    window = round(sample_rate * 0.005)
    envelope = [
        max(abs(value) for value in samples[start:start + window])
        for start in range(0, len(samples), window)
    ]
    active = [value >= 0.008 for value in envelope]
    regions: list[tuple[int, int]] = []
    start_index: int | None = None
    for index, is_active in enumerate(active + [False]):
        if is_active and start_index is None:
            start_index = index
        elif not is_active and start_index is not None:
            regions.append((start_index * 5, index * 5))
            start_index = None
    return regions


def signal_metrics(samples: list[float], sample_rate: int) -> dict[str, Any]:
    peak = max(abs(value) for value in samples)
    rms = math.sqrt(sum(value * value for value in samples) / len(samples))
    dc = abs(sum(samples) / len(samples))
    clipping = sum(abs(value) >= 0.999 for value in samples)
    difference_rms = math.sqrt(
        sum((samples[index] - samples[index - 1]) ** 2 for index in range(1, len(samples)))
        / (len(samples) - 1)
    )
    return {
        "peak_dbfs": round(20.0 * math.log10(max(peak, 1e-12)), 6),
        "rms_dbfs": round(20.0 * math.log10(max(rms, 1e-12)), 6),
        "dc_offset": dc,
        "clip_sample_count": clipping,
        "brightness_proxy": difference_rms / max(rms, 1e-12),
        "active_regions_ms": active_regions(samples, sample_rate),
    }


def evaluate_matrix(items: list[dict[str, Any]]) -> dict[str, Any]:
    require(len(items) == 12, "rendered denominator drift")
    item_results = []
    for item in items:
        metrics = item["metrics"]
        expected_count = EXPECTED_PATTERNS[item["event_id"]][1]
        passed = bool(
            abs(metrics["peak_dbfs"] - (-8.0)) <= 0.01
            and metrics["rms_dbfs"] >= -40.0
            and metrics["dc_offset"] <= 0.002
            and metrics["clip_sample_count"] == 0
            and len(metrics["active_regions_ms"]) == expected_count
        )
        item_results.append({
            "trial_id": item["trial_id"],
            "event_id": item["event_id"],
            "style_id": item["style_id"],
            "passed": passed,
        })
    event_consistency = []
    for event_id in EXPECTED_EVENT_IDS:
        rows = [item for item in items if item["event_id"] == event_id]
        require(len(rows) == 3, "event/style closure drift")
        region_sets = [row["metrics"]["active_regions_ms"] for row in rows]
        rms_values = [row["metrics"]["rms_dbfs"] for row in rows]
        timing_consistent = all(
            len(value) == len(region_sets[0])
            and all(
                abs(region[0] - reference[0]) <= 5 and abs(region[1] - reference[1]) <= 5
                for region, reference in zip(value, region_sets[0], strict=True)
            )
            for value in region_sets[1:]
        )
        event_consistency.append({
            "event_id": event_id,
            "timing_tolerance_ms": 5,
            "timing_consistent": timing_consistent,
            "cross_style_rms_spread_db": round(max(rms_values) - min(rms_values), 6),
            "passed": timing_consistent and max(rms_values) - min(rms_values) <= 1.5,
        })
    style_brightness = []
    for style_id in EXPECTED_STYLE_IDS:
        values = [item["metrics"]["brightness_proxy"] for item in items if item["style_id"] == style_id]
        style_brightness.append({"style_id": style_id, "mean_brightness_proxy": sum(values) / len(values)})
    brightness_values = [item["mean_brightness_proxy"] for item in style_brightness]
    style_separation_passed = brightness_values[0] < brightness_values[1] < brightness_values[2]
    passed = (
        all(item["passed"] for item in item_results)
        and all(item["passed"] for item in event_consistency)
        and style_separation_passed
    )
    return {
        "trial_count": 12,
        "trial_pass_count": sum(item["passed"] for item in item_results),
        "item_results": item_results,
        "event_consistency": event_consistency,
        "style_brightness": style_brightness,
        "style_separation_passed": style_separation_passed,
        "automatic_matrix_passed": passed,
        "human_review_complete": False,
        "style_standard_granted": False,
    }


def build_review_html(plan: dict[str, Any], items: list[dict[str, Any]]) -> str:
    cards = []
    for event in plan["events"]:
        variants = []
        for style in plan["styles"]:
            item = next(row for row in items if row["event_id"] == event["event_id"] and row["style_id"] == style["style_id"])
            variants.append(
                f'<div class="variant"><h3>{html.escape(style["label_zh"])}</h3>'
                f'<audio controls preload="metadata" src="{html.escape(item["audio"]["path"])}"></audio></div>'
            )
        cards.append(
            f'<section><h2>{html.escape(event["label_zh"])}</h2>'
            f'<p>统一语义结构：{html.escape(event["semantic_pattern"])}</p>'
            f'<div class="variants">{"".join(variants)}</div></section>'
        )
    return f'''<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>系统交互音效风格统一测试</title><style>:root{{color-scheme:dark}}body{{font:16px system-ui;max-width:1180px;margin:30px auto;padding:0 20px;background:#101218;color:#edf1f7}}.notice,section{{background:#171a22;border:1px solid #414957;border-radius:14px;padding:18px;margin:18px 0}}.variants{{display:grid;grid-template-columns:repeat(3,1fr);gap:14px}}.variant{{border:1px solid #515b69;border-radius:10px;padding:12px}}audio{{width:100%}}@media(max-width:850px){{.variants{{grid-template-columns:1fr}}}}</style></head><body><h1>系统交互音效风格统一测试</h1><div class="notice"><p>共 4 个事件，每个事件使用相同时间与语义骨架，只改变音色风格。请判断：同一列是否像一个统一主题；同一行是否仍表达相同系统含义；哪种风格最适合作为默认主题。</p><p>本页没有提交表单。听完后直接回复偏好风格和不合格事件即可。</p></div>{''.join(cards)}</body></html>'''


def render_matrix(plan_path: Path, output: Path) -> dict[str, Any]:
    require(not output.exists(), "style matrix output already exists")
    plan = load_plan(plan_path)
    output.mkdir()
    items = []
    ordinal = 0
    for event in plan["events"]:
        for style in plan["styles"]:
            ordinal += 1
            samples = render_samples(plan, event, style)
            trial_id = f"system-style-{ordinal:02d}"
            relative_path = Path("audio") / f"{event['event_id']}--{style['style_id']}.wav"
            audio_path = output / relative_path
            write_wav_atomic(audio_path, samples, plan["sample_rate_hz"], plan["channels"])
            items.append({
                "trial_id": trial_id,
                "event_id": event["event_id"],
                "style_id": style["style_id"],
                "semantic_pattern": event["semantic_pattern"],
                "duration_ms": event["target_ms"],
                "audio": {
                    "path": relative_path.as_posix(),
                    "sha256": sha256_file(audio_path),
                    "bytes": audio_path.stat().st_size,
                    "sample_rate_hz": plan["sample_rate_hz"],
                    "channels": plan["channels"],
                    "sample_width_bits": plan["sample_width_bits"],
                    "frames": len(samples),
                },
                "metrics": signal_metrics(samples, plan["sample_rate_hz"]),
            })
    evaluation = evaluate_matrix(items)
    manifest = {
        "schema_version": "1.0.0",
        "manifest_id": "sfx-system-interaction-style-matrix-generation-v1",
        "plan_file_sha256": sha256_file(plan_path),
        "renderer_version": RENDERER_VERSION,
        "items": items,
        "evaluation": evaluation,
    }
    manifest["manifest_payload_sha256"] = hashlib.sha256(canonical_json(manifest)).hexdigest()
    (output / "generation-manifest.json").write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    (output / "review.html").write_text(build_review_html(plan, items), encoding="utf-8")
    return manifest


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--plan", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    manifest = render_matrix(args.plan.resolve(), args.output.resolve())
    print(json.dumps({
        "status": "ready_for_style_consistency_review",
        "output": str(args.output.resolve()),
        "trialCount": manifest["evaluation"]["trial_count"],
        "trialPassCount": manifest["evaluation"]["trial_pass_count"],
        "automaticMatrixPassed": manifest["evaluation"]["automatic_matrix_passed"],
        "styleStandardGranted": False,
    }, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
