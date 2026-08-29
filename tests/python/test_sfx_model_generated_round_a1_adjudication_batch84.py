from __future__ import annotations

import json
from pathlib import Path
import shutil
import subprocess
import sys

from jsonschema import Draft202012Validator


ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "outputs/sfx-batch84/round-a1-manual-replay-review-v3"
EXECUTION = ROOT / "outputs/sfx-batch84/round-a1-sa3-existing-v1/execution-manifest.json"
TOOL = ROOT / "tools/sfx/adjudicate_model_generated_sfx_round_a1_review.py"
SCHEMA = ROOT / "schemas/sfx/model-generated-sfx-round-a1-adjudication.v1.schema.json"


def strict_json(path: Path) -> dict:
    def pairs(rows):
        value = {}
        for key, item in rows:
            if key in value:
                raise ValueError(key)
            value[key] = item
        return value

    return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=pairs)


def copy_pending_review(tmp_path: Path) -> Path:
    target = tmp_path / "review"
    shutil.copytree(SOURCE, target)
    for relative in (
        "control/post-review-adjudication.json",
        "control/ui/post-review-reveal.json",
        "control/magic/post-review-reveal.json",
    ):
        (target / relative).unlink(missing_ok=True)
    return target


def run(target: Path) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [
            sys.executable,
            "-B",
            str(TOOL),
            "--review-root",
            str(target),
            "--execution-manifest",
            str(EXECUTION),
        ],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
    )


def test_batch84_a1_adjudication_schema_is_strict() -> None:
    schema = strict_json(SCHEMA)
    Draft202012Validator.check_schema(schema)
    assert schema["additionalProperties"] is False


def test_batch84_a1_adjudication_reveals_exact_stop_and_advance_sets(
    tmp_path: Path,
) -> None:
    target = copy_pending_review(tmp_path)
    result = run(target)
    assert result.returncode == 0, result.stderr
    adjudication = strict_json(target / "control/post-review-adjudication.json")
    schema = strict_json(SCHEMA)
    assert list(Draft202012Validator(schema).iter_errors(adjudication)) == []
    rows = {
        (row["providerId"], row["scopeId"]): row
        for row in adjudication["scopedCandidates"]
    }
    medium_ui = rows[("sa3_medium_post_trained", "ui_system_interaction")]
    medium_magic = rows[("sa3_medium_post_trained", "game_magic_skill")]
    small_ui = rows[("sa3_small_sfx_post_trained", "ui_system_interaction")]
    small_magic = rows[("sa3_small_sfx_post_trained", "game_magic_skill")]
    assert (medium_ui["humanHighQualityPassCount"], medium_ui["systematicWrongClassCount"]) == (1, 2)
    assert (medium_magic["humanHighQualityPassCount"], medium_magic["systematicWrongClassCount"]) == (0, 2)
    assert (small_ui["humanHighQualityPassCount"], small_ui["systematicWrongClassCount"]) == (0, 4)
    assert (small_magic["humanHighQualityPassCount"], small_magic["systematicWrongClassCount"]) == (0, 3)
    assert medium_ui["a1Disposition"] == medium_magic["a1Disposition"] == "advance_to_a2"
    assert small_ui["a1Disposition"] == small_magic["a1Disposition"] == "stop_scope_after_a1"
    assert adjudication["a2ProviderScopes"] == [
        {"providerId": "sa3_medium_post_trained", "scopeId": "ui_system_interaction"},
        {"providerId": "sa3_medium_post_trained", "scopeId": "game_magic_skill"},
    ]
    assert adjudication["stoppedProviderScopes"] == [
        {"providerId": "sa3_small_sfx_post_trained", "scopeId": "ui_system_interaction"},
        {"providerId": "sa3_small_sfx_post_trained", "scopeId": "game_magic_skill"},
    ]
    assert medium_ui["itemResults"][0]["notes"] == "声音太小了，音量过小"
    for label in ("ui", "magic"):
        reveal = strict_json(target / f"control/{label}/post-review-reveal.json")
        assert len(reveal["itemMappings"]) == len(reveal["derivedItemOutcomes"]) == 8
        assert reveal["pairAdjudications"] == []
        assert all(mapping["role"] == "unpaired" for mapping in reveal["itemMappings"])
    second = run(target)
    assert second.returncode != 0
    assert "write-once" in second.stderr


def test_batch84_a1_adjudication_rejects_response_audio_rebind(tmp_path: Path) -> None:
    target = copy_pending_review(tmp_path)
    path = target / "control/ui/human-response.json"
    response = strict_json(path)
    response["itemReviews"][0]["servedWavSha256"] = "f" * 64
    path.write_text(json.dumps(response, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    result = run(target)
    assert result.returncode != 0
    assert "audio/scope rebound" in result.stderr
