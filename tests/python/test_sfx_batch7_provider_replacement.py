from __future__ import annotations

import importlib.util
from pathlib import Path

import pytest


ROOT = Path(__file__).resolve().parents[2]
MODULE_PATH = ROOT / "tools" / "sfx" / "run_moss_soundeffect_v2_smoke.py"
SPEC = importlib.util.spec_from_file_location("run_moss_soundeffect_v2_smoke", MODULE_PATH)
assert SPEC and SPEC.loader
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)

WORKER_PATH = ROOT / "workers" / "sfx-moss-v2" / "worker.py"
WORKER_SPEC = importlib.util.spec_from_file_location("moss_v2_worker", WORKER_PATH)
assert WORKER_SPEC and WORKER_SPEC.loader
WORKER = importlib.util.module_from_spec(WORKER_SPEC)
WORKER_SPEC.loader.exec_module(WORKER)

RUNNER_PATH = ROOT / "tools" / "sfx" / "run_moss_v2_qualification.py"
RUNNER_SPEC = importlib.util.spec_from_file_location("run_moss_v2_qualification", RUNNER_PATH)
assert RUNNER_SPEC and RUNNER_SPEC.loader
RUNNER = importlib.util.module_from_spec(RUNNER_SPEC)
RUNNER_SPEC.loader.exec_module(RUNNER)

SCORER_PATH = ROOT / "tools" / "sfx" / "score_moss_v2_qualification.py"
SCORER_SPEC = importlib.util.spec_from_file_location("score_moss_v2_qualification", SCORER_PATH)
assert SCORER_SPEC and SCORER_SPEC.loader
SCORER = importlib.util.module_from_spec(SCORER_SPEC)
SCORER_SPEC.loader.exec_module(SCORER)


def test_batch7_freezes_three_bounded_smoke_cases_without_fixed_30s_latent() -> None:
    cases = MODULE.frozen_cases()
    assert [case["caseId"] for case in cases] == [
        "ui-confirmation-1500ms",
        "wood-crate-impact-3000ms",
        "forest-ambience-10000ms",
    ]
    assert [case["durationSeconds"] for case in cases] == [1.5, 3.0, 10.0]
    assert len({case["seed"] for case in cases}) == 3
    assert all("no music" in case["prompt"] for case in cases)


def test_batch7_freezes_official_revision_and_all_large_artifact_hashes() -> None:
    assert MODULE.MODEL_REVISION == "e35df4d82fbe87fcd5d14e5d100e349c0c3c076d"
    assert MODULE.SOURCE_REVISION == "58b20a0d5fcc6766658d50967a90a9d890009a46"
    assert set(MODULE.EXPECTED_ARTIFACTS) == {
        "transformer/diffusion_pytorch_model.safetensors",
        "text_encoder/model-00001-of-00002.safetensors",
        "text_encoder/model-00002-of-00002.safetensors",
        "vae/vae_128d_48k.pth",
    }
    for size, digest in MODULE.EXPECTED_ARTIFACTS.values():
        assert size > 600_000_000
        assert len(digest) == 64
        assert digest == digest.lower()


def test_batch7_bfloat16_cast_preserves_complex_rope_buffers() -> None:
    class FakeTensor:
        def __init__(self, kind: str) -> None:
            self.kind = kind
            self.cast_to = None

        def is_floating_point(self) -> bool:
            return self.kind == "floating"

        def to(self, *, dtype):
            converted = FakeTensor(self.kind)
            converted.cast_to = dtype
            return converted

    class FakeModule:
        def __init__(self) -> None:
            self.state = [FakeTensor("floating"), FakeTensor("complex"), FakeTensor("integral")]

        def _apply(self, function):
            self.state = [function(tensor) for tensor in self.state]
            return self

    module = FakeModule()
    complex_before = module.state[1]
    integral_before = module.state[2]
    result = WORKER.cast_floating_module_preserving_complex(module, "bfloat16")
    assert result is module
    assert module.state[0].cast_to == "bfloat16"
    assert module.state[1] is complex_before
    assert module.state[2] is integral_before


