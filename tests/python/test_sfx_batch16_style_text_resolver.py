from __future__ import annotations

import importlib.util
import json
from pathlib import Path

import pytest


ROOT = Path(__file__).resolve().parents[2]
REGISTRY_PATH = ROOT / "outputs/sfx-batch16/system-interaction-style-registry-v1.json"
QUALIFICATION_PATH = ROOT / "outputs/sfx-batch16/system-interaction-style-qualification-v1.json"


def load_module():
    path = ROOT / "tools/sfx/resolve_system_interaction_style_text.py"
    spec = importlib.util.spec_from_file_location("style_text_resolver", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


RESOLVER = load_module()
REGISTRY = json.loads(REGISTRY_PATH.read_text(encoding="utf-8"))
QUALIFICATION = json.loads(QUALIFICATION_PATH.read_text(encoding="utf-8"))


@pytest.mark.parametrize(
    ("hint", "style_id"),
    [
        ("中性清晰", "neutral_clear--balanced"),
        ("柔和圆润", "soft_round--balanced"),
        ("科技晶亮", "crystal_tech--balanced"),
        ("机械触感", "mechanical_tactile--balanced"),
        ("复古像素", "retro_pixel--balanced"),
        ("活泼气泡", "playful_bubble--balanced"),
        ("暗黑电影", "dark_cinematic--balanced"),
        ("精致玻璃", "luxury_glass--balanced"),
        ("温暖模拟", "warm_analog--balanced"),
        ("极简禅意", "minimal_zen--balanced"),
        ("街机冲击", "arcade_punch--balanced"),
        ("全息空气", "holographic_air--balanced"),
        ("工业硬朗", "industrial_rugged--balanced"),
        ("幻想符文", "fantasy_rune--balanced"),
        ("生物有机", "bio_organic--balanced"),
        ("赛博故障", "cyber_glitch--balanced"),
    ],
)
def test_all_approved_archetypes_resolve_to_production_ready_balanced_profiles(
    hint: str, style_id: str,
) -> None:
    result = RESOLVER.resolve_style_hint(hint, REGISTRY, QUALIFICATION)
    assert result["style_id"] == style_id
    assert result["production_ready"] is True
    assert result["raw_parameter_controls_exposed"] is False


def test_palette_text_unlocks_registered_profiles_without_false_qualification() -> None:
    result = RESOLVER.resolve_style_hint("科技晶亮，宽阔", REGISTRY, QUALIFICATION)
    assert result["style_id"] == "crystal_tech--spacious"
    assert result["registered"] is True
    assert result["production_ready"] is False
    assert result["route_status"] == "registered_unqualified"


def test_blank_defaults_but_unknown_or_ambiguous_style_fails_closed() -> None:
    defaulted = RESOLVER.resolve_style_hint("", REGISTRY, QUALIFICATION)
    assert defaulted["style_id"] == "neutral_clear--balanced"
    assert defaulted["defaulted"] is True
    with pytest.raises(ValueError, match="unsupported"):
        RESOLVER.resolve_style_hint("从未注册的量子果冻风格", REGISTRY, QUALIFICATION)
    with pytest.raises(ValueError, match="ambiguous"):
        RESOLVER.resolve_style_hint("机械触感和复古像素", REGISTRY, QUALIFICATION)
