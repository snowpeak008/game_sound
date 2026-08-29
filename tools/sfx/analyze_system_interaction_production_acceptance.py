#!/usr/bin/env python3
"""Analyze the fixed four-item Batch 28 human production acceptance."""

from __future__ import annotations

import hashlib
import importlib.util
import json
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
OUTPUT = ROOT / "outputs/sfx-batch28/production-route-run-a"
MANIFEST = OUTPUT / "review-manifest.json"
RESPONSE = OUTPUT / "human-response.json"
ANALYSIS = OUTPUT / "human-analysis.json"


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def write_json_atomic(path: Path, value: Any) -> None:
    temporary = path.with_suffix(path.suffix + ".tmp")
    temporary.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    temporary.replace(path)


def load_server():
    path = ROOT / "tools/sfx/serve_local_blind_review.py"
    spec = importlib.util.spec_from_file_location("batch28_review_server", path)
    if spec is None or spec.loader is None:
        raise ValueError("cannot load review server")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def analyze(manifest_path: Path = MANIFEST, response_path: Path = RESPONSE) -> dict[str, Any]:
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    response = json.loads(response_path.read_text(encoding="utf-8"))
    load_server().validate_response(response, manifest)
    results = []
    for decision in response["decisions"]:
        strict_pass = (
            decision["semantic_identity"] == "pass"
            and decision["event_structure"] == "pass"
            and decision["timbre_comfort"] >= 3
            and decision["production_usable"] is True
        )
        results.append({**decision, "strict_pass": strict_pass})
    strict_pass_ids = [item["item_id"] for item in results if item["strict_pass"]]
    blocked_ids = [item["item_id"] for item in results if not item["strict_pass"]]
    return {
        "schema_version": "1.0.0",
        "package_id": manifest["package_id"],
        "purpose": manifest["purpose"],
        "manifest_sha256": sha256_file(manifest_path),
        "human_response_sha256": sha256_file(response_path),
        "item_count": 4,
        "results": results,
        "summary": {
            "strict_pass_count": len(strict_pass_ids),
            "strict_pass_item_ids": strict_pass_ids,
            "blocked_count": len(blocked_ids),
            "blocked_item_ids": blocked_ids,
            "all_four_production_events_stable": len(blocked_ids) == 0,
            "warning_tempo_advisory": any(item["item_id"] == "production-warning" and bool(item["notes"].strip()) for item in results),
            "notification_quality_blocked": "production-notification" in blocked_ids,
        },
        "decision": "partial_pass_notification_quality_blocked" if blocked_ids == ["production-notification"] else "failed",
        "qualification_granted": False,
    }


def main() -> int:
    analysis = analyze()
    write_json_atomic(ANALYSIS, analysis)
    print(json.dumps({"status": analysis["decision"], **analysis["summary"], "qualificationGranted": False}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
