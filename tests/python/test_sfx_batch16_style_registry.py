from __future__ import annotations

import importlib.util
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]


def load_module():
    path = ROOT / "tools/sfx/build_system_interaction_style_registry.py"
    spec = importlib.util.spec_from_file_location("system_style_registry", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


REGISTRY_BUILDER = load_module()


def test_registry_has_128_unique_multidimensional_profiles() -> None:
    registry = REGISTRY_BUILDER.build_registry()
    assert registry["archetype_count"] == 16
    assert registry["palette_count"] == 8
    assert registry["style_profile_count"] == 128
    assert len({profile["style_id"] for profile in registry["profiles"]}) == 128
    assert len({profile["effective_design_fingerprint"] for profile in registry["profiles"]}) == 128
    assert len({profile["profile_fingerprint"] for profile in registry["profiles"]}) == 128
    assert all(
        len(profile["changed_controls_from_balanced"]) >= 4
        for profile in registry["profiles"]
        if profile["palette_id"] != "balanced"
    )


def test_style_registry_never_owns_event_pitch_or_claims_production_quality() -> None:
    registry = REGISTRY_BUILDER.build_registry()
    assert registry["semantic_pitch_owned_by_event_grammar"] is True
    assert registry["raw_parameter_controls_publicly_exposed"] is False
    assert registry["human_approved_archetype_count"] == 16
    assert registry["human_archetype_review_complete"] is True
    assert registry["archetype_style_standard_granted"] is True
    assert registry["production_ready_profile_count"] == 0
    assert registry["style_standard_granted"] is False
    assert all("pitch" not in key for key in REGISTRY_BUILDER.CONTROL_KEYS)
    assert all(profile["human_archetype_approved"] is True for profile in registry["profiles"])
    assert all(profile["production_ready"] is False for profile in registry["profiles"])


def test_registry_is_canonical_and_repeatable() -> None:
    first = REGISTRY_BUILDER.build_registry()
    second = REGISTRY_BUILDER.build_registry()
    assert first == second
    assert len(first["registry_payload_sha256"]) == 64
