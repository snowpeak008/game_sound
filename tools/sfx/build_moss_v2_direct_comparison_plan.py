#!/usr/bin/env python3
"""Build the frozen same-input 12-item MOSS-v2 versus Woosh plan."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import sys
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "workers" / "shared"))
sys.path.insert(0, str(ROOT / "tools" / "sfx"))
from sfx_mastering import canonical_json  # noqa: E402
from build_woosh_dflow_acceptance_plan import SCENARIOS, SEEDS  # noqa: E402


MODEL_REVISION = "e35df4d82fbe87fcd5d14e5d100e349c0c3c076d"
SOURCE_REVISION = "58b20a0d5fcc6766658d50967a90a9d890009a46"
PLAN_ID = "sfx-moss-v2-woosh-direct-comparison-v1"


CONFUSERS = {
    "fantasy_scifi_skill": [
        "Harsh electronic noise.", "A musical phrase.", "A human voice.",
        "A gunshot.", "A generic explosion.", "A repeating alarm.", "Background ambience.",
    ],
    "ui_electronic_alarm": [
        "Harsh electronic noise.", "A musical phrase.", "A human voice.",
        "A continuous siren.", "A mechanical hum.", "Repeated random beeps.", "An explosion.",
    ],
    "sustained_soundscape": [
        "Harsh electronic noise.", "A musical bed.", "A human voice.",
        "Traffic ambience.", "A mechanical engine.", "A short isolated impact.", "Indoor room tone.",
    ],
}


def sha(value: Any) -> str:
    return hashlib.sha256(canonical_json(value)).hexdigest()


def build_plan() -> dict[str, Any]:
    cases = []
    for ordinal, (scenario, seed) in enumerate(zip(SCENARIOS, SEEDS, strict=True), start=1):
        intent_identity = {
            "scenario_id": scenario["scenario_id"],
            "group": scenario["group"],
            "duration_ms": 5_000,
            "expectation_zh": scenario["expectation_zh"],
        }
        cases.append({
            "trial_id": f"moss-v2-direct-comparison-trial-{ordinal:02d}",
            "ordinal": ordinal,
            "category": scenario["group"],
            "scenario_id": scenario["scenario_id"],
            "intent_sha256": sha(intent_identity),
            "prompt_profile": "moss_natural_event_v1",
            "prompt_text": scenario["prompt"],
            "prompt_sha256": sha(scenario["prompt"]),
            "evaluation_positive_caption": scenario["prompt"],
            "confuser_captions": CONFUSERS[scenario["group"]],
            "seed": seed,
            "duration_ms": 5_000,
            "mastering_profile": scenario["mastering_profile"],
            "human_review_required": False,
            "qualification_granted": False,
        })
    suite_identity = {
        "source_plan_payload_sha256": "ce46244a75c2fd440d83a75e34400b7c43e015a803601a52a9258a7fcd5a8c17",
        "scenario_ids": [scenario["scenario_id"] for scenario in SCENARIOS],
        "seeds": SEEDS,
    }
    return {
        "schema_version": "1.0.0",
        "plan_id": PLAN_ID,
        "compiler_version": "moss-natural-event-compiler-v1",
        "suite_sha256": sha(suite_identity),
        "model_revision": MODEL_REVISION,
        "source_revision": SOURCE_REVISION,
        "steps": 100,
        "cfg_milli": 4_000,
        "sigma_shift_milli": 5_000,
        "expected_trial_count": 12,
        "allow_seed_extension": False,
        "human_review_required": False,
        "qualification_granted": False,
        "cases": cases,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    plan = build_plan()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(plan, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"output": str(args.output.resolve()), "trialCount": 12, "qualificationGranted": False}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
