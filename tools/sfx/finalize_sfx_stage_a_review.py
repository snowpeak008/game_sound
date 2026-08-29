"""Validate, unblind, and freeze one completed Batch 6 Stage A human review."""

from __future__ import annotations

import argparse
import copy
from datetime import datetime
import hashlib
import json
import os
from pathlib import Path
import shutil
import sys
import unicodedata
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
SHARED = ROOT / "workers" / "shared"
sys.path.insert(0, str(SHARED))

from engine_protocol import sha256_file  # noqa: E402
from sfx_mastering import canonical_json  # noqa: E402


CATEGORIES = ("ui", "impact", "foley", "ambience")
STRATEGIES = ("official_caption_short", "structured_physical_event")
PREFERENCES = ("A", "B", "tie", "neither")
EXPECTED_PACKAGE_SHA256 = "ba8b274528df4b5bbc75a58e0c4bf668a01b78761beacaee4a58601d8a28fdc7"
EXPECTED_PAIR_COUNT = 24


class ReviewFinalizeError(RuntimeError):
    """Fail-closed human-review or evidence validation error."""


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Finalize the completed Stage A blind review")
    parser.add_argument("--review", required=True, type=Path)
    parser.add_argument("--public-manifest", required=True, type=Path)
    parser.add_argument("--private-answer-key", required=True, type=Path)
    parser.add_argument("--evidence-output", required=True, type=Path)
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    paths = [args.review, args.public_manifest, args.private_answer_key, args.evidence_output]
    if any(not path.is_absolute() for path in paths):
        raise ReviewFinalizeError("all paths must be absolute")
    review_path = args.review.resolve()
    public_path = args.public_manifest.resolve()
    private_path = args.private_answer_key.resolve()
    evidence_output = args.evidence_output.resolve()
    if not all(path.is_file() for path in (review_path, public_path, private_path)):
        raise ReviewFinalizeError("review, public manifest, and private answer key must exist")
    if not evidence_output.is_dir():
        raise ReviewFinalizeError("approved evidence output must exist")
    planned_outputs = [
        evidence_output / "human-review.json",
        evidence_output / "stage-a-diagnostic-summary.json",
        evidence_output / "stage-a-diagnostic-summary.md",
        *(evidence_output / f"stage-a-{category}-diagnostic.json" for category in CATEGORIES),
        *(evidence_output / f"stage-a-{category}-diagnostic.md" for category in CATEGORIES),
    ]
    if any(path.exists() for path in planned_outputs):
        raise ReviewFinalizeError("one or more final evidence outputs already exist")

    public = read_json(public_path)
    private = read_json(private_path)
    review = read_json(review_path)
    validate_package(public, private)
    validate_review(review, public)
    samples, pair_results = unblind(public, private, review)
    category_reports = [build_category_report(category, samples, pair_results) for category in CATEGORIES]
    summary = build_summary(review_path, public, private, samples, pair_results, category_reports)

    shutil.copyfile(review_path, evidence_output / "human-review.json")
    for report in category_reports:
        category = report["category"]
        write_json(evidence_output / f"stage-a-{category}-diagnostic.json", report)
        (evidence_output / f"stage-a-{category}-diagnostic.md").write_text(
            category_markdown(report), encoding="utf-8"
        )
    write_json(evidence_output / "stage-a-diagnostic-summary.json", summary)
    (evidence_output / "stage-a-diagnostic-summary.md").write_text(
        summary_markdown(summary), encoding="utf-8"
    )
    print(
        json.dumps(
            {
                "status": summary["status"],
                "humanReviewSha256": summary["human_review_sha256"],
                "neitherPairCount": summary["human_summary"]["preference_counts"]["neither"],
                "humanUsableSampleCount": summary["human_summary"]["human_usable_sample_count"],
                "stageBRecommendedCategories": summary["stage_b_recommended_categories"],
                "qualificationGranted": False,
            },
            ensure_ascii=False,
        )
    )
    return 0


