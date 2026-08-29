#!/usr/bin/env python3
"""Build the one fixed eight-item Batch 22 final human review."""

from __future__ import annotations

import hashlib
import html
import json
from pathlib import Path
import shutil
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
MATRIX = ROOT / "outputs/sfx-batch22/system-interaction-v2-matrix-run-a"
ANALYSIS = ROOT / "outputs/sfx-batch22/system-interaction-v2-automatic-analysis.json"
OUTPUT = ROOT / "outputs/sfx-batch22/system-interaction-v2-final-review-v1"
PACKAGE_ID = "sfx-batch22-system-interaction-v2-final-review-v1"
PURPOSE = "single_terminal_eight_item_system_interaction_v2_review"

PAIRS: tuple[dict[str, Any], ...] = (
    {"pair_id":"pointer-feedback-repair","label_zh":"指针与按压修复","variants":(
        ("A","hover","neutral_clear--balanced","悬停提示 · 中性清晰","应是极短、轻微但有空气边缘和软触点的悬停反馈，不像完成音。"),
        ("B","select","neutral_clear--balanced","按下选择 · 中性清晰","应有一次清晰触点和按钮实体回馈，比悬停更扎实，不像纯音。"),
    )},
    {"pair_id":"progress-delete-repair","label_zh":"步进与删除修复","variants":(
        ("A","progress_tick","neutral_clear--balanced","进度步进 · 中性清晰","应像一次可重复使用的机械/队列步进，但本样本只发生一次，不能像流程完成。"),
        ("B","delete_commit","neutral_clear--balanced","删除已执行 · 中性清晰","应有短促消解过程和低位终止，像对象被移除，不像普通错误。"),
    )},
    {"pair_id":"low-comfort-repair","label_zh":"低舒适度修复","variants":(
        ("A","toggle_on","neutral_clear--balanced","开关开启 · 中性清晰","两段上行并带开关触点和落位，含义清晰，质感不应只是两个简单音调。"),
        ("B","panel_close","neutral_clear--balanced","面板关闭 · 中性清晰","三段下行收束并带轻微移动材质，结尾干净，不像错误警报。"),
    )},
    {"pair_id":"cross-style-stress","label_zh":"跨风格压力检查","variants":(
        ("A","notification","luxury_glass--balanced","普通通知 · 精致玻璃","单次通知含义必须保留；玻璃泛音应精致舒适，不能变成刺耳奖励音。"),
        ("B","achievement","cyber_glitch--balanced","成就解锁 · 赛博故障","多段上行奖励结构必须清楚；故障纹理不能破坏开始、过程和高位结束。"),
    )},
)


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


