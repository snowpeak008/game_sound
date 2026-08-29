from __future__ import annotations

import importlib.util
import json
from pathlib import Path

import pytest


ROOT = Path(__file__).resolve().parents[2]


def load_module(name: str, relative: str):
    path = ROOT / relative
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


BUILDER = load_module("batch33_candidate_runtime", "tools/sfx/build_system_interaction_palette_candidate_runtime.py")
ANALYZER = load_module("batch33_palette_analyzer", "tools/sfx/analyze_system_interaction_palette_qualification.py")
REVIEW = load_module("batch33_palette_review", "tools/sfx/build_system_interaction_palette_calibration_review.py")
SERVER = load_module("batch33_review_server", "tools/sfx/serve_local_blind_review.py")


def test_candidate_runtime_is_exactly_the_frozen_128_profiles() -> None:
    expected = json.loads(
        (ROOT / "schemas/sfx/qualification/system-interaction-style-candidate-runtime.v1.json").read_text(encoding="utf-8")
    )
    assert BUILDER.build_candidate_runtime() == expected
    assert expected["profile_count"] == 128
    assert expected["qualification_granted"] is False
    assert expected["production_exposure_allowed"] is False


def test_two_real_rust_runs_close_the_automatic_gate() -> None:
    report = ANALYZER.analyze(
        ROOT / "outputs/sfx-batch33/palette-matrix-run-a",
        ROOT / "outputs/sfx-batch33/palette-matrix-run-b",
    )
    assert report["automatic_summary"] == {
        "trial_count_per_run": 384,
        "technical_pass_count": 384,
        "deterministic_audio_match_count": 384,
        "unique_audio_count": 384,
        "candidate_profile_count": 112,
        "candidate_core_pass_count": 112,
        "palette_gate_pass_count": 7,
        "automatic_gate_passed": True,
    }
    assert report["bounded_human_calibration_allowed"] is True
    assert report["machine_scores_can_promote"] is False
    assert report["production_ready_profile_count_before_human_calibration"] == 16
    assert report["registered_unqualified_profile_count"] == 112


def test_palette_review_response_is_strict_and_cannot_grant_qualification() -> None:
    manifest = json.loads(
        (ROOT / "outputs/sfx-batch33/palette-calibration-review-v1/review-manifest.json").read_text(encoding="utf-8")
    )
    response = {
        "schema_version": "1.0.0",
        "package_id": manifest["package_id"],
        "purpose": manifest["purpose"],
        "reviewer": {"kind": "human", "reviewed_at_utc": "2026-08-22T00:00:00Z"},
        "decisions": [
            {
                "pair_id": pair["pair_id"],
                "palette_difference_clear": True,
                "palette_character_match": True,
                "event_semantics_preserved": True,
                "harmful_side_effects_absent": True,
                "candidate_production_usable": True,
                "notes": "",
            }
            for pair in manifest["pairs"]
        ],
        "human_review_complete": True,
        "qualification_granted": False,
    }
    assert SERVER.validate_response(response, manifest) == response
    changed = json.loads(json.dumps(response))
    changed["qualification_granted"] = True
    with pytest.raises(ValueError, match="cannot grant qualification"):
        SERVER.validate_response(changed, manifest)
    changed = json.loads(json.dumps(response))
    changed["decisions"][0]["future"] = True
    with pytest.raises(ValueError, match="unknown or incomplete"):
        SERVER.validate_response(changed, manifest)