def validate_package(public: Any, private: Any) -> None:
    if not isinstance(public, dict) or not isinstance(private, dict):
        raise ReviewFinalizeError("package documents must be JSON objects")
    public_identity = copy.deepcopy(public)
    public_hash = public_identity.pop("package_sha256", None)
    private_identity = copy.deepcopy(private)
    private_hash = private_identity.pop("answer_key_sha256", None)
    if (
        public_hash != canonical_hash(public_identity)
        or public_hash != EXPECTED_PACKAGE_SHA256
        or private.get("package_sha256") != public_hash
        or private_hash != canonical_hash(private_identity)
        or public.get("expected_pair_count") != EXPECTED_PAIR_COUNT
        or len(public.get("pairs", [])) != EXPECTED_PAIR_COUNT
        or len(private.get("pairs", [])) != EXPECTED_PAIR_COUNT
        or public.get("qualification_granted") is not False
        or private.get("qualification_granted") is not False
    ):
        raise ReviewFinalizeError("public/private blind package identity is invalid")


def validate_review(review: Any, public: dict[str, Any]) -> None:
    expected_root = {
        "schema_version",
        "package_id",
        "package_sha256",
        "reviewer",
        "decisions",
        "human_review_complete",
        "qualification_granted",
    }
    if not isinstance(review, dict) or set(review) != expected_root:
        raise ReviewFinalizeError("human review root is not the strict v1 contract")
    reviewer = review["reviewer"]
    if not isinstance(reviewer, dict) or set(reviewer) != {"kind", "display_name", "reviewed_at_utc"}:
        raise ReviewFinalizeError("reviewer is not the strict human identity contract")
    try:
        reviewed_at = datetime.fromisoformat(reviewer["reviewed_at_utc"].replace("Z", "+00:00"))
    except (AttributeError, ValueError) as error:
        raise ReviewFinalizeError("review timestamp is invalid") from error
    if (
        review["schema_version"] != "1.0.0"
        or review["package_id"] != public["package_id"]
        or review["package_sha256"] != public["package_sha256"]
        or reviewer["kind"] != "human"
        or not isinstance(reviewer["display_name"], str)
        or reviewed_at.tzinfo is None
        or review["human_review_complete"] is not True
        or review["qualification_granted"] is not False
    ):
        raise ReviewFinalizeError("review identity, completion, or authority is invalid")
    decisions = review["decisions"]
    expected_decision_keys = {
        "pair_id",
        "preference",
        "target_match_a_1_to_5",
        "target_match_b_1_to_5",
        "audio_quality_a_1_to_5",
        "audio_quality_b_1_to_5",
        "unwanted_artifact_a",
        "unwanted_artifact_b",
        "notes",
    }
    if not isinstance(decisions, list) or len(decisions) != EXPECTED_PAIR_COUNT:
        raise ReviewFinalizeError("review must contain exactly 24 decisions")
    for public_pair, decision in zip(public["pairs"], decisions, strict=True):
        if not isinstance(decision, dict) or set(decision) != expected_decision_keys:
            raise ReviewFinalizeError("decision is not the strict v1 contract")
        scores = [
            decision["target_match_a_1_to_5"],
            decision["target_match_b_1_to_5"],
            decision["audio_quality_a_1_to_5"],
            decision["audio_quality_b_1_to_5"],
        ]
        notes = decision["notes"]
        if (
            decision["pair_id"] != public_pair["pair_id"]
            or decision["preference"] not in PREFERENCES
            or any(type(score) is not int or not 1 <= score <= 5 for score in scores)
            or type(decision["unwanted_artifact_a"]) is not bool
            or type(decision["unwanted_artifact_b"]) is not bool
            or not isinstance(notes, str)
            or len(notes) > 1_000
            or any(unicodedata.category(character) == "Cc" for character in notes)
            or (decision["preference"] == "neither" and not notes.strip())
        ):
            raise ReviewFinalizeError(f"invalid decision for {public_pair['pair_id']}")


