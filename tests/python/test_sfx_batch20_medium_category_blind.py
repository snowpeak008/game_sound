import importlib.util
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
TOOL = ROOT / "tools" / "sfx" / "run_stable_audio_3_medium_category_blind.py"
SPEC = importlib.util.spec_from_file_location("batch20_medium_blind", TOOL)
MODULE = importlib.util.module_from_spec(SPEC)
assert SPEC.loader is not None
SPEC.loader.exec_module(MODULE)

ANALYZER = ROOT / "tools" / "sfx" / "analyze_stable_audio_3_medium_category_blind.py"
ANALYZER_SPEC = importlib.util.spec_from_file_location("batch20_medium_blind_analyzer", ANALYZER)
ANALYZER_MODULE = importlib.util.module_from_spec(ANALYZER_SPEC)
assert ANALYZER_SPEC.loader is not None
ANALYZER_SPEC.loader.exec_module(ANALYZER_MODULE)


def test_batch20_freezes_four_categories_and_eight_unique_trials():
    identity = {
        "engine": "stable-audio-3",
        "model_variant": "medium",
        "model_revision": "a" * 40,
        "runtime_revision": "b" * 40,
        "model_sha256": "c" * 64,
        "text_encoder_sha256": "d" * 64,
    }
    plan = MODULE.build_plan(identity)
    assert plan["expected_trial_count"] == 8
    assert len(plan["trials"]) == 8
    assert len({trial["seed"] for trial in plan["trials"]}) == 8
    assert len({trial["request_fingerprint"] for trial in plan["trials"]}) == 8
    assert {trial["category"] for trial in plan["trials"]} == {
        "simple_single_source_foley",
        "single_energy_skill",
        "continuous_natural_ambience",
        "concrete_material_transformation",
    }
    assert all(trial["parameters"]["steps"] == 8 for trial in plan["trials"])
    assert all(trial["parameters"]["cfg_scale"] == 1.0 for trial in plan["trials"])
    assert all(trial["parameters"]["negative_prompt"] == "" for trial in plan["trials"])
    assert all("TrackType: SFX" in trial["parameters"]["prompt"] for trial in plan["trials"])
    assert all("Length:" in trial["parameters"]["prompt"] for trial in plan["trials"])
    assert plan["qualification_granted"] is False


def test_batch20_blind_order_is_deterministic_and_keeps_both_seeds():
    for scenario in MODULE.SCENARIOS:
        first = MODULE.blind_sides(scenario["pair_id"], scenario["seeds"])
        second = MODULE.blind_sides(scenario["pair_id"], scenario["seeds"])
        assert first == second
        assert set(first) == {"A", "B"}
        assert set(first.values()) == set(scenario["seeds"])


def test_batch20_review_page_posts_human_only_nonqualification():
    assert "qualification_granted:false" in MODULE.REVIEW_HTML
    assert "reviewer:{kind:'human'" in MODULE.REVIEW_HTML
    assert "提交并保存到项目" in MODULE.REVIEW_HTML
    assert "全部 4 组" in MODULE.REVIEW_HTML


def test_batch20_serial_runner_reuses_one_verified_medium_model_session():
    worker_source = (ROOT / "workers" / "sfx" / "worker.py").read_text(encoding="utf-8")
    assert "_IN_PROCESS_MODEL_SESSION" in worker_source
    assert "_IN_PROCESS_MODEL_SESSION[0] == session_key" in worker_source
    assert 'verify_model_hashes"]' in worker_source
    assert 'importlib.util.find_spec("triton") is None' in worker_source
    assert "stable_audio_transformer.flex_attention_available = False" in worker_source


def test_batch20_analysis_policy_is_category_split_and_never_global_qualification():
    assert ANALYZER_MODULE.category_disposition(
        "continuous_natural_ambience", 2, 4.0
    ) == "narrow_source_development_qualified"
    assert ANALYZER_MODULE.category_disposition(
        "concrete_material_transformation", 2, 2.5
    ) == "conditional_candidate_route_with_timbre_gate"
    assert ANALYZER_MODULE.category_disposition(
        "single_energy_skill", 1, 3.0
    ) == "continue_only_as_seed_screened_candidate_route"
    assert ANALYZER_MODULE.category_disposition(
        "simple_single_source_foley", 0, 1.5
    ) == "do_not_advance"
