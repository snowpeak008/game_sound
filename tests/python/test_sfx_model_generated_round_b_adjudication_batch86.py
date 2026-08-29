from __future__ import annotations

import hashlib
import json
from pathlib import Path
import subprocess
import sys

from jsonschema import Draft202012Validator


ROOT = Path(__file__).resolve().parents[2]
REVIEW = ROOT / "outputs/sfx-batch86/round-b-manual-replay-review-v1"
EXECUTION = ROOT / "outputs/sfx-batch86/round-b-combined-execution-v1/execution-manifest.json"
TOOL = ROOT / "tools/sfx/adjudicate_model_generated_sfx_round_b_review.py"
SCHEMA = ROOT / "schemas/sfx/model-generated-sfx-round-b-adjudication.v1.schema.json"
TASKS = {
    "ui_system_interaction": ["select", "dismiss", "confirm", "error"],
    "game_magic_skill": [
        "charge_release_impact",
        "launch_travel_impact",
        "activation_sustain_collapse",
        "summon_materialize_decay",
    ],
}


def strict_json(path: Path) -> dict:
    def pairs(rows):
        value = {}
        for key, item in rows:
            if key in value:
                raise ValueError(key)
            value[key] = item
        return value

    return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=pairs)


def sha(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run_tool(output_root: Path) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [
            sys.executable,
            "-B",
            str(TOOL),
            "--review-root",
            str(REVIEW),
            "--execution-manifest",
            str(EXECUTION),
            "--output-root",
            str(output_root),
        ],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
    )


def test_batch86_round_b_adjudication_closes_real_responses_and_zero_of_three(
    tmp_path: Path,
) -> None:
    output = tmp_path / "adjudication"
    result = run_tool(output)
    assert result.returncode == 0, result.stderr
    value = strict_json(output / "post-review-adjudication.json")
    schema = strict_json(SCHEMA)
    Draft202012Validator.check_schema(schema)
    assert list(Draft202012Validator(schema).iter_errors(value)) == []
    assert value["roundBExecutionManifestRawSha256"] == sha(EXECUTION)
    assert value["roundBDeliveryManifestRawSha256"] == sha(
        REVIEW / "control/delivery-manifest.json"
    )
    assert value["provisionalAdapterCandidateScopes"] == []
    assert value["authority"] == {
        "additionalRoundBGenerationAuthorized": False,
        "codecGateAuthorized": False,
        "baseCheckpointDownloadAuthorized": False,
        "trainingAuthorized": False,
        "qualificationGranted": False,
        "productionReachable": False,
        "productionReady": False,
    }

    candidates = {row["scopeId"]: row for row in value["scopedCandidates"]}
    assert set(candidates) == set(TASKS)
    for scope, candidate in candidates.items():
        assert candidate["fixedSlotCount"] == 12
        assert candidate["roundBHumanHighQualityPassCount"] == 0
        assert candidate["zeroPassTaskIds"] == TASKS[scope]
        assert candidate["allTasksMeetTwoOfThree"] is False
        assert candidate["roundBDisposition"] == "do_not_advance_round_b_zero_of_three"
        assert candidate["codecGateRequired"] is False
        assert candidate["adapterTrainingAuthorized"] is False
        for task in candidate["taskResults"]:
            assert task["fixedSlotCount"] == 3
            assert [row["trialIndex"] for row in task["slotResults"]] == [3, 4, 5]
            assert task["humanHighQualityPassCount"] == 0
            assert task["roundBTaskDisposition"] == "stop_zero_of_three"

    ui = candidates["ui_system_interaction"]
    assert (ui["reviewedSlotCount"], ui["failedNonRetryableCount"]) == (11, 1)
    dismiss = next(row for row in ui["taskResults"] if row["taskId"] == "dismiss")
    failed = [row for row in dismiss["slotResults"] if row["status"] == "failed_non_retryable"]
    assert failed == [
        {
            "status": "failed_non_retryable",
            "trialIndex": 4,
            "slotId": "slot_round_b_medium_dismiss_t4",
            "failureClass": "infrastructure_storage_exhaustion",
            "humanHighQualityPass": False,
            "reasonCodes": ["failed_non_retryable"],
            "retryAllowed": False,
        }
    ]
    magic = candidates["game_magic_skill"]
    assert (magic["reviewedSlotCount"], magic["failedNonRetryableCount"]) == (12, 0)
    assert (output / "ui/post-review-reveal.json").is_file()
    assert (output / "magic/post-review-reveal.json").is_file()


def test_batch86_round_b_adjudication_preserves_raw_notes_and_review_hashes(
    tmp_path: Path,
) -> None:
    output = tmp_path / "adjudication"
    assert run_tool(output).returncode == 0
    value = strict_json(output / "post-review-adjudication.json")
    evidence = {row["label"]: row for row in value["scopeEvidence"]}
    for label, count in (("ui", 11), ("magic", 12)):
        response_path = REVIEW / f"control/{label}/human-response.json"
        assert evidence[label]["humanResponseRawSha256"] == sha(response_path)
        assert evidence[label]["reviewItemCount"] == count
    ui = next(
        row for row in value["scopedCandidates"] if row["scopeId"] == "ui_system_interaction"
    )
    reviewed = [
        slot
        for task in ui["taskResults"]
        for slot in task["slotResults"]
        if slot["status"] == "technical_complete_human_reviewed"
    ]
    assert sum(slot["notes"] == "声音小，短，听不到" for slot in reviewed) == 9
    assert {slot["notes"] for slot in reviewed} >= {
        "像是机械运行的声音截取了一段",
        "杂音重",
    }


def test_batch86_round_b_adjudication_is_write_once_and_schema_fail_closed(
    tmp_path: Path,
) -> None:
    output = tmp_path / "adjudication"
    first = run_tool(output)
    assert first.returncode == 0, first.stderr
    second = run_tool(output)
    assert second.returncode != 0
    value = strict_json(output / "post-review-adjudication.json")
    schema = strict_json(SCHEMA)
    validator = Draft202012Validator(schema)
    value["unexpected"] = True
    assert list(validator.iter_errors(value))
    value.pop("unexpected")
    value["authority"]["trainingAuthorized"] = True
    assert list(validator.iter_errors(value))

