#!/usr/bin/env python3
"""Analyze the fixed Batch 31 toggle/panel human review."""

from __future__ import annotations

import hashlib
import importlib.util
import json
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
OUTPUT = ROOT / "outputs/sfx-batch31/toggle-panel-run-a"
MANIFEST = OUTPUT / "review-manifest.json"
RESPONSE = OUTPUT / "human-response.json"
ANALYSIS = OUTPUT / "human-analysis.json"


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def load_server():
    path = ROOT / "tools/sfx/serve_local_blind_review.py"
    spec = importlib.util.spec_from_file_location("batch31_server", path)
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
    all_b_passed = True
    for decision in response["decisions"]:
        strict = {}
        for side, value in decision["variants"].items():
            strict[side] = (
                value["semantic_identity"] == "pass"
                and value["event_structure"] == "pass"
                and value["timbre_comfort"] >= 3
                and value["production_usable"] is True
            )
        all_b_passed = all_b_passed and strict["B"]
        results.append({
            "pair_id": decision["pair_id"],
            "variants": decision["variants"],
            "preference": decision["preference"],
            "notes": decision["notes"],
            "strict_pass": strict,
            "preference_strictness_conflict": decision["preference"] == "both" and not all(strict.values()),
        })
    return {
        "schema_version": "1.0.0",
        "package_id": manifest["package_id"],
        "purpose": manifest["purpose"],
        "manifest_sha256": sha256_file(manifest_path),
        "human_response_sha256": sha256_file(response_path),
        "pair_count": len(results),
        "pair_results": results,
        "all_b_strict_passed": all_b_passed,
        "promotable_event_ids": [
            result["pair_id"].removesuffix("-material-repair")
            for result in results
            if result["strict_pass"]["B"]
        ],
        "failed_event_ids": [
            result["pair_id"].removesuffix("-material-repair")
            for result in results
            if not result["strict_pass"]["B"]
        ],
        "decision": "all_three_candidates_passed" if all_b_passed else "partial_or_failed",
        "qualification_granted": False,
    }


def main() -> int:
    report = analyze()
    temporary = ANALYSIS.with_suffix(".json.tmp")
    temporary.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    temporary.replace(ANALYSIS)
    print(json.dumps({"status": report["decision"], "promotableEventIds": report["promotable_event_ids"], "qualificationGranted": False}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
