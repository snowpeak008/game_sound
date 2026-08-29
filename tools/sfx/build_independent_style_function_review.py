#!/usr/bin/env python3
"""Build Batch 48's fixed 4-style x 4-function human review."""

from __future__ import annotations

import html
import json
import math
from pathlib import Path
from typing import Any
import wave

from build_system_interaction_role_repair_review import pcm24_metrics, require, sha256_file, write_json_atomic


ROOT = Path(__file__).resolve().parents[2]
RUN_A = ROOT / "outputs/sfx-batch48/independent-style-function-run-a"
RUN_B = ROOT / "outputs/sfx-batch48/independent-style-function-run-b"
PACKAGE_ID = "sfx-batch48-independent-style-functional-expansion-v1"
PURPOSE = "four_independent_styles_by_four_new_system_functions"
STYLES = ["soft_round--balanced", "crystal_tech--balanced", "mechanical_tactile--balanced", "warm_analog--balanced"]
EVENTS = ["save_complete", "undo_applied", "connection_established", "drag_drop_committed"]


def read_mono(path: Path) -> list[float]:
    with wave.open(str(path), "rb") as stream:
        require((stream.getnchannels(), stream.getsampwidth(), stream.getframerate()) == (2, 3, 48_000), f"{path.name}: PCM contract drift")
        raw = stream.readframes(stream.getnframes())
    channels = []
    for offset in range(0, len(raw), 3):
        value = raw[offset] | raw[offset + 1] << 8 | raw[offset + 2] << 16
        if value & 0x800000:
            value -= 0x1000000
        channels.append(value / 8_388_608.0)
    return [(channels[index] + channels[index + 1]) * 0.5 for index in range(0, len(channels), 2)]


def pollution_proxies(samples: list[float], regions: list[list[int]]) -> dict[str, Any]:
    active_mask = [False] * len(samples)
    for start_ms, end_ms in regions:
        start = start_ms * 48
        end = min(len(samples), end_ms * 48)
        active_mask[start:end] = [True] * (end - start)
    active = [value for value, allowed in zip(samples, active_mask) if allowed]
    outside_peak = max((abs(value) for value, allowed in zip(samples, active_mask) if not allowed), default=0.0)
    dc = sum(active) / max(1, len(active))
    nonzero_pairs = [(left, right) for left, right in zip(active, active[1:]) if abs(left) + abs(right) > 1e-7]
    zcr = sum((left < 0) != (right < 0) for left, right in nonzero_pairs) / max(1, len(nonzero_pairs))
    energy = sum(value * value for value in active)
    difference = sum((right - left) ** 2 for left, right in zip(active, active[1:]))
    return {
        "outside_planned_region_peak": round(outside_peak, 10),
        "active_dc_offset": round(dc, 10),
        "active_zero_crossing_rate": round(zcr, 8),
        "high_frequency_difference_ratio": round(difference / max(energy, 1e-15), 8),
        "automatic_pollution_proxy_passed": outside_peak <= 1e-7 and abs(dc) <= 0.002 and zcr <= 0.42 and difference / max(energy, 1e-15) <= 1.85,
    }


def absolute_correlation(left: list[float], right: list[float]) -> float:
    length = max(len(left), len(right))
    padded_left = left + [0.0] * (length - len(left))
    padded_right = right + [0.0] * (length - len(right))
    dot = sum(a * b for a, b in zip(padded_left, padded_right))
    norm_left = math.sqrt(sum(a * a for a in padded_left))
    norm_right = math.sqrt(sum(b * b for b in padded_right))
    return abs(dot) / max(norm_left * norm_right, 1e-15)


