from __future__ import annotations

import importlib.util
from pathlib import Path
import json
import zipfile

import pytest


ROOT = Path(__file__).resolve().parents[2]


def load_module(name: str, relative_path: str):
    path = ROOT / relative_path
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


RUNNER = load_module("run_woosh_flow_smoke", "tools/sfx/run_woosh_flow_smoke.py")
COMPARISON = load_module(
    "run_woosh_flow_vs_dflow_comparison",
    "tools/sfx/run_woosh_flow_vs_dflow_comparison.py",
)
REVIEW = load_module(
    "build_woosh_flow_vs_dflow_blind_review",
    "tools/sfx/build_woosh_flow_vs_dflow_blind_review.py",
)
SERVER = load_module(
    "serve_local_blind_review_batch13",
    "tools/sfx/serve_local_blind_review.py",
)
OFFICIAL_SANITY = load_module(
    "run_woosh_flow_official_prompt_sanity",
    "tools/sfx/run_woosh_flow_official_prompt_sanity.py",
)


def test_quality_first_smoke_identity_is_frozen() -> None:
    RUNNER.validate_smoke_case(RUNNER.SMOKE_CASE)
    assert RUNNER.SMOKE_CASE["scenario_id"] == "wood-fire-burning"
    assert RUNNER.SMOKE_CASE["seed"] == 304253
    assert RUNNER.SMOKE_CASE["latent_frames"] == 501
    assert RUNNER.SMOKE_CASE["ode_method"] == "dopri5"
    assert RUNNER.SMOKE_CASE["rtol_millionths"] == 1_000
    assert RUNNER.SMOKE_CASE["atol_millionths"] == 1_000
    assert RUNNER.ARCHIVE_SHA256 == "f748c70972798ca09f98fe49e505e700ccfe4d38b3b12b955a06cb89aa0e024c"
    assert RUNNER.ARCHIVE_BYTES == 1_253_883_744


def test_smoke_identity_rejects_speed_or_quality_parameter_drift() -> None:
    changed = dict(RUNNER.SMOKE_CASE)
    changed["rtol_millionths"] = 10_000
    with pytest.raises(RUNNER.WooshFlowSmokeError, match="tolerance"):
        RUNNER.validate_smoke_case(changed)


