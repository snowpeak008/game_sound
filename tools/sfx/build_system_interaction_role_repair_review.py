#!/usr/bin/env python3
"""Build the fixed five-item Batch 45 role-repair review."""

from __future__ import annotations

import hashlib
import html
import json
import math
from pathlib import Path
import shutil
from typing import Any
import wave


ROOT = Path(__file__).resolve().parents[2]
RUN_A = ROOT / "outputs/sfx-batch45/a-family-role-repair-run-a"
RUN_B = ROOT / "outputs/sfx-batch45/a-family-role-repair-run-b"
BATCH42 = ROOT / "outputs/sfx-batch42/remaining-core-run-a"
BATCH44 = ROOT / "outputs/sfx-batch44/sonic-family-run-a"
PACKAGE_ID = "sfx-batch45-system-interaction-a-family-role-repair-v1"
PURPOSE = "five_single_candidate_role_repairs_against_batch42_production"
EVENTS = ["toggle_on", "toggle_off", "hover", "progress_increment", "workflow_step_advanced"]
PRODUCTION_FILES = {
    "toggle_on": "01-toggle_on.wav",
    "toggle_off": "02-toggle_off.wav",
    "hover": "05-hover.wav",
    "progress_increment": "06-progress_increment.wav",
    "workflow_step_advanced": "07-workflow_step_advanced.wav",
}
ACCEPTED_A_EVENTS = ["panel_open", "panel_close", "delete_commit", "denied", "achievement"]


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


def pcm24_metrics(path: Path) -> dict[str, Any]:
    with wave.open(str(path), "rb") as stream:
        channels, width, rate, frames = stream.getnchannels(), stream.getsampwidth(), stream.getframerate(), stream.getnframes()
        raw = stream.readframes(frames)
    require((channels, width, rate) == (2, 3, 48_000), f"{path.name}: PCM24 contract drift")
    require(len(raw) == frames * 6 and frames > 0, f"{path.name}: frame closure drift")
    values = []
    clip_count = 0
    for offset in range(0, len(raw), 3):
        value = raw[offset] | raw[offset + 1] << 8 | raw[offset + 2] << 16
        if value & 0x800000:
            value -= 0x1000000
        values.append(value / 8_388_608.0)
        clip_count += int(abs(value) >= 8_388_607)
    peak = max(abs(value) for value in values)
    rms = math.sqrt(sum(value * value for value in values) / len(values))
    require(peak > 0.001 and clip_count == 0, f"{path.name}: silence or clipping")
    return {
        "frames": frames,
        "duration_ms": round(frames * 1000 / rate, 6),
        "peak_dbfs": round(20 * math.log10(peak), 6),
        "rms_dbfs": round(20 * math.log10(max(rms, 1e-12)), 6),
        "clip_sample_count": clip_count,
        "sample_rate_hz": rate,
        "channels": channels,
        "sample_width_bits": width * 8,
    }


