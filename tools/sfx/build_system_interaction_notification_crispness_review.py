#!/usr/bin/env python3
"""Verify and build the single-pair Batch 29 notification crispness review."""

from __future__ import annotations

import hashlib
import importlib.util
import json
import math
from pathlib import Path
from typing import Any

import numpy as np


ROOT = Path(__file__).resolve().parents[2]
RUN_A = ROOT / "outputs/sfx-batch29/notification-run-a"
RUN_B = ROOT / "outputs/sfx-batch29/notification-run-b"
PROTOCOL = ROOT / "schemas/sfx/qualification/system-interaction-notification-crispness-repair.v1.json"
PACKAGE_ID = "sfx-batch29-notification-crispness-repair-v1"
PURPOSE = "single_bounded_notification_crispness_review"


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
    temporary.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    temporary.replace(path)


def load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    require(spec is not None and spec.loader is not None, f"cannot load {name}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def perceptual_timing(samples: np.ndarray) -> dict[str, float | int]:
    mono = samples.mean(axis=1)
    absolute = np.max(np.abs(samples), axis=1)
    threshold = float(absolute.max()) * 0.01
    active_indices = np.flatnonzero(absolute >= threshold)
    require(active_indices.size > 0, "audio has no active samples")
    onset_ms = float(active_indices[0]) / 48.0
    split_gaps = np.diff(active_indices)
    onset_count = 1 + int(np.count_nonzero(split_gaps >= 40 * 48))
    energy = mono * mono
    cumulative = np.cumsum(energy)
    require(float(cumulative[-1]) > 0.0, "audio energy is empty")
    energy_95_ms = float(np.searchsorted(cumulative, float(cumulative[-1]) * 0.95)) / 48.0
    magnitude = np.abs(np.fft.rfft(mono * np.hanning(len(mono))))
    frequencies = np.fft.rfftfreq(len(mono), 1.0 / 48_000.0)
    spectral_centroid_hz = float(np.sum(magnitude * frequencies) / np.sum(magnitude))
    return {
        "onset_ms": round(onset_ms, 6),
        "energy_95_ms": round(energy_95_ms, 6),
        "spectral_centroid_hz": round(spectral_centroid_hz, 6),
        "onset_count": onset_count,
    }


def analyze(output: Path = RUN_A, run_b: Path = RUN_B) -> dict[str, Any]:
    protocol = json.loads(PROTOCOL.read_text(encoding="utf-8"))
    require(protocol["generation_backend"] == "deterministic_rust_dsp", "backend drift")
    require(protocol["model_generation_allowed"] is False and protocol["external_asset_allowed"] is False, "generation boundary drift")
    require(protocol["candidate_count"] == 1 and protocol["human_review_pair_count"] == 1, "denominator drift")
    require(protocol["allow_extension"] is False and protocol["qualification_granted"] is False, "authority drift")
    index_path = output / "rust-index.json"
    run_b_index_path = run_b / "rust-index.json"
    index = json.loads(index_path.read_text(encoding="utf-8"))
    require(index == json.loads(run_b_index_path.read_text(encoding="utf-8")), "Rust index is not deterministic")
    require(index["package_id"] == PACKAGE_ID and index["purpose"] == PURPOSE, "identity drift")
    require(index["renderer_version"] == protocol["renderer_version"], "renderer drift")
    require(index["pair_count"] == 1 and index["item_count"] == 2 and len(index["items"]) == 2, "item closure drift")
    require(index["model_generation_used"] is False and index["external_asset_used"] is False, "Rust route drift")

    helpers = load_module("batch29_metrics", ROOT / "tools/sfx/build_system_interaction_non_regression_review.py")
    grouped = {}
    analyzed_items = []
    for item in index["items"]:
        side = item["side"]
        require(side in {"A", "B"} and side not in grouped, "side drift")
        path = output / item["relative_path"]
        mirror = run_b / item["relative_path"]
        audio_sha = sha256_file(path)
        require(audio_sha == sha256_file(mirror), "WAV is not byte-stable")
        metrics = helpers.metrics(path)
        samples, _ = helpers.read_samples(path)
        timing = perceptual_timing(samples)
        require(metrics["clip_sample_count"] == 0 and metrics["dc_offset_max"] <= 0.001, "signal safety failed")
        require(timing["onset_count"] == 1, "notification must remain one gesture")
        grouped[side] = {**item, "audio_sha256": audio_sha, "metrics": metrics, "timing": timing, "byte_stable": True, "technical_passed": True}
        analyzed_items.append(grouped[side])
    require(grouped["A"]["audio_sha256"] == protocol["baseline_sha256"], "baseline binding drift")
    candidate_metrics = grouped["B"]["metrics"]
    candidate_timing = grouped["B"]["timing"]
    baseline_timing = grouped["A"]["timing"]
    require(protocol["target_ms_min"] <= candidate_metrics["duration_ms"] <= protocol["target_ms_max"], "candidate duration drift")
    require(abs(candidate_metrics["peak_dbfs"] - protocol["target_peak_dbfs"]) <= 0.01, "candidate peak drift")
    require(protocol["active_rms_min_dbfs"] <= candidate_metrics["active_rms_dbfs"] <= protocol["active_rms_max_dbfs"], "candidate active loudness drift")
    onset_advance = baseline_timing["onset_ms"] - candidate_timing["onset_ms"]
    energy_95_advance = baseline_timing["energy_95_ms"] - candidate_timing["energy_95_ms"]
    centroid_ratio = candidate_timing["spectral_centroid_hz"] / baseline_timing["spectral_centroid_hz"]
    require(onset_advance >= protocol["onset_advance_min_ms"], "candidate onset is not sufficiently earlier")
    require(energy_95_advance >= protocol["energy_95_advance_min_ms"], "candidate energy gesture is not sufficiently shorter")
    require(centroid_ratio <= protocol["spectral_centroid_ratio_max"], "candidate became too bright")
    return {
        "schema_version":"1.0.0",
        "package_id":PACKAGE_ID,
        "purpose":PURPOSE,
        "protocol_sha256":sha256_file(PROTOCOL),
        "run_a_index_sha256":sha256_file(index_path),
        "run_b_index_sha256":sha256_file(run_b_index_path),
        "pair_count":1,
        "item_count":2,
        "items":analyzed_items,
        "comparison":{
            "onset_advance_ms":round(onset_advance, 6),
            "energy_95_advance_ms":round(energy_95_advance, 6),
            "spectral_centroid_ratio":round(centroid_ratio, 6),
            "single_gesture_preserved":True,
            "candidate_not_brighter":centroid_ratio <= 1.0,
            "automatic_gate_passed":True,
        },
        "human_review_complete":False,
        "qualification_granted":False,
    }


def build(output: Path = RUN_A, run_b: Path = RUN_B) -> dict[str, Any]:
    require(not (output / "review-manifest.json").exists(), "review package already built")
    automatic = analyze(output, run_b)
    write_json_atomic(output / "automatic-analysis.json", automatic)
    by_side = {item["side"]: item for item in automatic["items"]}
    label = "普通通知干脆度修复"
    expectation = "一次轻量、立即、干脆的消息或状态变化提示；必须保持单次上行通知语义，B 应比 A 更利落，但不能更尖锐、更响、像确认成功或警告。"
    variants = {}
    answer_variants = {}
    review_helpers = load_module("batch29_review_helpers", ROOT / "tools/sfx/build_system_interaction_v2_final_review.py")
    cards = []
    for side in ("A", "B"):
        item = by_side[side]
        variants[side] = {
            "token": f"notification-crispness-{side.lower()}",
            "label_zh": f"{label} · 方案 {side}",
            "expectation_zh": expectation,
            "audio_path": item["relative_path"],
            "audio_sha256": item["audio_sha256"],
            "technical_passed": True,
        }
        answer_variants[side] = {
            "architecture": item["architecture"],
            "source_identity": item["source_identity"],
            "audio_sha256": item["audio_sha256"],
        }
        cards.append(review_helpers.variant_html("notification-crispness-repair", side, f"{label} · 方案 {side}", expectation, item["relative_path"]))
    manifest = {
        "schema_version":"1.0.0",
        "package_id":PACKAGE_ID,
        "purpose":PURPOSE,
        "selection_rule":"single_frozen_notification_baseline_vs_single_crisp_candidate_no_extension",
        "automatic_analysis_sha256":sha256_file(output / "automatic-analysis.json"),
        "pair_count":1,
        "item_count":2,
        "pairs":[{"pair_id":"notification-crispness-repair","label_zh":label,"variants":variants}],
        "human_review_complete":False,
        "qualification_granted":False,
    }
    answer_key = {
        "schema_version":"1.0.0",
        "package_id":PACKAGE_ID,
        "purpose":PURPOSE,
        "public_manifest_payload_sha256":hashlib.sha256(canonical_bytes(manifest)).hexdigest(),
        "pairs":[{"pair_id":"notification-crispness-repair","variants":answer_variants}],
        "qualification_granted":False,
    }
    answer_key["answer_key_payload_sha256"] = hashlib.sha256(canonical_bytes(answer_key)).hexdigest()
    write_json_atomic(output / "review-manifest.json", manifest)
    write_json_atomic(output / "private-answer-key.json", answer_key)
    card = review_helpers.pair_html({"pair_id":"notification-crispness-repair","label_zh":label}, "".join(cards))
    page = review_helpers.REVIEW_HTML
    page = page.replace("系统交互音效 v2 最终终审（固定 8 条）", "普通通知干脆度修复（固定 1 组 / 2 条）")
    page = page.replace("系统交互音效 v2 最终终审", "普通通知干脆度修复")
    page = page.replace("这是最后一次固定终审。此前 224 条自动矩阵已全部通过，本页不会追加版本，也不会自动授予生产资格。", "只复验普通通知，不复验确认、错误或警告。本页只有 1 组，提交后结束。")
    page = page.replace("请判断声音是否适合目标交互、结构是否正确、质感是否舒适。全部提交后由分析器按 8/8、单条舒适度至少 3、平均至少 3.5 判定。", "A 是上一轮不够干脆的固定基线；请判断 B 是否保持通知语义，并变得更即时、更干脆，同时不能更刺耳。")
    page = page.replace("__CARDS__", card).replace("__MANIFEST__", json.dumps(manifest, ensure_ascii=False).replace("</", "<\\/"))
    (output / "review.html").write_text(page, encoding="utf-8")
    return manifest


def main() -> int:
    manifest = build()
    print(json.dumps({"status":"ready_for_single_notification_review","output":str(RUN_A),"itemCount":manifest["item_count"],"qualificationGranted":False}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