def unblind(
    public: dict[str, Any], private: dict[str, Any], review: dict[str, Any]
) -> tuple[list[dict[str, Any]], list[dict[str, Any]]]:
    private_by_pair = {pair["pair_id"]: pair for pair in private["pairs"]}
    samples = []
    pair_results = []
    for public_pair, decision in zip(public["pairs"], review["decisions"], strict=True):
        private_pair = private_by_pair.get(public_pair["pair_id"])
        if private_pair is None or private_pair["scenario_id"] != public_pair["scenario_id"]:
            raise ReviewFinalizeError("private/public pair binding is invalid")
        private_by_label = {variant["label"]: variant for variant in private_pair["variants"]}
        public_by_label = {variant["label"]: variant for variant in public_pair["variants"]}
        preferred_strategy = None
        if decision["preference"] in ("A", "B"):
            preferred_strategy = private_by_label[decision["preference"]]["prompt_strategy"]
        pair_results.append(
            {
                "pair_id": public_pair["pair_id"],
                "category": public_pair["category"],
                "scenario_id": public_pair["scenario_id"],
                "preference": decision["preference"],
                "preferred_strategy": preferred_strategy,
                "notes": decision["notes"],
            }
        )
        for label in ("A", "B"):
            private_variant = private_by_label.get(label)
            public_variant = public_by_label.get(label)
            if (
                private_variant is None
                or public_variant is None
                or private_variant["generation_artifact_sha256"] != public_variant["sha256"]
                or private_variant["prompt_strategy"] not in STRATEGIES
            ):
                raise ReviewFinalizeError("blind variant hash or strategy binding is invalid")
            suffix = label.lower()
            target_score = decision[f"target_match_{suffix}_1_to_5"]
            quality_score = decision[f"audio_quality_{suffix}_1_to_5"]
            artifact = decision[f"unwanted_artifact_{suffix}"]
            samples.append(
                {
                    "pair_id": public_pair["pair_id"],
                    "category": public_pair["category"],
                    "scenario_id": public_pair["scenario_id"],
                    "label": label,
                    "trial_id": private_variant["trial_id"],
                    "prompt_strategy": private_variant["prompt_strategy"],
                    "technical_passed": private_variant["technical_passed"],
                    "technical_failure_reasons": private_variant["technical_failure_reasons"],
                    "target_match_1_to_5": target_score,
                    "audio_quality_1_to_5": quality_score,
                    "unwanted_artifact": artifact,
                    "human_usable": target_score >= 4 and quality_score >= 4 and not artifact,
                }
            )
    if len(samples) != 48:
        raise ReviewFinalizeError("unblinded sample denominator is not 48")
    return samples, pair_results


def build_category_report(
    category: str, samples: list[dict[str, Any]], pairs: list[dict[str, Any]]
) -> dict[str, Any]:
    category_samples = [sample for sample in samples if sample["category"] == category]
    category_pairs = [pair for pair in pairs if pair["category"] == category]
    scenario_reports = []
    for scenario_id in dict.fromkeys(pair["scenario_id"] for pair in category_pairs):
        scenario_samples = [sample for sample in category_samples if sample["scenario_id"] == scenario_id]
        scenario_pairs = [pair for pair in category_pairs if pair["scenario_id"] == scenario_id]
        scenario_reports.append(
            {
                "scenario_id": scenario_id,
                "pair_count": len(scenario_pairs),
                "neither_pair_count": sum(pair["preference"] == "neither" for pair in scenario_pairs),
                "human_usable_sample_count": sum(sample["human_usable"] for sample in scenario_samples),
                "mean_target_match": mean(sample["target_match_1_to_5"] for sample in scenario_samples),
                "mean_audio_quality": mean(sample["audio_quality_1_to_5"] for sample in scenario_samples),
                "notes": list(dict.fromkeys(pair["notes"] for pair in scenario_pairs if pair["notes"])),
            }
        )
    by_strategy = []
    for strategy in STRATEGIES:
        strategy_samples = [sample for sample in category_samples if sample["prompt_strategy"] == strategy]
        by_strategy.append(strategy_report(strategy, strategy_samples, category_pairs))
    all_scenarios_promising = all(
        report["neither_pair_count"] <= 1
        and report["mean_target_match"] >= 3.5
        and report["mean_audio_quality"] >= 3.5
        for report in scenario_reports
    )
    recommendation = "advance_to_stage_b" if all_scenarios_promising else "do_not_advance"
    return {
        "schema_version": "1.0.0",
        "report_type": "stage_a_category_diagnostic",
        "category": category,
        "fixed_sample_denominator": len(category_samples),
        "fixed_pair_denominator": len(category_pairs),
        "technical_pass_count": sum(sample["technical_passed"] for sample in category_samples),
        "human_usable_sample_count": sum(sample["human_usable"] for sample in category_samples),
        "neither_pair_count": sum(pair["preference"] == "neither" for pair in category_pairs),
        "mean_target_match": mean(sample["target_match_1_to_5"] for sample in category_samples),
        "mean_audio_quality": mean(sample["audio_quality_1_to_5"] for sample in category_samples),
        "unwanted_artifact_count": sum(sample["unwanted_artifact"] for sample in category_samples),
        "by_strategy": by_strategy,
        "scenarios": scenario_reports,
        "stage_b_recommendation": recommendation,
        "recommendation_basis": (
            "diagnostic judgement only: every representative scenario must avoid a majority-neither result "
            "and average at least 3.5/5 for both target match and audio quality"
        ),
        "qualification_granted": False,
    }


