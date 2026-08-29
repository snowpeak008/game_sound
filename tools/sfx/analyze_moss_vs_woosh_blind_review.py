#!/usr/bin/env python3
"""Unblind and summarize the frozen Batch 12 six-pair human review."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
from typing import Any


PACKAGE_ID = "sfx-batch12-provider-blind-direct-comparison-v1"
PROVIDERS = ("moss", "woosh")
GROUP_BY_SCENARIO = {
    "arcane-spell-cast": "fantasy_scifi_skill",
    "teleport-rift": "fantasy_scifi_skill",
    "ui-positive-notification": "ui_electronic_alarm",
    "rule-violation-warning": "ui_electronic_alarm",
    "wood-fire-burning": "sustained_soundscape",
    "strong-natural-wind": "sustained_soundscape",
}


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def empty_metrics() -> dict[str, Any]:
    return {
        "sample_count": 0,
        "semantic_pass_count": 0,
        "structure_pass_count": 0,
        "production_usable_count": 0,
        "comfort_total": 0,
    }


def finalize(metrics: dict[str, Any]) -> dict[str, Any]:
    sample_count = metrics["sample_count"]
    return {
        **metrics,
        "semantic_pass_rate": metrics["semantic_pass_count"] / sample_count,
        "structure_pass_rate": metrics["structure_pass_count"] / sample_count,
        "production_usable_rate": metrics["production_usable_count"] / sample_count,
        "mean_timbre_comfort": round(metrics["comfort_total"] / sample_count, 3),
    }


def analyze(response: dict[str, Any], mapping: dict[str, Any]) -> dict[str, Any]:
    require(response.get("package_id") == mapping.get("package_id") == PACKAGE_ID, "package identity drift")
    require(response.get("human_review_complete") is True, "human review incomplete")
    require(response.get("qualification_granted") is False, "review cannot grant qualification")
    decisions = response.get("decisions", [])
    pairs = mapping.get("pairs", [])
    require(len(decisions) == len(pairs) == 6, "pair denominator drift")
    decision_by_pair = {decision.get("pair_id"): decision for decision in decisions}
    require(len(decision_by_pair) == 6, "decision identity duplicated")

    totals = {provider: empty_metrics() for provider in PROVIDERS}
    groups: dict[str, dict[str, dict[str, Any]]] = {}
    preferences = {"moss": 0, "woosh": 0, "both": 0, "neither": 0}
    pair_results: list[dict[str, Any]] = []
    for pair in pairs:
        pair_id = pair["pair_id"]
        decision = decision_by_pair.get(pair_id)
        require(decision is not None, f"missing decision for {pair_id}")
        scenario_id = pair["scenario_id"]
        group = GROUP_BY_SCENARIO.get(scenario_id)
        require(group is not None, f"unknown scenario {scenario_id}")
        side_to_provider = {variant["side"]: variant["provider_key"] for variant in pair["variants"]}
        require(set(side_to_provider) == {"A", "B"} and set(side_to_provider.values()) == set(PROVIDERS), "side mapping drift")
        group_metrics = groups.setdefault(group, {provider: empty_metrics() for provider in PROVIDERS})
        provider_results: dict[str, Any] = {}
        for side in ("A", "B"):
            provider = side_to_provider[side]
            result = decision["variants"][side]
            provider_results[provider] = result
            for metrics in (totals[provider], group_metrics[provider]):
                metrics["sample_count"] += 1
                metrics["semantic_pass_count"] += int(result["semantic_identity"] == "pass")
                metrics["structure_pass_count"] += int(result["event_structure"] == "pass")
                metrics["production_usable_count"] += int(result["production_usable"])
                metrics["comfort_total"] += result["timbre_comfort"]
        preference = decision["preference"]
        if preference in {"A", "B"}:
            resolved_preference = side_to_provider[preference]
        else:
            resolved_preference = preference
        require(resolved_preference in preferences, "preference invalid")
        preferences[resolved_preference] += 1
        pair_results.append({
            "pair_id": pair_id,
            "scenario_id": scenario_id,
            "group": group,
            "provider_results": provider_results,
            "resolved_preference": resolved_preference,
        })

    finalized_groups = {
        group: {provider: finalize(metrics) for provider, metrics in provider_metrics.items()}
        for group, provider_metrics in groups.items()
    }
    return {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "pair_count": 6,
        "provider_metrics": {provider: finalize(metrics) for provider, metrics in totals.items()},
        "group_metrics": finalized_groups,
        "preference_outcomes": preferences,
        "pair_results": pair_results,
        "route_decisions": {
            "moss_v2": "do_not_advance",
            "woosh_dflow": "sustained_soundscape_stability_pilot_only",
            "ui_electronic_alarm": "retain_deterministic_dsp",
        },
        "human_review_complete": True,
        "qualification_granted": False,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--response", type=Path, required=True)
    parser.add_argument("--mapping", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    response = json.loads(args.response.read_text(encoding="utf-8"))
    mapping = json.loads(args.mapping.read_text(encoding="utf-8"))
    result = analyze(response, mapping)
    result["human_response_sha256"] = sha256_file(args.response)
    result["private_mapping_sha256"] = sha256_file(args.mapping)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"status": "analysis_complete", "output": str(args.output.resolve()), "mossUsable": result["provider_metrics"]["moss"]["production_usable_count"], "wooshUsable": result["provider_metrics"]["woosh"]["production_usable_count"], "qualificationGranted": False}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
