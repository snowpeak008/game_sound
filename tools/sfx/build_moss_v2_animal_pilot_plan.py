#!/usr/bin/env python3
"""Build the frozen three-animal x three-seed MOSS v2 pilot plan."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import sys


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "workers" / "shared"))
from sfx_mastering import canonical_json  # noqa: E402


MODEL_REVISION = "e35df4d82fbe87fcd5d14e5d100e349c0c3c076d"
SOURCE_REVISION = "58b20a0d5fcc6766658d50967a90a9d890009a46"
SEEDS = [104729, 130363, 155921]
SCENARIOS = [
    {
        "scenario_id": "animal-rooster-single-crow",
        "duration_ms": 3500,
        "prompt_text": "A clean close outdoor field recording of one adult rooster crowing once. One distinct natural cock-a-doodle-doo call with the characteristic rising then falling rooster vocal pattern, followed by silence. The rooster is the only animal audible. No hens, chicks, dogs, cows, people, speech, music, repeated calls, wind, farm machinery, or background ambience.",
        "evaluation_positive_caption": "A close clean recording of one adult rooster giving one distinct cock-a-doodle-doo crow and then stopping.",
        "confuser_captions": [
            "A chicken clucking repeatedly.", "A dog barking.", "A cow mooing.",
            "A person imitating an animal.", "Farm ambience with many animals.",
            "Harsh electronic noise.", "A musical phrase."
        ],
        "structure": {"minimum_peaks": 2, "maximum_peaks": 8},
    },
    {
        "scenario_id": "animal-dog-single-bark",
        "duration_ms": 1600,
        "prompt_text": "A clean close recording of one medium-sized adult dog giving exactly one short natural bark, followed by silence. A single dry canine bark with clear chest resonance and no growl or whine. No repeated barking, panting, people, speech, music, other animals, room noise, or outdoor ambience.",
        "evaluation_positive_caption": "A close clean recording of one medium-sized adult dog producing exactly one short natural bark and then stopping.",
        "confuser_captions": [
            "A dog barking repeatedly.", "A dog whining or growling.", "A rooster crowing.",
            "A cow mooing.", "A person speaking.", "An impact or explosion.",
            "Harsh electronic noise."
        ],
        "structure": {"minimum_peaks": 1, "maximum_peaks": 2},
    },
    {
        "scenario_id": "animal-cow-single-moo",
        "duration_ms": 3000,
        "prompt_text": "A clean close pasture recording of one adult cow giving one natural sustained moo, followed by silence. One low resonant bovine vocalization with a gentle onset and natural decay. No calves, dogs, roosters, people, speech, music, repeated calls, wind, insects, bells, or farm machinery.",
        "evaluation_positive_caption": "A close clean recording of one adult cow giving one low sustained natural moo and then stopping.",
        "confuser_captions": [
            "A dog barking.", "A rooster crowing.", "A sheep or goat bleating.",
            "A person imitating an animal.", "Farm ambience with many animals.",
            "A low mechanical horn.", "A musical drone."
        ],
        "structure": {"minimum_peaks": 1, "maximum_peaks": 3},
    },
]


def sha(value: object) -> str:
    return hashlib.sha256(canonical_json(value)).hexdigest()


def build_plan() -> dict[str, object]:
    cases = []
    ordinal = 0
    for scenario in SCENARIOS:
        intent_identity = {
            "scenario_id": scenario["scenario_id"],
            "duration_ms": scenario["duration_ms"],
            "evaluation_positive_caption": scenario["evaluation_positive_caption"],
            "structure": scenario["structure"],
        }
        for seed in SEEDS:
            ordinal += 1
            cases.append({
                "trial_id": f"moss-v2-animal-trial-{ordinal:02}",
                "ordinal": ordinal,
                "category": "animal",
                "scenario_id": scenario["scenario_id"],
                "intent_sha256": sha(intent_identity),
                "prompt_profile": "moss_natural_event_v1",
                "prompt_text": scenario["prompt_text"],
                "prompt_sha256": sha(scenario["prompt_text"]),
                "evaluation_positive_caption": scenario["evaluation_positive_caption"],
                "confuser_captions": scenario["confuser_captions"],
                "seed": seed,
                "duration_ms": scenario["duration_ms"],
                "mastering_profile": "foley_natural",
                "human_review_required": False,
                "qualification_granted": False,
            })
    return {
        "schema_version": "1.0.0",
        "plan_id": "sfx-moss-v2-animal-vocalization-pilot-v1",
        "compiler_version": "moss-natural-event-compiler-v1",
        "suite_sha256": sha({"scenarios": SCENARIOS, "seeds": SEEDS}),
        "model_revision": MODEL_REVISION,
        "source_revision": SOURCE_REVISION,
        "steps": 100,
        "cfg_milli": 4000,
        "sigma_shift_milli": 5000,
        "expected_trial_count": 9,
        "allow_seed_extension": False,
        "human_review_required": False,
        "qualification_granted": False,
        "cases": cases,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    plan = build_plan()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(plan, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"output": str(args.output.resolve()), "trialCount": 9, "allowSeedExtension": False, "qualificationGranted": False}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

