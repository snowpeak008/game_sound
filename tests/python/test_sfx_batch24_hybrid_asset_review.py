from __future__ import annotations

import json
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
PACKAGE = ROOT / "outputs/sfx-batch24/hybrid-asset-diagnostic-run-a"


def test_batch24_hybrid_automatic_gate_is_complete_and_unqualified() -> None:
    analysis = json.loads((PACKAGE / "automatic-analysis.json").read_text(encoding="utf-8"))
    assert analysis["pair_count"] == 4
    assert analysis["item_count"] == 8
    assert analysis["summary"] == {
        "technical_pass_count":8,
        "byte_stable_count":8,
        "source_lineage_pass_count":6,
        "baseline_binding_pass_count":2,
        "unique_audio_count":8,
        "automatic_gate_passed":True,
    }
    assert analysis["qualification_granted"] is False


def test_batch24_review_is_four_blind_pairs_with_split_progress_contexts() -> None:
    manifest = json.loads((PACKAGE / "review-manifest.json").read_text(encoding="utf-8"))
    assert manifest["pair_count"] == 4
    assert manifest["item_count"] == 8
    assert [pair["pair_id"] for pair in manifest["pairs"]] == [
        "hover-hybrid","select-hybrid","progress-increment-source","workflow-step-source",
    ]
    assert all(
        "architecture" not in variant and "source_identity" not in variant
        for pair in manifest["pairs"]
        for variant in pair["variants"].values()
    )
    page = (PACKAGE / "review.html").read_text(encoding="utf-8")
    assert page.count("<audio ") == 8
    assert "固定 4 组 / 8 条" in page
    assert manifest["qualification_granted"] is False
