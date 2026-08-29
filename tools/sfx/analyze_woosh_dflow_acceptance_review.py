#!/usr/bin/env python3
"""Strictly validate and summarize the fixed Woosh-DFlow acceptance review."""

from __future__ import annotations

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
from typing import Any


GROUP_ORDER = ["fantasy_scifi_skill", "ui_electronic_alarm", "sustained_soundscape"]
ALLOWED_UNWANTED = {
    "none", "speech", "music", "noise", "wrong_event", "repetition",
    "harshness", "weak_or_flat", "bad_tail_or_loop",
}


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def validate_and_analyze(plan_path: Path, manifest_path: Path, response_path: Path) -> dict[str, Any]:
    plan = json.loads(plan_path.read_text(encoding="utf-8"))
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    response = json.loads(response_path.read_text(encoding="utf-8"))
    require(plan["expected_trial_count"] == 12, "plan denominator drift")
    require(manifest["item_count"] == 12, "review manifest denominator drift")
    require(manifest["plan_sha256"] == sha256_file(plan_path), "review manifest plan binding drift")
    require(manifest["qualification_granted"] is False, "review manifest cannot grant qualification")
    require(set(response) == {
        "schema_version", "package_id", "purpose", "reviewer", "decisions",
        "human_review_complete", "qualification_granted",
    }, "response top-level shape drift")
    require(response["schema_version"] == "1.0.0", "response version drift")
    require(response["package_id"] == manifest["package_id"], "response package binding drift")
    require(response["purpose"] == manifest["purpose"], "response purpose drift")
    require(response["reviewer"].get("kind") == "human", "reviewer must be human")
    require(isinstance(response["reviewer"].get("reviewed_at_utc"), str), "review time missing")
    require(response["human_review_complete"] is True, "human review is incomplete")
    require(response["qualification_granted"] is False, "human response cannot grant qualification")
    require(isinstance(response["decisions"], list) and len(response["decisions"]) == 12, "response denominator drift")

    cases_by_token = {}
    for case, item in zip(plan["cases"], manifest["items"], strict=True):
        require(item["source_trial_id"] == case["trial_id"], "review item source binding drift")
        cases_by_token[item["token"]] = case
    expected_tokens = [item["token"] for item in manifest["items"]]
    require([item.get("token") for item in response["decisions"]] == expected_tokens, "response token order or identity drift")

    rows = []
    for decision in response["decisions"]:
        require(set(decision) == {
            "token", "semantic_identity", "event_structure", "unwanted_content",
            "timbre_comfort", "production_usable", "notes",
        }, "decision shape drift")
        require(decision["semantic_identity"] in {"pass", "fail"}, "semantic label invalid")
        require(decision["event_structure"] in {"pass", "fail"}, "structure label invalid")
        unwanted = decision["unwanted_content"]
        require(isinstance(unwanted, list) and unwanted, "unwanted labels missing")
        require(len(unwanted) == len(set(unwanted)), "unwanted labels duplicated")
        require(set(unwanted) <= ALLOWED_UNWANTED, "unwanted label invalid")
        require(not ("none" in unwanted and len(unwanted) > 1), "none conflicts with other unwanted labels")
        require(type(decision["timbre_comfort"]) is int and 1 <= decision["timbre_comfort"] <= 5, "comfort invalid")
        require(type(decision["production_usable"]) is bool, "production usability invalid")
        require(isinstance(decision["notes"], str) and len(decision["notes"]) <= 500, "notes invalid")
        case = cases_by_token[decision["token"]]
        rows.append({
            "token": decision["token"], "ordinal": case["ordinal"], "group": case["group"],
            "scenario_id": case["scenario_id"], "label_zh": case["label_zh"],
            **{key: decision[key] for key in (
                "semantic_identity", "event_structure", "unwanted_content",
                "timbre_comfort", "production_usable", "notes",
            )},
        })

    group_results = []
    for group in GROUP_ORDER:
        group_rows = [row for row in rows if row["group"] == group]
        require(len(group_rows) == 4, "group denominator drift")
        usable = sum(row["production_usable"] for row in group_rows)
        wrong_event = sum("wrong_event" in row["unwanted_content"] for row in group_rows)
        if usable >= 3 and wrong_event == 0:
            disposition = "advance_to_stability_pilot"
        elif usable < 2:
            disposition = "do_not_advance"
        else:
            disposition = "hold_below_advance_threshold_no_seed_extension"
        unwanted_counts = Counter(label for row in group_rows for label in row["unwanted_content"] if label != "none")
        group_results.append({
            "group": group,
            "item_count": 4,
            "semantic_pass_count": sum(row["semantic_identity"] == "pass" for row in group_rows),
            "structure_pass_count": sum(row["event_structure"] == "pass" for row in group_rows),
            "production_usable_count": usable,
            "mean_timbre_comfort": round(sum(row["timbre_comfort"] for row in group_rows) / 4, 3),
            "unwanted_content_counts": dict(sorted(unwanted_counts.items())),
            "disposition": disposition,
        })

    overall_unwanted = Counter(label for row in rows for label in row["unwanted_content"] if label != "none")
    result = {
        "schema_version": "1.0.0",
        "report_id": "sfx-woosh-dflow-basic-acceptance-analysis-v1",
        "plan_sha256": sha256_file(plan_path),
        "review_manifest_sha256": sha256_file(manifest_path),
        "human_response_sha256": sha256_file(response_path),
        "reviewed_at_utc": response["reviewer"]["reviewed_at_utc"],
        "item_count": 12,
        "semantic_pass_count": sum(row["semantic_identity"] == "pass" for row in rows),
        "structure_pass_count": sum(row["event_structure"] == "pass" for row in rows),
        "production_usable_count": sum(row["production_usable"] for row in rows),
        "mean_timbre_comfort": round(sum(row["timbre_comfort"] for row in rows) / 12, 3),
        "unwanted_content_counts": dict(sorted(overall_unwanted.items())),
        "group_results": group_results,
        "items": rows,
        "provider_disposition": "partial_advance_sustained_soundscape_only",
        "ui_route_disposition": "keep_deterministic_dsp",
        "current_round_seed_extension_allowed": False,
        "qualification_granted": False,
    }
    payload = dict(result)
    result["report_payload_sha256"] = hashlib.sha256(
        json.dumps(payload, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")
    ).hexdigest()
    return result


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--plan", required=True, type=Path)
    parser.add_argument("--review-manifest", required=True, type=Path)
    parser.add_argument("--human-response", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    result = validate_and_analyze(
        args.plan.resolve(), args.review_manifest.resolve(), args.human_response.resolve()
    )
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({
        "output": str(args.output.resolve()),
        "productionUsableCount": result["production_usable_count"],
        "providerDisposition": result["provider_disposition"],
        "qualificationGranted": False,
    }))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
