#!/usr/bin/env python3
"""Build the single bounded Batch 25 non-regression A/B review."""

from __future__ import annotations

import hashlib
import importlib.util
import json
import math
from pathlib import Path
from typing import Any
import wave

import numpy as np


ROOT = Path(__file__).resolve().parents[2]
RUN_A = ROOT / "outputs/sfx-batch25/non-regression-run-e"
RUN_B = ROOT / "outputs/sfx-batch25/non-regression-run-f"
PROTOCOL = ROOT / "schemas/sfx/qualification/system-interaction-non-regression-protocol.v1.json"
PREFILTER = RUN_A / "perceptual-prefilter.json"
PACKAGE_ID = "sfx-batch25-system-interaction-non-regression-v1"
PURPOSE = "single_bounded_system_interaction_non_regression_review"
PAIR_DETAILS = {
    "hover-non-regression": (
        "悬停提示",
        "鼠标经过可交互对象时的一次极轻中性反馈；短、低强度，不像确认、否定、金属弹片或随机杂音。",
    ),
    "select-non-regression": (
        "按下选择",
        "按下按钮或选中条目时的一次清晰反馈；一次动作、有接触和落位，不像否定音、乐器或鼓。",
    ),
    "progress-increment-non-regression": (
        "进度增加一格",
        "进度条增加一个可见增量时的一次反馈；包含短移动和落位，可重复但不表示完成或持续加载。",
    ),
    "workflow-step-non-regression": (
        "流程进入下一步骤",
        "向导或配置流程前进一次；一次移动、短间隔、一次落位，不是连续滚动、错乱多击或完成奖励。",
    ),
}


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


def read_samples(path: Path) -> tuple[np.ndarray, wave._wave_params]:
    with wave.open(str(path), "rb") as stream:
        params = stream.getparams()
        raw = stream.readframes(params.nframes)
    require(params.nchannels == 2 and params.sampwidth == 3 and params.framerate == 48_000, "WAV contract drift")
    octets = np.frombuffer(raw, dtype=np.uint8).reshape(-1, 3)
    values = octets[:, 0].astype(np.int32) | (octets[:, 1].astype(np.int32) << 8) | (octets[:, 2].astype(np.int32) << 16)
    values = np.where(values & 0x800000, values - 0x1000000, values).astype(np.int32)
    return values.reshape(-1, 2).astype(np.float64) / 8_388_608.0, params


def metrics(path: Path) -> dict[str, Any]:
    samples, params = read_samples(path)
    peak = float(np.max(np.abs(samples)))
    rms = float(np.sqrt(np.mean(samples * samples)))
    threshold = peak * 0.01
    active = samples[np.abs(samples) >= threshold]
    require(active.size > 0 and peak > 0.001 and math.isfinite(peak), "WAV silent or non-finite")
    active_rms = float(np.sqrt(np.mean(active * active)))
    return {
        "frames": params.nframes,
        "duration_ms": round(params.nframes * 1_000 / params.framerate, 6),
        "peak_dbfs": round(20 * math.log10(peak), 6),
        "whole_file_rms_dbfs": round(20 * math.log10(max(rms, 1e-12)), 6),
        "active_rms_dbfs": round(20 * math.log10(max(active_rms, 1e-12)), 6),
        "active_sample_count": int(active.size),
        "dc_offset_max": float(np.max(np.abs(samples.mean(axis=0)))),
        "clip_sample_count": int(np.count_nonzero(np.abs(samples) >= 0.9999999)),
    }


