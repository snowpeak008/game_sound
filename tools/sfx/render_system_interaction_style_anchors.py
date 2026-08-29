#!/usr/bin/env python3
"""Render three genuinely multidimensional style anchors for one system confirm event."""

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


RENDERER_VERSION = "procedural-system-interaction-renderer-v3"
PLAN_ID = "sfx-system-interaction-style-anchors-v1"
EXPECTED_STYLE_IDS = ("soft_round", "neutral_clear", "crystal_tech")
EXPECTED_DIMENSIONS = ("source_material", "transient", "envelope", "spatial", "tail")
EXPECTED_STYLE_TOKENS = {
    "soft_round": (
        "warm_sine_mallet", "soft_filtered_mallet", "slow_attack_long_round_decay",
        "subtle_asymmetric_room", "long_air_cushion",
    ),
    "neutral_clear": (
        "clean_sine_hybrid", "short_precise_click", "fast_attack_medium_dry_decay",
        "mono_center_dry", "minimal_tail",
    ),
    "crystal_tech": (
        "fm_digital_glass", "rising_digital_chirp", "instant_attack_segmented_decay",
        "stereo_motion_cross_delay", "short_shimmer_echo",
    ),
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
        "sample_width_bits", "target_peak_dbfs", "expected_anchor_count", "allow_variants",
        "common_event", "styles", "human_review_complete", "style_anchor_granted",
    }, "plan fields drift")
    require(plan["schema_version"] == "1.0.0" and plan["plan_id"] == PLAN_ID, "plan identity drift")
    require(plan["renderer_version"] == RENDERER_VERSION, "renderer identity drift")
    require(plan["sample_rate_hz"] == 48_000, "sample rate drift")
    require(plan["channels"] == 2 and plan["sample_width_bits"] == 24, "WAV contract drift")
    require(plan["target_peak_dbfs"] == -8.0, "peak standard drift")
    require(plan["expected_anchor_count"] == 3 and plan["allow_variants"] is False, "anchor budget drift")
    require(plan["human_review_complete"] is False and plan["style_anchor_granted"] is False, "plan pre-grants style")
    event = plan["common_event"]
    require(set(event) == {"event_id", "label_zh", "semantic_pattern", "target_ms", "pulses"}, "event fields drift")
    require(event["event_id"] == "confirm" and event["semantic_pattern"] == "rising_pair", "event identity drift")
    require(event["target_ms"] == 900, "event duration drift")
    require(event["pulses"] == [
        {"start_ms": 70, "frequency_hz": 523.25},
        {"start_ms": 300, "frequency_hz": 659.25},
    ], "common pitch/time skeleton drift")
    styles = plan["styles"]
    require([style.get("style_id") for style in styles] == list(EXPECTED_STYLE_IDS), "style identity/order drift")
    for style in styles:
        require(set(style) == {
            "style_id", "label_zh", "source_material", "transient_design", "envelope_design",
            "spatial_design", "tail_design", "audible_dimensions",
        }, "style fields drift")
        expected_tokens = EXPECTED_STYLE_TOKENS[style["style_id"]]
        actual_tokens = (
            style["source_material"], style["transient_design"], style["envelope_design"],
            style["spatial_design"], style["tail_design"],
        )
        require(actual_tokens == expected_tokens, "style design token drift")
        require(tuple(style["audible_dimensions"]) == EXPECTED_DIMENSIONS, "audible dimension closure drift")
    return plan


def deterministic_noise(index: int, salt: int) -> float:
    value = ((index + 1) * 0x9E3779B1 + salt * 0x85EBCA77) & 0xFFFFFFFF
    value ^= value >> 16
    value = (value * 0x7FEB352D) & 0xFFFFFFFF
    value ^= value >> 15
    return ((value & 0xFFFF) / 32767.5) - 1.0


def add_soft_pulse(mono: list[float], sample_rate: int, start_ms: int, frequency: float, salt: int) -> None:
    start = round(start_ms * sample_rate / 1000)
    length = round(0.46 * sample_rate)
    phase = 0.0
    sub_phase = 0.0
    filtered_noise = 0.0
    for offset in range(length):
        time_s = offset / sample_rate
        phase += 2.0 * math.pi * frequency / sample_rate
        sub_phase += 2.0 * math.pi * (frequency / 2.0) / sample_rate
        attack = math.sin(0.5 * math.pi * min(1.0, time_s / 0.026)) ** 2
        envelope = attack * math.exp(-time_s / 0.145)
        tone = 0.82 * math.sin(phase) + 0.13 * math.sin(sub_phase) + 0.035 * math.sin(2.0 * phase + 0.2)
        noise = deterministic_noise(offset, salt)
        filtered_noise = 0.91 * filtered_noise + 0.09 * noise
        mallet = filtered_noise * math.exp(-time_s / 0.018) * 0.07
        index = start + offset
        if index < len(mono):
            mono[index] += envelope * tone * 0.55 + mallet


