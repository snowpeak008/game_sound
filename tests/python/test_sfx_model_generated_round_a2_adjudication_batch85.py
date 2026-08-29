from __future__ import annotations

import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys

from jsonschema import Draft202012Validator


ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "outputs/sfx-batch85/round-a2-manual-replay-review-v1"
TOOL = ROOT / "tools/sfx/adjudicate_model_generated_sfx_round_a2_review.py"
SCHEMA = ROOT / "schemas/sfx/model-generated-sfx-round-a2-adjudication.v1.schema.json"


def strict_json(path: Path) -> dict:
    def pairs(rows):
        result = {}
        for key, value in rows:
            if key in result:
                raise ValueError(key)
            result[key] = value
        return result

    return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=pairs)


def run(tmp_path: Path) -> tuple[Path, subprocess.CompletedProcess[str]]:
    target = tmp_path / "review"
    shutil.copytree(SOURCE, target)
    for path in target.glob("control/**/post-review-reveal.json"):
        path.unlink()
    (target / "control/post-review-adjudication.json").unlink(missing_ok=True)
    result = subprocess.run(
        [sys.executable, "-B", str(TOOL), "--review-root", str(target)],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
    )
    return target, result


def test_batch85_a2_adjudication_closes_real_responses_and_round_b_formula(
    tmp_path: Path,
) -> None:
    target, result = run(tmp_path)
    assert result.returncode == 0, result.stderr
    value = strict_json(target / "control/post-review-adjudication.json")
    schema = strict_json(SCHEMA)
    Draft202012Validator.check_schema(schema)
    assert list(Draft202012Validator(schema).iter_errors(value)) == []
    by_scope = {row["scopeId"]: row for row in value["scopedCandidates"]}
    assert by_scope["ui_system_interaction"]["roundAHumanHighQualityPassCount"] == 1
    assert by_scope["ui_system_interaction"]["crossSeedConflictTasks"] == ["select"]
    assert by_scope["game_magic_skill"]["roundAHumanHighQualityPassCount"] == 0
    assert by_scope["game_magic_skill"]["crossSeedConflictTasks"] == []
    assert all(row["roundBDisposition"] == "advance_to_round_b" for row in by_scope.values())
    assert all(
        item["a2HumanHighQualityPass"] is False
        for row in by_scope.values()
        for item in row["roundAItemResults"]
    )
    assert value["roundBProviderScopes"] == [
        {"providerId": "sa3_medium_post_trained", "scopeId": "ui_system_interaction"},
        {"providerId": "sa3_medium_post_trained", "scopeId": "game_magic_skill"},
    ]


def test_batch85_a2_adjudication_rejects_response_rebinding(tmp_path: Path) -> None:
    target = tmp_path / "review"
    shutil.copytree(SOURCE, target)
    response_path = target / "control/ui/human-response.json"
    value = strict_json(response_path)
    value["itemReviews"][0]["servedWavSha256"] = "f" * 64
    response_path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    result = subprocess.run(
        [sys.executable, "-B", str(TOOL), "--review-root", str(target)],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode != 0
    assert "rebound" in result.stderr


def test_batch85_a2_response_hashes_are_frozen() -> None:
    assert hashlib.sha256((SOURCE / "control/ui/human-response.json").read_bytes()).hexdigest() == (
        "37001a3e31b448cda48c18e14d7e07506f15de2f38effc4d703a9024788f80a8"
    )
    assert hashlib.sha256((SOURCE / "control/magic/human-response.json").read_bytes()).hexdigest() == (
        "9ca26f04f7bfc8e8a56f8789566c5804d703a031d2126e95a5c7b7fd2a316d1c"
    )
