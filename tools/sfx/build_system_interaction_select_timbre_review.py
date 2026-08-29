#!/usr/bin/env python3
"""Build the single-pair Batch 26 select timbre review."""

from __future__ import annotations

import hashlib
import importlib.util
import json
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
RUN_A = ROOT / "outputs/sfx-batch26/select-timbre-run-a"
RUN_B = ROOT / "outputs/sfx-batch26/select-timbre-run-b"
PROTOCOL = ROOT / "schemas/sfx/qualification/system-interaction-select-timbre-repair.v1.json"
PREFILTER = RUN_A / "perceptual-comparison.json"
PACKAGE_ID = "sfx-batch26-select-timbre-family-repair-v1"
PURPOSE = "single_bounded_select_timbre_non_regression_review"


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def canonical_bytes(value: Any) -> bytes:
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")


def write_json_atomic(path: Path, value: Any) -> None:
    temporary = path.with_suffix(path.suffix + ".tmp")
    temporary.write_bytes(json.dumps(value, ensure_ascii=False, indent=2).encode("utf-8") + b"\n")
    temporary.replace(path)


def load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    require(spec is not None and spec.loader is not None, f"cannot load {name}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def build(output: Path = RUN_A, run_b: Path = RUN_B) -> dict[str, Any]:
    require(not (output / "review-manifest.json").exists(), "review package already built")
    protocol = json.loads(PROTOCOL.read_text(encoding="utf-8"))
    require(protocol["generation_backend"] == "deterministic_rust_dsp", "backend drift")
    require(protocol["model_generation_allowed"] is False and protocol["external_asset_allowed"] is False, "route boundary drift")
    require(protocol["candidate_count"] == 1 and protocol["human_review_pair_count"] == 1, "denominator drift")
    require(protocol["allow_extension"] is False and protocol["qualification_granted"] is False, "authority drift")
    frozen = protocol["frozen_unmodified_anchor_sha256"]
    frozen_paths = {
        "hover": ROOT / "outputs/sfx-batch25/non-regression-run-e/02-hover-B.wav",
        "progress_increment": ROOT / "outputs/sfx-batch25/non-regression-run-e/06-progress_increment-B.wav",
        "workflow_step_advanced": ROOT / "outputs/sfx-batch25/non-regression-run-e/08-workflow_step_advanced-B.wav",
    }
    require(all(sha256_file(frozen_paths[event]) == expected for event, expected in frozen.items()), "accepted anchor drift")

    index_a_path = output / "rust-index.json"
    index_b_path = run_b / "rust-index.json"
    index = json.loads(index_a_path.read_text(encoding="utf-8"))
    require(index == json.loads(index_b_path.read_text(encoding="utf-8")), "Rust index not deterministic")
    require(index["package_id"] == PACKAGE_ID and index["purpose"] == PURPOSE, "identity drift")
    require(index["renderer_version"] == protocol["renderer_version"], "renderer drift")
    require(index["pair_count"] == 1 and index["item_count"] == 2 and len(index["items"]) == 2, "Rust denominator drift")
    require(index["model_generation_used"] is False and index["external_asset_used"] is False, "Rust route drift")

    helpers = load_module("batch26_metrics", ROOT / "tools/sfx/build_system_interaction_non_regression_review.py")
    grouped = {}
    analysis_items = []
    for item in index["items"]:
        require(item["side"] in {"A", "B"} and item["side"] not in grouped, "side drift")
        path = output / item["relative_path"]
        mirror = run_b / item["relative_path"]
        audio_sha = sha256_file(path)
        require(audio_sha == sha256_file(mirror), "audio not byte-stable")
        item_metrics = helpers.metrics(path)
        require(item_metrics["clip_sample_count"] == 0 and item_metrics["dc_offset_max"] <= 0.001, "audio safety failed")
        if item["side"] == "A":
            require(audio_sha == protocol["baseline_sha256"], "select baseline drift")
        else:
            require(item_metrics["duration_ms"] == protocol["target_ms"], "candidate duration drift")
            require(abs(item_metrics["peak_dbfs"] - protocol["target_peak_dbfs"]) <= 0.01, "candidate peak drift")
            require(protocol["active_rms_min_dbfs"] <= item_metrics["active_rms_dbfs"] <= protocol["active_rms_max_dbfs"], "candidate active loudness drift")
        grouped[item["side"]] = {**item, "audio_sha256": audio_sha, "metrics": item_metrics, "byte_stable": True, "technical_passed": True}
        analysis_items.append(grouped[item["side"]])
    require(set(grouped) == {"A", "B"}, "pair closure drift")

    prefilter = json.loads(PREFILTER.read_text(encoding="utf-8"))
    require(prefilter["item_count"] == 2 and prefilter["summary"]["internal_prefilter_passed"] is True, "internal prefilter failed")
    require(prefilter["perceptual_quality_granted"] is False and prefilter["qualification_granted"] is False, "prefilter authority drift")
    automatic = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "protocol_sha256": sha256_file(PROTOCOL),
        "run_a_index_sha256": sha256_file(index_a_path),
        "run_b_index_sha256": sha256_file(index_b_path),
        "perceptual_comparison_sha256": sha256_file(PREFILTER),
        "pair_count": 1,
        "item_count": 2,
        "items": analysis_items,
        "summary": {
            "technical_pass_count": 2,
            "byte_stable_count": 2,
            "baseline_binding_pass_count": 1,
            "accepted_anchor_binding_pass_count": 3,
            "candidate_active_loudness_pass_count": 1,
            "candidate_structural_pass_count": 1,
            "candidate_clap_margin_improved": True,
            "candidate_audiobox_pq_not_lower": True,
            "candidate_audiobox_cu_drop_within_tolerance": True,
            "internal_prefilter_passed": True,
            "perceptual_quality_gate_passed": False,
            "single_human_review_ready": True,
        },
        "human_review_complete": False,
        "qualification_granted": False,
    }
    write_json_atomic(output / "automatic-analysis.json", automatic)

    review_helpers = load_module("batch26_review_helpers", ROOT / "tools/sfx/build_system_interaction_v2_final_review.py")
    label = "按下选择音色修复"
    expectation = "一次清晰、柔和、有质感的按钮按压或条目选择；语义不变，只判断 B 是否比 A 更舒适、更精致，不能像否定音、乐器、鼓或双击。"
    public_variants = {}
    private_variants = {}
    variant_cards = []
    for side in ("A", "B"):
        item = grouped[side]
        public_variants[side] = {
            "token": f"select-timbre-repair-{side.lower()}",
            "label_zh": f"{label} · 方案 {side}",
            "expectation_zh": expectation,
            "audio_path": item["relative_path"],
            "audio_sha256": item["audio_sha256"],
            "technical_passed": True,
        }
        private_variants[side] = {
            "event_id": "select",
            "architecture": item["architecture"],
            "source_identity": item["source_identity"],
            "audio_sha256": item["audio_sha256"],
        }
        variant_cards.append(review_helpers.variant_html("select-timbre-repair", side, f"{label} · 方案 {side}", expectation, item["relative_path"]))
    public = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "selection_rule": "single_frozen_select_baseline_vs_family_matched_candidate_no_extension",
        "automatic_analysis_sha256": sha256_file(output / "automatic-analysis.json"),
        "pair_count": 1,
        "item_count": 2,
        "pairs": [{"pair_id": "select-timbre-repair", "label_zh": label, "variants": public_variants}],
        "human_review_complete": False,
        "qualification_granted": False,
    }
    private = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "public_manifest_payload_sha256": hashlib.sha256(canonical_bytes(public)).hexdigest(),
        "pairs": [{"pair_id": "select-timbre-repair", "variants": private_variants}],
        "qualification_granted": False,
    }
    private["answer_key_payload_sha256"] = hashlib.sha256(canonical_bytes(private)).hexdigest()
    write_json_atomic(output / "review-manifest.json", public)
    write_json_atomic(output / "private-answer-key.json", private)
    card = review_helpers.pair_html({"pair_id": "select-timbre-repair", "label_zh": label}, "".join(variant_cards))
    page = review_helpers.REVIEW_HTML
    page = page.replace("系统交互音效 v2 最终终审（固定 8 条）", "select 音色家族局部修复（固定 1 组 / 2 条）")
    page = page.replace("系统交互音效 v2 最终终审", "select 音色家族局部修复")
    page = page.replace("这是最后一次固定终审。此前 224 条自动矩阵已全部通过，本页不会追加版本，也不会自动授予生产资格。", "只复验 select 音色，不复验或修改另外三个已合格事件。本页只有 1 组，提交后结束。")
    page = page.replace("请判断声音是否适合目标交互、结构是否正确、质感是否舒适。全部提交后由分析器按 8/8、单条舒适度至少 3、平均至少 3.5 判定。", "A 是语义合格但舒适度 2 的固定基线；请判断 B 是否保持同一选择语义，并把音色舒适度明确提升到至少 3。")
    page = page.replace("__CARDS__", card).replace("__MANIFEST__", json.dumps(public, ensure_ascii=False).replace("</", "<\\/"))
    (output / "review.html").write_text(page, encoding="utf-8")
    return public


def main() -> int:
    public = build()
    print(json.dumps({"status": "ready_for_single_select_timbre_review", "output": str(RUN_A), "itemCount": public["item_count"], "qualificationGranted": False}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
