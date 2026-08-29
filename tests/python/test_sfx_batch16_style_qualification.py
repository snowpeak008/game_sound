from __future__ import annotations

import importlib.util
import json
from pathlib import Path

import pytest


ROOT = Path(__file__).resolve().parents[2]
REGISTRY = ROOT / "outputs/sfx-batch16/system-interaction-style-registry-v1.json"
OBSERVATION = ROOT / "outputs/sfx-batch16/system-interaction-archetype-sampler-v2/human-archetype-observation.json"
MANIFEST = ROOT / "outputs/sfx-batch16/system-interaction-formal-event-matrix-v1/generation-manifest.json"


def load_module():
    path = ROOT / "tools/sfx/finalize_system_interaction_style_qualification.py"
    spec = importlib.util.spec_from_file_location("style_qualification", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


FINALIZER = load_module()


def test_overlay_qualifies_only_16_balanced_profiles() -> None:
    overlay = FINALIZER.finalize(REGISTRY, OBSERVATION, MANIFEST)
    assert overlay["production_ready_profile_count"] == 16
    assert overlay["registered_but_unqualified_profile_count"] == 112
    assert overlay["qualification_scope"]["palette_ids"] == ["balanced"]
    assert len({profile["style_id"] for profile in overlay["qualified_profiles"]}) == 16
    assert all(profile["style_id"].endswith("--balanced") for profile in overlay["qualified_profiles"])
    assert all(profile["production_ready"] is True for profile in overlay["qualified_profiles"])
    assert overlay["full_128_profile_standard_granted"] is False


def test_overlay_rejects_manifest_rebinding(tmp_path: Path) -> None:
    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    manifest["registry_payload_sha256"] = "0" * 64
    clone = dict(manifest)
    clone.pop("manifest_payload_sha256")
    manifest["manifest_payload_sha256"] = FINALIZER.hashlib.sha256(
        FINALIZER.canonical_json(clone)
    ).hexdigest()
    changed = tmp_path / "manifest.json"
    changed.write_text(json.dumps(manifest, ensure_ascii=False), encoding="utf-8")
    with pytest.raises(ValueError, match="registry binding"):
        FINALIZER.finalize(REGISTRY, OBSERVATION, changed)
