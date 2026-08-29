#!/usr/bin/env python3
"""Validate, unblind, and summarize the fixed Batch 20 Medium review."""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
from typing import Any


EXPECTED_PACKAGE_ID = "sfx-batch20-stable-audio-3-medium-category-blind-v1"
EXPECTED_PURPOSE = "bounded_medium_category_capability_blind_review"


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def canonical_bytes(value: Any) -> bytes:
    return json.dumps(
        value, ensure_ascii=False, sort_keys=True, separators=(",", ":")
    ).encode("utf-8")


def sha256_bytes(value: bytes) -> str:
    return hashlib.sha256(value).hexdigest()


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def load_review_validator(root: Path):
    path = root / "tools" / "sfx" / "serve_local_blind_review.py"
    spec = importlib.util.spec_from_file_location("batch20_review_server", path)
    module = importlib.util.module_from_spec(spec)
    require(spec.loader is not None, "review validator loader missing")
    spec.loader.exec_module(module)
    return module.validate_response


def category_disposition(category: str, usable_count: int, mean_comfort: float) -> str:
    if category == "continuous_natural_ambience" and usable_count == 2 and mean_comfort >= 4:
        return "narrow_source_development_qualified"
    if usable_count == 2:
        return "conditional_candidate_route_with_timbre_gate"
    if usable_count == 1:
        return "continue_only_as_seed_screened_candidate_route"
    return "do_not_advance"


