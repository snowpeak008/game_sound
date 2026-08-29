#!/usr/bin/env python3
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path


def sha(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def validate(vocabulary_path: Path, manifest_path: Path) -> list[str]:
    vocabulary = json.loads(vocabulary_path.read_text(encoding="utf-8"))
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    errors: list[str] = []
    if vocabulary.get("contract") != "timbre_system_theme_vocabularies_v1":
        errors.append("wrong vocabulary contract")
    themes = vocabulary.get("themes")
    if not isinstance(themes, list) or len(themes) != 4:
        return [*errors, "vocabulary must contain four themes"]
    if len({theme.get("theme_id") for theme in themes}) != 4:
        errors.append("theme IDs must be unique")
    native_events = [theme.get("representative_native_event", {}).get("event_id") for theme in themes]
    if len(set(native_events)) != 4 or any(not event for event in native_events):
        errors.append("theme-native events must be populated and unique")
    for theme in themes:
        actions = {item.get("action") for item in theme.get("action_lexicon", [])}
        score = theme.get("representative_native_event", {}).get("score", [])
        if len(actions) < 2 or len(score) not in (1, 2) or any(action not in actions for action in score):
            errors.append(f"{theme.get('theme_id')}: invalid action vocabulary/score")
        if not 2 <= len(theme.get("material_palette", [])) <= 4 or len(theme.get("pollution_boundaries", [])) < 4:
            errors.append(f"{theme.get('theme_id')}: incomplete material or pollution vocabulary")
    if manifest.get("contract") != "timbre_theme_vocabulary_representative_review_v1":
        errors.append("wrong manifest contract")
    if manifest.get("vocabulary_sha256") != sha(vocabulary_path):
        errors.append("vocabulary hash binding mismatch")
    items = manifest.get("items")
    if not isinstance(items, list) or len(items) != 4:
        return [*errors, "manifest must contain four items"]
    if manifest.get("production_reachable") is not False or manifest.get("automatic_quality_qualification_granted") is not False:
        errors.append("qualification boundary violated")
    for field in ("theme_id", "event_id", "engine_id", "graph_id", "engine_implementation_sha256", "wav_sha256"):
        values = [item.get(field) for item in items]
        if any(not value for value in values) or len(set(values)) != 4:
            errors.append(f"{field} must be populated and unique")
    for item in items:
        item_id = item.get("item_id", "unknown")
        if item.get("sample_rate_hz") != 48_000 or item.get("channels") != 2 or item.get("sample_width_bits") != 24:
            errors.append(f"{item_id}: wrong audio format")
        if item.get("byte_stable_source") is not True or item.get("technical_passed") is not True:
            errors.append(f"{item_id}: technical gate failed")
        if item.get("production_qualified") is not False:
            errors.append(f"{item_id}: production flag must remain false")
        anchor_path = manifest_path.parent / item.get("anchor", {}).get("wav", "")
        wav_path = manifest_path.parent / item.get("wav", "")
        if not anchor_path.is_file() or sha(anchor_path) != item.get("anchor", {}).get("wav_sha256"):
            errors.append(f"{item_id}: anchor artifact binding mismatch")
        if not wav_path.is_file() or sha(wav_path) != item.get("wav_sha256"):
            errors.append(f"{item_id}: native artifact binding mismatch")
    return errors


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("vocabulary", type=Path)
    parser.add_argument("manifest", type=Path)
    args = parser.parse_args()
    errors = validate(args.vocabulary, args.manifest)
    if errors:
        for error in errors:
            print(f"FAIL: {error}")
        return 1
    print("PASS: theme vocabulary and representative pack are valid")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