def build(output: Path = OUTPUT) -> dict[str, Any]:
    require(not output.exists(), "final review output already exists")
    analysis = json.loads(ANALYSIS.read_text(encoding="utf-8"))
    require(analysis["expected_item_count"] == 224, "automatic denominator drift")
    require(analysis["summary"]["automatic_gate_passed"] is True, "automatic gate not passed")
    require(analysis["qualification_granted"] is False, "analysis pre-grants qualification")
    index = json.loads((MATRIX / "rust-index.json").read_text(encoding="utf-8"))
    by_identity = {(item["event_id"], item["style_id"]): item for item in index["items"]}
    output.mkdir(parents=True)
    public_pairs = []
    private_pairs = []
    cards = []
    seen = set()
    for pair in PAIRS:
        public_variants = {}
        private_variants = {}
        variant_cards = []
        for side, event_id, style_id, label, expectation in pair["variants"]:
            require((event_id, style_id) not in seen, "final review identity duplicated")
            seen.add((event_id, style_id))
            item = by_identity[(event_id, style_id)]
            source = MATRIX / item["relative_path"]
            filename = f"{len(seen):02d}-{event_id}.wav"
            destination = output / filename
            shutil.copyfile(source, destination)
            audio_hash = sha256_file(destination)
            public_variants[side] = {
                "token": f"{pair['pair_id']}-{side.lower()}",
                "label_zh": label,
                "expectation_zh": expectation,
                "audio_path": filename,
                "audio_sha256": audio_hash,
                "technical_passed": True,
            }
            private_variants[side] = {
                "event_id": event_id,
                "style_id": style_id,
                "source_relative_path": item["relative_path"],
                "source_audio_sha256": audio_hash,
            }
            variant_cards.append(variant_html(pair["pair_id"], side, label, expectation, filename))
        public_pairs.append({"pair_id":pair["pair_id"],"label_zh":pair["label_zh"],"variants":public_variants})
        private_pairs.append({"pair_id":pair["pair_id"],"variants":private_variants})
        cards.append(pair_html(pair, "".join(variant_cards)))
    require(len(seen) == 8, "final review denominator drift")
    public = {
        "schema_version":"1.0.0",
        "package_id":PACKAGE_ID,
        "purpose":PURPOSE,
        "selection_rule":"eight_predeclared_items_after_224_automatic_gate_no_extension",
        "automatic_analysis_sha256":sha256_file(ANALYSIS),
        "pair_count":4,
        "item_count":8,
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
    page = REVIEW_HTML.replace("__CARDS__", "".join(cards)).replace(
        "__MANIFEST__", json.dumps(public, ensure_ascii=False).replace("</", "<\\/")
    )
    (output / "review.html").write_text(page, encoding="utf-8")
    return public


def variant_html(pair_id: str, side: str, label: str, expectation: str, filename: str) -> str:
    return (
        f'<div class="variant"><h3>{side} · {html.escape(label)}</h3><p>{html.escape(expectation)}</p>'
        f'<audio controls preload="metadata" src="{html.escape(filename)}"></audio>'
        f'<fieldset><legend>是否适合作为“{html.escape(label)}”？</legend><label><input type="radio" name="{pair_id}-{side}-semantic" value="pass">适合</label><label><input type="radio" name="{pair_id}-{side}-semantic" value="fail">不适合</label></fieldset>'
        f'<fieldset><legend>事件次数、顺序和起落是否正确？</legend><label><input type="radio" name="{pair_id}-{side}-structure" value="pass">正确</label><label><input type="radio" name="{pair_id}-{side}-structure" value="fail">错误</label></fieldset>'
        f'<label>听感舒适度（1 差—5 好）<select data-side="{side}"><option value="">请选择</option>'
        + "".join(f'<option value="{value}">{value}</option>' for value in range(1,6))
        + '</select></label>'
        f'<fieldset><legend>能否直接进入系统音效候选库？</legend><label><input type="radio" name="{pair_id}-{side}-usable" value="yes">能</label><label><input type="radio" name="{pair_id}-{side}-usable" value="no">不能</label></fieldset></div>'
    )


def pair_html(pair: dict[str, Any], variants: str) -> str:
    pair_id = pair["pair_id"]
    choices = "".join(
        f'<label><input type="radio" name="{pair_id}-preference" value="{value}">{label}</label>'
        for value,label in (("A","只有 A 合格"),("B","只有 B 合格"),("both","两者都合格"),("neither","两者都不合格"))
    )
    return f'<section data-pair="{pair_id}"><h2>{html.escape(pair["label_zh"])}</h2><div class="grid">{variants}</div><fieldset><legend>这一组结论</legend>{choices}</fieldset><textarea maxlength="500" placeholder="可选：记录仍然存在的具体问题"></textarea></section>'


REVIEW_HTML = r'''<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>系统交互音效 v2 最终终审</title><style>:root{color-scheme:dark}body{font:16px system-ui;max-width:1120px;margin:28px auto;padding:0 20px;background:#0d1015;color:#edf1f7}.notice{padding:16px;border:1px solid #53647a;border-radius:12px;background:#171d26}.grid{display:grid;grid-template-columns:1fr 1fr;gap:14px}.variant,section{border:1px solid #394452;border-radius:12px;background:#151a21;padding:16px}section{margin:22px 0}.variant p{min-height:78px;color:#c7d2df}audio,textarea{display:block;width:100%;box-sizing:border-box;margin:10px 0}fieldset{margin:12px 0;border-color:#3c4653}label{display:inline-block;margin:6px 16px 6px 0}textarea{min-height:70px}button{padding:12px 22px;font-weight:700}#progress{position:sticky;top:0;background:#0d1015;padding:10px 0;color:#9fc5ef}@media(max-width:760px){.grid{grid-template-columns:1fr}.variant p{min-height:0}}</style></head><body><h1>系统交互音效 v2 最终终审（固定 8 条）</h1><div class="notice"><p>这是最后一次固定终审。此前 224 条自动矩阵已全部通过，本页不会追加版本，也不会自动授予生产资格。</p><p>请判断声音是否适合目标交互、结构是否正确、质感是否舒适。全部提交后由分析器按 8/8、单条舒适度至少 3、平均至少 3.5 判定。</p></div><div id="progress">已完成 0 / 4</div>__CARDS__<button id="submit">提交并保存到项目</button><script>const manifest=__MANIFEST__;const sections=[...document.querySelectorAll('section')];function variant(section,side){const id=section.dataset.pair;const semantic=section.querySelector(`input[name="${id}-${side}-semantic"]:checked`);const structure=section.querySelector(`input[name="${id}-${side}-structure"]:checked`);const usable=section.querySelector(`input[name="${id}-${side}-usable"]:checked`);const comfort=section.querySelector(`select[data-side="${side}"]`).value;return{semantic_identity:semantic?.value||'',event_structure:structure?.value||'',timbre_comfort:comfort?Number(comfort):0,production_usable:usable?usable.value==='yes':null}}function decision(section){const id=section.dataset.pair;return{pair_id:id,variants:{A:variant(section,'A'),B:variant(section,'B')},preference:section.querySelector(`input[name="${id}-preference"]:checked`)?.value||'',notes:section.querySelector('textarea').value.trim()}}function complete(value){return['A','B'].every(side=>{const item=value.variants[side];return['pass','fail'].includes(item.semantic_identity)&&['pass','fail'].includes(item.event_structure)&&item.timbre_comfort>=1&&typeof item.production_usable==='boolean'})&&['A','B','both','neither'].includes(value.preference)}function update(){document.querySelector('#progress').textContent=`已完成 ${sections.map(decision).filter(complete).length} / ${sections.length}`}document.addEventListener('change',update);document.querySelector('#submit').onclick=async()=>{const decisions=sections.map(decision);const missing=decisions.findIndex(value=>!complete(value));if(missing>=0){alert('请完成全部 4 组 / 8 条必选项');sections[missing].scrollIntoView();return}const payload={schema_version:'1.0.0',package_id:manifest.package_id,purpose:manifest.purpose,reviewer:{kind:'human',reviewed_at_utc:new Date().toISOString()},decisions,human_review_complete:true,qualification_granted:false};const button=document.querySelector('#submit');button.disabled=true;button.textContent='正在保存…';try{const response=await fetch('/submit',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(payload)});const body=await response.json();if(!response.ok)throw new Error(body.message||body.error||'保存失败');button.textContent='已保存到项目';alert('终审结果已保存：'+body.responseFile)}catch(error){button.disabled=false;button.textContent='提交并保存到项目';alert('保存失败：'+error.message)}};</script></body></html>'''


def main() -> int:
    public = build()
    print(json.dumps({"status":"ready_for_single_terminal_human_review","output":str(OUTPUT),"itemCount":public["item_count"],"qualificationGranted":False},ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
