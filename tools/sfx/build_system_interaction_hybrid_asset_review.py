#!/usr/bin/env python3
"""Validate and build the fixed Batch 24 hybrid asset-backed review."""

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
RUN_A = ROOT / "outputs/sfx-batch24/hybrid-asset-diagnostic-run-a"
RUN_B = ROOT / "outputs/sfx-batch24/hybrid-asset-diagnostic-run-b"
SOURCE_REGISTRY = ROOT / "schemas/sfx/qualification/system-interaction-hybrid-source-registry.v1.json"
CANONICAL_INDEX = ROOT / "outputs/sfx-batch24/canonical-sources-v1/canonical-source-index.json"
BATCH22 = ROOT / "outputs/sfx-batch22/system-interaction-v2-final-review-v1"
PACKAGE_ID = "sfx-batch24-system-interaction-hybrid-asset-diagnostic-v1"
PURPOSE = "bounded_hybrid_asset_backed_system_interaction_diagnostic"
PAIR_DETAILS = {
    "hover-hybrid": ("悬停提示", "鼠标经过可交互对象时的一次极轻反馈；必须短、低强度、中性，不像确认、否定或物体弹片。"),
    "select-hybrid": ("按下选择", "按下按钮或选中条目时的一次清晰反馈；比悬停扎实，但不能像否定音或敲鼓。"),
    "progress-increment-source": ("进度增加一格", "确定进度条增加一个可见增量时的短反馈；可重复，不表示完成，也不是持续加载。"),
    "workflow-step-source": ("流程进入下一步骤", "向导、安装或配置流程从当前步骤移动到下一步骤；应能感到移动和落位，但不是完成奖励。"),
}
BASELINE_HASHES = {
    "hover": "db4fc3bd5705978c427a36a69804395f3dacefd7f9ac221db82e325e99855817",
    "select": "7184304addfc82a571ec7ce4609be97ca012908b2cf573a80e2206c8f5d837f2",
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


def metrics(path: Path) -> dict[str, Any]:
    with wave.open(str(path), "rb") as stream:
        params = stream.getparams()
        raw = stream.readframes(params.nframes)
    require(params.nchannels == 2 and params.sampwidth == 3 and params.framerate == 48_000, "review WAV contract drift")
    octets = np.frombuffer(raw, dtype=np.uint8).reshape(-1, 3)
    values = octets[:, 0].astype(np.int32) | (octets[:, 1].astype(np.int32) << 8) | (octets[:, 2].astype(np.int32) << 16)
    values = np.where(values & 0x800000, values - 0x1000000, values).astype(np.int32)
    samples = values.reshape(-1, 2).astype(np.float64) / 8_388_608.0
    peak = float(np.max(np.abs(samples)))
    rms = float(np.sqrt(np.mean(samples * samples)))
    require(peak > 0.001 and math.isfinite(peak), "review WAV silent or non-finite")
    return {
        "frames":params.nframes,
        "duration_ms":round(params.nframes * 1000 / params.framerate, 6),
        "peak_dbfs":round(20 * math.log10(peak), 6),
        "rms_dbfs":round(20 * math.log10(max(rms, 1e-12)), 6),
        "dc_offset_max":float(np.max(np.abs(samples.mean(axis=0)))),
        "clip_sample_count":int(np.count_nonzero(np.abs(samples) >= 0.9999999)),
    }


def load_helpers():
    path = ROOT / "tools/sfx/build_system_interaction_v2_final_review.py"
    spec = importlib.util.spec_from_file_location("batch24_review_helpers", path)
    require(spec is not None and spec.loader is not None, "cannot load review helpers")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def build(output: Path = RUN_A, run_b: Path = RUN_B) -> dict[str, Any]:
    require(not (output / "review-manifest.json").exists(), "review package already built")
    index_a_path = output / "rust-index.json"
    index_b_path = run_b / "rust-index.json"
    index = json.loads(index_a_path.read_text(encoding="utf-8"))
    index_b = json.loads(index_b_path.read_text(encoding="utf-8"))
    require(index == index_b, "Rust diagnostic index not deterministic")
    require(index["package_id"] == PACKAGE_ID and index["purpose"] == PURPOSE, "diagnostic identity drift")
    require(index["pair_count"] == 4 and index["item_count"] == 8 and len(index["items"]) == 8, "diagnostic denominator drift")
    require(index["qualification_granted"] is False, "Rust index pre-grants qualification")
    source_registry = json.loads(SOURCE_REGISTRY.read_text(encoding="utf-8"))
    canonical = json.loads(CANONICAL_INDEX.read_text(encoding="utf-8"))
    source_ids = {f"kenney:{item['source_relative_path']}":item for item in canonical["items"]}
    require(canonical["registry_sha256"] == sha256_file(SOURCE_REGISTRY), "canonical source registry binding drift")
    require(source_registry["qualification_granted"] is False and canonical["qualification_granted"] is False, "source evidence pre-grants qualification")

    expected_pairs = list(PAIR_DETAILS)
    grouped: dict[str, dict[str, Any]] = {pair_id:{} for pair_id in expected_pairs}
    analysis_items = []
    audio_hashes = set()
    for item in index["items"]:
        require(item["pair_id"] in grouped and item["side"] in {"A", "B"}, "unexpected pair or side")
        require(item["side"] not in grouped[item["pair_id"]], "duplicate pair side")
        path = output / item["relative_path"]
        path_b = run_b / item["relative_path"]
        audio_sha = sha256_file(path)
        require(audio_sha == sha256_file(path_b), "review WAV not byte-stable")
        item_metrics = metrics(path)
        require(item_metrics["peak_dbfs"] <= -7.99, "review WAV peak unsafe")
        require(item_metrics["clip_sample_count"] == 0, "review WAV clips")
        require(item_metrics["dc_offset_max"] <= 0.001, "review WAV DC unsafe")
        if item["architecture"] == "tone_first_v2_baseline":
            require(audio_sha == BASELINE_HASHES[item["event_id"]], "Batch 22 baseline hash drift")
        else:
            require(item["source_identity"] in source_ids, "hybrid source lineage missing")
        require(audio_sha not in audio_hashes, "review audio duplicated")
        audio_hashes.add(audio_sha)
        enriched = {**item,"audio_sha256":audio_sha,"metrics":item_metrics,"byte_stable":True,"technical_passed":True}
        grouped[item["pair_id"]][item["side"]] = enriched
        analysis_items.append(enriched)
    require(all(set(variants) == {"A", "B"} for variants in grouped.values()), "pair side closure drift")
    require(grouped["progress-increment-source"]["A"]["metrics"]["duration_ms"] == 250.0, "increment duration drift")
    require(grouped["progress-increment-source"]["B"]["metrics"]["duration_ms"] == 250.0, "increment duration drift")
    require(grouped["workflow-step-source"]["A"]["metrics"]["duration_ms"] == 1100.0, "workflow duration drift")
    require(grouped["workflow-step-source"]["B"]["metrics"]["duration_ms"] == 1100.0, "workflow duration drift")

    automatic = {
        "schema_version":"1.0.0","package_id":PACKAGE_ID,"purpose":PURPOSE,
        "source_registry_sha256":sha256_file(SOURCE_REGISTRY),"canonical_source_index_sha256":sha256_file(CANONICAL_INDEX),
        "run_a_index_sha256":sha256_file(index_a_path),"run_b_index_sha256":sha256_file(index_b_path),
        "pair_count":4,"item_count":8,"items":analysis_items,
        "summary":{"technical_pass_count":8,"byte_stable_count":8,"source_lineage_pass_count":6,"baseline_binding_pass_count":2,"unique_audio_count":8,"automatic_gate_passed":True},
        "human_review_complete":False,"qualification_granted":False,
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
                "token":f"{pair_id}-{side.lower()}","label_zh":f"{label} · 方案 {side}","expectation_zh":expectation,
                "audio_path":item["relative_path"],"audio_sha256":item["audio_sha256"],"technical_passed":True,
            }
            private_variants[side] = {
                "event_id":item["event_id"],"architecture":item["architecture"],"source_identity":item["source_identity"],"audio_sha256":item["audio_sha256"],
            }
            variant_cards.append(helpers.variant_html(pair_id,side,f"{label} · 方案 {side}",expectation,item["relative_path"]))
        public_pairs.append({"pair_id":pair_id,"label_zh":label,"variants":public_variants})
        private_pairs.append({"pair_id":pair_id,"variants":private_variants})
        cards.append(helpers.pair_html({"pair_id":pair_id,"label_zh":label},"".join(variant_cards)))
    public = {
        "schema_version":"1.0.0","package_id":PACKAGE_ID,"purpose":PURPOSE,
        "selection_rule":"four_predeclared_hybrid_asset_pairs_no_extension","automatic_analysis_sha256":sha256_file(output / "automatic-analysis.json"),
        "pair_count":4,"item_count":8,"pairs":public_pairs,"human_review_complete":False,"qualification_granted":False,
    }
    private = {
        "schema_version":"1.0.0","package_id":PACKAGE_ID,"purpose":PURPOSE,
        "public_manifest_payload_sha256":hashlib.sha256(canonical_bytes(public)).hexdigest(),"pairs":private_pairs,"qualification_granted":False,
    }
    private["answer_key_payload_sha256"] = hashlib.sha256(canonical_bytes(private)).hexdigest()
    write_json_atomic(output / "review-manifest.json", public)
    write_json_atomic(output / "private-answer-key.json", private)
    page = helpers.REVIEW_HTML
    page = page.replace("系统交互音效 v2 最终终审（固定 8 条）","系统交互 hybrid / asset-backed 架构诊断（固定 4 组 / 8 条）")
    page = page.replace("系统交互音效 v2 最终终审","系统交互 hybrid / asset-backed 架构诊断")
    page = page.replace("这是最后一次固定终审。此前 224 条自动矩阵已全部通过，本页不会追加版本，也不会自动授予生产资格。","本页验证真实 CC0 界面素材支撑的 hybrid 架构。固定 4 组，不追加候选，不自动授予生产资格。方案身份提交后才解盲。")
    page = page.replace("请判断声音是否适合目标交互、结构是否正确、质感是否舒适。全部提交后由分析器按 8/8、单条舒适度至少 3、平均至少 3.5 判定。","请严格按每组给出的具体交互语境评价语义、结构、舒适度和可用性，并选择更接近目标的方案。")
    page = page.replace("请完成全部 4 组 / 8 条必选项","请完成全部 4 组 / 8 条必选项")
    page = page.replace("__CARDS__","".join(cards)).replace("__MANIFEST__",json.dumps(public,ensure_ascii=False).replace("</","<\\/"))
    (output / "review.html").write_text(page,encoding="utf-8")
    return public


def main() -> int:
    public = build()
    print(json.dumps({"status":"ready_for_bounded_hybrid_asset_review","output":str(RUN_A),"itemCount":public["item_count"],"qualificationGranted":False},ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
