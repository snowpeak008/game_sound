#!/usr/bin/env python3
"""Build the fixed Batch 44 two-family system-interaction review package."""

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
RUN_A = ROOT / "outputs/sfx-batch44/sonic-family-run-a"
RUN_B = ROOT / "outputs/sfx-batch44/sonic-family-run-b"
PACKAGE_ID = "sfx-batch44-system-interaction-sonic-family-ab-v1"
PURPOSE = "bounded_two_family_full_suite_human_selection"
EVENTS = [
    "toggle_on", "toggle_off", "panel_open", "panel_close", "hover",
    "progress_increment", "workflow_step_advanced", "delete_commit", "denied", "achievement",
]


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


def pcm24(path: Path) -> tuple[dict[str, Any], list[float]]:
    with wave.open(str(path), "rb") as stream:
        channels = stream.getnchannels()
        width = stream.getsampwidth()
        rate = stream.getframerate()
        frames = stream.getnframes()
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
    return ({
        "frames": frames,
        "duration_ms": round(frames * 1000 / rate, 6),
        "peak_dbfs": round(20 * math.log10(peak), 6),
        "rms_dbfs": round(20 * math.log10(max(rms, 1e-12)), 6),
        "clip_sample_count": clip_count,
        "sample_rate_hz": rate,
        "channels": channels,
        "sample_width_bits": width * 8,
    }, values)


def correlation(left: list[float], right: list[float]) -> float:
    require(len(left) == len(right) and left, "correlation length drift")
    left_mean = sum(left) / len(left)
    right_mean = sum(right) / len(right)
    numerator = sum((a - left_mean) * (b - right_mean) for a, b in zip(left, right))
    left_power = sum((a - left_mean) ** 2 for a in left)
    right_power = sum((b - right_mean) ** 2 for b in right)
    return numerator / math.sqrt(left_power * right_power)