def build() -> dict[str, Any]:
    index_a_path = RUN_A / "rust-index.json"
    index_b_path = RUN_B / "rust-index.json"
    index = json.loads(index_a_path.read_text(encoding="utf-8"))
    require(index == json.loads(index_b_path.read_text(encoding="utf-8")), "Rust repair index is not deterministic")
    require(index["package_id"] == PACKAGE_ID and index["purpose"] == PURPOSE, "package identity drift")
    require(index["candidate_count"] == 5 and len(index["items"]) == 5, "fixed denominator drift")
    require(index["production_audio_modified"] is False, "production audio must remain unchanged")
    require(index["retired_b_family_used"] is False and index["third_family_created"] is False, "Batch44 stop rule drift")
    require([item["event_id"] for item in index["items"]] == EVENTS, "repair event order drift")

    batch44_analysis = json.loads((BATCH44 / "automatic-analysis.json").read_text(encoding="utf-8"))
    batch44_human = json.loads((BATCH44 / "human-response.json").read_text(encoding="utf-8"))
    a_fingerprint = batch44_analysis["family_fingerprint_sha256"]["A"]
    human_by_event = {decision["pair_id"].removeprefix("sonic-family-"): decision for decision in batch44_human["decisions"]}
    reference_dir = RUN_A / "accepted-a-reference"
    require(not reference_dir.exists(), "review reference package already exists")
    reference_dir.mkdir()
    reference_items = []
    analysis_by_event = {item["event_id"]: item for item in batch44_analysis["items"]}
    for position, event_id in enumerate(ACCEPTED_A_EVENTS, start=1):
        require(human_by_event[event_id]["variants"]["A"]["production_usable"] is True, f"{event_id}: A reference was not human accepted")
        source = BATCH44 / analysis_by_event[event_id]["A"]["relative_path"]
        expected_sha = analysis_by_event[event_id]["A"]["audio_sha256"]
        require(sha256_file(source) == expected_sha, f"{event_id}: A reference bytes drift")
        relative_path = f"accepted-a-reference/{position:02}-{event_id}.wav"
        shutil.copyfile(source, RUN_A / relative_path)
        reference_items.append({"event_id": event_id, "audio_path": relative_path, "audio_sha256": expected_sha})

    public_items = []
    analysis_items = []
    hashes = set()
    for item in index["items"]:
        event_id = item["event_id"]
        require(item["family_id"] == "coherent-clear-resonant-v1", f"{event_id}: wrong family")
        require(item["family_fingerprint_sha256"] == a_fingerprint, f"{event_id}: A family fingerprint drift")
        require(item["production_activity_regions_ms"] == item["candidate_activity_regions_ms"], f"{event_id}: production timeline mismatch")
        production_path = BATCH42 / PRODUCTION_FILES[event_id]
        require(sha256_file(production_path) == item["production_audio_sha256"], f"{event_id}: production evidence rebinding")
        path_a = RUN_A / item["relative_path"]
        path_b = RUN_B / item["relative_path"]
        media_sha256 = sha256_file(path_a)
        require(media_sha256 == sha256_file(path_b), f"{event_id}: repair bytes are not stable")
        require(media_sha256 not in hashes, f"{event_id}: duplicate repair audio")
        hashes.add(media_sha256)
        metrics = pcm24_metrics(path_a)
        public_items.append({
            "item_id": item["item_id"],
            "event_id": event_id,
            "label_zh": item["label_zh"],
            "purpose_zh": item["purpose_zh"],
            "sound_logic_zh": item["sound_logic_zh"],
            "repair_goal_zh": item["repair_goal_zh"],
            "must_not_zh": item["must_not_zh"],
            "audio_path": item["relative_path"],
            "audio_sha256": media_sha256,
            "technical_passed": True,
        })
        analysis_items.append({**item, "audio_sha256": media_sha256, "metrics": metrics, "byte_stable": True})

    automatic = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "batch42_human_response_sha256": "9b2bec7c32af7326777b5ed3af0d4440f6c0a4e35030d0283f9c60ab70f2469b",
        "batch44_human_response_sha256": sha256_file(BATCH44 / "human-response.json"),
        "a_family_fingerprint_sha256": a_fingerprint,
        "accepted_a_reference_count": 5,
        "accepted_a_references": reference_items,
        "items": analysis_items,
        "summary": {
            "candidate_count": 5,
            "technical_pass_count": 5,
            "byte_stable_count": 5,
            "unique_audio_count": 5,
            "production_sha_binding_pass_count": 5,
            "production_activity_timeline_pass_count": 5,
            "a_family_identity_pass_count": 5,
            "retired_b_family_used": False,
            "third_family_created": False,
            "semantic_quality_granted_by_machine": False,
            "suite_style_standard_granted": False,
        },
    }
    write_json_atomic(RUN_A / "automatic-analysis.json", automatic)
    manifest = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "review_contract": "role_repair_v1",
        "selection_rule": "five_failed_a_cells_one_candidate_each_no_extension",
        "automatic_analysis_sha256": sha256_file(RUN_A / "automatic-analysis.json"),
        "accepted_a_references": reference_items,
        "item_count": 5,
        "items": public_items,
        "human_review_complete": False,
        "qualification_granted": False,
    }
    write_json_atomic(RUN_A / "review-manifest.json", manifest)
    (RUN_A / "review.html").write_text(review_html(manifest), encoding="utf-8")
    return manifest


