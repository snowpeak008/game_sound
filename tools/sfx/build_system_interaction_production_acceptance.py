#!/usr/bin/env python3
"""Verify the real production renderer and build the fixed four-item Batch 28 review."""

from __future__ import annotations

import hashlib
import importlib.util
import json
import math
from pathlib import Path
from typing import Any

import numpy as np


ROOT = Path(__file__).resolve().parents[2]
RUN_A = ROOT / "outputs/sfx-batch28/production-route-run-a"
RUN_B = ROOT / "outputs/sfx-batch28/production-route-run-b"
PACKAGE_ID = "sfx-batch28-system-interaction-production-route-acceptance-v1"
PURPOSE = "single_bounded_production_route_human_acceptance"
REGISTRY_SHA = "dd736db8174550479e0582182b019254fb51c1ff5284b662fa98005f4b9a2774"
QUALIFICATION_SHA = "b99ba13ec1d6cdec0d63cf9f450742aedd74e79ea8bca6c904ee7d7a60f959e1"
EXPECTED = {
    "confirm": {"target_ms": 900.0, "onsets_ms": [70, 300]},
    "error": {"target_ms": 900.0, "onsets_ms": [65, 300]},
    "warning": {"target_ms": 1_100.0, "onsets_ms": [60, 295, 530]},
    "notification": {"target_ms": 800.0, "onsets_ms": [75]},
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


def write_json_atomic(path: Path, value: Any) -> None:
    temporary = path.with_suffix(path.suffix + ".tmp")
    temporary.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    temporary.replace(path)


def load_metrics_helpers():
    path = ROOT / "tools/sfx/build_system_interaction_non_regression_review.py"
    spec = importlib.util.spec_from_file_location("batch28_metrics", path)
    require(spec is not None and spec.loader is not None, "cannot load metrics helpers")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def window_rms_dbfs(samples: np.ndarray, start_ms: int, duration_ms: int = 120) -> float:
    start = start_ms * 48
    window = samples[start : start + duration_ms * 48]
    require(window.size > 0, "onset window is empty")
    rms = float(np.sqrt(np.mean(window * window)))
    return round(20 * math.log10(max(rms, 1e-12)), 6)


def analyze(run_a: Path = RUN_A, run_b: Path = RUN_B) -> dict[str, Any]:
    helpers = load_metrics_helpers()
    index_a_path = run_a / "rust-index.json"
    index_b_path = run_b / "rust-index.json"
    index = json.loads(index_a_path.read_text(encoding="utf-8"))
    require(index == json.loads(index_b_path.read_text(encoding="utf-8")), "Rust index is not deterministic")
    require(index["package_id"] == PACKAGE_ID and index["purpose"] == PURPOSE, "package identity drift")
    require(index["generation_backend"] == "system_interaction_template_service_rust", "production route drift")
    require(index["model_generation_used"] is False and index["external_asset_used"] is False, "generation boundary drift")
    require(index["style_id"] == "neutral_clear--balanced", "style drift")
    require(index["item_count"] == 4 and len(index["items"]) == 4, "item denominator drift")
    require([item["event_id"] for item in index["items"]] == list(EXPECTED), "event order drift")

    analyzed_items = []
    for item in index["items"]:
        event_id = item["event_id"]
        contract = EXPECTED[event_id]
        require(item["production_ready"] is True and item["raw_dsp_controls_exposed"] is False, "qualification authority drift")
        require(item["registry_payload_sha256"] == REGISTRY_SHA, "registry binding drift")
        require(item["qualification_payload_sha256"] == QUALIFICATION_SHA, "qualification binding drift")
        require(item["sample_rate_hz"] == 48_000 and item["channels"] == 2 and item["sample_width_bits"] == 24, "WAV projection drift")
        path_a = run_a / item["relative_path"]
        path_b = run_b / item["relative_path"]
        audio_sha = sha256_file(path_a)
        require(audio_sha == sha256_file(path_b), "WAV is not byte-stable")
        metrics = helpers.metrics(path_a)
        samples, _ = helpers.read_samples(path_a)
        require(metrics["duration_ms"] == contract["target_ms"], "duration drift")
        require(metrics["clip_sample_count"] == 0 and metrics["dc_offset_max"] <= 0.001, "signal safety failed")
        require(-30.0 <= metrics["whole_file_rms_dbfs"] <= -14.0, "whole-file loudness out of bounds")
        windows = [window_rms_dbfs(samples, onset) for onset in contract["onsets_ms"]]
        require(len(windows) == item["expected_onset_count"] and all(value >= -24.0 for value in windows), "event onset structure failed")
        analyzed_items.append({
            **item,
            "audio_sha256": audio_sha,
            "metrics": metrics,
            "onset_window_rms_dbfs": windows,
            "byte_stable": True,
            "technical_passed": True,
        })
    return {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "run_a_index_sha256": sha256_file(index_a_path),
        "run_b_index_sha256": sha256_file(index_b_path),
        "item_count": 4,
        "items": analyzed_items,
        "summary": {
            "production_route_binding_pass_count": 4,
            "byte_stable_count": 4,
            "pcm24_contract_pass_count": 4,
            "signal_safety_pass_count": 4,
            "duration_pass_count": 4,
            "structure_window_pass_count": 4,
            "automatic_gate_passed": True,
        },
        "human_review_complete": False,
        "qualification_granted": False,
    }


def build(run_a: Path = RUN_A, run_b: Path = RUN_B) -> dict[str, Any]:
    require(not (run_a / "review-manifest.json").exists(), "review package already built")
    automatic = analyze(run_a, run_b)
    write_json_atomic(run_a / "automatic-analysis.json", automatic)
    public_items = [{
        "item_id": item["item_id"],
        "label_zh": item["label_zh"],
        "expectation_zh": item["expectation_zh"],
        "audio_path": item["relative_path"],
        "audio_sha256": item["audio_sha256"],
        "technical_passed": True,
    } for item in automatic["items"]]
    manifest = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "selection_rule": "all_four_production_events_in_canonical_order_no_extension",
        "automatic_analysis_sha256": sha256_file(run_a / "automatic-analysis.json"),
        "item_count": 4,
        "items": public_items,
        "human_review_complete": False,
        "qualification_granted": False,
    }
    write_json_atomic(run_a / "review-manifest.json", manifest)
    (run_a / "review.html").write_text(review_html(manifest), encoding="utf-8")
    return manifest