def build(run_a: Path = RUN_A, run_b: Path = RUN_B) -> dict[str, Any]:
    index_a_path = run_a / "rust-index.json"
    index_b_path = run_b / "rust-index.json"
    index = json.loads(index_a_path.read_text(encoding="utf-8"))
    require(index == json.loads(index_b_path.read_text(encoding="utf-8")), "Rust index is not deterministic")
    require(index["package_id"] == PACKAGE_ID and index["purpose"] == PURPOSE, "package identity drift")
    require(index["production_audio_modified"] is False, "production audio must remain untouched")
    require(index["model_generation_used"] is False and index["external_asset_used"] is False, "candidate supply chain drift")
    require(index["family_count"] == 2 and len(index["families"]) == 2, "family denominator drift")
    require(index["event_count_per_family"] == 10, "event denominator drift")

    blind = run_a / "blind"
    require(not blind.exists(), "blind review package already exists")
    blind.mkdir()
    family_items: list[dict[str, dict[str, Any]]] = []
    family_fingerprints = []
    family_dimensions = []
    all_hashes = set()
    analysis_items = []
    for family in index["families"]:
        items = family["items"]
        require([item["event_id"] for item in items] == EVENTS, "family event order drift")
        fingerprints = {item["family_fingerprint_sha256"] for item in items}
        dimensions = {tuple(item["shared_dimension_ids"]) for item in items}
        require(len(fingerprints) == 1 and len(dimensions) == 1, "shared family identity drift across events")
        dimension_tuple = next(iter(dimensions))
        require(len(dimension_tuple) == 5 and len(set(dimension_tuple)) == 5, "five shared dimensions are incomplete")
        family_fingerprints.append(next(iter(fingerprints)))
        family_dimensions.append(dimension_tuple)
        by_event = {}
        for item in items:
            source_a = run_a / item["relative_path"]
            source_b = run_b / item["relative_path"]
            media_sha256 = sha256_file(source_a)
            require(media_sha256 == sha256_file(source_b), f"{item['event_id']}: bytes are not stable")
            require(media_sha256 not in all_hashes, f"duplicate candidate audio: {item['event_id']}")
            all_hashes.add(media_sha256)
            metrics, samples = pcm24(source_a)
            by_event[item["event_id"]] = {**item, "audio_sha256": media_sha256, "metrics": metrics, "samples": samples}
        family_items.append(by_event)
    require(family_fingerprints[0] != family_fingerprints[1], "family fingerprints must differ")
    require(all(a != b for a, b in zip(family_dimensions[0], family_dimensions[1])), "all five family dimensions must differ")

    pairs = []
    correlations = []
    for index_value, event_id in enumerate(EVENTS, start=1):
        item_a = family_items[0][event_id]
        item_b = family_items[1][event_id]
        require(item_a["event_structure_id"] == item_b["event_structure_id"], f"{event_id}: event structure drift")
        require(item_a["frames"] == item_b["frames"], f"{event_id}: duration drift")
        coefficient = correlation(item_a.pop("samples"), item_b.pop("samples"))
        require(abs(coefficient) < 0.995, f"{event_id}: families collapse to a near-identical waveform")
        correlations.append(abs(coefficient))
        path_a = f"blind/{index_value:02}-{event_id}-A.wav"
        path_b = f"blind/{index_value:02}-{event_id}-B.wav"
        shutil.copyfile(run_a / item_a["relative_path"], run_a / path_a)
        shutil.copyfile(run_a / item_b["relative_path"], run_a / path_b)
        pairs.append({
            "pair_id": f"sonic-family-{event_id}",
            "event_id": event_id,
            "label_zh": item_a["label_zh"],
            "purpose_zh": item_a["purpose_zh"],
            "sound_logic_zh": item_a["sound_logic_zh"],
            "must_not_zh": item_a["must_not_zh"],
            "variants": {
                "A": {"audio_path": path_a, "audio_sha256": item_a["audio_sha256"]},
                "B": {"audio_path": path_b, "audio_sha256": item_b["audio_sha256"]},
            },
        })
        analysis_items.append({
            "event_id": event_id,
            "event_structure_id": item_a["event_structure_id"],
            "absolute_waveform_correlation": round(abs(coefficient), 9),
            "A": {key: value for key, value in item_a.items() if key not in {"label_zh", "purpose_zh", "sound_logic_zh", "must_not_zh"}},
            "B": {key: value for key, value in item_b.items() if key not in {"label_zh", "purpose_zh", "sound_logic_zh", "must_not_zh"}},
        })

    automatic = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "family_side_mapping": {
            "A": index["families"][0]["family_id"],
            "B": index["families"][1]["family_id"],
        },
        "family_fingerprint_sha256": {"A": family_fingerprints[0], "B": family_fingerprints[1]},
        "shared_dimension_ids": {"A": family_dimensions[0], "B": family_dimensions[1]},
        "items": analysis_items,
        "summary": {
            "family_count": 2,
            "event_count_per_family": 10,
            "technical_pass_count": 20,
            "byte_stable_count": 20,
            "unique_audio_count": 20,
            "shared_family_identity_pass_count": 2,
            "frozen_event_structure_pair_pass_count": 10,
            "five_dimension_difference_passed": True,
            "max_absolute_cross_family_waveform_correlation": round(max(correlations), 9),
            "semantic_quality_granted_by_machine": False,
            "suite_style_standard_granted": False,
        },
    }
    write_json_atomic(run_a / "automatic-analysis.json", automatic)
    manifest = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "review_contract": "sonic_family_ab_v1",
        "selection_rule": "two_anonymous_complete_families_times_ten_frozen_events_no_extension",
        "automatic_analysis_sha256": sha256_file(run_a / "automatic-analysis.json"),
        "pair_count": 10,
        "pairs": pairs,
        "human_review_complete": False,
        "qualification_granted": False,
    }
    write_json_atomic(run_a / "review-manifest.json", manifest)
    (run_a / "review.html").write_text(review_html(manifest), encoding="utf-8")
    return manifest


