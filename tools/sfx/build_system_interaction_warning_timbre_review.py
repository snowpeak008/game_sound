#!/usr/bin/env python3
"""Analyze Batch 36 warning timbre candidates and build one bounded review page."""

from __future__ import annotations

import json
import math
from pathlib import Path
import sys
from typing import Any

import numpy as np


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

from tools.sfx.build_system_interaction_warning_semantic_review import (  # noqa: E402
    dbfs,
    read_pcm24,
    sha256_file,
    write_json_atomic,
)


RUN_A = ROOT / "outputs/sfx-batch36/warning-timbre-run-a"
RUN_B = ROOT / "outputs/sfx-batch36/warning-timbre-run-b"
PACKAGE_ID = "sfx-batch36-warning-anchor-timbre-polish-v1"
PURPOSE = "single_bounded_warning_anchor_timbre_polish_review"


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def analyze(run_a: Path = RUN_A, run_b: Path = RUN_B) -> dict[str, Any]:
    index_a_path = run_a / "rust-index.json"
    index_b_path = run_b / "rust-index.json"
    index = json.loads(index_a_path.read_text(encoding="utf-8"))
    require(index == json.loads(index_b_path.read_text(encoding="utf-8")), "Rust index is not deterministic")
    require(index["package_id"] == PACKAGE_ID and index["purpose"] == PURPOSE, "package identity drift")
    require(index["renderer_version"] == "warning-anchor-timbre-polish-dsp-v1", "renderer version drift")
    require(index["candidate_count"] == 3 and len(index["items"]) == 3, "candidate denominator drift")
    require(index["model_generation_used"] is False and index["external_asset_used"] is False, "generation boundary drift")
    require(index["machine_scores_can_promote"] is False and index["qualification_granted"] is False, "authority drift")
    expected_peaks = (-10.0, -10.5, -10.5)
    hashes: set[str] = set()
    items = []
    for item_index, item in enumerate(index["items"]):
        require(item["target_ms"] == 760, "duration identity drift")
        require(item["onsets_ms"] == [35, 155, 290] and item["durations_ms"] == [82, 82, 235], "frozen rhythm drift")
        require(item["frozen_rhythm_grammar"] == "short_short_long_attention_rhythm", "grammar drift")
        require(item["source_semantic_anchor_audio_sha256"] == "cd631f86b56c73db4a124ad678eaf4946946434be331c5e12b922cebc07220ea", "semantic anchor binding drift")
        path_a = run_a / item["relative_path"]
        path_b = run_b / item["relative_path"]
        audio_hash = sha256_file(path_a)
        require(audio_hash == sha256_file(path_b), "candidate WAV is not byte-stable")
        require(audio_hash not in hashes, "candidate WAV duplicate")
        hashes.add(audio_hash)
        samples, contract = read_pcm24(path_a)
        peak = float(np.max(np.abs(samples)))
        rms = float(np.sqrt(np.mean(samples * samples)))
        dc = float(np.max(np.abs(np.mean(samples, axis=0))))
        require(abs(dbfs(peak) - expected_peaks[item_index]) <= 0.01, "peak target drift")
        require(-32.0 <= dbfs(rms) <= -15.0, "RMS out of bounds")
        require(dc <= 0.001 and peak < 1.0, "signal safety failed")
        onset_rms = []
        for onset_ms in item["onsets_ms"]:
            window = samples[onset_ms * 48 : (onset_ms + 60) * 48]
            value = dbfs(float(np.sqrt(np.mean(window * window))))
            require(value >= -27.0, "onset is not audible")
            onset_rms.append(value)
        items.append({
            **item,
            "audio_sha256": audio_hash,
            "audio_contract": contract,
            "peak_dbfs": dbfs(peak),
            "whole_file_rms_dbfs": dbfs(rms),
            "dc_offset_max": round(dc, 9),
            "onset_window_rms_dbfs": onset_rms,
            "byte_stable": True,
            "technical_passed": True,
        })
    return {
        "schema_version":"1.0.0",
        "package_id":PACKAGE_ID,
        "purpose":PURPOSE,
        "run_a_index_sha256":sha256_file(index_a_path),
        "run_b_index_sha256":sha256_file(index_b_path),
        "candidate_count":3,
        "items":items,
        "summary":{
            "byte_stable_count":3,
            "unique_audio_count":3,
            "pcm24_contract_pass_count":3,
            "signal_safety_pass_count":3,
            "frozen_rhythm_pass_count":3,
            "semantic_identity_machine_proven":False,
            "timbre_quality_machine_proven":False,
        },
        "machine_scores_can_promote":False,
        "human_review_complete":False,
        "qualification_granted":False,
    }


