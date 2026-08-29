#!/usr/bin/env python3
"""Build a strict 128-profile system-interaction Style DNA registry."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
from typing import Any


REGISTRY_VERSION = "system-interaction-style-registry-v1"
CONTROL_KEYS = (
    "brightness_milli", "transient_hardness_milli", "attack_ms", "decay_ms",
    "modulation_depth_milli", "stereo_width_milli", "tail_ms",
    "saturation_milli", "texture_milli",
)
CONTROL_RANGES = {
    "brightness_milli": (40, 960),
    "transient_hardness_milli": (40, 960),
    "attack_ms": (1, 60),
    "decay_ms": (35, 360),
    "modulation_depth_milli": (0, 950),
    "stereo_width_milli": (0, 900),
    "tail_ms": (5, 520),
    "saturation_milli": (0, 900),
    "texture_milli": (0, 950),
}


def archetype(
    archetype_id: str, label_zh: str, design: tuple[str, str, str, str, str, str],
    controls: tuple[int, int, int, int, int, int, int, int, int],
) -> dict[str, Any]:
    return {
        "archetype_id": archetype_id,
        "label_zh": label_zh,
        "source_material": design[0],
        "transient_family": design[1],
        "envelope_family": design[2],
        "modulation_family": design[3],
        "space_family": design[4],
        "tail_family": design[5],
        "base_controls": dict(zip(CONTROL_KEYS, controls, strict=True)),
    }


ARCHETYPES = (
    archetype("neutral_clear", "中性清晰", ("clean_sine_hybrid", "precise_click", "fast_dry", "none", "mono_dry", "minimal_tail"), (500, 520, 5, 105, 0, 0, 35, 80, 80)),
    archetype("soft_round", "柔和圆润", ("warm_sine_mallet", "soft_filtered_mallet", "slow_round", "gentle_drift", "subtle_room", "long_air"), (330, 220, 26, 210, 90, 140, 260, 60, 180)),
    archetype("crystal_tech", "科技晶亮", ("fm_digital_glass", "digital_chirp", "fast_segmented", "fm_shimmer", "stereo_cross", "shimmer_tail"), (780, 680, 3, 125, 470, 430, 145, 160, 260)),
    archetype("mechanical_tactile", "机械触感", ("relay_resonator", "metal_clack", "double_stage", "ring_mod", "narrow_chamber", "damped_ring"), (570, 820, 2, 135, 280, 120, 130, 330, 510)),
    archetype("retro_pixel", "复古像素", ("pulse_chip", "quantized_blip", "hard_gate", "step_mod", "mono_quantized", "bit_release"), (690, 740, 1, 70, 390, 0, 45, 520, 420)),
    archetype("playful_bubble", "活泼弹性", ("elastic_sine", "bubble_pop", "bounce", "pitch_scoop", "alternating_pan", "spring_echo"), (540, 430, 4, 155, 510, 320, 165, 130, 340)),
    archetype("dark_cinematic", "暗黑电影", ("low_resonator", "sub_impact", "slow_bloom", "low_pulse", "wide_hall", "dark_tail"), (170, 760, 18, 285, 210, 520, 380, 480, 250)),
    archetype("luxury_glass", "精致玻璃", ("bell_partial", "delicate_tap", "clean_long", "slow_shimmer", "wide_salon", "glass_tail"), (860, 360, 6, 245, 240, 380, 300, 40, 120)),
    archetype("warm_analog", "温暖模拟", ("analog_triangle", "soft_switch", "rounded", "chorus", "narrow_tape", "warm_decay"), (390, 330, 11, 190, 330, 150, 215, 390, 210)),
    archetype("minimal_zen", "极简禅意", ("pure_sine", "wood_tick", "sparse", "none", "mono_room", "short_natural"), (260, 280, 9, 145, 0, 55, 110, 0, 55)),
    archetype("arcade_punch", "街机冲击", ("square_stack", "punch_click", "snappy", "rapid_vibrato", "stereo_snap", "short_arcade"), (720, 870, 1, 80, 520, 260, 70, 610, 470)),
    archetype("holographic_air", "全息空气", ("airy_additive", "light_spark", "hover", "spectral_motion", "wide_float", "air_tail"), (810, 300, 14, 235, 640, 610, 350, 70, 290)),
    archetype("industrial_rugged", "工业硬朗", ("metal_noise", "hard_clank", "hard_gate", "amplitude_pulse", "wide_factory", "metal_decay"), (610, 920, 1, 125, 430, 470, 180, 690, 760)),
    archetype("fantasy_rune", "幻想符文", ("harmonic_bell", "rune_strike", "ritual_bloom", "slow_tremolo", "stereo_orbit", "magic_tail"), (700, 490, 12, 260, 360, 490, 340, 180, 360)),
    archetype("bio_organic", "生物有机", ("formant_organic", "wet_pop", "soft_pulse", "organic_wobble", "asymmetric_body", "breath_tail"), (420, 460, 8, 205, 580, 270, 240, 260, 720)),
    archetype("cyber_glitch", "赛博故障", ("granular_digital", "glitch_tick", "cut_segment", "data_stutter", "stereo_jump", "glitch_tail"), (830, 880, 1, 95, 790, 680, 105, 730, 820)),
)


PALETTES = (
    ("balanced", "均衡", {}),
    ("soft_color", "柔化", {"brightness_milli": -120, "transient_hardness_milli": -130, "attack_ms": 7, "decay_ms": 28, "tail_ms": 35, "saturation_milli": -35}),
    ("bright_color", "明亮", {"brightness_milli": 135, "transient_hardness_milli": 75, "attack_ms": -2, "modulation_depth_milli": 45, "texture_milli": 55}),
    ("dark_color", "深色", {"brightness_milli": -155, "decay_ms": 35, "modulation_depth_milli": -40, "tail_ms": 60, "saturation_milli": 70}),
    ("compact", "紧凑", {"transient_hardness_milli": 35, "attack_ms": -2, "decay_ms": -38, "stereo_width_milli": -110, "tail_ms": -80, "texture_milli": -35}),
    ("spacious", "宽阔", {"decay_ms": 24, "modulation_depth_milli": 35, "stereo_width_milli": 180, "tail_ms": 135, "texture_milli": 25}),
    ("restrained", "克制", {"transient_hardness_milli": -90, "decay_ms": -20, "modulation_depth_milli": -75, "stereo_width_milli": -35, "saturation_milli": -90, "texture_milli": -70}),
    ("expressive", "张扬", {"brightness_milli": 65, "transient_hardness_milli": 90, "modulation_depth_milli": 105, "stereo_width_milli": 70, "saturation_milli": 85, "texture_milli": 80}),
)


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def canonical_json(value: Any) -> bytes:
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")


def clamp_control(key: str, value: int) -> int:
    minimum, maximum = CONTROL_RANGES[key]
    return max(minimum, min(maximum, value))


def design_signature(value: dict[str, Any]) -> tuple[str, ...]:
    return tuple(value[key] for key in (
        "source_material", "transient_family", "envelope_family",
        "modulation_family", "space_family", "tail_family",
    ))


def build_registry() -> dict[str, Any]:
    require(len(ARCHETYPES) == 16 and len(PALETTES) == 8, "registry axis denominator drift")
    require(len({item["archetype_id"] for item in ARCHETYPES}) == 16, "archetype identity duplicated")
    require(len({design_signature(item) for item in ARCHETYPES}) == 16, "archetype design signature duplicated")
    require(len({item[0] for item in PALETTES}) == 8, "palette identity duplicated")
    profiles = []
    for archetype_value in ARCHETYPES:
        for palette_id, palette_label_zh, deltas in PALETTES:
            require(set(deltas) <= set(CONTROL_KEYS), "palette changes unknown control")
            if palette_id != "balanced":
                require(len(deltas) >= 5, "palette must change at least five controls")
            controls = {
                key: clamp_control(key, archetype_value["base_controls"][key] + deltas.get(key, 0))
                for key in CONTROL_KEYS
            }
            changed_controls = [
                key for key in CONTROL_KEYS
                if controls[key] != archetype_value["base_controls"][key]
            ]
            if palette_id != "balanced":
                require(len(changed_controls) >= 4, "clamping collapsed multidimensional palette")
            profile_identity = {
                "registry_version": REGISTRY_VERSION,
                "style_id": f"{archetype_value['archetype_id']}--{palette_id}",
                "archetype_id": archetype_value["archetype_id"],
                "palette_id": palette_id,
                "design_signature": design_signature(archetype_value),
                "resolved_controls": controls,
            }
            effective_design = {
                "design_signature": profile_identity["design_signature"],
                "resolved_controls": controls,
            }
            profiles.append({
                "style_id": profile_identity["style_id"],
                "label_zh": f"{archetype_value['label_zh']} / {palette_label_zh}",
                "archetype_id": archetype_value["archetype_id"],
                "palette_id": palette_id,
                "source_material": archetype_value["source_material"],
                "transient_family": archetype_value["transient_family"],
                "envelope_family": archetype_value["envelope_family"],
                "modulation_family": archetype_value["modulation_family"],
                "space_family": archetype_value["space_family"],
                "tail_family": archetype_value["tail_family"],
                "resolved_controls": controls,
                "changed_controls_from_balanced": changed_controls,
                "effective_design_fingerprint": hashlib.sha256(
                    canonical_json(effective_design)
                ).hexdigest(),
                "profile_fingerprint": hashlib.sha256(canonical_json(profile_identity)).hexdigest(),
                "human_archetype_approved": True,
                "production_ready": False,
            })
    require(len(profiles) == 128, "profile denominator drift")
    require(len({item["style_id"] for item in profiles}) == 128, "style identity duplicated")
    require(
        len({item["effective_design_fingerprint"] for item in profiles}) == 128,
        "effective style design duplicated",
    )
    require(len({item["profile_fingerprint"] for item in profiles}) == 128, "profile fingerprint duplicated")
    require(all("pitch" not in key for key in CONTROL_KEYS), "style registry must not own semantic pitch")
    registry = {
        "schema_version": "1.0.0",
        "registry_version": REGISTRY_VERSION,
        "architecture": "16_audible_archetypes_x_8_multidimensional_palettes",
        "archetype_count": 16,
        "palette_count": 8,
        "style_profile_count": 128,
        "semantic_pitch_owned_by_event_grammar": True,
        "raw_parameter_controls_publicly_exposed": False,
        "profiles": profiles,
        "human_approved_archetype_count": 16,
        "human_archetype_review_complete": True,
        "archetype_style_standard_granted": True,
        "production_ready_profile_count": 0,
        "style_standard_granted": False,
    }
    registry["registry_payload_sha256"] = hashlib.sha256(canonical_json(registry)).hexdigest()
    return registry


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    output = args.output.resolve()
    require(args.output.is_absolute() and output.parent.is_dir(), "output parent must exist")
    require(not output.exists(), "registry output already exists")
    registry = build_registry()
    output.write_text(json.dumps(registry, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({
        "status": "style_registry_built_not_production_ready",
        "output": str(output),
        "archetypeCount": registry["archetype_count"],
        "paletteCount": registry["palette_count"],
        "styleProfileCount": registry["style_profile_count"],
        "humanApprovedArchetypeCount": registry["human_approved_archetype_count"],
        "styleStandardGranted": False,
    }, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