def build() -> dict[str, Any]:
    index = json.loads((RUN_A / "rust-index.json").read_text(encoding="utf-8"))
    require(index == json.loads((RUN_B / "rust-index.json").read_text(encoding="utf-8")), "Rust index is not deterministic")
    require(index["package_id"] == PACKAGE_ID and index["purpose"] == PURPOSE, "package identity drift")
    require((index["style_count"], index["new_function_count"], index["candidate_count"]) == (4, 4, 16), "matrix denominator drift")
    require(index["shared_complete_event_skeleton_used"] is False, "shared complete event skeleton is forbidden")
    require(index["style_specific_content_profiles_required"] is True, "style-specific content policy drift")
    require(index["random_seed_used"] is False and index["production_audio_modified"] is False, "candidate isolation drift")
    expected_order = [(event, style) for event in EVENTS for style in STYLES]
    require([(item["event_id"], item["style_id"]) for item in index["items"]] == expected_order, "matrix order drift")

    analysis_items = []
    public_items = []
    audio_hashes = set()
    samples_by_event: dict[str, list[tuple[str, list[float]]]] = {event: [] for event in EVENTS}
    for item in index["items"]:
        event_id, style_id = item["event_id"], item["style_id"]
        path_a, path_b = RUN_A / item["relative_path"], RUN_B / item["relative_path"]
        audio_sha256 = sha256_file(path_a)
        require(audio_sha256 == sha256_file(path_b), f"{event_id}/{style_id}: byte stability failed")
        require(audio_sha256 not in audio_hashes, f"{event_id}/{style_id}: duplicate audio")
        audio_hashes.add(audio_sha256)
        samples = read_mono(path_a)
        samples_by_event[event_id].append((style_id, samples))
        metrics = pcm24_metrics(path_a)
        pollution = pollution_proxies(samples, item["planned_activity_regions_ms"])
        require(pollution["automatic_pollution_proxy_passed"], f"{event_id}/{style_id}: automatic pollution proxy failed: {pollution}")
        require(len(item["candidate_activity_regions_ms"]) == item["expected_onset_count"], f"{event_id}/{style_id}: onset topology drift")
        analysis_items.append({**item, "audio_sha256": audio_sha256, "metrics": metrics, "pollution_proxies": pollution, "byte_stable": True})
        public_items.append({
            "item_id": item["item_id"], "event_id": event_id, "event_label_zh": item["event_label_zh"],
            "purpose_zh": item["purpose_zh"], "semantic_must_not_zh": item["semantic_must_not_zh"],
            "style_id": style_id, "style_label_zh": item["style_label_zh"], "style_intent_zh": item["style_intent_zh"],
            "pollution_must_not_zh": item["pollution_must_not_zh"], "content_logic_zh": item["content_logic_zh"],
            "audio_path": item["relative_path"], "audio_sha256": audio_sha256, "technical_passed": True,
        })

    correlations = []
    max_correlation = 0.0
    for event_id, candidates in samples_by_event.items():
        for left_index in range(len(candidates)):
            for right_index in range(left_index + 1, len(candidates)):
                value = absolute_correlation(candidates[left_index][1], candidates[right_index][1])
                max_correlation = max(max_correlation, value)
                correlations.append({"event_id": event_id, "left_style_id": candidates[left_index][0], "right_style_id": candidates[right_index][0], "absolute_waveform_correlation": round(value, 9)})
    require(max_correlation < 0.96, f"cross-style audio regressed to parameter variants: {max_correlation}")
    for event_id in EVENTS:
        event_items = [item for item in analysis_items if item["event_id"] == event_id]
        require(len({item["content_profile_id"] for item in event_items}) == 4, f"{event_id}: content profiles are not independent")
        require(len({item["event_structure_id"] for item in event_items}) == 4, f"{event_id}: event structures are not independent")
        require(len({json.dumps(item["planned_activity_regions_ms"]) for item in event_items}) == 4, f"{event_id}: timing skeleton was copied")

    automatic = {
        "schema_version": "1.0.0", "package_id": PACKAGE_ID, "purpose": PURPOSE,
        "items": analysis_items, "cross_style_correlations": correlations,
        "summary": {
            "style_count": 4, "new_function_count": 4, "candidate_count": 16,
            "technical_pass_count": 16, "byte_stable_count": 16, "unique_audio_count": 16,
            "independent_content_profile_event_count": 4, "independent_structure_event_count": 4,
            "independent_timing_skeleton_event_count": 4, "automatic_pollution_proxy_pass_count": 16,
            "max_absolute_cross_style_waveform_correlation": round(max_correlation, 9),
            "semantic_quality_granted_by_machine": False, "style_function_qualification_granted": False,
        },
    }
    write_json_atomic(RUN_A / "automatic-analysis.json", automatic)
    manifest = {
        "schema_version": "1.0.0", "package_id": PACKAGE_ID, "purpose": PURPOSE,
        "review_contract": "independent_style_function_v1",
        "selection_rule": "four_styles_by_four_new_functions_one_candidate_per_cell_no_extension",
        "automatic_analysis_sha256": sha256_file(RUN_A / "automatic-analysis.json"),
        "style_ids": STYLES, "event_ids": EVENTS, "item_count": 16, "items": public_items,
        "human_review_complete": False, "qualification_granted": False,
    }
    write_json_atomic(RUN_A / "review-manifest.json", manifest)
    (RUN_A / "review.html").write_text(review_html(manifest), encoding="utf-8")
    return manifest


