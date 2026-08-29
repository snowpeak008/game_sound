#!/usr/bin/env python3
"""Render one bounded 16-archetype system-confirm listening sampler."""

from __future__ import annotations

import argparse
import hashlib
import html
import importlib.util
import json
import math
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
PLAN_PATH = ROOT / "schemas/sfx/qualification/system-interaction-style-anchors.v1.json"
REGISTRY_PATH = ROOT / "tools/sfx/build_system_interaction_style_registry.py"
BASE_RENDERER_PATH = ROOT / "tools/sfx/render_system_interaction_style_anchors.py"
SAMPLER_VERSION = "system-interaction-archetype-sampler-v2"


def load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    if not spec or not spec.loader:
        raise ValueError(f"cannot load module: {name}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


REGISTRY = load_module("batch16_style_registry", REGISTRY_PATH)
BASE_RENDERER = load_module("batch15_style_anchors", BASE_RENDERER_PATH)


DESCRIPTIONS = {
    "neutral_clear": "短、干、居中，强调信息清晰和低打扰。",
    "soft_round": "柔软起音、圆润衰减，带轻微空气感。",
    "crystal_tech": "数字晶体材质、立体声运动和闪烁尾音。",
    "mechanical_tactile": "继电器与金属触点质感，瞬态明确。",
    "retro_pixel": "受限位深与脉冲波材质，接近复古像素界面。",
    "playful_bubble": "弹性气泡瞬态、轻摆动和跳跃空间感。",
    "dark_cinematic": "低频共鸣、暗色冲击和较宽的电影尾部。",
    "luxury_glass": "精细玻璃泛音、轻触瞬态和干净长尾。",
    "warm_analog": "三角波与轻微漂移，形成温暖模拟电路感。",
    "minimal_zen": "纯净正弦与木质轻点，稀疏而克制。",
    "arcade_punch": "方波堆叠与快速硬瞬态，强调街机冲击。",
    "holographic_air": "空气噪声、频谱漂浮和宽阔全息空间。",
    "industrial_rugged": "金属噪声、硬碰撞和工厂空间反射。",
    "fantasy_rune": "谐波钟声、缓慢颤动和魔法轨迹尾音。",
    "bio_organic": "湿润有机瞬态、非对称摆动和呼吸尾部。",
    "cyber_glitch": "颗粒门控、数据断续和左右跳变。",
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


def deterministic_noise(index: int, salt: int) -> float:
    value = ((index + 1) * 0x9E3779B1 + salt * 0x85EBCA77) & 0xFFFFFFFF
    value ^= value >> 16
    value = (value * 0x7FEB352D) & 0xFFFFFFFF
    value ^= value >> 15
    return ((value & 0xFFFF) / 32767.5) - 1.0


def triangle(phase: float) -> float:
    return (2.0 / math.pi) * math.asin(math.sin(phase))


def source_sample(style_id: str, phase: float, time_s: float, noise: float, pulse_index: int) -> float:
    if style_id == "neutral_clear":
        return math.sin(phase) + 0.14 * math.sin(2.0 * phase + 0.17)
    if style_id == "soft_round":
        return 0.82 * math.sin(phase) + 0.13 * math.sin(0.5 * phase) + 0.035 * math.sin(2.0 * phase + 0.2)
    if style_id == "crystal_tech":
        fm = math.sin(phase + 1.25 * math.exp(-time_s / 0.11) * math.sin(2.0 * math.pi * (83.0 + 17.0 * pulse_index) * time_s))
        return fm + 0.18 * math.sin(2.0 * phase + 0.4) + 0.07 * math.sin(3.0 * phase + 0.8)
    if style_id == "mechanical_tactile":
        return 0.56 * math.sin(phase) + 0.27 * math.sin(1.414 * phase + 0.4) + 0.10 * noise
    if style_id == "retro_pixel":
        raw = 0.76 * (1.0 if math.sin(phase) >= 0.0 else -1.0) + 0.18 * triangle(2.0 * phase)
        return round(raw * 7.0) / 7.0
    if style_id == "playful_bubble":
        return 0.80 * math.sin(phase + 0.42 * math.sin(2.0 * math.pi * 13.0 * time_s)) + 0.15 * math.sin(2.0 * phase)
    if style_id == "dark_cinematic":
        return 0.54 * math.sin(phase) + 0.33 * math.sin(0.5 * phase) + 0.08 * noise
    if style_id == "luxury_glass":
        return 0.58 * math.sin(phase) + 0.27 * math.sin(2.71 * phase + 0.2) + 0.13 * math.sin(4.07 * phase)
    if style_id == "warm_analog":
        drift = 0.018 * math.sin(2.0 * math.pi * 4.2 * time_s + pulse_index)
        chorus = 0.12 * math.sin(2.0 * math.pi * 3.1 * time_s + 0.7 * pulse_index)
        return 0.48 * triangle(phase + drift) + 0.25 * triangle(0.995 * phase + 0.8 + chorus) + 0.16 * math.sin(2.0 * phase)
    if style_id == "minimal_zen":
        return 0.94 * math.sin(phase)
    if style_id == "arcade_punch":
        square = 1.0 if math.sin(phase) >= 0.0 else -1.0
        return 0.43 * square + 0.29 * triangle(1.5 * phase + 0.2) + 0.18 * math.sin(3.93 * phase + 0.4)
    if style_id == "holographic_air":
        shimmer = math.sin(phase + 1.8 * math.sin(2.0 * math.pi * 31.0 * time_s))
        return 0.54 * shimmer + 0.19 * math.sin(2.0 * phase) + 0.16 * noise
    if style_id == "industrial_rugged":
        return 0.40 * math.sin(phase) + 0.30 * math.sin(1.73 * phase) + 0.20 * math.sin(2.37 * phase + 0.6) + 0.22 * noise
    if style_id == "fantasy_rune":
        tremolo = 0.78 + 0.22 * math.sin(2.0 * math.pi * 6.5 * time_s)
        return tremolo * (0.55 * math.sin(phase) + 0.24 * math.sin(2.0 * phase) + 0.15 * math.sin(3.01 * phase + 0.5))
    if style_id == "bio_organic":
        wobble = 1.0 + 0.22 * math.sin(2.0 * math.pi * 9.0 * time_s + 0.7 * pulse_index)
        return 0.64 * math.sin(phase) * wobble + 0.18 * math.sin(2.43 * phase) + 0.12 * noise
    if style_id == "cyber_glitch":
        gate = 1.0 if int(time_s * 92.0 + pulse_index) % 5 not in (1, 4) else 0.12
        crushed = round(math.sin(phase + 0.8 * math.sin(2.0 * math.pi * 47.0 * time_s)) * 6.0) / 6.0
        return gate * (0.72 * crushed + 0.20 * noise)
    raise ValueError(f"unsupported generated archetype: {style_id}")


def add_transient(style_id: str, time_s: float, noise: float, phase: float) -> float:
    if style_id == "neutral_clear":
        return 0.065 * math.sin(3.6 * phase) * math.exp(-time_s / 0.0035)
    if style_id == "soft_round":
        return 0.055 * noise * math.exp(-time_s / 0.018)
    if style_id == "crystal_tech":
        return 0.10 * math.sin(5.2 * phase) * math.exp(-time_s / 0.008)
    if style_id in {"mechanical_tactile", "industrial_rugged"}:
        return (0.34 * noise + 0.16 * math.sin(5.3 * phase)) * math.exp(-time_s / 0.009)
    if style_id in {"retro_pixel", "arcade_punch", "cyber_glitch"}:
        return 0.24 * math.sin(7.0 * phase) * math.exp(-time_s / 0.004)
    if style_id in {"luxury_glass", "fantasy_rune"}:
        return 0.13 * math.sin(4.8 * phase) * math.exp(-time_s / 0.014)
    if style_id in {"playful_bubble", "bio_organic"}:
        return 0.16 * noise * math.exp(-time_s / 0.018)
    if style_id == "minimal_zen":
        return 0.10 * noise * math.exp(-time_s / 0.006)
    if style_id in {"dark_cinematic", "warm_analog", "holographic_air"}:
        return 0.07 * noise * math.exp(-time_s / 0.024)
    return 0.0


def render_generated_style(
    plan: dict[str, Any], style_id: str, controls: dict[str, int], ordinal: int,
) -> tuple[list[float], list[float]]:
    sample_rate = plan["sample_rate_hz"]
    length = round(plan["common_event"]["target_ms"] * sample_rate / 1000)
    left = [0.0] * length
    right = [0.0] * length
    attack_s = controls["attack_ms"] / 1000.0
    decay_s = max(0.040, controls["decay_ms"] / 1000.0 * 0.58)
    width = controls["stereo_width_milli"] / 1000.0
    modulation = controls["modulation_depth_milli"] / 1000.0
    saturation = controls["saturation_milli"] / 1000.0
    for pulse_index, pulse in enumerate(plan["common_event"]["pulses"]):
        start = round(pulse["start_ms"] * sample_rate / 1000)
        render_s = min(0.58, (controls["decay_ms"] + controls["tail_ms"] + 95) / 1000.0)
        render_samples = min(length - start, round(render_s * sample_rate))
        phase = 0.0
        for offset in range(render_samples):
            time_s = offset / sample_rate
            motion = 1.0
            if style_id == "playful_bubble":
                motion += 0.085 * math.exp(-time_s / 0.055)
            elif style_id == "bio_organic":
                motion += 0.018 * math.sin(2.0 * math.pi * 7.0 * time_s)
            elif style_id == "cyber_glitch":
                motion += 0.012 * (1.0 if int(time_s * 35.0) % 2 == 0 else -1.0)
            elif style_id == "holographic_air":
                motion += 0.008 * modulation * math.sin(2.0 * math.pi * 11.0 * time_s)
            phase += 2.0 * math.pi * pulse["frequency_hz"] * motion / sample_rate
            attack = math.sin(0.5 * math.pi * min(1.0, time_s / max(attack_s, 1.0 / sample_rate))) ** 2
            envelope = attack * math.exp(-time_s / decay_s)
            noise = deterministic_noise(offset, ordinal * 17 + pulse_index * 31)
            value = envelope * source_sample(style_id, phase, time_s, noise, pulse_index)
            if style_id == "minimal_zen":
                value *= math.exp(-time_s / 0.065)
            value += add_transient(style_id, time_s, noise, phase)
            if saturation > 0.0:
                drive = 1.0 + 2.2 * saturation
                value = math.tanh(value * drive) / math.tanh(drive)
            pan_motion = 0.0
            if style_id in {"holographic_air", "fantasy_rune"}:
                pan_motion = 0.32 * math.sin(2.0 * math.pi * (1.8 + pulse_index) * time_s)
            elif style_id == "cyber_glitch":
                pan_motion = 0.48 * (1.0 if int(time_s * 24.0) % 2 == 0 else -1.0)
            base_pan = (-0.24 if pulse_index == 0 else 0.24) * width + pan_motion * width
            pan = max(-0.82, min(0.82, base_pan))
            left_gain = math.sqrt((1.0 - pan) * 0.5)
            right_gain = math.sqrt((1.0 + pan) * 0.5)
            index = start + offset
            left[index] += value * left_gain
            right[index] += value * right_gain
    delay_ms = 17 + round(36 * width)
    delay_samples = round(delay_ms * sample_rate / 1000)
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
    require(peak > 0.05, "archetype renderer produced silence")
    target_peak = 10.0 ** (plan["target_peak_dbfs"] / 20.0)
    gain = target_peak / peak
    return [value * gain for value in left], [value * gain for value in right]


def normalized_correlation(a: list[float], b: list[float]) -> float:
    numerator = sum(left * right for left, right in zip(a, b, strict=True))
    denominator = math.sqrt(sum(value * value for value in a) * sum(value * value for value in b))
    return numerator / max(denominator, 1e-12)


def build_review_html(items: list[dict[str, Any]]) -> str:
    cards = []
    for item in items:
        cards.append(
            '<section>'
            f'<div class="num">{item["ordinal"]:02d}</div>'
            f'<h2>{html.escape(item["label_zh"])}</h2>'
            f'<p>{html.escape(DESCRIPTIONS[item["archetype_id"]])}</p>'
            f'<audio controls preload="metadata" src="{html.escape(item["audio"]["path"])}"></audio>'
            '</section>'
        )
    return f'''<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>16 种系统音效基础风格</title><style>:root{{color-scheme:dark}}body{{font:16px system-ui;max-width:1120px;margin:30px auto;padding:0 18px;background:#0e1117;color:#edf2f7}}.notice{{background:#18202c;border:1px solid #4c6079;border-radius:14px;padding:18px;margin:18px 0 26px}}main{{display:grid;grid-template-columns:repeat(auto-fit,minmax(310px,1fr));gap:14px}}section{{position:relative;background:#171b24;border:1px solid #394455;border-radius:14px;padding:18px}}.num{{position:absolute;right:14px;top:12px;color:#8291a7;font:700 14px monospace}}h2{{font-size:19px;margin:0 0 8px}}p{{min-height:48px;color:#bac5d3}}audio{{width:100%}}</style></head><body><h1>同一确认事件：16 种基础风格原型</h1><div class="notice"><p>所有样本使用相同的上行双音、音高位置、开始时间、900 ms 总长度和 -8 dBFS 峰值。差异来自声源材质、瞬态、包络、调制、空间和尾音。</p><p>这次只听基础原型，不需要检查 128 个变体。重点判断：是否明显像不同风格；是否仍表达“确认成功”；是否存在彼此近似或明显难听的原型。</p></div><main>{''.join(cards)}</main></body></html>'''


def render_sampler(output: Path) -> dict[str, Any]:
    require(not output.exists(), "archetype sampler output already exists")
    plan = BASE_RENDERER.load_plan(PLAN_PATH)
    registry = REGISTRY.build_registry()
    balanced = [profile for profile in registry["profiles"] if profile["palette_id"] == "balanced"]
    require(len(balanced) == 16, "balanced archetype denominator drift")
    output.mkdir(parents=False)
    waveforms: dict[str, tuple[list[float], list[float]]] = {}
    items = []
    approved = set(BASE_RENDERER.EXPECTED_STYLE_IDS)
    for ordinal, profile in enumerate(balanced, start=1):
        style_id = profile["archetype_id"]
        if style_id in approved:
            left, right = BASE_RENDERER.render_style(plan, style_id)
            renderer = "batch15_human_approved_anchor"
        else:
            left, right = render_generated_style(plan, style_id, profile["resolved_controls"], ordinal)
            renderer = SAMPLER_VERSION
        waveforms[style_id] = (left, right)
        relative_path = Path("audio") / f"confirm--{style_id}.wav"
        audio_path = output / relative_path
        BASE_RENDERER.write_wav_atomic(audio_path, left, right, plan["sample_rate_hz"])
        item_metrics = BASE_RENDERER.metrics(left, right, plan["sample_rate_hz"])
        items.append({
            "ordinal": ordinal,
            "archetype_id": style_id,
            "label_zh": profile["label_zh"].split(" / ", 1)[0],
            "effective_design_fingerprint": profile["effective_design_fingerprint"],
            "renderer": renderer,
            "human_approved_before_sampler": style_id in approved,
            "audio": {
                "path": relative_path.as_posix(),
                "sha256": sha256_file(audio_path),
                "frames": len(left),
                "sample_rate_hz": plan["sample_rate_hz"],
                "channels": 2,
                "sample_width_bits": 24,
            },
            "metrics": item_metrics,
        })
    technical_pass_count = sum(
        abs(item["metrics"]["peak_dbfs"] + 8.0) <= 0.01
        and item["metrics"]["clip_sample_count"] == 0
        and item["metrics"]["dc_offset_max"] <= 0.00001
        for item in items
    )
    correlations = []
    for left_index, left_item in enumerate(items):
        left_style = left_item["archetype_id"]
        left_mono = [(a + b) * 0.5 for a, b in zip(*waveforms[left_style], strict=True)]
        for right_item in items[left_index + 1:]:
            right_style = right_item["archetype_id"]
            right_mono = [(a + b) * 0.5 for a, b in zip(*waveforms[right_style], strict=True)]
            correlations.append({
                "left": left_style,
                "right": right_style,
                "correlation": normalized_correlation(left_mono, right_mono),
            })
    unique_audio_count = len({item["audio"]["sha256"] for item in items})
    manifest = {
        "schema_version": "1.0.0",
        "sampler_version": SAMPLER_VERSION,
        "common_event": plan["common_event"],
        "archetype_count": 16,
        "items": items,
        "automatic_evaluation": {
            "technical_pass_count": technical_pass_count,
            "unique_audio_count": unique_audio_count,
            "maximum_absolute_waveform_correlation": max(abs(item["correlation"]) for item in correlations),
            "pairwise_correlations": correlations,
            "duplicate_audio_detected": unique_audio_count != 16,
        },
        "human_review_complete": False,
        "human_approved_archetype_count": 3,
        "style_standard_granted": False,
    }
    manifest["manifest_payload_sha256"] = hashlib.sha256(canonical_json(manifest)).hexdigest()
    (output / "generation-manifest.json").write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    (output / "review.html").write_text(build_review_html(items), encoding="utf-8")
    return manifest


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    output = args.output.resolve()
    require(args.output.is_absolute() and output.parent.is_dir(), "output parent must exist")
    manifest = render_sampler(output)
    print(json.dumps({
        "status": "ready_for_bounded_16_archetype_listening",
        "output": str(output),
        "technicalPassCount": manifest["automatic_evaluation"]["technical_pass_count"],
        "uniqueAudioCount": manifest["automatic_evaluation"]["unique_audio_count"],
        "maximumAbsoluteWaveformCorrelation": manifest["automatic_evaluation"]["maximum_absolute_waveform_correlation"],
        "styleStandardGranted": False,
    }, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