def review_html(manifest: dict[str, Any]) -> str:
    cards = []
    for index_value, pair in enumerate(manifest["pairs"], start=1):
        variants = []
        for side in ("A", "B"):
            variants.append(f'''<div class="variant"><h3>套装 {side}</h3><audio controls preload="metadata" src="{html.escape(pair["variants"][side]["audio_path"])}"></audio>
<fieldset><legend>用途表达</legend><label><input type="radio" name="{pair['pair_id']}-{side}-semantic" value="pass">准确</label><label><input type="radio" name="{pair['pair_id']}-{side}-semantic" value="fail">不准确</label></fieldset>
<fieldset><legend>动作结构</legend><label><input type="radio" name="{pair['pair_id']}-{side}-structure" value="pass">顺畅闭合</label><label><input type="radio" name="{pair['pair_id']}-{side}-structure" value="fail">有错/多余</label></fieldset>
<label>舒适度 <select data-side="{side}"><option value="">请选择</option>{''.join(f'<option>{n}</option>' for n in range(1,6))}</select></label>
<fieldset><legend>单条可正式使用</legend><label><input type="radio" name="{pair['pair_id']}-{side}-usable" value="true">能</label><label><input type="radio" name="{pair['pair_id']}-{side}-usable" value="false">不能</label></fieldset></div>''')
        cards.append(f'''<section data-pair="{pair['pair_id']}"><h2>{index_value}. {html.escape(pair['label_zh'])}</h2><p><b>目的：</b>{html.escape(pair['purpose_zh'])}<br><b>声音逻辑：</b>{html.escape(pair['sound_logic_zh'])}<br><b>禁止误读：</b>{html.escape(pair['must_not_zh'])}</p><div class="grid">{''.join(variants)}</div><label>本组实际听感与问题<textarea maxlength="500"></textarea></label></section>''')
    payload = json.dumps(manifest, ensure_ascii=False).replace("</", "<\\/")
    return f'''<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>系统音效统一家族 A/B</title><style>:root{{color-scheme:dark}}body{{font:16px system-ui;max-width:1120px;margin:28px auto;padding:0 20px;background:#0d1015;color:#edf1f7}}.notice,.suite,section{{border:1px solid #465467;border-radius:12px;background:#151a21;padding:18px;margin:20px 0}}.grid{{display:grid;grid-template-columns:1fr 1fr;gap:14px}}.variant{{border:1px solid #394452;border-radius:10px;padding:14px}}audio,textarea{{display:block;width:100%;box-sizing:border-box;margin:10px 0}}fieldset{{border-color:#3c4653}}fieldset label{{margin-right:18px}}textarea{{min-height:70px}}button{{padding:12px 22px;font-weight:700}}#progress{{position:sticky;top:0;background:#0d1015;padding:10px 0;color:#9fc5ef}}@media(max-width:760px){{.grid{{grid-template-columns:1fr}}}}</style></head><body><h1>系统音效统一声音家族：固定 A/B</h1><div class="notice">套装 A 与 B 各自都用同一个声音家族覆盖全部10个事件，不是逐条随意换音色，也不是只改音高/响度。请先逐项判断事件是否仍正确，最后再判断整套是否像同一个产品。两套都可以失败；提交后不会自动追加。</div><div id="progress">已完成 0 / 10</div>{''.join(cards)}<div class="suite"><h2>整套判断</h2>{''.join(f'''<fieldset><legend>套装 {side}</legend><label><input type="radio" name="suite-{side}-coherent" value="true">风格统一</label><label><input type="radio" name="suite-{side}-coherent" value="false">仍不统一</label><br><label><input type="radio" name="suite-{side}-distinct" value="true">事件区分保留</label><label><input type="radio" name="suite-{side}-distinct" value="false">事件混淆</label><br><label><input type="radio" name="suite-{side}-usable" value="true">整套可正式使用</label><label><input type="radio" name="suite-{side}-usable" value="false">整套不可用</label></fieldset>''' for side in ('A','B'))}<fieldset><legend>最终偏好</legend>{''.join(f'<label><input type="radio" name="suite-preference" value="{value}">{label}</label>' for value,label in [('A','套装A'),('B','套装B'),('both','两套都可'),('neither','两套都不可')])}</fieldset><label>整套风格说明<textarea id="suite-notes" maxlength="500"></textarea></label></div><button id="submit">提交并保存到项目</button><script>const manifest={payload};const sections=[...document.querySelectorAll('section')];function variant(section,side){{const id=section.dataset.pair;return{{semantic_identity:section.querySelector(`input[name="${{id}}-${{side}}-semantic"]:checked`)?.value||'',event_structure:section.querySelector(`input[name="${{id}}-${{side}}-structure"]:checked`)?.value||'',timbre_comfort:Number(section.querySelector(`select[data-side="${{side}}"]`).value||0),production_usable:section.querySelector(`input[name="${{id}}-${{side}}-usable"]:checked`)?.value==='true'}}}}function decision(section){{return{{pair_id:section.dataset.pair,variants:{{A:variant(section,'A'),B:variant(section,'B')}},notes:section.querySelector('textarea').value.trim()}}}}function complete(d){{return ['A','B'].every(s=>['pass','fail'].includes(d.variants[s].semantic_identity)&&['pass','fail'].includes(d.variants[s].event_structure)&&d.variants[s].timbre_comfort>=1&&sectionBoolean(d,s))}}function sectionBoolean(d,s){{const section=document.querySelector(`[data-pair="${{d.pair_id}}"]`);return !!section.querySelector(`input[name="${{d.pair_id}}-${{s}}-usable"]:checked`)}}function suiteSide(side){{const value=name=>document.querySelector(`input[name="suite-${{side}}-${{name}}"]:checked`)?.value;return{{style_coherent:value('coherent')==='true',event_distinctions_preserved:value('distinct')==='true',production_suite_usable:value('usable')==='true'}}}}function suiteComplete(){{return ['A','B'].every(s=>['coherent','distinct','usable'].every(n=>document.querySelector(`input[name="suite-${{s}}-${{n}}"]:checked`)))&&document.querySelector('input[name="suite-preference"]:checked')}}function update(){{document.querySelector('#progress').textContent=`已完成 ${{sections.map(decision).filter(complete).length}} / 10`}}document.addEventListener('change',update);document.querySelector('#submit').onclick=async()=>{{const decisions=sections.map(decision);const missing=decisions.findIndex(d=>!complete(d));if(missing>=0){{alert('请完成全部10组的必选项');sections[missing].scrollIntoView();return}}if(!suiteComplete()){{alert('请完成最后的整套判断');return}}const body={{schema_version:'1.0.0',package_id:manifest.package_id,purpose:manifest.purpose,reviewer:{{kind:'human',reviewed_at_utc:new Date().toISOString()}},decisions,suite_assessment:{{A:suiteSide('A'),B:suiteSide('B'),preference:document.querySelector('input[name="suite-preference"]:checked').value,notes:document.querySelector('#suite-notes').value.trim()}},human_review_complete:true,qualification_granted:false}};const button=document.querySelector('#submit');button.disabled=true;button.textContent='正在保存…';try{{const response=await fetch('/submit',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify(body)}});const result=await response.json();if(!response.ok)throw new Error(result.message||result.error);button.textContent='已保存到项目';alert('验收结果已保存：'+result.responseFile)}}catch(error){{button.disabled=false;button.textContent='提交并保存到项目';alert('保存失败：'+error.message)}}}};</script></body></html>'''


if __name__ == "__main__":
    result = build()
    print(json.dumps({"status": "built", "pairCount": result["pair_count"], "review": str(RUN_A / "review.html")}, ensure_ascii=False))
