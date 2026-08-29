#!/usr/bin/env python3
"""Build the hash-bound 128-profile runtime used only for palette qualification."""

from __future__ import annotations

import argparse
import json
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "outputs/sfx-batch16/system-interaction-style-registry-v1.json"
EXPECTED_REGISTRY_SHA256 = "dd736db8174550479e0582182b019254fb51c1ff5284b662fa98005f4b9a2774"
CONTROL_KEYS = {
    "brightness_milli",
    "transient_hardness_milli",
    "attack_ms",
    "decay_ms",
    "modulation_depth_milli",
    "stereo_width_milli",
    "tail_ms",
    "saturation_milli",
    "texture_milli",
}


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def build_candidate_runtime(source: Path = SOURCE) -> dict[str, Any]:
    registry = json.loads(source.read_text(encoding="utf-8"))
    require(registry["registry_payload_sha256"] == EXPECTED_REGISTRY_SHA256, "registry hash drift")
    require(registry["style_profile_count"] == 128, "registry denominator drift")
    require(registry["production_ready_profile_count"] == 0, "source registry pre-grants production")
    require(registry["style_standard_granted"] is False, "source registry pre-grants style standard")
    profiles = []
    for profile in registry["profiles"]:
        require(set(profile["resolved_controls"]) == CONTROL_KEYS, "control fields drift")
        profiles.append({
            "style_id": profile["style_id"],
            "archetype_id": profile["archetype_id"],
            "controls": profile["resolved_controls"],
            "source_profile_fingerprint": profile["profile_fingerprint"],
        })
    require(len(profiles) == 128, "candidate denominator drift")
    require(len({item["style_id"] for item in profiles}) == 128, "candidate style duplicated")
    require(len({item["source_profile_fingerprint"] for item in profiles}) == 128, "candidate fingerprint duplicated")
    return {
        "schema_version": "1.0.0",
        "registry_version": "system-interaction-style-candidate-runtime-v1",
        "source_registry_payload_sha256": EXPECTED_REGISTRY_SHA256,
        "profile_count": 128,
        "profiles": profiles,
        "qualification_granted": False,
        "production_exposure_allowed": False,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    output = args.output.resolve()
    require(args.output.is_absolute(), "output must be absolute")
    require(output.parent.is_dir(), "output parent must exist")
    runtime = build_candidate_runtime()
    output.write_text(json.dumps(runtime, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({
        "status": "candidate_runtime_built_not_qualified",
        "output": str(output),
        "profileCount": runtime["profile_count"],
        "qualificationGranted": False,
        "productionExposureAllowed": False,
    }, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
