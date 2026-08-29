from __future__ import annotations

from pathlib import Path
import shutil
import sys


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

from tools.sfx.build_system_interaction_warning_timbre_review import (  # noqa: E402
    RUN_A,
    RUN_B,
    analyze,
    build,
)
from tools.sfx.serve_local_blind_review import validate_response  # noqa: E402
from tools.sfx.analyze_system_interaction_warning_timbre_review import (  # noqa: E402
    analyze as analyze_human,
)


def test_warning_timbre_candidates_freeze_the_reviewed_rhythm_and_remain_unqualified() -> None:
    report = analyze()
    assert report["candidate_count"] == 3
    assert report["summary"]["frozen_rhythm_pass_count"] == 3
    assert report["summary"]["unique_audio_count"] == 3
    assert report["summary"]["semantic_identity_machine_proven"] is False
    assert report["summary"]["timbre_quality_machine_proven"] is False
    assert report["qualification_granted"] is False
    for item in report["items"]:
        assert item["onsets_ms"] == [35, 155, 290]
        assert item["durations_ms"] == [82, 82, 235]
        assert item["frozen_rhythm_grammar"] == "short_short_long_attention_rhythm"


def test_warning_timbre_page_is_exact_three_and_uses_project_save(tmp_path: Path) -> None:
    run_a = tmp_path / "run-a"
    run_b = tmp_path / "run-b"
    shutil.copytree(RUN_A, run_a)
    shutil.copytree(RUN_B, run_b)
    for filename in ("automatic-analysis.json", "review-manifest.json", "review.html"):
        (run_a / filename).unlink(missing_ok=True)
    manifest = build(run_a, run_b)
    assert manifest["item_count"] == 3
    assert manifest["qualification_granted"] is False
    page = (run_a / "review.html").read_text(encoding="utf-8")
    assert page.count("<audio controls") == 3
    assert "警告逻辑已经冻结" in page
    assert "提交并保存到项目" in page
    response = {
        "schema_version":"1.0.0",
        "package_id":manifest["package_id"],
        "purpose":manifest["purpose"],
        "reviewer":{"kind":"human","reviewed_at_utc":"2026-08-22T00:00:00Z"},
        "decisions":[{
            "item_id":item["item_id"],
            "semantic_identity":"pass",
            "event_structure":"pass",
            "timbre_comfort":3,
            "production_usable":True,
            "notes":"",
        } for item in manifest["items"]],
        "human_review_complete":True,
        "qualification_granted":False,
    }
    assert validate_response(response, manifest) == response


def test_warning_timbre_human_result_triggers_the_bounded_stop_rule() -> None:
    report = analyze_human()
    assert report["human_response_sha256"] == "a9884e118af2b53a67a9034e281328e4d63f1573fbb7e806135598a9be04c779"
    assert report["summary"] == {
        "reviewed_count": 3,
        "warning_semantic_pass_count": 0,
        "event_structure_pass_count": 3,
        "comfort_at_least_three_count": 0,
        "human_production_usable_observation_count": 1,
        "warning_production_qualified_count": 0,
        "all_timbre_variants_failed_warning_semantics": True,
        "batch36_stop_rule_triggered": True,
        "further_automatic_human_pack_allowed": False,
        "batch35_audio_example_remains_a_reference_only": True,
        "short_short_long_rhythm_alone_is_not_a_proven_semantic_authority": True,
        "warning_production_qualified": False,
        "warning_cross_style_qualified": False,
        "stop_reason": "batch36_all_timbre_variants_failed_semantic_identity",
    }
    assert all(not item["warning_production_qualified"] for item in report["results"])
    assert report["qualification_granted"] is False
