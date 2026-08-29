from __future__ import annotations

import importlib.util
import json
from pathlib import Path
import wave

import pytest


ROOT = Path(__file__).resolve().parents[2]


def load_module(name: str, relative_path: str):
    path = ROOT / relative_path
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


BUILDER = load_module("build_woosh_dflow_acceptance_plan", "tools/sfx/build_woosh_dflow_acceptance_plan.py")
RUNNER = load_module("run_woosh_dflow_acceptance", "tools/sfx/run_woosh_dflow_acceptance.py")
REVIEW = load_module("build_woosh_dflow_acceptance_review", "tools/sfx/build_woosh_dflow_acceptance_review.py")
ANALYZER = load_module("analyze_woosh_dflow_acceptance_review", "tools/sfx/analyze_woosh_dflow_acceptance_review.py")


def write_silent_pcm24(path: Path) -> None:
    with wave.open(str(path), "wb") as output:
        output.setnchannels(2)
        output.setsampwidth(3)
        output.setframerate(48_000)
        output.writeframes(b"\0" * 3 * 2 * 48)


def test_plan_freezes_exact_three_groups_and_twelve_cases(tmp_path: Path) -> None:
    plan = BUILDER.build_plan()
    path = tmp_path / "plan.json"
    path.write_text(json.dumps(plan), encoding="utf-8")
    decoded = RUNNER.load_plan(path)
    assert decoded["plan_id"] == "sfx-woosh-dflow-basic-acceptance-v1"
    assert decoded["expected_trial_count"] == 12
    assert decoded["allow_seed_extension"] is False
    assert decoded["human_review_item_count"] == 12
    assert decoded["qualification_granted"] is False
    assert [case["group"] for case in decoded["cases"]] == (
        ["fantasy_scifi_skill"] * 4
        + ["ui_electronic_alarm"] * 4
        + ["sustained_soundscape"] * 4
    )
    assert len({case["seed"] for case in decoded["cases"]}) == 12
    assert all(case["latent_frames"] == 501 for case in decoded["cases"])


def test_plan_rejects_prompt_or_seed_extension_tampering(tmp_path: Path) -> None:
    plan = BUILDER.build_plan()
    plan["cases"][0]["prompt_text"] += " changed"
    path = tmp_path / "prompt-tampered.json"
    path.write_text(json.dumps(plan), encoding="utf-8")
    with pytest.raises(RUNNER.WooshRunError, match="authority|validation"):
        RUNNER.load_plan(path)

    plan = BUILDER.build_plan()
    plan["allow_seed_extension"] = True
    path = tmp_path / "extension-tampered.json"
    path.write_text(json.dumps(plan), encoding="utf-8")
    with pytest.raises(RUNNER.WooshRunError, match="authority"):
        RUNNER.load_plan(path)


def test_review_contains_all_twelve_frozen_items(tmp_path: Path) -> None:
    plan = BUILDER.build_plan()
    plan_path = tmp_path / "plan.json"
    plan_path.write_text(json.dumps(plan), encoding="utf-8")
    audio_root = tmp_path / "audio-root"
    mastered = audio_root / "mastered"
    mastered.mkdir(parents=True)
    generated_items = []
    for case in plan["cases"]:
        audio_path = mastered / f"{case['trial_id']}.wav"
        write_silent_pcm24(audio_path)
        generated_items.append({
            "trial_id": case["trial_id"],
            "state": "generated",
            "mastered": {
                "path": f"mastered/{audio_path.name}",
                "sha256": REVIEW.sha256_file(audio_path),
            },
        })
    generation = {
        "generation": {"terminal_trial_count": 12},
        "items": generated_items,
        "qualification_granted": False,
    }
    generation_path = tmp_path / "generation.json"
    generation_path.write_text(json.dumps(generation), encoding="utf-8")
    output = tmp_path / "review"
    manifest = REVIEW.build_package(plan_path, generation_path, audio_root, output)
    assert manifest["item_count"] == 12
    page = (output / "review.html").read_text(encoding="utf-8")
    assert page.count("<section data-token=") == 12
    assert "不追加样本" in page
    assert "qualificationGranted" not in page


def test_analysis_keeps_group_denominators_and_partial_disposition(tmp_path: Path) -> None:
    plan = BUILDER.build_plan()
    plan_path = tmp_path / "plan.json"
    plan_path.write_text(json.dumps(plan), encoding="utf-8")
    tokens = [f"woosh-basic-{index:02d}" for index in range(1, 13)]
    manifest = {
        "package_id": "sfx-woosh-dflow-basic-acceptance-review-v1",
        "purpose": "bounded_noncommercial_basic_capability_acceptance_not_qualification",
        "plan_sha256": ANALYZER.sha256_file(plan_path),
        "item_count": 12,
        "items": [
            {"token": token, "source_trial_id": case["trial_id"]}
            for token, case in zip(tokens, plan["cases"], strict=True)
        ],
        "qualification_granted": False,
    }
    manifest_path = tmp_path / "manifest.json"
    manifest_path.write_text(json.dumps(manifest), encoding="utf-8")
    usable = [True, True, False, False, True, False, False, False, False, True, True, True]
    response = {
        "schema_version": "1.0.0",
        "package_id": manifest["package_id"],
        "purpose": manifest["purpose"],
        "reviewer": {"kind": "human", "reviewed_at_utc": "2026-08-16T00:00:00Z"},
        "decisions": [
            {
                "token": token,
                "semantic_identity": "pass",
                "event_structure": "pass",
                "unwanted_content": ["none"],
                "timbre_comfort": 4,
                "production_usable": accepted,
                "notes": "",
            }
            for token, accepted in zip(tokens, usable, strict=True)
        ],
        "human_review_complete": True,
        "qualification_granted": False,
    }
    response_path = tmp_path / "response.json"
    response_path.write_text(json.dumps(response), encoding="utf-8")
    result = ANALYZER.validate_and_analyze(plan_path, manifest_path, response_path)
    assert [group["production_usable_count"] for group in result["group_results"]] == [2, 1, 3]
    assert [group["disposition"] for group in result["group_results"]] == [
        "hold_below_advance_threshold_no_seed_extension",
        "do_not_advance",
        "advance_to_stability_pilot",
    ]
    assert result["provider_disposition"] == "partial_advance_sustained_soundscape_only"
    assert result["current_round_seed_extension_allowed"] is False
    assert result["qualification_granted"] is False
