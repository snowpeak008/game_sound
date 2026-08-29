#!/usr/bin/env python3
"""Build the single bounded Batch 31 toggle/panel A/B review."""

from __future__ import annotations

import hashlib
import importlib.util
import json
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
RUN_A = ROOT / "outputs/sfx-batch31/toggle-panel-run-a"
RUN_B = ROOT / "outputs/sfx-batch31/toggle-panel-run-b"
PROTOCOL = ROOT / "schemas/sfx/qualification/system-interaction-toggle-panel-repair.v1.json"
PACKAGE_ID = "sfx-batch31-system-interaction-toggle-panel-repair-v1"
PURPOSE = "single_bounded_toggle_panel_material_repair_review"
DETAILS = {
    "toggle_on": (
        "开关开启",
        "一次开关从关闭变为开启：应听到轻量机械触点、向开启方向的状态移动和落位；不能像确认成功、警告、乐器或金属撞击。",
    ),
    "toggle_off": (
        "开关关闭",
        "一次开关从开启变为关闭：应听到与开启相反的轻量运动和落位；不能像错误提示、鼓点或物体掉落。",
    ),
    "panel_open": (
        "面板打开",
        "界面面板被打开：一次起始触点、短暂连续展开运动和柔和落位；不能像三次独立提示、抽屉木材摩擦或完成奖励。",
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
    temporary.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    temporary.replace(path)


def load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    require(spec is not None and spec.loader is not None, f"cannot load {name}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def analyze(output: Path = RUN_A, run_b: Path = RUN_B) -> dict[str, Any]:
    protocol = json.loads(PROTOCOL.read_text(encoding="utf-8"))
    require(protocol["pair_count"] == 3 and protocol["item_count"] == 6, "protocol denominator drift")
    require(protocol["candidate_count_per_event"] == 1, "candidate denominator drift")
    require(protocol["generation_backend"] == "deterministic_rust_dsp", "backend drift")
    require(protocol["model_generation_allowed"] is False and protocol["external_asset_allowed"] is False, "route drift")
    require(protocol["allow_human_review_extension"] is False and protocol["qualification_granted"] is False, "authority drift")
    contracts = {item["event_id"]: item for item in protocol["events"]}
    require(set(contracts) == set(DETAILS), "event denominator drift")

    index_path = output / "rust-index.json"
    mirror_index_path = run_b / "rust-index.json"
    index = json.loads(index_path.read_text(encoding="utf-8"))
    mirror_index = json.loads(mirror_index_path.read_text(encoding="utf-8"))
    require(index == mirror_index, "Rust index is not deterministic")
    require(index["package_id"] == PACKAGE_ID and index["purpose"] == PURPOSE, "identity drift")
    require(index["renderer_version"] == protocol["renderer_version"], "renderer drift")
    require(index["pair_count"] == 3 and index["item_count"] == 6 and len(index["items"]) == 6, "index closure drift")
    require(index["model_generation_used"] is False and index["external_asset_used"] is False, "Rust route drift")

    metrics_helper = load_module("batch31_metrics", ROOT / "tools/sfx/build_system_interaction_non_regression_review.py")
    timing_helper = load_module("batch31_timing", ROOT / "tools/sfx/build_system_interaction_notification_crispness_review.py")
    grouped: dict[str, dict[str, Any]] = {event_id: {} for event_id in DETAILS}
    items = []
    hashes = set()
    for item in index["items"]:
        event_id = item["event_id"]
        side = item["side"]
        require(event_id in grouped and side in {"A", "B"} and side not in grouped[event_id], "pair closure drift")
        path = output / item["relative_path"]
        mirror = run_b / item["relative_path"]
        audio_sha = sha256_file(path)
        require(audio_sha == sha256_file(mirror), "WAV is not byte-stable")
        require(audio_sha not in hashes, "duplicate review audio")
        hashes.add(audio_sha)
        metrics = metrics_helper.metrics(path)
        samples, _ = metrics_helper.read_samples(path)
        timing = timing_helper.perceptual_timing(samples)
        require(metrics["clip_sample_count"] == 0 and metrics["dc_offset_max"] <= 0.001, "signal safety failed")
        contract = contracts[event_id]
        if side == "A":
            require(audio_sha == contract["baseline_sha256"], "baseline binding drift")
        else:
            require(metrics["duration_ms"] == contract["target_ms"], "candidate duration drift")
            require(abs(metrics["peak_dbfs"] - contract["target_peak_dbfs"]) <= 0.01, "candidate peak drift")
            require(contract["active_rms_min_dbfs"] <= metrics["active_rms_dbfs"] <= contract["active_rms_max_dbfs"], "candidate active RMS drift")
            require(timing["spectral_centroid_hz"] <= contract["spectral_centroid_max_hz"], "candidate brightness drift")
            require(timing["onset_count"] == contract["expected_onset_count"], "candidate structure drift")
        enriched = {**item, "audio_sha256": audio_sha, "metrics": metrics, "timing": timing, "byte_stable": True, "technical_passed": True}
        grouped[event_id][side] = enriched
        items.append(enriched)
    require(all(set(pair) == {"A", "B"} for pair in grouped.values()), "missing pair side")
    return {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "protocol_sha256": sha256_file(PROTOCOL),
        "run_a_index_sha256": sha256_file(index_path),
        "run_b_index_sha256": sha256_file(mirror_index_path),
        "pair_count": 3,
        "item_count": 6,
        "items": items,
        "summary": {
            "technical_pass_count": 6,
            "byte_stable_count": 6,
            "candidate_gate_pass_count": 3,
            "human_review_extension_allowed": False,
            "technical_gate_passed": True,
        },
        "human_review_complete": False,
        "qualification_granted": False,
    }


def build(output: Path = RUN_A, run_b: Path = RUN_B) -> dict[str, Any]:
    require(not (output / "review-manifest.json").exists(), "review package already exists")
    automatic = analyze(output, run_b)
    write_json_atomic(output / "automatic-analysis.json", automatic)
    grouped = {event_id: {} for event_id in DETAILS}
    for item in automatic["items"]:
        grouped[item["event_id"]][item["side"]] = item
    helpers = load_module("batch31_review", ROOT / "tools/sfx/build_system_interaction_v2_final_review.py")
    public_pairs = []
    private_pairs = []
    cards = []
    for event_id, (label, expectation) in DETAILS.items():
        public_variants = {}
        private_variants = {}
        variant_cards = []
        pair_id = f"{event_id}-material-repair"
        for side in ("A", "B"):
            item = grouped[event_id][side]
            public_variants[side] = {
                "token": f"{pair_id}-{side.lower()}",
                "label_zh": f"{label} · 方案 {side}",
                "expectation_zh": expectation,
                "audio_path": item["relative_path"],
                "audio_sha256": item["audio_sha256"],
                "technical_passed": True,
            }
            private_variants[side] = {
                "event_id": event_id,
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
        "selection_rule": "three_frozen_low_comfort_baselines_vs_one_material_first_candidate_each_no_extension",
        "automatic_analysis_sha256": sha256_file(output / "automatic-analysis.json"),
        "pair_count": 3,
        "item_count": 6,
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
    page = page.replace("系统交互音效 v2 最终终审（固定 8 条）", "系统开关与面板材质修复（固定 3 组 / 6 条）")
    page = page.replace("系统交互音效 v2 最终终审", "系统开关与面板材质修复")
    page = page.replace(
        "这是最后一次固定终审。此前 224 条自动矩阵已全部通过，本页不会追加版本，也不会自动授予生产资格。",
        "只验收开关开启、开关关闭、面板打开。A 是旧低质基线，B 是唯一材质优先修复；3 组后结束，不追加版本。",
    )
    page = page.replace(
        "请判断声音是否适合目标交互、结构是否正确、质感是否舒适。全部提交后由分析器按 8/8、单条舒适度至少 3、平均至少 3.5 判定。",
        "请重点判断 B 是否真的像对应交互，并且比 A 更自然、舒适。提交只记录你的结论，不会自动授予生产资格。",
    )
    page = page.replace("已完成 0 / 4", "已完成 0 / 3")
    page = page.replace("请完成全部 4 组 / 8 条必选项", "请完成全部 3 组 / 6 条必选项")
    page = page.replace("__CARDS__", "".join(cards)).replace("__MANIFEST__", json.dumps(public, ensure_ascii=False).replace("</", "<\\/"))
    (output / "review.html").write_text(page, encoding="utf-8")
    return public


def main() -> int:
    manifest = build()
    print(json.dumps({"status": "ready_for_fixed_toggle_panel_review", "output": str(RUN_A), "itemCount": manifest["item_count"], "qualificationGranted": False}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