def review_html(manifest: dict[str, Any]) -> str:
    references = "".join(f'''<div><b>{html.escape(item["event_id"])}</b><audio controls preload="metadata" src="{html.escape(item["audio_path"])}"></audio></div>''' for item in manifest["accepted_a_references"])
    cards = []
    for index_value, item in enumerate(manifest["items"], start=1):
        item_id = item["item_id"]
        cards.append(f'''<article data-item="{item_id}"><h2>{index_value}. {html.escape(item["label_zh"])}</h2><p><b>用途：</b>{html.escape(item["purpose_zh"])}<br><b>冻结逻辑：</b>{html.escape(item["sound_logic_zh"])}<br><b>本次只修：</b>{html.escape(item["repair_goal_zh"])}<br><b>禁止误读：</b>{html.escape(item["must_not_zh"])}</p><audio controls preload="metadata" src="{html.escape(item["audio_path"])}"></audio>
<fieldset><legend>用途表达</legend><label><input type="radio" name="{item_id}-semantic" value="pass">准确</label><label><input type="radio" name="{item_id}-semantic" value="fail">不准确</label></fieldset>
<fieldset><legend>动作结构</legend><label><input type="radio" name="{item_id}-structure" value="pass">顺畅闭合</label><label><input type="radio" name="{item_id}-structure" value="fail">有错/多余</label></fieldset>
<label>舒适度 <select data-field="comfort"><option value="">请选择</option>{''.join(f'<option>{n}</option>' for n in range(1,6))}</select></label>
<fieldset><legend>单条可正式使用</legend><label><input type="radio" name="{item_id}-usable" value="true">能</label><label><input type="radio" name="{item_id}-usable" value="false">不能</label></fieldset>
<fieldset><legend>是否仍属于上方A家族的产品风格</legend><label><input type="radio" name="{item_id}-family" value="true">属于</label><label><input type="radio" name="{item_id}-family" value="false">不属于</label></fieldset><label>实际听感与问题<textarea maxlength="500"></textarea></label></article>''')
    payload = json.dumps(manifest, ensure_ascii=False).replace("</", "<\\/")
    return f'''<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>A家族角色层定点修复</title><style>:root{{color-scheme:dark}}body{{font:16px system-ui;max-width:980px;margin:28px auto;padding:0 20px;background:#0d1015;color:#edf1f7}}.notice,.references,article{{border:1px solid #465467;border-radius:12px;background:#151a21;padding:18px;margin:20px 0}}.references{{display:grid;grid-template-columns:repeat(auto-fit,minmax(260px,1fr));gap:12px}}audio,textarea{{display:block;width:100%;box-sizing:border-box;margin:10px 0}}fieldset{{border-color:#3c4653}}fieldset label{{margin-right:20px}}textarea{{min-height:74px}}button{{padding:12px 22px;font-weight:700}}#progress{{position:sticky;top:0;background:#0d1015;padding:10px 0;color:#9fc5ef}}</style></head><body><h1>A家族事件角色层：固定5条</h1><div class="notice">上轮通过的5条A音效保持原字节并列在下方作为可选风格参考。本轮只有5条、每条1个候选；不会生成B或第三套，也不会在失败后自动追加。</div><h2>已通过的A家族参考（按需回听）</h2><div class="references">{references}</div><div id="progress">已完成 0 / 5</div>{''.join(cards)}<button id="submit">提交并保存到项目</button><script>const manifest={payload};const cards=[...document.querySelectorAll('article')];function decision(card){{const id=card.dataset.item;const checked=s=>card.querySelector(`input[name="${{id}}-${{s}}"]:checked`);return{{item_id:id,semantic_identity:checked('semantic')?.value||'',event_structure:checked('structure')?.value||'',timbre_comfort:Number(card.querySelector('select').value||0),production_usable:checked('usable')?checked('usable').value==='true':null,a_family_match:checked('family')?checked('family').value==='true':null,notes:card.querySelector('textarea').value.trim()}}}}function complete(d){{return ['pass','fail'].includes(d.semantic_identity)&&['pass','fail'].includes(d.event_structure)&&d.timbre_comfort>=1&&typeof d.production_usable==='boolean'&&typeof d.a_family_match==='boolean'}}function update(){{document.querySelector('#progress').textContent=`已完成 ${{cards.map(decision).filter(complete).length}} / 5`}}document.addEventListener('change',update);document.querySelector('#submit').onclick=async()=>{{const decisions=cards.map(decision);const missing=decisions.findIndex(d=>!complete(d));if(missing>=0){{alert('请完成全部5条必选项');cards[missing].scrollIntoView();return}}const body={{schema_version:'1.0.0',package_id:manifest.package_id,purpose:manifest.purpose,reviewer:{{kind:'human',reviewed_at_utc:new Date().toISOString()}},decisions,human_review_complete:true,qualification_granted:false}};const button=document.querySelector('#submit');button.disabled=true;button.textContent='正在保存…';try{{const response=await fetch('/submit',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify(body)}});const result=await response.json();if(!response.ok)throw new Error(result.message||result.error);button.textContent='已保存到项目';alert('验收结果已保存：'+result.responseFile)}}catch(error){{button.disabled=false;button.textContent='提交并保存到项目';alert('保存失败：'+error.message)}}}};</script></body></html>'''


if __name__ == "__main__":
    result = build()
    print(json.dumps({"status": "built", "itemCount": result["item_count"], "review": str(RUN_A / "review.html")}, ensure_ascii=False))
