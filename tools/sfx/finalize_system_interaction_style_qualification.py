#!/usr/bin/env python3
"""Finalize the non-circular qualification overlay for formal system SFX styles."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
from typing import Any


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


def payload_hash(value: dict[str, Any], field: str) -> str:
    clone = dict(value)
    actual = clone.pop(field)
    require(isinstance(actual, str) and len(actual) == 64, f"{field} invalid")
    expected = hashlib.sha256(canonical_json(clone)).hexdigest()
    require(actual == expected, f"{field} mismatch")
    return actual


def finalize(registry_path: Path, observation_path: Path, manifest_path: Path) -> dict[str, Any]:
    registry = json.loads(registry_path.read_text(encoding="utf-8"))
    observation = json.loads(observation_path.read_text(encoding="utf-8"))
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    registry_sha = payload_hash(registry, "registry_payload_sha256")
    manifest_sha = payload_hash(manifest, "manifest_payload_sha256")
    observation_file_sha = sha256_file(observation_path)
    require(registry["style_profile_count"] == 128, "registry denominator drift")
    require(registry["human_approved_archetype_count"] == 16, "registry human approval drift")
    require(registry["archetype_style_standard_granted"] is True, "archetype standard not granted")
    require(observation["approved_archetype_count"] == 16, "observation denominator drift")
    require(observation["archetype_style_standard_granted"] is True, "observation did not grant standard")
    require(manifest["registry_payload_sha256"] == registry_sha, "manifest registry binding drift")
    require(manifest["human_observation_file_sha256"] == observation_file_sha, "manifest observation binding drift")
    evaluation = manifest["automatic_evaluation"]
    require(manifest["trial_count"] == 64, "formal matrix denominator drift")
    require(evaluation["technical_pass_count"] == 64, "formal technical denominator failed")
    require(evaluation["unique_audio_count"] == 64, "formal audio uniqueness failed")
    require(evaluation["maximum_absolute_cross_style_correlation"] < 0.97, "formal styles collapsed")
    require(evaluation["automatic_cross_event_qualification_passed"] is True, "formal qualification failed")
    require(manifest["balanced_profiles_production_ready"] is True, "balanced readiness missing")
    qualified = [profile for profile in registry["profiles"] if profile["palette_id"] == "balanced"]
    require(len(qualified) == 16, "balanced profile denominator drift")
    require(len({profile["archetype_id"] for profile in qualified}) == 16, "balanced archetype closure drift")
    overlay = {
        "schema_version": "1.0.0",
        "qualification_id": "system-interaction-style-qualification-v1",
        "registry_payload_sha256": registry_sha,
        "human_observation_file_sha256": observation_file_sha,
        "formal_matrix_manifest_payload_sha256": manifest_sha,
        "qualification_scope": {
            "category": "ui",
            "use_case": "system_interaction",
            "event_ids": ["confirm", "error", "warning", "notification"],
            "palette_ids": ["balanced"],
        },
        "qualified_profiles": [
            {
                "style_id": profile["style_id"],
                "archetype_id": profile["archetype_id"],
                "profile_fingerprint": profile["profile_fingerprint"],
                "effective_design_fingerprint": profile["effective_design_fingerprint"],
                "production_ready": True,
            }
            for profile in qualified
        ],
        "production_ready_profile_count": 16,
        "registered_but_unqualified_profile_count": 112,
        "full_128_profile_standard_granted": False,
        "raw_parameter_controls_publicly_exposed": False,
    }
    overlay["qualification_payload_sha256"] = hashlib.sha256(canonical_json(overlay)).hexdigest()
    return overlay


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--registry", type=Path, required=True)
    parser.add_argument("--observation", type=Path, required=True)
    parser.add_argument("--manifest", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    for path in (args.registry, args.observation, args.manifest, args.output):
        require(path.is_absolute(), "all paths must be absolute")
    output = args.output.resolve()
    require(output.parent.is_dir() and not output.exists(), "output target invalid")
    overlay = finalize(
        args.registry.resolve(), args.observation.resolve(), args.manifest.resolve()
    )
    output.write_text(json.dumps(overlay, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({
        "status": "balanced_system_interaction_styles_production_ready",
        "output": str(output),
        "productionReadyProfileCount": overlay["production_ready_profile_count"],
        "registeredButUnqualifiedProfileCount": overlay["registered_but_unqualified_profile_count"],
        "full128ProfileStandardGranted": overlay["full_128_profile_standard_granted"],
    }, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