def build(run_a: Path = RUN_A, run_b: Path = RUN_B) -> dict[str, Any]:
    require(not (run_a / "review-manifest.json").exists(), "review package already built")
    automatic = analyze(run_a, run_b)
    write_json_atomic(run_a / "automatic-analysis.json", automatic)
    labels = ("音色修复甲", "音色修复乙", "音色修复丙")
    items = [{
        "item_id": item["candidate_id"],
        "label_zh": labels[index],
        "expectation_zh": "必须保留短、短、长的系统警告逻辑，同时比上一轮更清晰、圆润、不刺耳；不能退化成消息通知。",
        "audio_path": item["relative_path"],
        "audio_sha256": item["audio_sha256"],
        "technical_passed": True,
    } for index, item in enumerate(automatic["items"])]
    manifest = {
        "schema_version":"1.0.0",
        "package_id":PACKAGE_ID,
        "purpose":PURPOSE,
        "selection_rule":"exact_three_timbre_variants_frozen_short_short_long_grammar",
        "source_human_analysis_sha256":"963aa98f75a9426e4a376364403aa145eae3c9e260b20f597450aa6d7a63c301",
        "automatic_analysis_sha256":sha256_file(run_a / "automatic-analysis.json"),
        "item_count":3,
        "items":items,
        "human_review_complete":False,
        "qualification_granted":False,
    }
    write_json_atomic(run_a / "review-manifest.json", manifest)
    (run_a / "review.html").write_text(review_html(manifest), encoding="utf-8")
    return manifest


def review_html(manifest: dict[str, Any]) -> str:
    cards = []
    for item in manifest["items"]:
        item_id = item["item_id"]
        cards.append(f'''<article data-item="{item_id}"><h2>{item["label_zh"]}</h2><p>{item["expectation_zh"]}</p><audio controls preload="metadata" src="{item["audio_path"]}"></audio>
<fieldset><legend>是否仍然明确像系统警告，而不是消息通知？</legend><label><input type="radio" name="{item_id}-semantic" value="pass">是</label><label><input type="radio" name="{item_id}-semantic" value="fail">否</label></fieldset>
<fieldset><legend>短、短、长的节奏与结束是否清楚？</legend><label><input type="radio" name="{item_id}-structure" value="pass">清楚</label><label><input type="radio" name="{item_id}-structure" value="fail">不清楚</label></fieldset>
<label>音色舒适度（1 差—5 好）<select data-field="comfort"><option value="">请选择</option><option>1</option><option>2</option><option>3</option><option>4</option><option>5</option></select></label>
<fieldset><legend>作为中性系统警告能否直接使用？</legend><label><input type="radio" name="{item_id}-usable" value="true">能</label><label><input type="radio" name="{item_id}-usable" value="false">不能</label></fieldset>
<label>可选：仍然不舒服或偏离的具体原因<textarea data-field="notes" maxlength="500"></textarea></label></article>''')
    payload = json.dumps(manifest, ensure_ascii=False).replace("</", "<\\/")
    return f'''<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>系统警告音色修复验收</title><style>body{{font-family:system-ui,sans-serif;background:#101318;color:#eef2f7;max-width:920px;margin:auto;padding:28px}}article{{background:#1a2029;border:1px solid #364152;border-radius:12px;padding:20px;margin:18px 0}}audio{{width:100%;margin:10px 0}}fieldset,label{{display:block;margin:12px 0}}fieldset label{{display:inline-block;margin-right:24px}}select,textarea,button{{font:inherit}}textarea{{display:block;width:100%;min-height:64px;background:#0e1116;color:#eef2f7;border:1px solid #4b586b;border-radius:6px}}button{{padding:12px 20px;border:0;border-radius:8px;background:#4f86f7;color:white;font-weight:700}}#status{{margin-left:12px}}</style></head><body><h1>系统警告音色修复（固定 3 条）</h1><p>警告逻辑已经冻结，本页只判断音色是否改善且语义没有丢失。三条都可以失败；提交后不再自动追加。</p>{''.join(cards)}<button id="submit">提交并保存到项目</button><span id="status"></span><script>const manifest={payload};document.querySelector('#submit').addEventListener('click',async()=>{{const decisions=[];for(const item of manifest.items){{const card=document.querySelector(`[data-item="${{item.item_id}}"]`);const semantic=card.querySelector(`input[name="${{item.item_id}}-semantic"]:checked`);const structure=card.querySelector(`input[name="${{item.item_id}}-structure"]:checked`);const comfort=card.querySelector('[data-field="comfort"]').value;const usable=card.querySelector(`input[name="${{item.item_id}}-usable"]:checked`);if(!semantic||!structure||!comfort||!usable){{document.querySelector('#status').textContent='请完成全部必填项';return}}decisions.push({{item_id:item.item_id,semantic_identity:semantic.value,event_structure:structure.value,timbre_comfort:Number(comfort),production_usable:usable.value==='true',notes:card.querySelector('[data-field="notes"]').value}})}}const body={{schema_version:'1.0.0',package_id:manifest.package_id,purpose:manifest.purpose,reviewer:{{kind:'human',reviewed_at_utc:new Date().toISOString()}},decisions,human_review_complete:true,qualification_granted:false}};try{{const response=await fetch('/submit',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify(body)}});const result=await response.json();document.querySelector('#status').textContent=response.ok?'已保存到项目':`保存失败：${{result.message||result.error}}`;}}catch(error){{document.querySelector('#status').textContent=`保存失败：${{error instanceof Error?error.message:String(error)}}`;}}}});</script></body></html>'''


def main() -> int:
    manifest = build()
    print(json.dumps({"status":"ready_for_warning_timbre_review","output":str(RUN_A),"itemCount":manifest["item_count"],"qualificationGranted":False}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