def add_neutral_pulse(mono: list[float], sample_rate: int, start_ms: int, frequency: float) -> None:
    start = round(start_ms * sample_rate / 1000)
    length = round(0.245 * sample_rate)
    phase = 0.0
    for offset in range(length):
        time_s = offset / sample_rate
        phase += 2.0 * math.pi * frequency / sample_rate
        attack = math.sin(0.5 * math.pi * min(1.0, time_s / 0.005)) ** 2
        envelope = attack * math.exp(-time_s / 0.070)
        tone = math.sin(phase) + 0.14 * math.sin(2.0 * phase + 0.17)
        click = 0.065 * math.sin(2.0 * math.pi * 1_900.0 * time_s) * math.exp(-time_s / 0.0035)
        mono[start + offset] += envelope * tone * 0.56 + click


def add_scifi_pulse(
    left: list[float], right: list[float], sample_rate: int, start_ms: int,
    frequency: float, pulse_index: int,
) -> None:
    start = round(start_ms * sample_rate / 1000)
    length = round(0.34 * sample_rate)
    carrier_phase = 0.0
    mod_phase = 0.0
    pan = -0.30 if pulse_index == 0 else 0.30
    left_gain = math.sqrt((1.0 - pan) / 2.0)
    right_gain = math.sqrt((1.0 + pan) / 2.0)
    for offset in range(length):
        time_s = offset / sample_rate
        mod_frequency = 83.0 + 17.0 * pulse_index
        mod_phase += 2.0 * math.pi * mod_frequency / sample_rate
        modulation_index = 1.35 * math.exp(-time_s / 0.11)
        carrier_phase += 2.0 * math.pi * frequency / sample_rate
        attack = math.sin(0.5 * math.pi * min(1.0, time_s / 0.0025)) ** 2
        envelope = attack * math.exp(-time_s / 0.095)
        fm = math.sin(carrier_phase + modulation_index * math.sin(mod_phase))
        glass = 0.18 * math.sin(2.0 * carrier_phase + 0.4) + 0.07 * math.sin(3.0 * carrier_phase + 0.8)
        chirp_frequency = 1_600.0 + 2_400.0 * min(1.0, time_s / 0.014)
        chirp = 0.10 * math.sin(2.0 * math.pi * chirp_frequency * time_s) * math.exp(-time_s / 0.008)
        value = envelope * (fm + glass) * 0.50 + chirp
        index = start + offset
        left[index] += value * left_gain
        right[index] += value * right_gain


def delayed(source: list[float], delay_samples: int, gain: float) -> list[float]:
    result = [0.0] * len(source)
    for index in range(delay_samples, len(source)):
        result[index] = source[index - delay_samples] * gain
    return result


def render_style(plan: dict[str, Any], style_id: str) -> tuple[list[float], list[float]]:
    sample_rate = plan["sample_rate_hz"]
    length = round(plan["common_event"]["target_ms"] * sample_rate / 1000)
    pulses = plan["common_event"]["pulses"]
    if style_id == "soft_round":
        mono = [0.0] * length
        for index, pulse in enumerate(pulses):
            add_soft_pulse(mono, sample_rate, pulse["start_ms"], pulse["frequency_hz"], index + 11)
        left_delay = delayed(mono, round(0.011 * sample_rate), 0.12)
        right_delay = delayed(mono, round(0.019 * sample_rate), 0.16)
        left = [mono[index] + left_delay[index] for index in range(length)]
        right = [mono[index] + right_delay[index] for index in range(length)]
    elif style_id == "neutral_clear":
        mono = [0.0] * length
        for pulse in pulses:
            add_neutral_pulse(mono, sample_rate, pulse["start_ms"], pulse["frequency_hz"])
        left = list(mono)
        right = list(mono)
    elif style_id == "crystal_tech":
        base_left = [0.0] * length
        base_right = [0.0] * length
        for index, pulse in enumerate(pulses):
            add_scifi_pulse(
                base_left, base_right, sample_rate, pulse["start_ms"], pulse["frequency_hz"], index
            )
        left_echo = delayed(base_right, round(0.037 * sample_rate), 0.17)
        right_echo = delayed(base_left, round(0.053 * sample_rate), 0.19)
        left = [base_left[index] + left_echo[index] for index in range(length)]
        right = [base_right[index] + right_echo[index] for index in range(length)]
    else:
        raise ValueError("unsupported style")
    for channel in (left, right):
        mean = sum(channel) / len(channel)
        for index in range(len(channel)):
            channel[index] -= mean
    peak = max(max(abs(value) for value in left), max(abs(value) for value in right))
    require(peak > 0.1, "style renderer produced silence")
    target_peak = 10.0 ** (plan["target_peak_dbfs"] / 20.0)
    gain = target_peak / peak
    return ([value * gain for value in left], [value * gain for value in right])