def review_html(manifest: dict[str, Any]) -> str:
    style_labels = {item["style_id"]: item["style_label_zh"] for item in manifest["items"]}
    sections = []
    for event_id in EVENTS:
        event_items = [item for item in manifest["items"] if item["event_id"] == event_id]
        cards = []
        for item in event_items:
            item_id = item["item_id"]
            cards.append(f'''<article data-item="{item_id}"><h3>{html.escape(item["style_label_zh"])}</h3><p><b>风格目标：</b>{html.escape(item["style_intent_zh"])}<br><b>本风格的内容设计：</b>{html.escape(item["content_logic_zh"])}<br><b>功能禁止误读：</b>{html.escape(item["semantic_must_not_zh"])}<br><b>污染禁止项：</b>{html.escape(item["pollution_must_not_zh"])}</p><audio controls preload="metadata" src="{html.escape(item["audio_path"])}"></audio>
<fieldset><legend>功能表达</legend><label><input type="radio" name="{item_id}-function" value="pass">准确</label><label><input type="radio" name="{item_id}-function" value="fail">错误</label></fieldset>
<fieldset><legend>风格表达</legend><label><input type="radio" name="{item_id}-style" value="pass">成立</label><label><input type="radio" name="{item_id}-style" value="fail">不成立/奇怪</label></fieldset>
<fieldset><legend>内容逻辑</legend><label><input type="radio" name="{item_id}-logic" value="pass">合理闭合</label><label><input type="radio" name="{item_id}-logic" value="fail">混乱/不合理</label></fieldset>
<fieldset><legend>无污染</legend><label><input type="radio" name="{item_id}-clean" value="true">干净</label><label><input type="radio" name="{item_id}-clean" value="false">有杂音/无关声/刺耳污染</label></fieldset>
<label>舒适度 <select><option value="">请选择</option>{''.join(f'<option>{n}</option>' for n in range(1,6))}</select></label>
<fieldset><legend>可正式使用</legend><label><input type="radio" name="{item_id}-usable" value="true">能</label><label><input type="radio" name="{item_id}-usable" value="false">不能</label></fieldset><label>实际听感<textarea maxlength="500"></textarea></label></article>''')
        first = event_items[0]
        sections.append(f'''<section class="event"><h2>{html.escape(first["event_label_zh"])}</h2><p class="purpose"><b>统一功能结果：</b>{html.escape(first["purpose_zh"])}。下方四条必须功能相同，但声学内容不能是同一骨架换皮。</p><div class="grid">{''.join(cards)}</div></section>''')
    suites = ''.join(f'''<article class="suite" data-style="{style_id}"><h3>{html.escape(style_labels[style_id])}整套判断</h3>{''.join(f'<fieldset><legend>{legend}</legend><label><input type="radio" name="suite-{style_id}-{field}" value="true">是</label><label><input type="radio" name="suite-{style_id}-{field}" value="false">否</label></fieldset>' for field,legend in [("coherent","四个功能是否形成统一产品语言"),("independent","是否是独立设计而非其他风格换皮"),("clean","整套是否无污染"),("usable","整套是否可正式使用")])}<label>整套说明<textarea maxlength="500"></textarea></label></article>''' for style_id in STYLES)
    payload = json.dumps(manifest, ensure_ascii=False).replace("</", "<\\/")
    return f'''<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>独立风格与新功能音效验收</title><style>:root{{color-scheme:dark}}body{{font:15px system-ui;max-width:1500px;margin:24px auto;padding:0 18px;background:#0d1015;color:#edf1f7}}.notice,.event,article{{border:1px solid #465467;border-radius:12px;background:#151a21;padding:15px;margin:14px 0}}.grid{{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:14px}}.purpose{{font-size:17px}}audio,textarea{{display:block;width:100%;box-sizing:border-box;margin:9px 0}}fieldset{{border-color:#3c4653}}fieldset label{{margin-right:15px}}textarea{{min-height:64px}}button{{padding:13px 24px;font-weight:700}}#progress{{position:sticky;top:0;background:#0d1015;padding:10px;z-index:3;color:#9fc5ef}}@media(max-width:900px){{.grid{{grid-template-columns:1fr}}}}</style></head><body><h1>四种独立风格 × 四个新功能</h1><div class="notice">本轮共16条。请先按功能横向比较四个风格：功能结果必须一致，但声音内容必须独立。自动门禁已排除明显的削波、活动区外声音和高度相关换皮；“是否奇怪、是否污染、是否能用”仍以您的听感为准。允许任意单条或整套失败，提交后不会追加第17条。</div><div id="progress">单条 0 / 16 · 整套 0 / 4</div>{''.join(sections)}<h2>四套风格总评</h2><div class="grid">{suites}</div><button id="submit">提交并保存到项目</button><script>const manifest={payload};const cards=[...document.querySelectorAll('article[data-item]')],suites=[...document.querySelectorAll('article[data-style]')];function radio(name){{return document.querySelector(`input[name="${{name}}"]:checked`)}}function decision(card){{const id=card.dataset.item;return{{item_id:id,function_identity:radio(id+'-function')?.value||'',style_identity:radio(id+'-style')?.value||'',content_logic:radio(id+'-logic')?.value||'',pollution_absent:radio(id+'-clean')?radio(id+'-clean').value==='true':null,timbre_comfort:Number(card.querySelector('select').value||0),production_usable:radio(id+'-usable')?radio(id+'-usable').value==='true':null,notes:card.querySelector('textarea').value.trim()}}}}function itemComplete(d){{return ['pass','fail'].includes(d.function_identity)&&['pass','fail'].includes(d.style_identity)&&['pass','fail'].includes(d.content_logic)&&typeof d.pollution_absent==='boolean'&&d.timbre_comfort>=1&&typeof d.production_usable==='boolean'}}function suiteDecision(card){{const id=card.dataset.style;const value=f=>radio('suite-'+id+'-'+f);return{{style_id:id,suite_coherent:value('coherent')?value('coherent').value==='true':null,independent_not_copy:value('independent')?value('independent').value==='true':null,pollution_free:value('clean')?value('clean').value==='true':null,production_suite_usable:value('usable')?value('usable').value==='true':null,notes:card.querySelector('textarea').value.trim()}}}}function suiteComplete(d){{return [d.suite_coherent,d.independent_not_copy,d.pollution_free,d.production_suite_usable].every(v=>typeof v==='boolean')}}function update(){{document.querySelector('#progress').textContent=`单条 ${{cards.map(decision).filter(itemComplete).length}} / 16 · 整套 ${{suites.map(suiteDecision).filter(suiteComplete).length}} / 4`}}document.addEventListener('change',update);document.querySelector('#submit').onclick=async()=>{{const decisions=cards.map(decision),style_assessments=suites.map(suiteDecision);let missing=decisions.findIndex(d=>!itemComplete(d));if(missing>=0){{alert('请完成全部16条单项判断');cards[missing].scrollIntoView();return}}missing=style_assessments.findIndex(d=>!suiteComplete(d));if(missing>=0){{alert('请完成四套风格总评');suites[missing].scrollIntoView();return}}const body={{schema_version:'1.0.0',package_id:manifest.package_id,purpose:manifest.purpose,reviewer:{{kind:'human',reviewed_at_utc:new Date().toISOString()}},decisions,style_assessments,human_review_complete:true,qualification_granted:false}};const button=document.querySelector('#submit');button.disabled=true;button.textContent='正在保存…';try{{const response=await fetch('/submit',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify(body)}});const result=await response.json();if(!response.ok)throw new Error(result.message||result.error);button.textContent='已保存到项目';alert('验收结果已保存：'+result.responseFile)}}catch(error){{button.disabled=false;button.textContent='提交并保存到项目';alert('保存失败：'+error.message)}}}};</script></body></html>'''


if __name__ == "__main__":
    result = build()
    print(json.dumps({"status": "built", "itemCount": result["item_count"], "review": str(RUN_A / "review.html")}, ensure_ascii=False))
