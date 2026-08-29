#!/usr/bin/env python3
"""Build the fixed 12-item Woosh-DFlow basic-capability human review."""

from __future__ import annotations

import argparse
import hashlib
import html
import json
from pathlib import Path
import shutil
from typing import Any


UNWANTED = [
    "none", "speech", "music", "noise", "wrong_event", "repetition",
    "harshness", "weak_or_flat", "bad_tail_or_loop",
]
GROUP_LABELS = {
    "fantasy_scifi_skill": "魔法 / 科幻 / 特殊技能",
    "ui_electronic_alarm": "UI / 电子脉冲 / 规则警报",
    "sustained_soundscape": "燃烧 / 风雨持续声景",
}


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def build_package(plan_path: Path, generation_path: Path, audio_root: Path, output: Path) -> dict[str, Any]:
    plan = json.loads(plan_path.read_text(encoding="utf-8"))
    generation = json.loads(generation_path.read_text(encoding="utf-8"))
    require(plan["expected_trial_count"] == 12, "plan denominator drift")
    require(plan["allow_seed_extension"] is False, "seed extension drift")
    require(generation["generation"]["terminal_trial_count"] == 12, "generation incomplete")
    require(len(generation["items"]) == 12, "generation denominator drift")
    require(generation["qualification_granted"] is False, "generation cannot grant qualification")
    generated_by_trial = {item["trial_id"]: item for item in generation["items"]}
    require(len(generated_by_trial) == 12, "generation trial identity duplicated")
    require(all(item["state"] == "generated" for item in generation["items"]), "runtime failures must be fixed before human review")
    output.mkdir(parents=True, exist_ok=True)
    items = []
    for case in plan["cases"]:
        generated = generated_by_trial[case["trial_id"]]
        source = audio_root / generated["mastered"]["path"]
        require(source.is_file(), "review audio missing")
        require(sha256_file(source) == generated["mastered"]["sha256"], "review audio hash drift")
        token = f"woosh-basic-{case['ordinal']:02d}"
        destination = output / f"{token}.wav"
        shutil.copyfile(source, destination)
        items.append({
            "token": token,
            "ordinal": case["ordinal"],
            "group": case["group"],
            "scenario_id": case["scenario_id"],
            "label_zh": case["label_zh"],
            "expectation_zh": case["expectation_zh"],
            "audio_path": destination.name,
            "audio_sha256": sha256_file(destination),
            "source_trial_id": case["trial_id"],
        })
    manifest = {
        "schema_version": "1.0.0",
        "package_id": "sfx-woosh-dflow-basic-acceptance-review-v1",
        "purpose": "bounded_noncommercial_basic_capability_acceptance_not_qualification",
        "selection_rule": "all_twelve_frozen_single_seed_cases_in_canonical_order",
        "plan_sha256": sha256_file(plan_path),
        "generation_manifest_sha256": sha256_file(generation_path),
        "item_count": 12,
        "items": items,
        "human_review_complete": False,
        "qualification_granted": False,
    }
    (output / "review-manifest.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    cards = []
    previous_group = None
    for item in items:
        if item["group"] != previous_group:
            cards.append(f'<h2 class="group">{html.escape(GROUP_LABELS[item["group"]])}</h2>')
            previous_group = item["group"]
        token = item["token"]
        unwanted_boxes = "".join(
            f'<label><input type="checkbox" name="{token}-unwanted" value="{value}"> {value}</label>'
            for value in UNWANTED
        )
        comfort = "".join(f'<option value="{number}">{number}</option>' for number in range(1, 6))
        cards.append(f"""
<section data-token="{html.escape(token)}">
  <h3>{item['ordinal']:02d}. {html.escape(item['label_zh'])}</h3>
  <p class="expectation">目标：{html.escape(item['expectation_zh'])}</p>
  <audio controls preload="metadata" src="{html.escape(item['audio_path'])}"></audio>
  <fieldset><legend>一听能否识别目标声音？</legend><label><input type="radio" name="{token}-semantic" value="pass"> 能</label><label><input type="radio" name="{token}-semantic" value="fail"> 不能</label></fieldset>
  <fieldset><legend>事件次数、起落、停止或持续结构是否正确？</legend><label><input type="radio" name="{token}-structure" value="pass"> 正确</label><label><input type="radio" name="{token}-structure" value="fail"> 错误</label></fieldset>
  <fieldset data-unwanted><legend>错误内容（至少选一项；没有则选 none）</legend>{unwanted_boxes}</fieldset>
  <label>听感舒适度（1 差–5 好）<select data-comfort><option value="">请选择</option>{comfort}</select></label>
  <fieldset><legend>无需重做，能否直接作为项目候选？</legend><label><input type="radio" name="{token}-usable" value="yes"> 能</label><label><input type="radio" name="{token}-usable" value="no"> 不能</label></fieldset>
  <textarea maxlength="500" placeholder="可选：用一句话描述最明显的问题"></textarea>
</section>""")
    page = f"""<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Woosh 基础音效固定 12 条验收</title><style>
:root{{color-scheme:dark}}body{{font:16px system-ui;max-width:920px;margin:32px auto;padding:0 20px;background:#0e1014;color:#edf0f5}}.notice{{border:1px solid #51647d;background:#171e27;border-radius:12px;padding:16px}}.group{{margin-top:38px;border-bottom:1px solid #3d4652;padding-bottom:8px}}section{{border:1px solid #3a414c;background:#15181e;border-radius:12px;padding:18px;margin:16px 0}}h3{{margin-top:0}}.expectation{{color:#c9d3df}}audio,textarea{{display:block;width:100%;margin:12px 0}}fieldset{{margin:12px 0;border-color:#3a414c}}label{{display:inline-block;margin:6px 18px 6px 0}}button{{padding:12px 22px;font-weight:700}}select{{margin:0 8px}}textarea{{min-height:58px}}#progress{{position:sticky;top:0;background:#0e1014;padding:10px 0;color:#9fc1ea}}
</style></head><body><h1>Woosh 基础音效验收（固定 12 条）</h1><div class="notice"><p>本轮只有这 12 条，不追加样本。请按实际项目可用性判断，不需要因为“像一点”而通过。</p><p>公开权重仅用于非商业源码评估；本页不授予生产或商业资格。</p></div><div id="progress">已完成 0 / 12</div>{''.join(cards)}<button id="export">导出验收结果</button><script>
const allowed={json.dumps(UNWANTED)};const sections=[...document.querySelectorAll('section')];function update(){{let done=0;for(const section of sections){{const token=section.dataset.token;if(section.querySelector(`input[name="${{token}}-semantic"]:checked`)&&section.querySelector(`input[name="${{token}}-structure"]:checked`)&&section.querySelector(`input[name="${{token}}-usable"]:checked`)&&section.querySelector('[data-comfort]').value&&section.querySelectorAll(`input[name="${{token}}-unwanted"]:checked`).length)done++}}document.querySelector('#progress').textContent=`已完成 ${{done}} / 12`}}document.addEventListener('change',update);document.querySelector('#export').onclick=()=>{{const decisions=[];for(const section of sections){{const token=section.dataset.token;const semantic=section.querySelector(`input[name="${{token}}-semantic"]:checked`);const structure=section.querySelector(`input[name="${{token}}-structure"]:checked`);const usable=section.querySelector(`input[name="${{token}}-usable"]:checked`);const unwanted=[...section.querySelectorAll(`input[name="${{token}}-unwanted"]:checked`)].map(x=>x.value);const comfort=section.querySelector('[data-comfort]').value;if(!semantic||!structure||!usable||!comfort||unwanted.length===0){{alert('请完成全部 12 条的结构标签');section.scrollIntoView();return}}if(unwanted.includes('none')&&unwanted.length>1){{alert('none 不能与其它错误内容同时选择');section.scrollIntoView();return}}decisions.push({{token,semantic_identity:semantic.value,event_structure:structure.value,unwanted_content:unwanted,timbre_comfort:Number(comfort),production_usable:usable.value==='yes',notes:section.querySelector('textarea').value.trim()}})}}const result={{schema_version:'1.0.0',package_id:'sfx-woosh-dflow-basic-acceptance-review-v1',purpose:'bounded_noncommercial_basic_capability_acceptance_not_qualification',reviewer:{{kind:'human',reviewed_at_utc:new Date().toISOString()}},decisions,human_review_complete:true,qualification_granted:false}};const blob=new Blob([JSON.stringify(result,null,2)+'\\n'],{{type:'application/json'}});const a=document.createElement('a');a.href=URL.createObjectURL(blob);a.download='sfx-woosh-dflow-basic-acceptance-review.json';a.click();URL.revokeObjectURL(a.href)}};
</script></body></html>"""
    (output / "review.html").write_text(page, encoding="utf-8")
    return manifest


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--plan", type=Path, required=True)
    parser.add_argument("--generation", type=Path, required=True)
    parser.add_argument("--audio-root", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    manifest = build_package(
        args.plan.resolve(), args.generation.resolve(), args.audio_root.resolve(), args.output.resolve()
    )
    print(json.dumps({"output": str(args.output.resolve()), "itemCount": manifest["item_count"], "qualificationGranted": False}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
