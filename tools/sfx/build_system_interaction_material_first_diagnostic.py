#!/usr/bin/env python3
"""Validate and build the fixed five-pair Batch 23 material-first diagnostic."""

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
OUTPUT = ROOT / "outputs/sfx-batch23/system-interaction-material-first-diagnostic-v1"
RUN_B = ROOT / "outputs/sfx-batch23/system-interaction-material-first-diagnostic-determinism-run-b"
BATCH22 = ROOT / "outputs/sfx-batch22/system-interaction-v2-final-review-v1"
PACKAGE_ID = "sfx-batch23-system-interaction-material-first-diagnostic-v1"
PURPOSE = "bounded_material_first_architecture_diagnostic"
EVENT_DETAILS = {
    "hover": ("悬停提示", "极短、轻微的空气边缘和软触点；不应被高音调主导。"),
    "select": ("按下选择", "一次接触、按钮实体回馈和轻微回弹；应比悬停扎实。"),
    "progress_tick": ("进度步进", "一次进度向前移动：应能听到移动过程和落位，不能过短过轻。"),
    "toggle_on": ("开关开启", "触点、机构移动和锁止形成一次开启；质感不能只是廉价双音。"),
    "notification": ("普通通知", "通知含义清楚、音区适中、阻尼舒适，不应刺耳。"),
}
BASELINE_BATCH22_FILES = {
    "hover": "01-hover.wav",
    "select": "02-select.wav",
    "progress_tick": "03-progress_tick.wav",
    "toggle_on": "05-toggle_on.wav",
    "notification": "07-notification.wav",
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


def decode_pcm24(path: Path) -> tuple[wave._wave_params, np.ndarray]:
    with wave.open(str(path), "rb") as stream:
        params = stream.getparams()
        raw = stream.readframes(params.nframes)
    require(params.nchannels == 2, "WAV must be stereo")
    require(params.sampwidth == 3, "WAV must be PCM24")
    require(params.framerate == 48_000, "WAV must be 48 kHz")
    require(params.comptype == "NONE", "WAV must be uncompressed PCM")
    octets = np.frombuffer(raw, dtype=np.uint8).reshape(-1, 3)
    values = octets[:, 0].astype(np.int32) | (octets[:, 1].astype(np.int32) << 8) | (octets[:, 2].astype(np.int32) << 16)
    values = np.where(values & 0x800000, values - 0x1000000, values).astype(np.int32)
    return params, values.reshape(-1, 2).astype(np.float64) / 8_388_608.0


def metrics(path: Path) -> dict[str, Any]:
    params, samples = decode_pcm24(path)
    peak = float(np.max(np.abs(samples)))
    rms = float(np.sqrt(np.mean(np.square(samples))))
    dc = float(np.max(np.abs(np.mean(samples, axis=0))))
    require(peak > 0.001 and math.isfinite(peak), "WAV is silent or non-finite")
    return {
        "frames": params.nframes,
        "duration_ms": round(params.nframes * 1000 / params.framerate, 3),
        "peak_dbfs": round(20 * math.log10(peak), 6),
        "rms_dbfs": round(20 * math.log10(max(rms, 1e-12)), 6),
        "dc_offset_max": dc,
        "clip_sample_count": int(np.count_nonzero(np.abs(samples) >= 0.9999999)),
    }


def load_batch22_helpers():
    path = ROOT / "tools/sfx/build_system_interaction_v2_final_review.py"
    spec = importlib.util.spec_from_file_location("batch22_review_builder_helpers", path)
    require(spec is not None and spec.loader is not None, "cannot load review HTML helpers")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def build(output: Path = OUTPUT, run_b: Path = RUN_B) -> dict[str, Any]:
    index_path = output / "rust-index.json"
    run_b_index_path = run_b / "rust-index.json"
    require(index_path.is_file() and run_b_index_path.is_file(), "both Rust diagnostic runs are required")
    require(not (output / "review-manifest.json").exists(), "review package already built")
    index = json.loads(index_path.read_text(encoding="utf-8"))
    run_b_index = json.loads(run_b_index_path.read_text(encoding="utf-8"))
    require(index == run_b_index, "Rust diagnostic index is not deterministic")
    require(index["package_id"] == PACKAGE_ID and index["purpose"] == PURPOSE, "diagnostic identity drift")
    require(index["pair_count"] == 5 and index["item_count"] == 10 and len(index["items"]) == 5, "diagnostic denominator drift")
    require(index["qualification_granted"] is False, "diagnostic index pre-grants qualification")

    analysis_items = []
    public_pairs = []
    private_pairs = []
    cards = []
    helpers = load_batch22_helpers()
    for item in index["items"]:
        event_id = item["event_id"]
        require(event_id in EVENT_DETAILS, "unexpected diagnostic event")
        label, expectation = EVENT_DETAILS[event_id]
        public_variants = {}
        private_variants = {}
        variant_cards = []
        for side in ("A", "B"):
            relative_path = item["variants"][side]["relative_path"]
            path = output / relative_path
            run_b_path = run_b / relative_path
            audio_sha = sha256_file(path)
            require(audio_sha == sha256_file(run_b_path), "diagnostic WAV is not byte-stable")
            if side == "A":
                require(audio_sha == sha256_file(BATCH22 / BASELINE_BATCH22_FILES[event_id]), "Batch 22 baseline binding drift")
            item_metrics = metrics(path)
            require(item_metrics["peak_dbfs"] <= -7.99, "peak safety budget exceeded")
            require(item_metrics["dc_offset_max"] <= 0.001, "DC offset budget exceeded")
            require(item_metrics["clip_sample_count"] == 0, "clipped diagnostic WAV")
            public_variants[side] = {
                "token": f"{item['pair_id']}-{side.lower()}",
                "label_zh": f"{label} · 方案 {side}",
                "expectation_zh": expectation,
                "audio_path": relative_path,
                "audio_sha256": audio_sha,
                "technical_passed": True,
            }
            private_variants[side] = {
                "event_id": event_id,
                "architecture": item["variants"][side]["architecture"],
                "audio_sha256": audio_sha,
            }
            variant_cards.append(helpers.variant_html(item["pair_id"], side, f"{label} · 方案 {side}", expectation, relative_path))
            analysis_items.append({"pair_id":item["pair_id"],"event_id":event_id,"side":side,"audio_sha256":audio_sha,"byte_stable":True,"technical_passed":True,**item_metrics})
        require(public_variants["A"]["audio_sha256"] != public_variants["B"]["audio_sha256"], "A/B audio duplicated")
        pair = {"pair_id":item["pair_id"],"label_zh":label,"variants":(("A",),("B",))}
        public_pairs.append({"pair_id":item["pair_id"],"label_zh":label,"variants":public_variants})
        private_pairs.append({"pair_id":item["pair_id"],"variants":private_variants})
        cards.append(helpers.pair_html(pair, "".join(variant_cards)))

    automatic = {
        "schema_version":"1.0.0",
        "package_id":PACKAGE_ID,
        "purpose":PURPOSE,
        "renderer_version":index["renderer_version"],
        "run_a_index_sha256":sha256_file(index_path),
        "run_b_index_sha256":sha256_file(run_b_index_path),
        "pair_count":5,
        "item_count":10,
        "items":analysis_items,
        "summary":{"technical_pass_count":10,"byte_stable_count":10,"baseline_binding_pass_count":5,"unique_audio_count":len({item['audio_sha256'] for item in analysis_items}),"automatic_gate_passed":True},
        "human_review_complete":False,
        "qualification_granted":False,
    }
    write_json_atomic(output / "automatic-analysis.json", automatic)
    public = {
        "schema_version":"1.0.0",
        "package_id":PACKAGE_ID,
        "purpose":PURPOSE,
        "selection_rule":"five_predeclared_tone_first_vs_material_first_pairs_no_extension",
        "automatic_analysis_sha256":sha256_file(output / "automatic-analysis.json"),
        "pair_count":5,
        "item_count":10,
        "pairs":public_pairs,
        "human_review_complete":False,
        "qualification_granted":False,
    }
    private = {
        "schema_version":"1.0.0",
        "package_id":PACKAGE_ID,
        "purpose":PURPOSE,
        "public_manifest_payload_sha256":hashlib.sha256(canonical_bytes(public)).hexdigest(),
        "pairs":private_pairs,
        "qualification_granted":False,
    }
    private["answer_key_payload_sha256"] = hashlib.sha256(canonical_bytes(private)).hexdigest()
    write_json_atomic(output / "review-manifest.json", public)
    write_json_atomic(output / "private-answer-key.json", private)
    page = helpers.REVIEW_HTML
    page = page.replace("系统交互音效 v2 最终终审（固定 8 条）", "系统交互 material-first 架构诊断（固定 5 组 / 10 条）")
    page = page.replace("系统交互音效 v2 最终终审", "系统交互 material-first 架构诊断")
    page = page.replace("这是最后一次固定终审。此前 224 条自动矩阵已全部通过，本页不会追加版本，也不会自动授予生产资格。", "这是一次有限架构诊断：每组包含 Batch 22 原样基线和 material-first 新方案，但页面不揭示左右身份。固定 5 组，不追加候选，也不授予生产资格。")
    page = page.replace("请判断声音是否适合目标交互、结构是否正确、质感是否舒适。全部提交后由分析器按 8/8、单条舒适度至少 3、平均至少 3.5 判定。", "请分别评价语义、结构、舒适度和可用性，并选择每组更接近目标的方案。结果只决定是否继续 material-first 架构。")
    page = page.replace("已完成 0 / 4", "已完成 0 / 5")
    page = page.replace("请完成全部 4 组 / 8 条必选项", "请完成全部 5 组 / 10 条必选项")
    page = page.replace("__CARDS__", "".join(cards)).replace("__MANIFEST__", json.dumps(public, ensure_ascii=False).replace("</", "<\\/"))
    (output / "review.html").write_text(page, encoding="utf-8")
    return public


def main() -> int:
    public = build()
    print(json.dumps({"status":"ready_for_bounded_material_first_diagnostic","output":str(OUTPUT),"itemCount":public["item_count"],"qualificationGranted":False},ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