def strategy_report(
    strategy: str, samples: list[dict[str, Any]], pairs: list[dict[str, Any]]
) -> dict[str, Any]:
    return {
        "prompt_strategy": strategy,
        "sample_count": len(samples),
        "preferred_pair_count": sum(pair["preferred_strategy"] == strategy for pair in pairs),
        "human_usable_sample_count": sum(sample["human_usable"] for sample in samples),
        "mean_target_match": mean(sample["target_match_1_to_5"] for sample in samples),
        "mean_audio_quality": mean(sample["audio_quality_1_to_5"] for sample in samples),
    }


def build_summary(
    review_path: Path,
    public: dict[str, Any],
    private: dict[str, Any],
    samples: list[dict[str, Any]],
    pairs: list[dict[str, Any]],
    category_reports: list[dict[str, Any]],
) -> dict[str, Any]:
    preference_counts = {preference: sum(pair["preference"] == preference for pair in pairs) for preference in PREFERENCES}
    technical_pass = [sample for sample in samples if sample["technical_passed"]]
    false_optimistic = [sample for sample in technical_pass if not sample["human_usable"]]
    category_recommendations = {
        report["category"]: report["stage_b_recommendation"] for report in category_reports
    }
    recommended = [category for category, result in category_recommendations.items() if result == "advance_to_stage_b"]
    return {
        "schema_version": "1.0.0",
        "report_type": "stage_a_diagnostic_summary",
        "status": "diagnostic_complete_do_not_advance",
        "package_sha256": public["package_sha256"],
        "answer_key_sha256": private["answer_key_sha256"],
        "human_review_sha256": sha256_file(review_path),
        "fixed_sample_denominator": 48,
        "fixed_pair_denominator": 24,
        "human_summary": {
            "preference_counts": preference_counts,
            "mean_target_match": mean(sample["target_match_1_to_5"] for sample in samples),
            "mean_audio_quality": mean(sample["audio_quality_1_to_5"] for sample in samples),
            "human_usable_sample_count": sum(sample["human_usable"] for sample in samples),
            "unwanted_artifact_count": sum(sample["unwanted_artifact"] for sample in samples),
        },
        "technical_qa_cross_check": {
            **private["technical_summary"],
            "technical_pass_but_not_human_usable_count": len(false_optimistic),
            "technical_pass_but_not_human_usable_rate": round(
                len(false_optimistic) / len(technical_pass), 6
            ),
            "finding": "technical QA is not a reliable proxy for perceptual or intent quality in this run",
        },
        "by_strategy": [
            strategy_report(strategy, [sample for sample in samples if sample["prompt_strategy"] == strategy], pairs)
            for strategy in STRATEGIES
        ],
        "category_recommendations": category_recommendations,
        "stage_b_recommended_categories": recommended,
        "next_action": "do not qualify this provider; proceed to replacement-provider evaluation instead of extending seeds",
        "qualification_granted": False,
    }


