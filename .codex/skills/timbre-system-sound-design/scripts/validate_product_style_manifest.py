#!/usr/bin/env python3
from __future__ import annotations

import argparse
import json
from pathlib import Path


def validate(path: Path) -> list[str]:
    data = json.loads(path.read_text(encoding="utf-8"))
    errors: list[str] = []
    if data.get("contract") != "timbre_product_style_anchor_review_v2":
        errors.append("wrong contract")
    items = data.get("items")
    if not isinstance(items, list) or len(items) not in range(3, 5):
        return [*errors, "product anchor pack must contain 3 or 4 items"]
    if data.get("production_reachable") is not False or data.get("automatic_aesthetic_qualification_granted") is not False:
        errors.append("development pack may not grant production or aesthetic qualification")
    if data.get("shared_identity_renderer") is not False:
        errors.append("identity renderer must not be shared")
    for field in ("style_id", "engine_id", "graph_id", "engine_implementation_sha256", "wav_sha256"):
        values = [item.get(field) for item in items]
        if any(not isinstance(value, str) or not value for value in values) or len(set(values)) != len(values):
            errors.append(f"{field} must be populated and unique")
    if {item.get("event_id") for item in items} != {data.get("common_event_id")}:
        errors.append("all anchors must share the declared event")
    for item in items:
        item_id = item.get("item_id", "unknown")
        if item.get("sample_rate_hz") != 48_000 or item.get("channels") != 2 or item.get("sample_width_bits") != 24:
            errors.append(f"{item_id}: wrong delivery format")
        if item.get("byte_stable_source") is not True or item.get("technical_passed") is not True:
            errors.append(f"{item_id}: technical gate failed")
        if item.get("production_qualified") is not False:
            errors.append(f"{item_id}: qualification boundary violated")
        phases = item.get("causal_phases")
        if not isinstance(phases, list) or len(phases) not in (1, 2):
            errors.append(f"{item_id}: causal economy requires one or two phases")
        metrics = item.get("technical_metrics", {})
        if metrics.get("onset_count", 99) > 2 or not 250 <= item.get("duration_ms", 0) <= 650:
            errors.append(f"{item_id}: outside product-conventional structural envelope")
        for field in ("mechanism", "intended_identity", "forbidden"):
            if not item.get(field):
                errors.append(f"{item_id}: missing {field}")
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
    print("PASS: product-conventional independent anchor manifest is valid")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
