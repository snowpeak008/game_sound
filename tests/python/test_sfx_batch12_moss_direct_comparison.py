from __future__ import annotations

import importlib.util
import json
from pathlib import Path

import pytest


ROOT = Path(__file__).resolve().parents[2]


def load_module(name: str, relative_path: str):
    path = ROOT / relative_path
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


BUILDER = load_module("build_moss_v2_direct_comparison_plan", "tools/sfx/build_moss_v2_direct_comparison_plan.py")
RUNNER = load_module("run_moss_v2_qualification_batch12", "tools/sfx/run_moss_v2_qualification.py")
REVIEW = load_module("build_moss_vs_woosh_blind_review", "tools/sfx/build_moss_vs_woosh_blind_review.py")
SERVER = load_module("serve_local_blind_review", "tools/sfx/serve_local_blind_review.py")
ANALYZER = load_module("analyze_moss_vs_woosh_blind_review", "tools/sfx/analyze_moss_vs_woosh_blind_review.py")


def test_direct_comparison_reuses_all_twelve_woosh_inputs_once(tmp_path: Path) -> None:
    plan = BUILDER.build_plan()
    path = tmp_path / "plan.json"
    path.write_text(json.dumps(plan), encoding="utf-8")
    decoded = RUNNER.load_plan(path)
    assert decoded["plan_id"] == "sfx-moss-v2-woosh-direct-comparison-v1"
    assert decoded["expected_trial_count"] == 12
    assert decoded["allow_seed_extension"] is False
    assert decoded["human_review_required"] is False
    assert decoded["qualification_granted"] is False
    assert len({case["scenario_id"] for case in decoded["cases"]}) == 12
    assert len({case["seed"] for case in decoded["cases"]}) == 12
    assert all(case["duration_ms"] == 5_000 for case in decoded["cases"])
    assert [case["prompt_text"] for case in decoded["cases"]] == [
        scenario["prompt"] for scenario in BUILDER.SCENARIOS
    ]


def test_direct_comparison_rejects_prompt_and_extension_tampering(tmp_path: Path) -> None:
    plan = BUILDER.build_plan()
    plan["cases"][0]["prompt_text"] += " changed"
    path = tmp_path / "prompt-tampered.json"
    path.write_text(json.dumps(plan), encoding="utf-8")
    with pytest.raises(RUNNER.QualificationRunError, match="strict validation"):
        RUNNER.load_plan(path)

    plan = BUILDER.build_plan()
    plan["allow_seed_extension"] = True
    path = tmp_path / "extension-tampered.json"
    path.write_text(json.dumps(plan), encoding="utf-8")
    with pytest.raises(RUNNER.QualificationRunError, match="identity or authority"):
        RUNNER.load_plan(path)


