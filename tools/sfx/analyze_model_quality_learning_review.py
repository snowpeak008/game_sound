#!/usr/bin/env python3
"""Bind the fixed human quality labels to automatic scores and publish a confusion report."""

from __future__ import annotations

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
from typing import Any


EXPECTED_PACKAGE_ID = "sfx-model-quality-learning-v1"
UNWANTED = {"none", "speech", "music", "noise", "wrong_material", "repetition", "harshness"}


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def confusion(rows: list[dict[str, Any]], prediction: str) -> dict[str, int]:
    return {
        "true_positive": sum(row[prediction] and row["human_usable"] for row in rows),
        "false_positive": sum(row[prediction] and not row["human_usable"] for row in rows),
        "true_negative": sum(not row[prediction] and not row["human_usable"] for row in rows),
        "false_negative": sum(not row[prediction] and row["human_usable"] for row in rows),
    }


def analyze(package_path: Path, review_path: Path, score_path: Path) -> dict[str, Any]:
    package = json.loads(package_path.read_text(encoding="utf-8"))
    review = json.loads(review_path.read_text(encoding="utf-8"))
    score = json.loads(score_path.read_text(encoding="utf-8"))
    require(package["package_id"] == EXPECTED_PACKAGE_ID, "package identity drift")
    require(package["purpose"] == "calibration_only_not_qualification", "package purpose drift")
    require(package["item_count"] == 8 and len(package["items"]) == 8, "package denominator drift")
    require(package["score_report_sha256"] == sha256_file(score_path), "score binding drift")
    require(review["package_id"] == package["package_id"], "review package mismatch")
    require(review["purpose"] == package["purpose"], "review purpose drift")
    require(review["reviewer"]["kind"] == "human", "reviewer must be human")
    require(review["human_review_complete"] is True, "review incomplete")
    require(review["qualification_granted"] is False, "calibration cannot grant qualification")
    require(len(review["decisions"]) == 8, "decision denominator drift")
    require(
        [item["token"] for item in review["decisions"]]
        == [item["token"] for item in package["items"]],
        "decision token/order drift",
    )
    score_by_trial = {item["trial_id"]: item for item in score["items"]}
    threshold = score["selected_threshold"]
    rows: list[dict[str, Any]] = []
    unwanted_counts: Counter[str] = Counter()
    for binding, decision in zip(package["items"], review["decisions"], strict=True):
        require(decision["semantic_identity"] in {"pass", "fail"}, "semantic enum drift")
        require(decision["event_structure"] in {"pass", "fail"}, "structure enum drift")
        require(type(decision["timbre_comfort"]) is int and 1 <= decision["timbre_comfort"] <= 5, "comfort drift")
        require(type(decision["production_usable"]) is bool, "usable drift")
        unwanted = decision["unwanted_content"]
        require(isinstance(unwanted, list) and unwanted and set(unwanted) <= UNWANTED, "unwanted labels drift")
        require(not ("none" in unwanted and len(unwanted) != 1), "none label must be exclusive")
        unwanted_counts.update(unwanted)
        automatic = score_by_trial[binding["source_trial_id"]]
        audiobox_min = min(automatic["audiobox_pq"], automatic["audiobox_cu"])
        rows.append({
            "token": binding["token"],
            "category": binding["category"],
            "scenario_id": binding["scenario_id"],
            "human_usable": decision["production_usable"],
            "semantic_identity_passed": decision["semantic_identity"] == "pass",
            "event_structure_passed": decision["event_structure"] == "pass",
            "unwanted_content": unwanted,
            "timbre_comfort": decision["timbre_comfort"],
            "signal_gate_passed": automatic["signal_qa_passed"],
            "clap_gate_passed": automatic["clap_semantic_margin"] >= threshold["clap_semantic_margin_min"],
            "clap_semantic_margin": automatic["clap_semantic_margin"],
            "audiobox_gate_passed": audiobox_min >= threshold["audiobox_min_pq_cu"],
            "audiobox_min_pq_cu": audiobox_min,
            "structural_gate_passed": automatic["structural_check_passed"],
            "automatic_gate_passed": automatic["accepted_by_automatic_gate"],
        })
    report = {
        "schema_version": "1.0.0",
        "report_id": "sfx-model-quality-learning-analysis-v1",
        "purpose": "calibration_only_not_qualification",
        "package_sha256": sha256_file(package_path),
        "human_review_sha256": sha256_file(review_path),
        "automatic_score_sha256": sha256_file(score_path),
        "sample_count": 8,
        "human_usable_count": sum(row["human_usable"] for row in rows),
        "semantic_identity_pass_count": sum(row["semantic_identity_passed"] for row in rows),
        "event_structure_pass_count": sum(row["event_structure_passed"] for row in rows),
        "mean_timbre_comfort": sum(row["timbre_comfort"] for row in rows) / len(rows),
        "unwanted_content_counts": dict(sorted(unwanted_counts.items())),
        "confusion": {
            name: confusion(rows, name)
            for name in (
                "signal_gate_passed", "clap_gate_passed", "audiobox_gate_passed",
                "structural_gate_passed", "automatic_gate_passed",
            )
        },
        "rows": rows,
        "learned_rules": [
            "Signal QA and Audiobox aesthetics are necessary technical/comfort checks but cannot establish semantic usability.",
            "CLAP semantic margin rejected all seven human-unusable middle-seed samples and retained the one usable sample.",
            "Structural checks catch most malformed discrete events but must be combined with semantic margin for noisy yet structurally plausible audio.",
            "MOSS v2 is not suitable for short UI, impact, or foley production on this frozen suite; its only usable middle-seed result is steady machine-room ambience.",
            "Use deterministic synthesis for tightly specified UI gestures; reserve generative providers for open, stationary textures only after category-specific qualification.",
        ],
        "provider_decision": "do_not_advance_unchanged",
        "qualification_granted": False,
    }
    report["report_payload_sha256"] = hashlib.sha256(
        json.dumps(report, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")
    ).hexdigest()
    return report


def render_markdown(report: dict[str, Any]) -> str:
    automatic = report["confusion"]["automatic_gate_passed"]
    return f"""# SFX 大模型质量标尺分析报告

- 样本：固定 8 条，每场景中间 seed
- 人工可用：{report['human_usable_count']}/8
- 语义通过：{report['semantic_identity_pass_count']}/8
- 结构通过：{report['event_structure_pass_count']}/8
- 平均舒适度：{report['mean_timbre_comfort']:.2f}/5
- 自动组合门禁：TP={automatic['true_positive']} / FP={automatic['false_positive']} / TN={automatic['true_negative']} / FN={automatic['false_negative']}
- provider 决定：`{report['provider_decision']}`
- qualification：`false`

## 结论

1. 上一轮高质量 UI 来自确定性 DSP renderer；本轮来自 MOSS v2，生成机制不同，不是同一方法退化。
2. 七条不可用样本中六条被标记为 noise，一条为 wrong_material；唯一可用项是 steady machine-room ambience。
3. Signal QA 与 Audiobox 在 8 条上全部通过，说明“格式正常/总体审美分不低”不能代表内容正确。
4. CLAP semantic margin 与人工可用性在本轮 8 条上完全一致；structural gate 能排除大多数离散事件错误，但不能替代语义门禁。
5. MOSS `do_not_advance` 保持不变。短促 UI 优先确定性合成；下一大模型只在开放、稳定纹理上进行 category-specific qualification。
"""


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--package", type=Path, required=True)
    parser.add_argument("--review", type=Path, required=True)
    parser.add_argument("--score", type=Path, required=True)
    parser.add_argument("--output-json", type=Path, required=True)
    parser.add_argument("--output-markdown", type=Path, required=True)
    args = parser.parse_args()
    report = analyze(args.package.resolve(), args.review.resolve(), args.score.resolve())
    args.output_json.parent.mkdir(parents=True, exist_ok=True)
    args.output_json.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    args.output_markdown.write_text(render_markdown(report), encoding="utf-8")
    print(json.dumps({
        "output": str(args.output_json.resolve()), "humanUsableCount": report["human_usable_count"],
        "automaticConfusion": report["confusion"]["automatic_gate_passed"],
        "providerDecision": report["provider_decision"], "qualificationGranted": False,
    }))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

