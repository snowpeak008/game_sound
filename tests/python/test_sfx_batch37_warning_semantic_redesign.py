from __future__ import annotations

import json
from pathlib import Path
import sys


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

from tools.sfx.analyze_system_interaction_warning_architecture_redesign import (  # noqa: E402
    GUARDRAILS,
    RUN_A,
    RUN_B,
    analyze,
)
from tools.sfx.build_system_interaction_warning_architecture_review import build  # noqa: E402
from tools.sfx.serve_local_blind_review import validate_response  # noqa: E402
from tools.sfx.analyze_system_interaction_warning_architecture_review import (  # noqa: E402
    analyze as analyze_human,
)

import shutil


def test_logic_failure_retires_the_old_renderer_and_forbids_parameter_retries() -> None:
    policy = json.loads(GUARDRAILS.read_text(encoding="utf-8"))
    assert "warning-anchor-timbre-polish-dsp-v1" in policy["retired_renderer_versions"]
    assert "short_short_long_attention_rhythm" in policy["revoked_isolated_authorities"]
    assert set(policy["prohibited_followups"]) == {
        "same_architecture_pitch_variant",
        "same_architecture_tempo_variant",
        "same_architecture_gain_variant",
        "same_architecture_harmonic_variant",
        "same_architecture_eq_variant",
    }
    assert policy["minimum_dimensions_changed_from_failed_family"] == 4
    assert policy["automatic_retry_after_human_failure"] is False


def test_warning_redesign_is_materially_different_before_human_review() -> None:
    report = analyze()
    assert report["summary"] == {
        "candidate_count": 3,
        "byte_stable_count": 3,
        "historical_audio_non_repeat_count": 3,
        "technical_pass_count": 3,
        "architecture_difference_pass_count": 3,
        "pairwise_material_difference_pass_count": 3,
        "retired_renderer_reused": False,
        "parameter_only_candidate_count": 0,
        "architecture_difference_gate_passed": True,
        "eligible_for_at_most_one_bounded_human_review": True,
        "semantic_identity_machine_proven": False,
    }
    assert [item["active_region_count"] for item in report["items"]] == [6, 3, 2]
    assert all(item["architecture_dimension_change_count"] == 6 for item in report["items"])
    assert all(item["max_absolute_waveform_correlation_to_batch35_36"] < 0.20 for item in report["items"])
    assert all(pair["architecture_dimension_distance"] >= 5 for pair in report["pairwise"])
    assert report["human_review_package_created"] is False
    assert report["qualification_granted"] is False


def test_warning_redesign_review_is_exact_three_and_cannot_auto_retry(tmp_path: Path) -> None:
    run_a = tmp_path / "run-a"
    run_b = tmp_path / "run-b"
    shutil.copytree(RUN_A, run_a)
    shutil.copytree(RUN_B, run_b)
    for filename in ("automatic-analysis.json", "review-manifest.json", "review.html"):
        (run_a / filename).unlink(missing_ok=True)
    manifest = build(run_a, run_b)
    assert manifest["item_count"] == 3
    assert manifest["automatic_retry_allowed"] is False
    assert manifest["qualification_granted"] is False
    page = (run_a / "review.html").read_text(encoding="utf-8")
    assert page.count("<audio controls") == 3
    assert "同骨架调参已经退役" in page
    assert "不会自动追加" in page
    response = {
        "schema_version": "1.0.0",
        "package_id": manifest["package_id"],
        "purpose": manifest["purpose"],
        "reviewer": {"kind": "human", "reviewed_at_utc": "2026-08-22T00:00:00Z"},
        "decisions": [
            {
                "item_id": item["item_id"],
                "semantic_identity": "fail",
                "event_structure": "pass",
                "timbre_comfort": 3,
                "production_usable": False,
                "notes": "",
            }
            for item in manifest["items"]
        ],
        "human_review_complete": True,
        "qualification_granted": False,
    }
    assert validate_response(response, manifest) == response


def test_warning_redesign_human_result_selects_only_candidate_a_for_promotion() -> None:
    report = analyze_human()
    assert report["human_response_sha256"] == "36261fb7483b03db8c533ef57f4bdb8ee35cd2bdffa49fe7deea7f56b0960d0e"
    assert report["summary"] == {
        "reviewed_count": 3,
        "warning_semantic_pass_count": 1,
        "event_structure_pass_count": 3,
        "comfort_at_least_three_count": 2,
        "human_production_usable_count": 1,
        "single_candidate_promotion_eligible_count": 1,
        "selected_candidate_id": "warning-redesign-a",
        "selected_audio_sha256": "ddad4b42a74822622f12bfd96218d40ad175a23d17babe9c7734d247790f3038",
        "selected_architecture_family": "alternating_dissonant_alarm_pairs",
        "new_architecture_change_was_human_perceptible": True,
        "further_batch37_human_review_allowed": False,
        "single_candidate_promotion_required": True,
        "warning_production_qualified": False,
        "warning_cross_style_qualified": False,
    }
    assert [item["single_candidate_promotion_eligible"] for item in report["results"]] == [True, False, False]
    assert report["qualification_granted"] is False
