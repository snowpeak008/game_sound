#!/usr/bin/env python3
"""Validate the two-item human response and publish bound procedural UI qualification evidence."""

from __future__ import annotations

import argparse
from datetime import datetime
import hashlib
import json
from pathlib import Path
from typing import Any


EXPECTED_PACKAGE_ID = "sfx-procedural-ui-terminal-review-v1"


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def canonical_json(value: Any) -> str:
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def safe_notes(value: Any) -> bool:
    return isinstance(value, str) and len(value) <= 500 and not any(ord(char) < 32 or ord(char) == 127 for char in value)


def finalize(package_path: Path, response_path: Path, score_path: Path, output_path: Path) -> dict[str, Any]:
    package = json.loads(package_path.read_text(encoding="utf-8"))
    response = json.loads(response_path.read_text(encoding="utf-8"))
    score = json.loads(score_path.read_text(encoding="utf-8"))
    require(package["package_id"] == EXPECTED_PACKAGE_ID, "package identity drift")
    require(package["item_count"] == 2 and len(package["items"]) == 2, "package denominator drift")
    require(package["human_review_complete"] is False, "package cannot pre-complete review")
    require(package["qualification_granted"] is False, "package cannot pre-grant qualification")
    require(package["score_report_sha256"] == sha256_file(score_path), "score binding drift")
    require(score["category"] == "ui", "score category drift")
    require(score["automatic_gate_accept_count"] == 6, "automatic gate is not 6/6")
    require(score["category_passed"] is True, "automatic category gate failed")
    require(score["qualification_granted"] is False, "automatic score cannot grant qualification")
    require(
        set(response) == {
            "schema_version", "package_id", "reviewer", "decisions",
            "human_review_complete", "qualification_granted",
        },
        "response fields drift",
    )
    require(response["schema_version"] == "1.0.0", "response schema drift")
    require(response["package_id"] == package["package_id"], "response package mismatch")
    require(response["human_review_complete"] is True, "human review is incomplete")
    require(response["qualification_granted"] is False, "browser response cannot grant qualification")
    reviewer = response["reviewer"]
    require(set(reviewer) == {"kind", "reviewed_at_utc"}, "reviewer fields drift")
    require(reviewer["kind"] == "human", "reviewer must be human")
    require(isinstance(reviewer["reviewed_at_utc"], str), "review time missing")
    try:
        reviewed_at = datetime.fromisoformat(reviewer["reviewed_at_utc"].replace("Z", "+00:00"))
    except ValueError as error:
        raise ValueError("review time invalid") from error
    require(reviewed_at.tzinfo is not None, "review time must include timezone")
    expected_tokens = [item["token"] for item in package["items"]]
    require(len(response["decisions"]) == 2, "decision denominator drift")
    require([item.get("token") for item in response["decisions"]] == expected_tokens, "decision token/order drift")
    for decision in response["decisions"]:
        require(set(decision) == {"token", "decision", "notes"}, "decision fields drift")
        require(decision["decision"] in {"pass", "fail"}, "decision enum drift")
        require(safe_notes(decision["notes"]), "decision notes invalid")
        require(decision["decision"] == "pass", "human terminal review did not fully pass")
    for item in package["items"]:
        audio_path = package_path.parent / item["audio_path"]
        require(audio_path.is_file(), "review audio missing")
        require(sha256_file(audio_path) == item["audio_sha256"], "review audio hash drift")
    report = {
        "schema_version": "1.0.0",
        "report_id": "sfx-procedural-ui-qualification-v1",
        "category": "ui",
        "route_status": "source_development_qualified",
        "automatic_score_report_sha256": sha256_file(score_path),
        "review_package_sha256": sha256_file(package_path),
        "human_response_sha256": sha256_file(response_path),
        "reviewed_at_utc": reviewer["reviewed_at_utc"],
        "automatic_trial_count": 6,
        "automatic_gate_accept_count": 6,
        "human_review_item_count": 2,
        "human_pass_count": 2,
        "human_review_complete": True,
        "qualification_granted": True,
    }
    report["report_payload_sha256"] = hashlib.sha256(
        canonical_json(report).encode("utf-8")
    ).hexdigest()
    output_path.parent.mkdir(parents=True, exist_ok=True)
    temporary_path = output_path.with_suffix(output_path.suffix + ".tmp")
    temporary_path.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    temporary_path.replace(output_path)
    return report


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--package", type=Path, required=True)
    parser.add_argument("--response", type=Path, required=True)
    parser.add_argument("--score", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    report = finalize(args.package.resolve(), args.response.resolve(), args.score.resolve(), args.output.resolve())
    print(json.dumps({
        "output": str(args.output.resolve()),
        "category": report["category"],
        "routeStatus": report["route_status"],
        "qualificationGranted": report["qualification_granted"],
    }))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