def load_helpers():
    path = ROOT / "tools/sfx/build_system_interaction_v2_final_review.py"
    spec = importlib.util.spec_from_file_location("batch25_review_helpers", path)
    require(spec is not None and spec.loader is not None, "cannot load review helpers")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def build(output: Path = RUN_A, run_b: Path = RUN_B) -> dict[str, Any]:
    require(not (output / "review-manifest.json").exists(), "review package already built")
    protocol = json.loads(PROTOCOL.read_text(encoding="utf-8"))
    require(protocol["generation_backend"] == "deterministic_rust_dsp", "backend drift")
    require(protocol["model_generation_allowed"] is False, "model generation must remain disabled")
    require(protocol["external_asset_allowed"] is False, "external asset must remain disabled")
    require(protocol["candidate_count_per_event"] == 1, "candidate count drift")
    require(protocol["human_review_pair_count"] == 4, "human pair count drift")
    require(protocol["allow_human_review_extension"] is False, "human extension must remain disabled")
    require(protocol["qualification_granted"] is False, "protocol cannot grant qualification")
    event_contracts = {item["event_id"]: item for item in protocol["events"]}
    require(len(event_contracts) == 4, "protocol event denominator drift")

    index_a_path = output / "rust-index.json"
    index_b_path = run_b / "rust-index.json"
    index = json.loads(index_a_path.read_text(encoding="utf-8"))
    index_b = json.loads(index_b_path.read_text(encoding="utf-8"))
    require(index == index_b, "Rust index not deterministic")
    require(index["package_id"] == PACKAGE_ID and index["purpose"] == PURPOSE, "package identity drift")
    require(index["renderer_version"] == protocol["renderer_version"], "renderer version drift")
    require(index["generation_backend"] == "deterministic_rust_dsp", "Rust backend drift")
    require(index["model_generation_used"] is False and index["external_asset_used"] is False, "Rust route boundary drift")
    require(index["pair_count"] == 4 and index["item_count"] == 8 and len(index["items"]) == 8, "Rust denominator drift")

    prefilter = json.loads(PREFILTER.read_text(encoding="utf-8"))
    require(prefilter["item_count"] == 4, "prefilter denominator drift")
    require(prefilter["structural_pass_count"] == 4, "structural prefilter failed")
    require(prefilter["audiobox_prefilter_pass_count"] == 4, "aesthetic prefilter failed")
    require(prefilter["semantic_prefilter_inconclusive"] is True, "semantic prefilter truth drift")
    require(prefilter["perceptual_quality_granted"] is False, "prefilter cannot grant quality")

    grouped: dict[str, dict[str, Any]] = {pair_id: {} for pair_id in PAIR_DETAILS}
    analysis_items = []
    audio_hashes = set()
    for item in index["items"]:
        require(item["pair_id"] in grouped and item["side"] in {"A", "B"}, "unexpected pair or side")
        require(item["side"] not in grouped[item["pair_id"]], "duplicate pair side")
        path = output / item["relative_path"]
        mirror = run_b / item["relative_path"]
        audio_sha = sha256_file(path)
        require(audio_sha == sha256_file(mirror), "review WAV not byte-stable")
        item_metrics = metrics(path)
        require(item_metrics["clip_sample_count"] == 0 and item_metrics["dc_offset_max"] <= 0.001, "WAV safety gate failed")
        contract = event_contracts[item["event_id"]]
        if item["side"] == "A":
            require(audio_sha == contract["baseline_sha256"], "baseline hash drift")
        else:
            require(item_metrics["duration_ms"] == contract["target_ms"], "candidate duration drift")
            require(abs(item_metrics["peak_dbfs"] - contract["target_peak_dbfs"]) <= 0.01, "candidate peak drift")
            require(
                contract["active_rms_min_dbfs"] <= item_metrics["active_rms_dbfs"] <= contract["active_rms_max_dbfs"],
                "candidate active loudness drift",
            )
        require(audio_sha not in audio_hashes, "review audio duplicated")
        audio_hashes.add(audio_sha)
        enriched = {**item, "audio_sha256": audio_sha, "metrics": item_metrics, "byte_stable": True, "technical_passed": True}
        grouped[item["pair_id"]][item["side"]] = enriched
        analysis_items.append(enriched)
    require(all(set(variants) == {"A", "B"} for variants in grouped.values()), "pair closure drift")

    automatic = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "protocol_sha256": sha256_file(PROTOCOL),
        "run_a_index_sha256": sha256_file(index_a_path),
        "run_b_index_sha256": sha256_file(index_b_path),
        "perceptual_prefilter_sha256": sha256_file(PREFILTER),
        "pair_count": 4,
        "item_count": 8,
        "items": analysis_items,
        "summary": {
            "technical_pass_count": 8,
            "byte_stable_count": 8,
            "baseline_binding_pass_count": 4,
            "candidate_active_loudness_pass_count": 4,
            "candidate_structural_pass_count": 4,
            "candidate_audiobox_prefilter_pass_count": 4,
            "candidate_calibrated_clap_pass_count": prefilter["calibrated_clap_pass_count"],
            "semantic_prefilter_inconclusive": True,
            "technical_gate_passed": True,
            "perceptual_quality_gate_passed": False,
            "bounded_human_review_ready_by_explicit_request": True,
        },
        "human_review_complete": False,
        "qualification_granted": False,
    }
    write_json_atomic(output / "automatic-analysis.json", automatic)

    helpers = load_helpers()
    public_pairs = []
    private_pairs = []
    cards = []
    for pair_id, (label, expectation) in PAIR_DETAILS.items():
        public_variants = {}
        private_variants = {}
        variant_cards = []
        for side in ("A", "B"):
            item = grouped[pair_id][side]
            public_variants[side] = {
                "token": f"{pair_id}-{side.lower()}",
                "label_zh": f"{label} · 方案 {side}",
                "expectation_zh": expectation,
                "audio_path": item["relative_path"],
                "audio_sha256": item["audio_sha256"],
                "technical_passed": True,
            }
            private_variants[side] = {
                "event_id": item["event_id"],
                "architecture": item["architecture"],
                "source_identity": item["source_identity"],
                "audio_sha256": item["audio_sha256"],
            }
            variant_cards.append(helpers.variant_html(pair_id, side, f"{label} · 方案 {side}", expectation, item["relative_path"]))
        public_pairs.append({"pair_id": pair_id, "label_zh": label, "variants": public_variants})
        private_pairs.append({"pair_id": pair_id, "variants": private_variants})
        cards.append(helpers.pair_html({"pair_id": pair_id, "label_zh": label}, "".join(variant_cards)))
    public = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "selection_rule": "four_frozen_baseline_vs_single_deterministic_candidate_pairs_no_extension",
        "automatic_analysis_sha256": sha256_file(output / "automatic-analysis.json"),
        "pair_count": 4,
        "item_count": 8,
        "pairs": public_pairs,
        "human_review_complete": False,
        "qualification_granted": False,
    }
    private = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "public_manifest_payload_sha256": hashlib.sha256(canonical_bytes(public)).hexdigest(),
        "pairs": private_pairs,
        "qualification_granted": False,
    }
    private["answer_key_payload_sha256"] = hashlib.sha256(canonical_bytes(private)).hexdigest()
    write_json_atomic(output / "review-manifest.json", public)
    write_json_atomic(output / "private-answer-key.json", private)
    page = helpers.REVIEW_HTML
    page = page.replace("系统交互音效 v2 最终终审（固定 8 条）", "系统交互非退化修复（固定 4 组 / 8 条）")
    page = page.replace("系统交互音效 v2 最终终审", "系统交互非退化修复")
    page = page.replace(
        "这是最后一次固定终审。此前 224 条自动矩阵已全部通过，本页不会追加版本，也不会自动授予生产资格。",
        "这是一次固定基线与确定性 Rust DSP 修复的 A/B。4 组后结束，不追加候选，不自动授予资格。",
    )
    page = page.replace(
        "请判断声音是否适合目标交互、结构是否正确、质感是否舒适。全部提交后由分析器按 8/8、单条舒适度至少 3、平均至少 3.5 判定。",
        "请比较每组是否真正改善目标语义、结构、舒适度和可用性。机器语义预筛对这些细粒度事件不具备批准权，以你的固定 4 组结果为准。",
    )
    page = page.replace("__CARDS__", "".join(cards)).replace("__MANIFEST__", json.dumps(public, ensure_ascii=False).replace("</", "<\\/"))
    (output / "review.html").write_text(page, encoding="utf-8")
    return public


def main() -> int:
    public = build()
    print(json.dumps({"status": "ready_for_single_non_regression_review", "output": str(RUN_A), "itemCount": public["item_count"], "qualificationGranted": False}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