def pcm24_stereo_bytes(left: list[float], right: list[float]) -> bytes:
    require(len(left) == len(right), "stereo length mismatch")
    output = bytearray()
    for left_value, right_value in zip(left, right, strict=True):
        for value in (left_value, right_value):
            integer = max(-8_388_608, min(8_388_607, round(value * 8_388_607)))
            output.extend(struct.pack("<i", integer)[:3])
    return bytes(output)


def write_wav_atomic(path: Path, left: list[float], right: list[float], sample_rate: int) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=path.parent, suffix=".wav.tmp", delete=False) as temporary:
        temporary_path = Path(temporary.name)
    try:
        with wave.open(str(temporary_path), "wb") as writer:
            writer.setnchannels(2)
            writer.setsampwidth(3)
            writer.setframerate(sample_rate)
            writer.writeframes(pcm24_stereo_bytes(left, right))
        temporary_path.replace(path)
    finally:
        temporary_path.unlink(missing_ok=True)


def rms(values: list[float]) -> float:
    return math.sqrt(sum(value * value for value in values) / len(values))


def metrics(left: list[float], right: list[float], sample_rate: int) -> dict[str, Any]:
    combined = [(left[index] + right[index]) * 0.5 for index in range(len(left))]
    mid = combined
    side = [(left[index] - right[index]) * 0.5 for index in range(len(left))]
    peak = max(max(abs(value) for value in left), max(abs(value) for value in right))
    combined_rms = math.sqrt((sum(value * value for value in left) + sum(value * value for value in right)) / (2 * len(left)))
    difference_rms = rms([combined[index] - combined[index - 1] for index in range(1, len(combined))])
    tail_start = round(0.52 * sample_rate)
    tail_rms = math.sqrt(
        (
            sum(value * value for value in left[tail_start:])
            + sum(value * value for value in right[tail_start:])
        ) / (2 * (len(left) - tail_start))
    )
    return {
        "peak_dbfs": round(20.0 * math.log10(max(peak, 1e-12)), 6),
        "rms_dbfs": round(20.0 * math.log10(max(combined_rms, 1e-12)), 6),
        "dc_offset_max": max(abs(sum(left) / len(left)), abs(sum(right) / len(right))),
        "clip_sample_count": sum(abs(value) >= 0.999 for value in left + right),
        "brightness_proxy": difference_rms / max(rms(combined), 1e-12),
        "stereo_width_ratio": rms(side) / max(rms(mid), 1e-12),
        "tail_energy_ratio": tail_rms / max(combined_rms, 1e-12),
    }


def normalized_correlation(a: list[float], b: list[float]) -> float:
    numerator = sum(left * right for left, right in zip(a, b, strict=True))
    denominator = math.sqrt(sum(value * value for value in a) * sum(value * value for value in b))
    return numerator / max(denominator, 1e-12)


def evaluate(items: list[dict[str, Any]], waveforms: dict[str, tuple[list[float], list[float]]]) -> dict[str, Any]:
    require(len(items) == 3, "anchor denominator drift")
    technical_pass_count = sum(
        abs(item["metrics"]["peak_dbfs"] + 8.0) <= 0.01
        and item["metrics"]["rms_dbfs"] >= -36.0
        and item["metrics"]["dc_offset_max"] <= 0.00001
        and item["metrics"]["clip_sample_count"] == 0
        for item in items
    )
    metric_by_style = {item["style_id"]: item["metrics"] for item in items}
    brightness = [metric_by_style[style]["brightness_proxy"] for style in EXPECTED_STYLE_IDS]
    width = [metric_by_style[style]["stereo_width_ratio"] for style in EXPECTED_STYLE_IDS]
    tails = [metric_by_style[style]["tail_energy_ratio"] for style in EXPECTED_STYLE_IDS]
    pairwise = []
    for left_index, left_style in enumerate(EXPECTED_STYLE_IDS):
        for right_style in EXPECTED_STYLE_IDS[left_index + 1:]:
            left_mono = [sum(values) * 0.5 for values in zip(*waveforms[left_style], strict=True)]
            right_mono = [sum(values) * 0.5 for values in zip(*waveforms[right_style], strict=True)]
            pairwise.append({
                "left_style": left_style,
                "right_style": right_style,
                "waveform_correlation": normalized_correlation(left_mono, right_mono),
            })
    distinctness_passed = bool(
        brightness[0] < brightness[1] < brightness[2]
        and width[1] < width[0] < width[2]
        and tails[1] < tails[2] < tails[0]
        and all(abs(item["waveform_correlation"]) < 0.97 for item in pairwise)
    )
    return {
        "anchor_count": 3,
        "technical_pass_count": technical_pass_count,
        "brightness_order": list(EXPECTED_STYLE_IDS),
        "brightness_values": brightness,
        "stereo_width_order": ["neutral_clear", "soft_round", "crystal_tech"],
        "stereo_width_values_by_style_order": width,
        "tail_energy_order": ["neutral_clear", "crystal_tech", "soft_round"],
        "tail_energy_values_by_style_order": tails,
        "pairwise_waveform": pairwise,
        "automatic_distinctness_passed": technical_pass_count == 3 and distinctness_passed,
        "human_review_complete": False,
        "style_anchor_granted": False,
    }