def test_archive_verifier_rejects_unpinned_or_unsafe_package(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    archive = tmp_path / "fake.zip"
    with zipfile.ZipFile(archive, "w") as package:
        package.writestr("../escape", b"bad")
    monkeypatch.setattr(RUNNER, "ARCHIVE_BYTES", archive.stat().st_size)
    monkeypatch.setattr(RUNNER, "ARCHIVE_SHA256", RUNNER.sha256_file(archive))
    with pytest.raises(RUNNER.WooshFlowSmokeError, match="unsafe|member set"):
        RUNNER.official_archive_members(archive.resolve())


def test_official_archive_install_is_atomic_and_idempotent(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    runtime = tmp_path / "runtime"
    target = runtime / "checkpoints" / "Woosh-Flow"
    target.mkdir(parents=True)
    archive = tmp_path / "flow.zip"
    with zipfile.ZipFile(archive, "w") as package:
        package.writestr("checkpoints/Woosh-Flow/config.yaml", b"config")
        package.writestr("checkpoints/Woosh-Flow/weights.safetensors", b"weights")
    monkeypatch.setattr(RUNNER, "ARCHIVE_BYTES", archive.stat().st_size)
    monkeypatch.setattr(RUNNER, "ARCHIVE_SHA256", RUNNER.sha256_file(archive))
    first = RUNNER.install_official_archive(runtime.resolve(), archive.resolve())
    second = RUNNER.install_official_archive(runtime.resolve(), archive.resolve())
    assert [item["action"] for item in first] == ["installed", "installed"]
    assert [item["action"] for item in second] == ["verified_existing", "verified_existing"]
    assert (target / "config.yaml").read_bytes() == b"config"
    assert (target / "weights.safetensors").read_bytes() == b"weights"


def test_official_archive_install_normalizes_only_equivalent_config_line_endings(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    runtime = tmp_path / "runtime"
    target = runtime / "checkpoints" / "Woosh-Flow"
    target.mkdir(parents=True)
    (target / "config.yaml").write_bytes(b"model: flow\r\nquality: full\r\n")
    archive = tmp_path / "flow.zip"
    with zipfile.ZipFile(archive, "w") as package:
        package.writestr("checkpoints/Woosh-Flow/config.yaml", b"model: flow\nquality: full\n")
        package.writestr("checkpoints/Woosh-Flow/weights.safetensors", b"weights")
    monkeypatch.setattr(RUNNER, "ARCHIVE_BYTES", archive.stat().st_size)
    monkeypatch.setattr(RUNNER, "ARCHIVE_SHA256", RUNNER.sha256_file(archive))
    actions = RUNNER.install_official_archive(runtime.resolve(), archive.resolve())
    assert actions[0]["action"] == "normalized_line_endings_to_official"
    assert (target / "config.yaml").read_bytes() == b"model: flow\nquality: full\n"

    (target / "config.yaml").write_bytes(b"model: distilled\r\nquality: full\r\n")
    with pytest.raises(RUNNER.WooshFlowSmokeError, match="conflicts"):
        RUNNER.install_official_archive(runtime.resolve(), archive.resolve())


def test_flow_vs_dflow_comparison_reuses_only_the_frozen_six_cases() -> None:
    plan = (ROOT / "outputs/sfx-batch11/woosh-dflow-basic-acceptance-plan-v1.json").resolve()
    selected = COMPARISON.validate_source_plan(plan)
    assert COMPARISON.SELECTED_ORDINALS == (1, 3, 5, 7, 9, 11)
    assert [case["source_ordinal"] for case in selected] == [1, 3, 5, 7, 9, 11]
    assert len({(case["scenario_id"], case["seed"]) for case in selected}) == 6
    assert all(case["rtol_millionths"] == case["atol_millionths"] == 1_000 for case in selected)
    assert all(case["ode_method"] == "dopri5" for case in selected)
    assert all(case["cfg_milli"] == 4_500 for case in selected)
    assert all("source_ordinal" not in COMPARISON.comparison_case_for_generation(case) for case in selected)


def test_flow_vs_dflow_comparison_rejects_seed_extension_even_with_rehashed_file(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    source = ROOT / "outputs/sfx-batch11/woosh-dflow-basic-acceptance-plan-v1.json"
    value = json.loads(source.read_text(encoding="utf-8"))
    value["allow_seed_extension"] = True
    changed = tmp_path / "changed-plan.json"
    changed.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    monkeypatch.setattr(COMPARISON, "SOURCE_PLAN_FILE_SHA256", RUNNER.sha256_file(changed))
    with pytest.raises(COMPARISON.flow.WooshFlowSmokeError, match="seed extension"):
        COMPARISON.validate_source_plan(changed.resolve())


def test_flow_vs_dflow_blind_side_map_is_deterministic_and_balanced() -> None:
    scenarios = list(REVIEW.TARGETS)
    first = REVIEW.side_map_for_flow(scenarios)
    second = REVIEW.side_map_for_flow(list(reversed(scenarios)))
    assert first == second
    assert list(first.values()).count("A") == 3
    assert list(first.values()).count("B") == 3


def test_flow_vs_dflow_real_manifests_are_complete_but_do_not_grant_quality() -> None:
    dflow = json.loads((
        ROOT / "outputs/sfx-batch11/woosh-dflow-basic-acceptance-v1/generation-manifest.json"
    ).read_text(encoding="utf-8"))
    flow = json.loads((
        ROOT / "outputs/sfx-batch13/woosh-flow-vs-dflow-six-generation-v1/generation-manifest.json"
    ).read_text(encoding="utf-8"))
    assert set(REVIEW.validate_dflow_manifest(dflow)) == set(range(1, 13))
    assert set(REVIEW.validate_flow_manifest(flow)) == set(REVIEW.SELECTED_ORDINALS)
    sample_public_manifest = {
        "pairs": [],
        "package_id": REVIEW.PACKAGE_ID,
        "purpose": "bounded_same_input_model_blind_quality_comparison",
    }
    page = REVIEW.build_html(sample_public_manifest)
    assert "sony-woosh-flow-public" not in page
    assert "sony-woosh-dflow-public" not in page
    private_mapping = json.loads((
        ROOT / "outputs/sfx-batch13/model-blind-six-private-mapping-v1.json"
    ).read_text(encoding="utf-8"))
    rule = private_mapping["decision_rule"]
    assert rule["minimum_production_usable_delta"] == 2
    assert rule["minimum_preference_win_delta"] == 2
    assert rule["semantic_pass_count_must_not_regress"] is True
    assert rule["event_structure_pass_count_must_not_regress"] is True
    assert rule["automatic_stable_quality_grant"] is False


def test_review_server_accepts_batch13_quality_field_and_preserves_legacy_field() -> None:
    pairs = [{"pair_id": f"pair-{number:02d}"} for number in range(1, 7)]
    decisions = [{
        "pair_id": pair["pair_id"],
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
    } for pair in pairs]
    common = {
        "schema_version": "1.0.0",
        "package_id": "package",
        "purpose": "review",
        "reviewer": {"kind": "human", "reviewed_at_utc": "2026-08-16T00:00:00Z"},
        "decisions": decisions,
        "human_review_complete": True,
    }
    current_manifest = {
        "package_id": "package",
        "purpose": "review",
        "pairs": pairs,
        "internal_stable_quality_granted": False,
    }
    assert SERVER.validate_response(
        {**common, "internal_stable_quality_granted": False}, current_manifest
    )["human_review_complete"] is True
    with pytest.raises(ValueError, match="unknown fields|cannot grant"):
        SERVER.validate_response({**common, "qualification_granted": False}, current_manifest)

    legacy_manifest = {
        "package_id": "package",
        "purpose": "review",
        "pairs": pairs,
        "qualification_granted": False,
    }
    assert SERVER.validate_response(
        {**common, "qualification_granted": False}, legacy_manifest
    )["human_review_complete"] is True


def test_official_prompt_sanity_is_single_frozen_model_native_case() -> None:
    OFFICIAL_SANITY.validate_case(OFFICIAL_SANITY.CASE)
    assert OFFICIAL_SANITY.OFFICIAL_PROMPT == "sportscar engine revving and driving away quickly"
    assert OFFICIAL_SANITY.CASE["seed"] == 401_287
    assert OFFICIAL_SANITY.CASE["mastering_profile"] == "general_transparent"
    changed = dict(OFFICIAL_SANITY.CASE)
    changed["prompt_text"] = "a heavy wooden door slams once"
    with pytest.raises(OFFICIAL_SANITY.flow.WooshFlowSmokeError, match="prompt drift"):
        OFFICIAL_SANITY.validate_case(changed)
