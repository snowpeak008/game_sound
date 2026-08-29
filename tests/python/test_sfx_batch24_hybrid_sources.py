from __future__ import annotations

import json
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
INDEX = ROOT / "outputs/sfx-batch24/canonical-sources-v1/canonical-source-index.json"


def test_batch24_sources_are_hash_bound_canonical_and_unqualified() -> None:
    index = json.loads(INDEX.read_text(encoding="utf-8"))
    assert index["package_id"] == "kenney-interface-sounds-1.0"
    assert index["license_id"] == "CC0-1.0"
    assert index["item_count"] == 12
    assert len(index["items"]) == 12
    assert len({item["source_sha256"] for item in index["items"]}) == 12
    assert len({item["canonical_sha256"] for item in index["items"]}) == 12
    assert all(item["metrics"]["clip_sample_count"] == 0 for item in index["items"])
    assert all(item["metrics"]["duration_ms"] <= 1100 for item in index["items"])
    assert index["qualification_granted"] is False