def review_html(manifest: dict[str, Any]) -> str:
    cards = []
    for item in manifest["items"]:
        item_id = item["item_id"]
        cards.append(f'''<article data-item="{item_id}"><h2>{item["label_zh"]}</h2><p>{item["expectation_zh"]}</p>
<audio controls preload="metadata" src="{item["audio_path"]}"></audio>
<fieldset><legend>语义是否正确？</legend><label><input type="radio" name="{item_id}-semantic" value="pass">正确</label><label><input type="radio" name="{item_id}-semantic" value="fail">错误</label></fieldset>
<fieldset><legend>事件次数、顺序和起落是否正确？</legend><label><input type="radio" name="{item_id}-structure" value="pass">正确</label><label><input type="radio" name="{item_id}-structure" value="fail">错误</label></fieldset>
<label>听感舒适度（1 差—5 好）<select data-field="comfort"><option value="">请选择</option><option>1</option><option>2</option><option>3</option><option>4</option><option>5</option></select></label>
<fieldset><legend>能否直接作为正式系统音效？</legend><label><input type="radio" name="{item_id}-usable" value="true">能</label><label><input type="radio" name="{item_id}-usable" value="false">不能</label></fieldset>
<label>可选：具体问题<textarea data-field="notes" maxlength="500"></textarea></label></article>''')
    payload = json.dumps(manifest, ensure_ascii=False).replace("</", "<\\/")
    return f'''<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>正式系统交互音效生产链验收</title><style>
body{{font-family:system-ui,sans-serif;background:#101318;color:#eef2f7;max-width:920px;margin:auto;padding:28px}}article{{background:#1a2029;border:1px solid #364152;border-radius:12px;padding:20px;margin:18px 0}}audio{{width:100%;margin:10px 0}}fieldset,label{{display:block;margin:12px 0}}fieldset label{{display:inline-block;margin-right:24px}}select,textarea,button{{font:inherit}}textarea{{display:block;width:100%;min-height:64px;background:#0e1116;color:#eef2f7;border:1px solid #4b586b;border-radius:6px}}button{{padding:12px 20px;border:0;border-radius:8px;background:#4f86f7;color:white;font-weight:700}}#status{{margin-left:12px}}
</style></head><body><h1>正式系统交互音效生产链验收（固定 4 条）</h1><p>这是当前正式 Rust 生产入口的代表验收，不包含 select 等实验事件。请按每条目标独立判断；保存后本轮结束。</p>{''.join(cards)}<button id="submit">提交并保存到项目</button><span id="status"></span><script>
const manifest={payload};
document.querySelector('#submit').addEventListener('click',async()=>{{
 const decisions=[];
 for(const item of manifest.items){{const card=document.querySelector(`[data-item="${{item.item_id}}"]`);const semantic=card.querySelector(`input[name="${{item.item_id}}-semantic"]:checked`);const structure=card.querySelector(`input[name="${{item.item_id}}-structure"]:checked`);const comfort=card.querySelector('[data-field="comfort"]').value;const usable=card.querySelector(`input[name="${{item.item_id}}-usable"]:checked`);if(!semantic||!structure||!comfort||!usable){{document.querySelector('#status').textContent='请完成全部必填项';return}}decisions.push({{item_id:item.item_id,semantic_identity:semantic.value,event_structure:structure.value,timbre_comfort:Number(comfort),production_usable:usable.value==='true',notes:card.querySelector('[data-field="notes"]').value}})}}
 const body={{schema_version:'1.0.0',package_id:manifest.package_id,purpose:manifest.purpose,reviewer:{{kind:'human',reviewed_at_utc:new Date().toISOString()}},decisions,human_review_complete:true,qualification_granted:false}};
 const response=await fetch('/submit',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify(body)}});const result=await response.json();document.querySelector('#status').textContent=response.ok?'已保存到项目':`保存失败：${{result.message||result.error}}`;
}});</script></body></html>'''


def main() -> int:
    manifest = build()
    print(json.dumps({"status": "ready_for_production_acceptance", "output": str(RUN_A), "itemCount": manifest["item_count"], "qualificationGranted": False}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
