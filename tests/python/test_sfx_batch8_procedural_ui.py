from __future__ import annotations

import importlib.util
import json
from pathlib import Path
import wave

import pytest


ROOT = Path(__file__).resolve().parents[2]
MODULE_PATH = ROOT / "tools" / "sfx" / "render_procedural_ui_pilot.py"
REVIEW_MODULE_PATH = ROOT / "tools" / "sfx" / "build_procedural_ui_terminal_review.py"
FINALIZER_MODULE_PATH = ROOT / "tools" / "sfx" / "finalize_procedural_ui_qualification.py"
PLAN_PATH = ROOT / "schemas" / "sfx" / "qualification" / "procedural-ui-pilot.v1.json"


def load_renderer():
    spec = importlib.util.spec_from_file_location("render_procedural_ui_pilot", MODULE_PATH)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def load_review_builder():
    spec = importlib.util.spec_from_file_location("build_procedural_ui_terminal_review", REVIEW_MODULE_PATH)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def load_finalizer():
    spec = importlib.util.spec_from_file_location("finalize_procedural_ui_qualification", FINALIZER_MODULE_PATH)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_frozen_procedural_ui_pilot_is_byte_deterministic(tmp_path: Path) -> None:
    renderer = load_renderer()
    first = tmp_path / "first"
    second = tmp_path / "second"
    first_manifest = renderer.render_plan(PLAN_PATH, first)
    second_manifest = renderer.render_plan(PLAN_PATH, second)

    assert first_manifest["terminal_trial_count"] == 6
    assert first_manifest["runtime_failure_count"] == 0
    assert first_manifest["qualification_granted"] is False
    assert [item["audio"]["sha256"] for item in first_manifest["items"]] == [
        item["audio"]["sha256"] for item in second_manifest["items"]
    ]
    assert len({item["audio"]["sha256"] for item in first_manifest["items"]}) == 6
    assert all(item["technical_passed"] for item in first_manifest["items"])

    for item in first_manifest["items"]:
        with wave.open(str(first / item["audio"]["path"]), "rb") as reader:
            assert reader.getframerate() == 48_000
            assert reader.getnchannels() == 2
            assert reader.getsampwidth() == 3
            assert reader.getnframes() == round(48_000 * item["duration_ms"] / 1000)


def test_procedural_ui_plan_tamper_fails_closed(tmp_path: Path) -> None:
    renderer = load_renderer()
    plan = json.loads(PLAN_PATH.read_text(encoding="utf-8"))
    plan["seeds"].append(999_983)
    tampered = tmp_path / "tampered.json"
    tampered.write_text(json.dumps(plan), encoding="utf-8")
    with pytest.raises(ValueError, match="seed set drift"):
        renderer.load_plan(tampered)


def test_terminal_review_uses_only_middle_frozen_seed(tmp_path: Path) -> None:
    renderer = load_renderer()
    builder = load_review_builder()
    generated_root = tmp_path / "generated"
    generation = renderer.render_plan(PLAN_PATH, generated_root)
    generation_path = generated_root / "generation-manifest.json"
    score = {
        "category": "ui",
        "trial_count": 6,
        "automatic_gate_accept_count": 6,
        "category_passed": True,
        "qualification_granted": False,
        "generation_manifest_sha256": builder.sha256_file(generation_path),
        "items": [
            {
                "trial_id": item["trial_id"],
                "scenario_id": item["scenario_id"],
                "seed": item["seed"],
            }
            for item in generation["items"]
        ],
    }
    score_path = tmp_path / "score.json"
    score_path.write_text(json.dumps(score), encoding="utf-8")
    package = builder.build_package(
        score_path, generation_path, generated_root, tmp_path / "review"
    )
    assert package["item_count"] == 2
    assert [item["seed"] for item in package["items"]] == [130363, 130363]
    assert [item["scenario_id"] for item in package["items"]] == builder.EXPECTED_SCENARIOS
    assert package["qualification_granted"] is False
    page = (tmp_path / "review" / "review.html").read_text(encoding="utf-8")
    assert "自动分数" in page
    assert "provider" not in page.lower()


def test_human_terminal_response_is_bound_before_qualification(tmp_path: Path) -> None:
    renderer = load_renderer()
    builder = load_review_builder()
    finalizer = load_finalizer()
    generated_root = tmp_path / "generated"
    generation = renderer.render_plan(PLAN_PATH, generated_root)
    generation_path = generated_root / "generation-manifest.json"
    score = {
        "category": "ui", "trial_count": 6, "automatic_gate_accept_count": 6,
        "category_passed": True, "qualification_granted": False,
        "generation_manifest_sha256": builder.sha256_file(generation_path),
        "items": [
            {"trial_id": item["trial_id"], "scenario_id": item["scenario_id"], "seed": item["seed"]}
            for item in generation["items"]
        ],
    }
    score_path = tmp_path / "score.json"
    score_path.write_text(json.dumps(score), encoding="utf-8")
    review_root = tmp_path / "review"
    package = builder.build_package(score_path, generation_path, generated_root, review_root)
    response = {
        "schema_version": "1.0.0", "package_id": package["package_id"],
        "reviewer": {"kind": "human", "reviewed_at_utc": "2026-08-16T02:19:02.812Z"},
        "decisions": [
            {"token": item["token"], "decision": "pass", "notes": ""}
            for item in package["items"]
        ],
        "human_review_complete": True, "qualification_granted": False,
    }
    response_path = tmp_path / "response.json"
    response_path.write_text(json.dumps(response), encoding="utf-8")
    report = finalizer.finalize(
        review_root / "review-manifest.json", response_path, score_path, tmp_path / "qualification.json"
    )
    assert report["automatic_gate_accept_count"] == 6
    assert report["human_pass_count"] == 2
    assert report["route_status"] == "source_development_qualified"
    assert report["qualification_granted"] is True

    response["decisions"][1]["decision"] = "fail"
    response_path.write_text(json.dumps(response), encoding="utf-8")
    with pytest.raises(ValueError, match="did not fully pass"):
        finalizer.finalize(
            review_root / "review-manifest.json", response_path, score_path, tmp_path / "rejected.json"
        )