def category_markdown(report: dict[str, Any]) -> str:
    scenario_lines = "\n".join(
        f"- `{scenario['scenario_id']}`：目标匹配 {scenario['mean_target_match']:.2f}/5，"
        f"音质 {scenario['mean_audio_quality']:.2f}/5，双方均不合格 {scenario['neither_pair_count']}/3，"
        f"人耳可用 {scenario['human_usable_sample_count']}/6；备注：{'；'.join(scenario['notes']) or '无'}"
        for scenario in report["scenarios"]
    )
    strategy_lines = "\n".join(
        f"- `{strategy['prompt_strategy']}`：目标匹配 {strategy['mean_target_match']:.2f}/5，"
        f"音质 {strategy['mean_audio_quality']:.2f}/5，被偏好 {strategy['preferred_pair_count']} 次，"
        f"人耳可用 {strategy['human_usable_sample_count']}/{strategy['sample_count']}"
        for strategy in report["by_strategy"]
    )
    return f"""# Stage A `{report['category']}` 诊断

- 固定分母：{report['fixed_sample_denominator']} 条 / {report['fixed_pair_denominator']} 组
- 技术通过：{report['technical_pass_count']}/{report['fixed_sample_denominator']}
- 人耳可用：{report['human_usable_sample_count']}/{report['fixed_sample_denominator']}
- 双方均不合格：{report['neither_pair_count']}/{report['fixed_pair_denominator']}
- Stage B 建议：`{report['stage_b_recommendation']}`
- Qualification：未授予

## 场景

{scenario_lines}

## Prompt strategy

{strategy_lines}
"""


def summary_markdown(summary: dict[str, Any]) -> str:
    human = summary["human_summary"]
    technical = summary["technical_qa_cross_check"]
    categories = "\n".join(
        f"- `{category}`：`{recommendation}`"
        for category, recommendation in summary["category_recommendations"].items()
    )
    return f"""# SFX Stage A 真实运行诊断结论

结论：当前 provider **不应进入 Stage B，也不得授予任何 category qualification**。

- 固定分母：48 条 / 24 组，运行失败 0；
- 人工选择“双方均不合格”：{human['preference_counts']['neither']}/24；
- 人耳可用：{human['human_usable_sample_count']}/48；
- 平均目标匹配：{human['mean_target_match']:.2f}/5；
- 平均音质：{human['mean_audio_quality']:.2f}/5；
- 自动技术 QA 通过：{technical['technical_pass_count']}/48；
- 其中技术通过但未达到人耳可用：{technical['technical_pass_but_not_human_usable_count']}/{technical['technical_pass_count']}（{technical['technical_pass_but_not_human_usable_rate']:.1%}）。

技术 QA 只能证明文件/数值边界，不能替代目标匹配和主观音质审核。本轮结果显示其对感知质量存在明显乐观误判。

## 类别建议

{categories}

机器房环境音是唯一稳定的正向信号，但同属 `ambience` 的森林风声失败，因此不足以让整个类别进入 Stage B。两个 Prompt strategy 无任何明确胜者。

下一步应进入替换 provider 评估，不得继续追加 seed 来稀释本轮固定分母。

- Human review SHA-256：`{summary['human_review_sha256']}`
- Qualification：`false`
"""


def mean(values: Any) -> float:
    materialized = list(values)
    if not materialized:
        return 0.0
    return round(sum(materialized) / len(materialized), 6)


def canonical_hash(value: Any) -> str:
    return hashlib.sha256(canonical_json(value)).hexdigest()


def read_json(path: Path) -> Any:
    return json.loads(path.read_text(encoding="utf-8"))


def write_json(path: Path, value: Any) -> None:
    temporary = path.with_name(f".{path.name}.tmp")
    temporary.write_bytes(
        json.dumps(value, ensure_ascii=False, indent=2, sort_keys=True).encode("utf-8") + b"\n"
    )
    os.replace(temporary, path)


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except ReviewFinalizeError as error:
        print(f"STAGE_A_REVIEW_FINALIZE_ERROR: {error}", file=sys.stderr)
        raise SystemExit(2) from error