def build_review_html(plan: dict[str, Any], items: list[dict[str, Any]]) -> str:
    cards = []
    descriptions = {
        "soft_round": "应听到柔软起音、圆润衰减和轻微空气/空间尾音。",
        "neutral_clear": "应听到清晰短瞬态、干燥中心声像和较短尾音。",
        "crystal_tech": "应听到数字/FM 材质、立体声运动和短闪烁尾音。",
    }
    for style in plan["styles"]:
        item = next(value for value in items if value["style_id"] == style["style_id"])
        cards.append(
            f'<section><h2>{html.escape(style["label_zh"])}</h2>'
            f'<p>{html.escape(descriptions[style["style_id"]])}</p>'
            f'<audio controls preload="metadata" src="{html.escape(item["audio"]["path"])}"></audio></section>'
        )
    return f'''<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>系统确认音三风格锚点</title><style>:root{{color-scheme:dark}}body{{font:17px system-ui;max-width:900px;margin:34px auto;padding:0 20px;background:#101218;color:#eef2f7}}.notice,section{{background:#171a22;border:1px solid #414957;border-radius:14px;padding:19px;margin:18px 0}}audio{{width:100%;margin-top:10px}}</style></head><body><h1>系统确认音：三种真实风格锚点</h1><div class="notice"><p>三条使用完全相同的上行双音、音高和时间位置，不再通过移调制造差异。请判断它们是否真的像三个不同主题，同时是否都仍表达“确认成功”。</p><p>只需回复：三种是否明显不同；哪一种适合作为默认主题；哪一种仍不合格。</p></div>{''.join(cards)}</body></html>'''


def render_anchors(plan_path: Path, output: Path) -> dict[str, Any]:
    require(not output.exists(), "style anchor output already exists")
    plan = load_plan(plan_path)
    output.mkdir()
    items = []
    waveforms: dict[str, tuple[list[float], list[float]]] = {}
    for ordinal, style in enumerate(plan["styles"], start=1):
        style_id = style["style_id"]
        left, right = render_style(plan, style_id)
        waveforms[style_id] = (left, right)
        relative_path = Path("audio") / f"confirm--{style_id}.wav"
        audio_path = output / relative_path
        write_wav_atomic(audio_path, left, right, plan["sample_rate_hz"])
        items.append({
            "anchor_id": f"system-style-anchor-{ordinal:02d}",
            "event_id": "confirm",
            "style_id": style_id,
            "audible_dimensions": style["audible_dimensions"],
            "audio": {
                "path": relative_path.as_posix(),
                "sha256": sha256_file(audio_path),
                "bytes": audio_path.stat().st_size,
                "sample_rate_hz": plan["sample_rate_hz"],
                "channels": plan["channels"],
                "sample_width_bits": plan["sample_width_bits"],
                "frames": len(left),
            },
            "metrics": metrics(left, right, plan["sample_rate_hz"]),
        })
    evaluation = evaluate(items, waveforms)
    manifest = {
        "schema_version": "1.0.0",
        "manifest_id": "sfx-system-interaction-style-anchors-generation-v1",
        "plan_file_sha256": sha256_file(plan_path),
        "renderer_version": RENDERER_VERSION,
        "common_event": plan["common_event"],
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
    manifest = render_anchors(args.plan.resolve(), args.output.resolve())
    evaluation = manifest["evaluation"]
    print(json.dumps({
        "status": "ready_for_three_anchor_human_review",
        "output": str(args.output.resolve()),
        "technicalPassCount": evaluation["technical_pass_count"],
        "automaticDistinctnessPassed": evaluation["automatic_distinctness_passed"],
        "styleAnchorGranted": False,
    }, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