def test_moss_runner_freezes_windows_eager_mode(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv("TORCHDYNAMO_DISABLE", raising=False)
    RUNNER.configure_moss_execution_environment()
    assert RUNNER.os.environ["TORCHDYNAMO_DISABLE"] == "1"
    assert RUNNER.os.environ["HF_HUB_OFFLINE"] == "1"


def fake_generation(root: Path, prefix: str, plan_id: str | None = None) -> Path:
    items = []
    for ordinal in range(1, 13):
        audio = root / "mastered" / f"{prefix}-{ordinal:02d}.wav"
        audio.parent.mkdir(parents=True, exist_ok=True)
        audio.write_bytes(f"audio-{prefix}-{ordinal}".encode())
        items.append({
            "ordinal": ordinal,
            "trial_id": f"{prefix}-{ordinal:02d}",
            "state": "generated",
            "technical_passed": ordinal != 7,
            "technical_failure_reasons": [] if ordinal != 7 else ["sub_bass_ratio"],
            "mastered": {"path": f"mastered/{audio.name}", "sha256": REVIEW.sha256_file(audio)},
        })
    manifest = {
        "generation": {"expected_trial_count": 12, "terminal_trial_count": 12},
        "items": items,
        "qualification_granted": False,
    }
    if plan_id:
        manifest["plan_id"] = plan_id
    path = root / "generation-manifest.json"
    path.write_text(json.dumps(manifest), encoding="utf-8")
    return path


def test_blind_review_is_fixed_six_pair_provider_neutral_package(tmp_path: Path) -> None:
    plan = BUILDER.build_plan()
    plan_path = tmp_path / "plan.json"
    plan_path.write_text(json.dumps(plan), encoding="utf-8")
    moss_root = tmp_path / "moss"
    woosh_root = tmp_path / "woosh"
    moss_generation = fake_generation(moss_root, "moss", plan["plan_id"])
    woosh_generation = fake_generation(woosh_root, "woosh")
    output = tmp_path / "review"
    private = tmp_path / "private.json"
    public = REVIEW.build_package(
        plan_path, moss_generation, moss_root, woosh_generation, woosh_root, output, private
    )
    assert public["selected_ordinals"] == [1, 3, 5, 7, 9, 11]
    assert public["pair_count"] == 6
    assert all([variant["side"] for variant in pair["variants"]] == ["A", "B"] for pair in public["pairs"])
    page = (output / "review.html").read_text(encoding="utf-8")
    public_json = (output / "review-manifest.json").read_text(encoding="utf-8")
    assert "MOSS" not in page and "Woosh" not in page
    assert "fetch('/submit'" in page
    assert "a.download" not in page
    assert "moss" not in public_json.lower() and "woosh" not in public_json.lower()
    mapping = json.loads(private.read_text(encoding="utf-8"))
    assert len(mapping["pairs"]) == 6
    moss_sides = [
        variant["side"]
        for pair in mapping["pairs"]
        for variant in pair["variants"]
        if variant["provider_key"] == "moss"
    ]
    assert moss_sides.count("A") == 3 and moss_sides.count("B") == 3
    assert any(not variant["technical_passed"] for pair in mapping["pairs"] for variant in pair["variants"])


def test_blind_review_side_rule_is_deterministic_and_runtime_failure_blocks(tmp_path: Path) -> None:
    scenarios = list(REVIEW.TARGETS)
    assert REVIEW.side_map_for_moss(scenarios) == REVIEW.side_map_for_moss(scenarios)
    assert list(REVIEW.side_map_for_moss(scenarios).values()).count("A") == 3
    manifest = {
        "generation": {"expected_trial_count": 12, "terminal_trial_count": 12},
        "items": [
            {"ordinal": n, "state": "failed" if n == 2 else "generated"}
            for n in range(1, 13)
        ],
        "qualification_granted": False,
    }
    with pytest.raises(ValueError, match="runtime failures"):
        REVIEW.validate_generation(manifest)


def test_local_review_server_strictly_validates_complete_six_pair_response() -> None:
    public = {
        "package_id": REVIEW.PACKAGE_ID,
        "purpose": "bounded_same_input_provider_blind_direct_comparison",
        "pairs": [{"pair_id": f"pair-{n:02d}"} for n in range(1, 7)],
    }
    response = {
        "schema_version": "1.0.0",
        "package_id": REVIEW.PACKAGE_ID,
        "purpose": public["purpose"],
        "reviewer": {"kind": "human", "reviewed_at_utc": "2026-08-16T00:00:00.000Z"},
        "decisions": [
            {
                "pair_id": f"pair-{n:02d}",
                "variants": {
                    side: {
                        "semantic_identity": "pass",
                        "event_structure": "pass",
                        "timbre_comfort": 4,
                        "production_usable": True,
                    }
                    for side in ("A", "B")
                },
                "preference": "both",
                "notes": "",
            }
            for n in range(1, 7)
        ],
        "human_review_complete": True,
        "qualification_granted": False,
    }
    assert SERVER.validate_response(response, public) is response
    response["decisions"][0]["variants"]["A"]["timbre_comfort"] = 0
    with pytest.raises(ValueError, match="comfort"):
        SERVER.validate_response(response, public)


def test_unblind_analysis_resolves_provider_metrics_and_preferences() -> None:
    mapping = {
        "package_id": REVIEW.PACKAGE_ID,
        "pairs": [
            {
                "pair_id": f"pair-{index:02d}",
                "scenario_id": scenario,
                "variants": [
                    {"side": "A", "provider_key": "moss" if index % 2 else "woosh"},
                    {"side": "B", "provider_key": "woosh" if index % 2 else "moss"},
                ],
            }
            for index, scenario in enumerate(ANALYZER.GROUP_BY_SCENARIO, start=1)
        ],
    }
    decisions = []
    for pair in mapping["pairs"]:
        moss_side = next(item["side"] for item in pair["variants"] if item["provider_key"] == "moss")
        decisions.append({
            "pair_id": pair["pair_id"],
            "variants": {
                side: {
                    "semantic_identity": "pass" if side != moss_side else "fail",
                    "event_structure": "pass" if side != moss_side else "fail",
                    "timbre_comfort": 4 if side != moss_side else 1,
                    "production_usable": side != moss_side,
                }
                for side in ("A", "B")
            },
            "preference": "B" if moss_side == "A" else "A",
            "notes": "",
        })
    response = {
        "package_id": REVIEW.PACKAGE_ID,
        "human_review_complete": True,
        "qualification_granted": False,
        "decisions": decisions,
    }
    result = ANALYZER.analyze(response, mapping)
    assert result["provider_metrics"]["moss"]["production_usable_count"] == 0
    assert result["provider_metrics"]["woosh"]["production_usable_count"] == 6
    assert result["preference_outcomes"]["woosh"] == 6
    assert result["qualification_granted"] is False
