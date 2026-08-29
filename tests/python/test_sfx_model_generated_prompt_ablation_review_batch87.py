from __future__ import annotations

from datetime import datetime, timezone
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[2]
BUILDER = ROOT / "tools/sfx/build_model_generated_sfx_prompt_ablation_review_batch87.py"
SERVER = ROOT / "tools/sfx/serve_model_generated_sfx_prompt_ablation_review_batch87.py"
ACTUAL_REVIEW = ROOT / "outputs/sfx-batch87/prompt-ablation-blind-review-v1"


def load(path: Path, name: str):
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def strict_json(path: Path):
    return json.loads(path.read_text(encoding="utf-8"))


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def build_review(tmp_path: Path) -> Path:
    review = tmp_path / "review"
    completed = subprocess.run(
        [
            sys.executable,
            "-B",
            str(BUILDER),
            "--review-root",
            str(review),
        ],
        cwd=ROOT,
        text=True,
        capture_output=True,
        check=False,
    )
    assert completed.returncode == 0, completed.stderr
    return review


def test_batch87_builder_freezes_two_anonymous_prompt_only_items_per_scope(
    tmp_path: Path,
) -> None:
    review = build_review(tmp_path)
    source = strict_json(review / "control/source-closure.json")
    assert source["promptIsOnlyInferenceParameterDifference"] is True
    assert source["singleAttemptPerNaturalSlot"] is True
    assert [item["taskId"] for item in source["tasks"]] == [
        "select",
        "charge_release_impact",
    ]
    assert all(item["onlyInferenceParameterDifference"] == ["prompt"] for item in source["tasks"])
    for label, task in (("ui", "select"), ("magic", "charge_release_impact")):
        public = strict_json(review / f"public/{label}/public-listener-envelope.json")
        sealed = strict_json(review / f"control/{label}/sealed-pre-review-control.json")
        assert len(public["items"]) == len(sealed["items"]) == 2
        assert {item["taskId"] for item in public["items"]} == {task}
        assert all("prompt" not in json.dumps(item) for item in public["items"])
        assert len({item["servedWavSha256"] for item in public["items"]}) == 2
        assert len({item["promptSha256"] for item in sealed["items"]}) == 2
        assert len({item["seed"] for item in sealed["items"]}) == 1
        assert any("prompt_ablation_natural" in item["slotId"] for item in sealed["items"])
        assert any("slot_round_b_medium" in item["slotId"] for item in sealed["items"])
        for item in public["items"]:
            audio = review / f"public/{label}/audio/{item['blindItemId']}.wav"
            assert sha256(audio) == item["servedWavSha256"]


def test_batch87_server_authority_accepts_exact_bound_manual_response(tmp_path: Path) -> None:
    review = build_review(tmp_path)
    server = load(SERVER, "batch87_prompt_review_server")
    authority = server.PromptAblationAuthority(review)
    for label, scope in (("ui", "ui_system_interaction"), ("magic", "game_magic_skill")):
        record = authority.scopes[label]
        context = authority.context(label)
        reviews = []
        for item in record["public"]["items"]:
            reviews.append(
                {
                    "order": item["order"],
                    "blindItemId": item["blindItemId"],
                    "servedWavSha256": item["servedWavSha256"],
                    "scopeId": scope,
                    "playbackEvidence": {
                        "firstOnsetMs": 1,
                        "atLeastOnePlayCompleted": True,
                        "observedCompletedPlayCount": 1,
                    },
                    "eventClarity": False,
                    "causalCoherence": False,
                    "themeIdentityClear": False,
                    "comfort": False,
                    "repetitionSuitable": False,
                    "productionUsable": False,
                    "domainFields": (
                        {
                            "kind": "ui",
                            "uiEventLogicClear": False,
                            "singleContinuousObject": False,
                            "endingBoundaryClear": False,
                            "repeatProtocolSuitable": False,
                        }
                        if label == "ui"
                        else {
                            "kind": "magic",
                            "phaseOrderClear": False,
                            "energyArcClear": False,
                            "skillIdentityClear": False,
                            "terminalTransitionCoherent": False,
                        }
                    ),
                    "qualityTier": "reject",
                    "decisionConfidence": "high",
                    "notes": "测试绑定，不代表人工答案。",
                }
            )
        response = {
            "contract": "timbre_model_generated_sfx_review_human_response_v3",
            "reviewId": context["expectedReviewId"],
            "reviewSessionId": context["reviewSessionId"],
            "outerPackageCanonicalSha256": context["outerPackageCanonicalSha256"],
            "publicEnvelopeCanonicalSha256": context["publicEnvelopeCanonicalSha256"],
            "sealedControlRawCommitmentSha256": context[
                "sealedControlRawCommitmentSha256"
            ],
            "reviewer": {
                "kind": "human",
                "reviewerId": "human_reviewer",
                "reviewedAtUtc": datetime.now(timezone.utc).isoformat(
                    timespec="milliseconds"
                ).replace("+00:00", "Z"),
            },
            "reviewSessionNonce": context["reviewSessionNonce"],
            "submittedVia": "local_human_review_page",
            "humanAttestation": True,
            "itemReviews": reviews,
            "pairDecisions": [],
            "humanReviewComplete": True,
            "writeOnce": True,
            "productionQualificationGranted": False,
        }
        assert authority.validate_response(label, response) == []


def test_batch87_review_page_uses_dynamic_task_count_and_manual_replay() -> None:
    text = (
        ROOT / "tools/sfx/model_generated_sfx_round_a1_manual_replay_review.html"
    ).read_text(encoding="utf-8")
    assert "const taskCount=new Set(envelope.items.map(item=>item.taskId)).size" in text
    assert "每次点击只播放一遍" in text
    assert "次数没有规定" in text


def test_batch87_conversation_observation_preserves_raw_text_without_filling_form() -> None:
    observation = strict_json(
        ACTUAL_REVIEW / "control/conversation-human-observation.json"
    )
    assert observation["source"]["rawText"] == (
        "UI选择里面都不太合适，不是合格的选择音效，声音小，质感一般，魔法音效，"
        "让我听起来和魔法毫无关系，A音效像是一个进度条一样的，B音效就是蓄力的，"
        "都是不完整流程的，只有蓄力阶段，没有释放阶段和命中阶段，"
    )
    assert observation["source"]["structuredPageResponsePresent"] is False
    assert observation["adjudication"]["humanStructuredFieldsInferred"] is False
    assert observation["adjudication"]["promptWordingAloneWasSufficientRepair"] is False
    assert observation["adjudication"]["qualificationGranted"] is False
    expected = {
        "blind_ui_01": "natural_description",
        "blind_ui_02": "structured_causal_description",
        "blind_magic_01": "natural_description",
        "blind_magic_02": "structured_causal_description",
    }
    assert {
        item["blindItemId"]: item["promptVariant"]
        for item in observation["blindOrderReveal"]
    } == expected
    bindings = observation["reviewBindings"]
    assert bindings["sourceClosureRawSha256"] == sha256(
        ACTUAL_REVIEW / "control/source-closure.json"
    )
    assert bindings["uiPublicEnvelopeRawSha256"] == sha256(
        ACTUAL_REVIEW / "public/ui/public-listener-envelope.json"
    )
    assert bindings["magicPublicEnvelopeRawSha256"] == sha256(
        ACTUAL_REVIEW / "public/magic/public-listener-envelope.json"
    )
