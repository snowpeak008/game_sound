#!/usr/bin/env python3
"""Analyze the single-pair Batch 29 notification human review."""

from __future__ import annotations

import hashlib
import importlib.util
import json
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
OUTPUT = ROOT / "outputs/sfx-batch29/notification-run-a"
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
    spec = importlib.util.spec_from_file_location("batch29_server", path)
    if spec is None or spec.loader is None:
        raise ValueError("cannot load review server")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def analyze(manifest_path: Path = MANIFEST, response_path: Path = RESPONSE) -> dict[str, Any]:
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    response = json.loads(response_path.read_text(encoding="utf-8"))
    load_server().validate_response(response, manifest)
    decision = response["decisions"][0]
    variants = decision["variants"]
    strict = {
        side: value["semantic_identity"] == "pass"
        and value["event_structure"] == "pass"
        and value["timbre_comfort"] >= 3
        and value["production_usable"] is True
        for side, value in variants.items()
    }
    notes = decision["notes"]
    candidate_crispness_confirmed = "干脆利落" in notes
    gain_balance_required = "声音小" in notes or "放大音量" in notes or "响度" in notes
    return {
        "schema_version":"1.0.0",
        "package_id":manifest["package_id"],
        "purpose":manifest["purpose"],
        "manifest_sha256":sha256_file(manifest_path),
        "human_response_sha256":sha256_file(response_path),
        "variants":variants,
        "preference":decision["preference"],
        "notes":notes,
        "strict_pass":{"A":strict["A"],"B":strict["B"]},
        "preference_strictness_conflict":decision["preference"] == "both" and not all(strict.values()),
        "candidate_crispness_confirmed":candidate_crispness_confirmed,
        "gain_balance_required":gain_balance_required,
        "decision":"candidate_passed_gain_balance_required" if strict["B"] and candidate_crispness_confirmed and gain_balance_required else "failed",
        "qualification_granted":False,
    }


def main() -> int:
    report = analyze()
    temporary = ANALYSIS.with_suffix(".json.tmp")
    temporary.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    temporary.replace(ANALYSIS)
    print(json.dumps({"status":report["decision"],"strictPassB":report["strict_pass"]["B"],"gainBalanceRequired":report["gain_balance_required"],"qualificationGranted":False}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
