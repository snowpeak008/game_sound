#!/usr/bin/env python3
"""Resolve a bounded natural-language style hint to one registered system SFX style ID."""

from __future__ import annotations

import argparse
import json
from pathlib import Path
import re
import unicodedata
from typing import Any


ARCHETYPE_TERMS = {
    "neutral_clear": ("中性清晰", "中性", "neutral clear", "neutral"),
    "soft_round": ("柔和圆润", "圆润", "柔和", "soft round"),
    "crystal_tech": ("科技晶亮", "晶体科技", "晶亮", "crystal tech", "crystal"),
    "mechanical_tactile": ("机械触感", "机械", "mechanical tactile", "mechanical"),
    "retro_pixel": ("复古像素", "像素", "retro pixel", "pixel"),
    "playful_bubble": ("活泼气泡", "气泡", "playful bubble", "playful"),
    "dark_cinematic": ("暗黑电影", "暗黑", "dark cinematic", "cinematic"),
    "luxury_glass": ("精致玻璃", "奢华玻璃", "luxury glass", "delicate glass"),
    "warm_analog": ("温暖模拟", "模拟电路", "warm analog", "analog"),
    "minimal_zen": ("极简禅意", "极简", "禅意", "minimal zen", "zen"),
    "arcade_punch": ("街机冲击", "街机", "arcade punch", "arcade"),
    "holographic_air": ("全息空气", "全息", "holographic air", "holographic"),
    "industrial_rugged": ("工业硬朗", "工业", "industrial rugged", "rugged"),
    "fantasy_rune": ("幻想符文", "符文", "魔法", "fantasy rune", "fantasy"),
    "bio_organic": ("生物有机", "有机生物", "bio organic", "organic"),
    "cyber_glitch": ("赛博故障", "赛博", "数据故障", "cyber glitch", "glitch"),
}

PALETTE_TERMS = {
    "balanced": ("均衡", "balanced"),
    "soft_color": ("柔化", "soft color"),
    "bright_color": ("明亮", "bright color", "bright"),
    "dark_color": ("深色", "dark color"),
    "compact": ("紧凑", "compact"),
    "spacious": ("宽阔", "宽广", "spacious"),
    "restrained": ("克制", "restrained"),
    "expressive": ("张扬", "expressive"),
}


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def normalize(value: str) -> str:
    normalized = unicodedata.normalize("NFKC", value).casefold().strip()
    return re.sub(r"\s+", " ", normalized)


def matching_ids(text: str, lexicon: dict[str, tuple[str, ...]]) -> list[str]:
    return [
        identity
        for identity, terms in lexicon.items()
        if any(normalize(term) in text for term in terms)
    ]


def resolve_style_hint(
    style_hint: str | None, registry: dict[str, Any], qualification: dict[str, Any],
) -> dict[str, Any]:
    require(registry["style_profile_count"] == 128, "registry denominator drift")
    require(qualification["registry_payload_sha256"] == registry["registry_payload_sha256"], "qualification registry binding drift")
    hint = normalize(style_hint or "")
    defaulted = not hint
    if defaulted:
        archetype_id = "neutral_clear"
        palette_id = "balanced"
        archetype_matches = []
        palette_matches = []
    else:
        archetype_matches = matching_ids(hint, ARCHETYPE_TERMS)
        palette_matches = matching_ids(hint, PALETTE_TERMS)
        require(archetype_matches, "unsupported style archetype text")
        require(len(archetype_matches) == 1, "ambiguous style archetype text")
        require(len(palette_matches) <= 1, "ambiguous style palette text")
        archetype_id = archetype_matches[0]
        palette_id = palette_matches[0] if palette_matches else "balanced"
    style_id = f"{archetype_id}--{palette_id}"
    profile = next((item for item in registry["profiles"] if item["style_id"] == style_id), None)
    require(profile is not None, "resolved style is not registered")
    qualified_ids = {item["style_id"] for item in qualification["qualified_profiles"]}
    production_ready = style_id in qualified_ids
    return {
        "resolver_version": "system-interaction-style-text-resolver-v1",
        "normalized_style_hint": hint,
        "defaulted": defaulted,
        "style_id": style_id,
        "archetype_id": archetype_id,
        "palette_id": palette_id,
        "profile_fingerprint": profile["profile_fingerprint"],
        "registered": True,
        "production_ready": production_ready,
        "route_status": "production_ready" if production_ready else "registered_unqualified",
        "raw_parameter_controls_exposed": False,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--style-hint", type=str)
    parser.add_argument("--registry", type=Path, required=True)
    parser.add_argument("--qualification", type=Path, required=True)
    args = parser.parse_args()
    require(args.registry.is_absolute() and args.qualification.is_absolute(), "input paths must be absolute")
    registry = json.loads(args.registry.read_text(encoding="utf-8"))
    qualification = json.loads(args.qualification.read_text(encoding="utf-8"))
    result = resolve_style_hint(args.style_hint, registry, qualification)
    print(json.dumps(result, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