def _valid_worker_job(tmp_path: Path) -> dict:
    model_root = tmp_path / "model"
    for relative_path in MODULE.EXPECTED_ARTIFACTS:
        artifact = model_root / relative_path
        artifact.parent.mkdir(parents=True, exist_ok=True)
        artifact.touch()
    return {
        "schema_version": "1.0.0",
        "job_id": "moss-provider-test",
        "engine": "sfx_provider",
        "output_path": str((tmp_path / "output.wav").resolve()),
        "runtime": {
            "model_root": str(model_root.resolve()),
            "verify_model_hashes": True,
            "verified_pack_manifest_sha256": "a" * 64,
        },
        "parameters": {
            "prompt": "one dry wooden impact",
            "negative_prompt": "music, voice",
            "duration_seconds": 2.2,
            "seed": 2_026_081_501,
            "mastering_profile": "impact_heavy",
        },
        "settings": {
            "provider_engine": "moss-soundeffect-v2",
            "steps": 30,
            "cfg_milli": 4_000,
            "sigma_shift_milli": 5_000,
            "cpu_offload": True,
            "max_inference_ms": 3_000,
        },
    }


def test_batch7_moss_worker_strictly_accepts_provider_neutral_invocation(tmp_path: Path) -> None:
    _, _, runtime, parameters, settings = WORKER.validate_job(_valid_worker_job(tmp_path))
    assert runtime["verified_pack_manifest_sha256"] == "a" * 64
    assert parameters["duration_seconds"] == 2.2
    assert settings == {
        "provider_engine": "moss-soundeffect-v2",
        "steps": 30,
        "cfg_scale": 4.0,
        "sigma_shift": 5.0,
        "cpu_offload": True,
        "max_inference_ms": 3_000,
    }


@pytest.mark.parametrize(
    ("mutation", "expected_code"),
    [
        (lambda job: job["settings"].update(provider_engine="stable-audio-3"), "PROVIDER_MISMATCH"),
        (lambda job: job["settings"].update(cpu_offload=False), "VRAM_POLICY_REQUIRED"),
        (lambda job: job["settings"].update(max_inference_ms=30_000), "DURATION_POLICY_MISMATCH"),
        (lambda job: job["settings"].update(future=True), "JOB_INVALID"),
        (
            lambda job: job["runtime"].update(verified_pack_manifest_sha256="A" * 64),
            "INVALID_REQUEST",
        ),
    ],
)
def test_batch7_moss_worker_fails_closed_on_identity_and_vram_mutations(
    tmp_path: Path, mutation, expected_code: str
) -> None:
    job = _valid_worker_job(tmp_path)
    mutation(job)
    with pytest.raises(WORKER.WorkerInputError) as caught:
        WORKER.validate_job(job)
    assert caught.value.code == expected_code


def test_batch7_qualification_plan_is_exactly_eight_scenarios_by_three_seeds() -> None:
    plan = RUNNER.load_plan(ROOT / "outputs" / "sfx-batch7" / "moss-v2-qualification-plan-v1.json")
    assert plan["expected_trial_count"] == 24
    assert plan["steps"] == 100
    assert plan["human_review_required"] is False
    assert plan["qualification_granted"] is False
    by_scenario: dict[str, list[dict]] = {}
    for case in plan["cases"]:
        by_scenario.setdefault(case["scenario_id"], []).append(case)
    assert len(by_scenario) == 8
    assert all(len(cases) == 3 for cases in by_scenario.values())


def test_batch7_gate_requires_all_six_trials_before_a_category_can_reach_human_review() -> None:
    rows = []
    for category in ("ui", "impact", "foley", "ambience"):
        for scenario_index in range(2):
            for seed_index in range(3):
                rows.append(
                    {
                        "category": category,
                        "scenario_id": f"{category}-{scenario_index}",
                        "accepted_by_automatic_gate": not (
                            category == "ui" and scenario_index == 1 and seed_index == 2
                        ),
                    }
                )
    results = {item["category"]: item for item in SCORER.aggregate(rows)}
    assert results["ui"]["passed"] is False
    assert results["ui"]["accepted_trial_count"] == 5
    assert all(results[category]["passed"] for category in ("impact", "foley", "ambience"))
