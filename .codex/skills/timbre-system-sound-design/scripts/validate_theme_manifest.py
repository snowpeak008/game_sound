#!/usr/bin/env python3
from __future__ import annotations

import argparse
import json
from pathlib import Path


def validate(path: Path) -> list[str]:
    data = json.loads(path.read_text(encoding="utf-8"))
    errors: list[str] = []
    if data.get("contract") != "timbre_system_style_anchor_review_v1":
        errors.append("wrong contract")
    items = data.get("items")
    if not isinstance(items, list) or len(items) not in range(3, 5):
        errors.append("anchor pack must contain 3 or 4 items")
        return errors
    if data.get("production_reachable") is not False:
        errors.append("prototype must be production unreachable")
    if data.get("automatic_theme_qualification_granted") is not False:
        errors.append("machine may not qualify themes")
    if data.get("shared_identity_renderer") is not False:
        errors.append("identity renderer must not be shared")
    fields = ("style_id", "engine_id", "graph_id", "engine_module", "engine_implementation_sha256", "wav_sha256")
    for field in fields:
        values = [item.get(field) for item in items]
        if any(not isinstance(value, str) or not value for value in values):
            errors.append(f"{field} must be a non-empty string")
        elif len(set(values)) != len(values):
            errors.append(f"{field} must be unique across themes")
    if len({item.get("event_id") for item in items}) != 1:
        errors.append("all anchors must share one common event")
    for item in items:
        if item.get("sample_rate_hz") != 48_000 or item.get("channels") != 2 or item.get("sample_width_bits") != 24:
            errors.append(f"{item.get('item_id')}: wrong delivery format")
        if item.get("byte_stable_source") is not True or item.get("technical_passed") is not True:
            errors.append(f"{item.get('item_id')}: technical gate failed")
        if item.get("production_qualified") is not False or item.get("human_theme_identity") != "pending":
            errors.append(f"{item.get('item_id')}: qualification boundary violated")
        if len(item.get("causal_phases", [])) < 2 or not item.get("forbidden"):
            errors.append(f"{item.get('item_id')}: incomplete listening brief")
    return errors


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("manifest", type=Path)
    args = parser.parse_args()
    errors = validate(args.manifest)
    if errors:
        for error in errors:
            print(f"FAIL: {error}")
        return 1
    print("PASS: independent engine anchor manifest is valid")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
