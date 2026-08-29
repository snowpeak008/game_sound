from __future__ import annotations

from pathlib import Path
import shutil
import sys

import pytest


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

from tools.sfx.build_system_interaction_warning_semantic_review import (  # noqa: E402
    RUN_A,
    RUN_B,
    analyze,
    build,
)
from tools.sfx.serve_local_blind_review import validate_response  # noqa: E402


def test_warning_candidates_are_distinct_stable_and_machine_unqualified() -> None:
    report = analyze()
    assert report["candidate_count"] == 3
    assert report["summary"] == {
        "byte_stable_count": 3,
        "unique_audio_count": 3,
        "pcm24_contract_pass_count": 3,
        "signal_safety_pass_count": 3,
        "structure_window_pass_count": 3,
        "automatic_gate_passed": True,
        "semantic_identity_machine_proven": False,
    }
    assert [item["expected_onset_count"] for item in report["items"]] == [3, 5, 3]
    assert report["machine_scores_can_promote"] is False
    assert report["qualification_granted"] is False


def test_warning_review_is_exact_three_and_persists_only_human_observation(tmp_path: Path) -> None:
    run_a = tmp_path / "run-a"
    run_b = tmp_path / "run-b"
    shutil.copytree(RUN_A, run_a)
    shutil.copytree(RUN_B, run_b)
    for filename in ("automatic-analysis.json", "review-manifest.json", "review.html"):
        (run_a / filename).unlink(missing_ok=True)
    manifest = build(run_a, run_b)
    assert manifest["item_count"] == 3
    assert [item["label_zh"] for item in manifest["items"]] == ["候选甲", "候选乙", "候选丙"]
    assert manifest["qualification_granted"] is False
    page = (run_a / "review.html").read_text(encoding="utf-8")
    assert page.count("<audio controls") == 3
    assert "这次只验证“是否真的像系统警告”" in page
    assert "不会继续追加候选" in page

    response = {
        "schema_version": "1.0.0",
        "package_id": manifest["package_id"],
        "purpose": manifest["purpose"],
        "reviewer": {"kind": "human", "reviewed_at_utc": "2026-08-22T00:00:00Z"},
        "decisions": [
            {
                "item_id": item["item_id"],
                "semantic_identity": "pass",
                "event_structure": "pass",
                "timbre_comfort": 4,
                "production_usable": True,
                "notes": "",
            }
            for item in manifest["items"]
        ],
        "human_review_complete": True,
        "qualification_granted": False,
    }
    assert validate_response(response, manifest) == response


def test_warning_analysis_rejects_cross_run_audio_tamper(tmp_path: Path) -> None:
    run_a = tmp_path / "run-a"
    run_b = tmp_path / "run-b"
    shutil.copytree(RUN_A, run_a)
    shutil.copytree(RUN_B, run_b)
    target = run_b / "01-warning-candidate-a.wav"
    payload = bytearray(target.read_bytes())
    payload[-1] ^= 1
    target.write_bytes(payload)
    with pytest.raises(ValueError, match="not byte-stable"):
        analyze(run_a, run_b)