def analyze(root: Path, output_root: Path) -> dict[str, Any]:
    review_root = output_root / "review"
    plan_path = output_root / "frozen-plan.json"
    generation_path = output_root / "generation-manifest.json"
    public_path = review_root / "review-manifest.json"
    private_path = output_root / "private-answer-key.json"
    response_path = review_root / "human-response.json"
    plan = json.loads(plan_path.read_text(encoding="utf-8"))
    generation = json.loads(generation_path.read_text(encoding="utf-8"))
    public = json.loads(public_path.read_text(encoding="utf-8"))
    private = json.loads(private_path.read_text(encoding="utf-8"))
    response = json.loads(response_path.read_text(encoding="utf-8"))

    for value, label in ((plan, "plan"), (generation, "generation"), (public, "public"),
                         (private, "private"), (response, "response")):
        require(value.get("package_id") == EXPECTED_PACKAGE_ID, f"{label} package identity drift")
        require(value.get("purpose") == EXPECTED_PURPOSE, f"{label} purpose drift")
        require(value.get("qualification_granted") is False, f"{label} cannot grant qualification")
    require(plan["expected_trial_count"] == 8 and len(plan["trials"]) == 8, "plan denominator drift")
    require(generation["expected_trial_count"] == 8, "generation denominator drift")
    require(generation["terminal_trial_count"] == 8, "generation terminal denominator drift")
    require(generation["generated_count"] == 8 and generation["runtime_failed_count"] == 0,
            "generation closure drift")
    require(all(item["technical_passed"] for item in generation["items"]), "technical failure retained")
    require(public["pair_count"] == 4 and len(public["pairs"]) == 4, "public pair denominator drift")
    require(public["generation_manifest_sha256"] == sha256_file(generation_path),
            "public generation manifest binding drift")
    require(private["public_manifest_payload_sha256"] == sha256_bytes(canonical_bytes(public)),
            "private/public manifest binding drift")
    stored_answer_hash = private["answer_key_payload_sha256"]
    answer_payload = dict(private)
    del answer_payload["answer_key_payload_sha256"]
    require(stored_answer_hash == sha256_bytes(canonical_bytes(answer_payload)),
            "private answer-key payload binding drift")
    load_review_validator(root)(response, public)

    plan_by_trial = {trial["trial_id"]: trial for trial in plan["trials"]}
    generation_by_trial = {item["trial_id"]: item for item in generation["items"]}
    private_by_pair = {pair["pair_id"]: pair for pair in private["pairs"]}
    decision_by_pair = {decision["pair_id"]: decision for decision in response["decisions"]}
    rows: list[dict[str, Any]] = []
    category_results: list[dict[str, Any]] = []
    for public_pair in public["pairs"]:
        pair_id = public_pair["pair_id"]
        private_pair = private_by_pair[pair_id]
        decision = decision_by_pair[pair_id]
        category_rows = []
        for side in ("A", "B"):
            public_variant = public_pair["variants"][side]
            private_variant = private_pair["variants"][side]
            human = decision["variants"][side]
            trial = plan_by_trial[private_variant["trial_id"]]
            generated = generation_by_trial[private_variant["trial_id"]]
            audio_path = review_root / public_variant["audio_path"]
            actual_audio_hash = sha256_file(audio_path)
            expected_audio_hash = public_variant["audio_sha256"]
            require(actual_audio_hash == expected_audio_hash, f"audio file binding drift: {pair_id}/{side}")
            require(private_variant["audio_sha256"] == expected_audio_hash,
                    f"private audio binding drift: {pair_id}/{side}")
            require(generated["mastered_sha256"] == expected_audio_hash,
                    f"generation audio binding drift: {pair_id}/{side}")
            require(private_variant["seed"] == trial["seed"] == generated["seed"],
                    f"seed binding drift: {pair_id}/{side}")
            require(private_variant["request_fingerprint"] == trial["request_fingerprint"]
                    == generated["request_fingerprint"], f"request binding drift: {pair_id}/{side}")
            row = {
                "pair_id": pair_id,
                "category": private_pair["category"],
                "side": side,
                "trial_id": private_variant["trial_id"],
                "seed": private_variant["seed"],
                "audio_sha256": expected_audio_hash,
                "semantic_identity_passed": human["semantic_identity"] == "pass",
                "event_structure_passed": human["event_structure"] == "pass",
                "timbre_comfort": human["timbre_comfort"],
                "production_usable": human["production_usable"],
                "off_target_reusable": human["off_target_reusable"],
                "reuse_description": human["reuse_description"],
                "pair_preference": decision["preference"],
                "pair_notes": decision["notes"],
            }
            rows.append(row)
            category_rows.append(row)
        usable_count = sum(row["production_usable"] for row in category_rows)
        mean_comfort = sum(row["timbre_comfort"] for row in category_rows) / 2
        category_results.append({
            "pair_id": pair_id,
            "category": private_pair["category"],
            "sample_count": 2,
            "semantic_pass_count": sum(row["semantic_identity_passed"] for row in category_rows),
            "structure_pass_count": sum(row["event_structure_passed"] for row in category_rows),
            "production_usable_count": usable_count,
            "off_target_reusable_count": sum(row["off_target_reusable"] for row in category_rows),
            "mean_timbre_comfort": mean_comfort,
            "preference": decision["preference"],
            "disposition": category_disposition(private_pair["category"], usable_count, mean_comfort),
        })

    report = {
        "schema_version": "1.0.0",
        "report_id": "sfx-batch20-stable-audio-3-medium-category-blind-analysis-v1",
        "package_id": EXPECTED_PACKAGE_ID,
        "purpose": EXPECTED_PURPOSE,
        "frozen_plan_payload_sha256": plan["plan_payload_sha256"],
        "generation_manifest_sha256": sha256_file(generation_path),
        "public_manifest_payload_sha256": sha256_bytes(canonical_bytes(public)),
        "private_answer_key_payload_sha256": stored_answer_hash,
        "human_response_sha256": sha256_file(response_path),
        "reviewed_at_utc": response["reviewer"]["reviewed_at_utc"],
        "sample_count": 8,
        "semantic_pass_count": sum(row["semantic_identity_passed"] for row in rows),
        "structure_pass_count": sum(row["event_structure_passed"] for row in rows),
        "production_usable_count": sum(row["production_usable"] for row in rows),
        "off_target_reusable_count": sum(row["off_target_reusable"] for row in rows),
        "mean_timbre_comfort": sum(row["timbre_comfort"] for row in rows) / 8,
        "category_results": category_results,
        "items": rows,
        "provider_disposition": "category_split_do_not_qualify_model_globally",
        "provider_status": "available_unapproved",
        "seed_extension_allowed": False,
        "qualification_granted": False,
    }
    payload = dict(report)
    report["report_payload_sha256"] = sha256_bytes(canonical_bytes(payload))
    return report


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, required=True)
    parser.add_argument("--output-root", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    report = analyze(args.root.resolve(), args.output_root.resolve())
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({
        "output": str(args.output.resolve()),
        "semanticPass": report["semantic_pass_count"],
        "structurePass": report["structure_pass_count"],
        "productionUsable": report["production_usable_count"],
        "meanComfort": report["mean_timbre_comfort"],
        "providerDisposition": report["provider_disposition"],
        "qualificationGranted": False,
    }, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
