#!/usr/bin/env python3
"""Build the bounded three-anchor Batch 46 pacing review."""

from __future__ import annotations

import html
import json
from pathlib import Path
import shutil
from typing import Any

from build_system_interaction_role_repair_review import pcm24_metrics, require, sha256_file, write_json_atomic


ROOT = Path(__file__).resolve().parents[2]
RUN_A = ROOT / "outputs/sfx-batch46/perceptual-pacing-run-a"
RUN_B = ROOT / "outputs/sfx-batch46/perceptual-pacing-run-b"
BATCH45 = ROOT / "outputs/sfx-batch45/a-family-role-repair-run-a"
PACKAGE_ID = "sfx-batch46-system-interaction-perceptual-pacing-v1"
PURPOSE = "shared_perceptual_pacing_calibration_with_three_human_anchors"
EVENTS = ["toggle_on", "toggle_off", "hover", "progress_increment", "workflow_step_advanced"]
ANCHORS = ["toggle_on", "hover", "workflow_step_advanced"]


def build() -> dict[str, Any]:
    index = json.loads((RUN_A / "rust-index.json").read_text(encoding="utf-8"))
    other_index = json.loads((RUN_B / "rust-index.json").read_text(encoding="utf-8"))
    require(index == other_index, "Rust pacing index is not deterministic")
    require(index["package_id"] == PACKAGE_ID and index["purpose"] == PURPOSE, "package identity drift")
    require(index["candidate_count"] == 5 and index["human_anchor_count"] == 3, "bounded denominator drift")
    require(index["finished_wav_time_stretch_used"] is False, "finished WAV time-stretch is forbidden")
    require(index["pitch_only_speed_change_used"] is False, "pitch-only speed repair is forbidden")
    require(index["total_duration_changed"] is False, "total response duration must remain fixed")
    require([item["event_id"] for item in index["items"]] == EVENTS, "event order drift")
    require([item["event_id"] for item in index["items"] if item["human_anchor"]] == ANCHORS, "anchor selection drift")

    batch45_analysis = json.loads((BATCH45 / "automatic-analysis.json").read_text(encoding="utf-8"))
    batch45_human = json.loads((BATCH45 / "human-response.json").read_text(encoding="utf-8"))
    require(batch45_human["human_review_complete"] is True, "Batch45 human review incomplete")
    require(all(decision["semantic_identity"] == "pass" for decision in batch45_human["decisions"]), "Batch45 semantic premise drift")
    require(all(decision["event_structure"] == "pass" for decision in batch45_human["decisions"]), "Batch45 structure premise drift")
    require(all(decision["notes"] == "音效太快了，可能会出现遗漏" for decision in batch45_human["decisions"]), "Batch45 shared pacing evidence drift")
    source_by_event = {item["event_id"]: item for item in batch45_analysis["items"]}

    reference_dir = RUN_A / "source-reference"
    require(not reference_dir.exists(), "source reference package already exists")
    reference_dir.mkdir()
    analysis_items = []
    public_items = []
    hashes = set()
    for item in index["items"]:
        event_id = item["event_id"]
        source = source_by_event[event_id]
        require(item["source_audio_sha256"] == source["audio_sha256"], f"{event_id}: Batch45 source rebinding")
        require(item["source_activity_regions_ms"] == source["candidate_activity_regions_ms"], f"{event_id}: source timeline drift")
        require(item["candidate_activity_regions_ms"] == item["target_activity_regions_ms"], f"{event_id}: target timeline drift")
        require(item["active_ratio_permille"] >= 550, f"{event_id}: perceptible activity ratio failed")
        path_a = RUN_A / item["relative_path"]
        path_b = RUN_B / item["relative_path"]
        media_sha256 = sha256_file(path_a)
        require(media_sha256 == sha256_file(path_b), f"{event_id}: pacing bytes are not stable")
        require(media_sha256 != item["source_audio_sha256"], f"{event_id}: pacing candidate did not change")
        require(media_sha256 not in hashes, f"{event_id}: duplicate pacing candidate")
        hashes.add(media_sha256)
        metrics = pcm24_metrics(path_a)
        require(metrics["frames"] == source["frames"], f"{event_id}: total duration changed")
        analysis_items.append({**item, "audio_sha256": media_sha256, "metrics": metrics, "byte_stable": True})
        if item["human_anchor"]:
            source_path = BATCH45 / source["relative_path"]
            require(sha256_file(source_path) == item["source_audio_sha256"], f"{event_id}: source audio bytes drift")
            old_relative = f"source-reference/{item['relative_path']}"
            shutil.copyfile(source_path, RUN_A / old_relative)
            public_items.append({
                "item_id": item["item_id"],
                "event_id": event_id,
                "label_zh": item["label_zh"],
                "purpose_zh": item["purpose_zh"],
                "topology_zh": item["topology_zh"],
                "pacing_goal_zh": item["pacing_goal_zh"],
                "source_audio_path": old_relative,
                "candidate_audio_path": item["relative_path"],
                "source_active_ratio_permille": sum(end - start for start, end in item["source_activity_regions_ms"]) * 1000 // (item["frames"] * 1000 // 48_000),
                "candidate_active_ratio_permille": item["active_ratio_permille"],
            })

    automatic = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "batch45_human_response_sha256": sha256_file(BATCH45 / "human-response.json"),
        "items": analysis_items,
        "summary": {
            "candidate_count": 5,
            "human_anchor_count": 3,
            "technical_pass_count": 5,
            "byte_stable_count": 5,
            "unique_audio_count": 5,
            "source_sha_binding_pass_count": 5,
            "total_duration_preserved_count": 5,
            "topology_onset_count_preserved_count": 5,
            "minimum_active_ratio_pass_count": 5,
            "finished_wav_time_stretch_used": False,
            "pitch_only_speed_change_used": False,
            "semantic_quality_granted_by_machine": False,
            "pacing_standard_granted": False,
        },
    }
    write_json_atomic(RUN_A / "automatic-analysis.json", automatic)
    manifest = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "review_contract": "pacing_calibration_v1",
        "selection_rule": "three_representative_anchors_no_second_speed_tier",
        "automatic_analysis_sha256": sha256_file(RUN_A / "automatic-analysis.json"),
        "item_count": 3,
        "items": public_items,
        "human_review_complete": False,
        "qualification_granted": False,
    }
    write_json_atomic(RUN_A / "review-manifest.json", manifest)
    (RUN_A / "review.html").write_text(review_html(manifest), encoding="utf-8")
    return manifest


def review_html(manifest: dict[str, Any]) -> str:
    cards = []
    for position, item in enumerate(manifest["items"], start=1):
        item_id = item["item_id"]
        old_percent = item["source_active_ratio_permille"] / 10
        new_percent = item["candidate_active_ratio_permille"] / 10
        cards.append(f'''<article data-item="{item_id}"><h2>{position}. {html.escape(item["label_zh"])}</h2><p><b>用途：</b>{html.escape(item["purpose_zh"])}<br><b>动作结构：</b>{html.escape(item["topology_zh"])}<br><b>本次只修：</b>{html.escape(item["pacing_goal_zh"])}<br><b>可听占比：</b>{old_percent:.1f}% → {new_percent:.1f}%（文件总时长不变）</p><div class="pair"><section><b>上轮：过快参考</b><audio controls preload="metadata" src="{html.escape(item["source_audio_path"])}"></audio></section><section><b>本轮：可感知节奏</b><audio controls preload="metadata" src="{html.escape(item["candidate_audio_path"])}"></audio></section></div>
<fieldset><legend>本轮速度</legend><label><input type="radio" name="{item_id}-speed" value="appropriate">合适</label><label><input type="radio" name="{item_id}-speed" value="too_fast">仍太快</label><label><input type="radio" name="{item_id}-speed" value="too_slow">太慢</label></fieldset>
<fieldset><legend>用途表达</legend><label><input type="radio" name="{item_id}-semantic" value="pass">准确</label><label><input type="radio" name="{item_id}-semantic" value="fail">不准确</label></fieldset>
<fieldset><legend>动作结构</legend><label><input type="radio" name="{item_id}-structure" value="pass">保持</label><label><input type="radio" name="{item_id}-structure" value="fail">被破坏</label></fieldset>
<label>舒适度 <select><option value="">请选择</option>{''.join(f'<option>{n}</option>' for n in range(1,6))}</select></label>
<fieldset><legend>本轮可正式使用</legend><label><input type="radio" name="{item_id}-usable" value="true">能</label><label><input type="radio" name="{item_id}-usable" value="false">不能</label></fieldset><label>实际听感<textarea maxlength="500"></textarea></label></article>''')
    payload = json.dumps(manifest, ensure_ascii=False).replace("</", "<\\/")
    return f'''<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>系统音效可感知节奏校准</title><style>:root{{color-scheme:dark}}body{{font:16px system-ui;max-width:980px;margin:28px auto;padding:0 20px;background:#0d1015;color:#edf1f7}}.notice,article{{border:1px solid #465467;border-radius:12px;background:#151a21;padding:18px;margin:20px 0}}.pair{{display:grid;grid-template-columns:1fr 1fr;gap:14px}}audio,textarea{{display:block;width:100%;box-sizing:border-box;margin:10px 0}}fieldset{{border-color:#3c4653}}fieldset label{{margin-right:18px}}textarea{{min-height:70px}}button{{padding:12px 22px;font-weight:700}}#progress{{position:sticky;top:0;background:#0d1015;padding:10px 0;color:#9fc5ef}}@media(max-width:700px){{.pair{{grid-template-columns:1fr}}}}</style></head><body><h1>系统音效“太快”修复：只验3个锚点</h1><div class="notice">左侧是您刚判定“太快”的原音，右侧是重新合成的节奏。总时长、用途、动作次数和A家族不变；只延长真正发声的动作。toggle off和progress已自动生成但不增加您的试听量。本轮失败后不会自动追加第二档速度。</div><div id="progress">已完成 0 / 3</div>{''.join(cards)}<button id="submit">提交并保存到项目</button><script>const manifest={payload};const cards=[...document.querySelectorAll('article')];function checked(card,s){{const id=card.dataset.item;return card.querySelector(`input[name="${{id}}-${{s}}"]:checked`)}}function decision(card){{return{{item_id:card.dataset.item,speed_appropriate:checked(card,'speed')?.value||'',semantic_identity:checked(card,'semantic')?.value||'',event_structure:checked(card,'structure')?.value||'',timbre_comfort:Number(card.querySelector('select').value||0),production_usable:checked(card,'usable')?checked(card,'usable').value==='true':null,notes:card.querySelector('textarea').value.trim()}}}}function complete(d){{return ['appropriate','too_fast','too_slow'].includes(d.speed_appropriate)&&['pass','fail'].includes(d.semantic_identity)&&['pass','fail'].includes(d.event_structure)&&d.timbre_comfort>=1&&typeof d.production_usable==='boolean'}}function update(){{document.querySelector('#progress').textContent=`已完成 ${{cards.map(decision).filter(complete).length}} / 3`}}document.addEventListener('change',update);document.querySelector('#submit').onclick=async()=>{{const decisions=cards.map(decision);const missing=decisions.findIndex(d=>!complete(d));if(missing>=0){{alert('请完成全部3条必选项');cards[missing].scrollIntoView();return}}const body={{schema_version:'1.0.0',package_id:manifest.package_id,purpose:manifest.purpose,reviewer:{{kind:'human',reviewed_at_utc:new Date().toISOString()}},decisions,human_review_complete:true,qualification_granted:false}};const button=document.querySelector('#submit');button.disabled=true;button.textContent='正在保存…';try{{const response=await fetch('/submit',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify(body)}});const result=await response.json();if(!response.ok)throw new Error(result.message||result.error);button.textContent='已保存到项目';alert('验收结果已保存：'+result.responseFile)}}catch(error){{button.disabled=false;button.textContent='提交并保存到项目';alert('保存失败：'+error.message)}}}};</script></body></html>'''


if __name__ == "__main__":
    result = build()
    print(json.dumps({"status": "built", "itemCount": result["item_count"], "review": str(RUN_A / "review.html")}, ensure_ascii=False))
