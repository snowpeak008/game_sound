#!/usr/bin/env python3
"""Build the fixed eight-item provider-blind quality-learning review."""

from __future__ import annotations

import argparse
import hashlib
import html
import json
from pathlib import Path
import shutil
from typing import Any


SELECTED_SEED = 130363
EXPECTED_SCENARIOS = [
    "ui-confirm-rising-pair",
    "ui-error-soft-double",
    "impact-wooden-crate-drop",
    "impact-stone-block-hit",
    "foley-leather-boot-step",
    "foley-cloth-jacket-turn",
    "ambience-forest-light-wind",
    "ambience-machine-room-steady",
]
UNWANTED = ["none", "speech", "music", "noise", "wrong_material", "repetition", "harshness"]


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def build_package(plan_path: Path, generation_path: Path, score_path: Path, audio_root: Path, output: Path) -> dict[str, Any]:
    plan = json.loads(plan_path.read_text(encoding="utf-8"))
    generation = json.loads(generation_path.read_text(encoding="utf-8"))
    score = json.loads(score_path.read_text(encoding="utf-8"))
    require(plan["expected_trial_count"] == 24, "plan denominator drift")
    require(plan["allow_seed_extension"] is False, "seed extension drift")
    require(generation["generation"]["terminal_trial_count"] == 24, "generation incomplete")
    require(score["trial_count"] == 24, "score denominator drift")
    require(score["qualification_granted"] is False, "source score cannot grant qualification")
    generated_by_trial = {item["trial_id"]: item for item in generation["items"]}
    selected_cases = [
        case for case in plan["cases"]
        if case["seed"] == SELECTED_SEED and case["scenario_id"] in EXPECTED_SCENARIOS
    ]
    require(len(selected_cases) == 8, "quality-learning selection must contain eight cases")
    require([case["scenario_id"] for case in selected_cases] == EXPECTED_SCENARIOS, "scenario order drift")
    output.mkdir(parents=True, exist_ok=True)
    items = []
    for index, case in enumerate(selected_cases, start=1):
        generated = generated_by_trial[case["trial_id"]]
        require(generated["state"] == "generated", "selected trial was not generated")
        source = audio_root / generated["mastered"]["path"]
        require(source.is_file(), "selected audio missing")
        require(sha256_file(source) == generated["mastered"]["sha256"], "selected audio hash drift")
        token = f"quality-learning-{index:02d}"
        destination = output / f"{token}.wav"
        shutil.copyfile(source, destination)
        items.append({
            "token": token,
            "category": case["category"],
            "scenario_id": case["scenario_id"],
            "expectation": case["evaluation_positive_caption"],
            "audio_path": destination.name,
            "audio_sha256": sha256_file(destination),
            "source_trial_id": case["trial_id"],
        })
    manifest = {
        "schema_version": "1.0.0",
        "package_id": "sfx-model-quality-learning-v1",
        "purpose": "calibration_only_not_qualification",
        "selection_rule": "middle_frozen_seed_130363_per_scenario",
        "plan_sha256": sha256_file(plan_path),
        "generation_manifest_sha256": sha256_file(generation_path),
        "score_report_sha256": sha256_file(score_path),
        "item_count": 8,
        "items": items,
        "human_review_complete": False,
        "qualification_granted": False,
    }
    (output / "review-manifest.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    cards = []
    for item in items:
        token = item["token"]
        unwanted_boxes = "".join(
            f'<label><input type="checkbox" name="{token}-unwanted" value="{value}"> {value}</label>'
            for value in UNWANTED
        )
        comfort = "".join(f'<option value="{number}">{number}</option>' for number in range(1, 6))
        cards.append(f"""
<section data-token="{html.escape(token)}">
  <h2>{index_label(item)}</h2><p>{html.escape(item['expectation'])}</p>
  <audio controls preload="metadata" src="{html.escape(item['audio_path'])}"></audio>
  <fieldset><legend>目标事件/材料是否可识别？</legend><label><input type="radio" name="{token}-semantic" value="pass"> 是</label><label><input type="radio" name="{token}-semantic" value="fail"> 否</label></fieldset>
  <fieldset><legend>事件次数、时序或循环结构是否正确？</legend><label><input type="radio" name="{token}-structure" value="pass"> 是</label><label><input type="radio" name="{token}-structure" value="fail"> 否</label></fieldset>
  <fieldset data-unwanted><legend>错误内容（至少选一项；无则选 none）</legend>{unwanted_boxes}</fieldset>
  <label>听感舒适度（1差–5好）<select data-comfort><option value="">请选择</option>{comfort}</select></label>
  <fieldset><legend>无需重做即可作为项目候选？</legend><label><input type="radio" name="{token}-usable" value="yes"> 是</label><label><input type="radio" name="{token}-usable" value="no"> 否</label></fieldset>
  <textarea maxlength="500" placeholder="可选备注"></textarea>
</section>""")
    page = f"""<!doctype html><html lang="zh-CN"><meta charset="utf-8"><title>音效模型质量标尺（固定 8 条）</title><style>
body{{font:16px system-ui;max-width:880px;margin:32px auto;padding:0 20px;background:#111;color:#eee}}section{{border:1px solid #444;border-radius:12px;padding:18px;margin:18px 0}}audio,textarea{{display:block;width:100%;margin:12px 0}}fieldset{{margin:12px 0}}label{{margin-right:16px}}button{{padding:10px 18px}}select{{margin:0 8px}}
</style><h1>大模型音效质量标尺</h1><p>固定 8 条、每场景一条。本轮只学习质量标准，不重新评定模型，也不会继续追加试听。页面不显示模型、seed 或自动分数。</p>{''.join(cards)}<button id="export">导出校准结果</button><script>
const allowed={json.dumps(UNWANTED)};document.querySelector('#export').onclick=()=>{{const decisions=[];for(const section of document.querySelectorAll('section')){{const token=section.dataset.token;const semantic=section.querySelector(`input[name="${{token}}-semantic"]:checked`);const structure=section.querySelector(`input[name="${{token}}-structure"]:checked`);const usable=section.querySelector(`input[name="${{token}}-usable"]:checked`);const unwanted=[...section.querySelectorAll(`input[name="${{token}}-unwanted"]:checked`)].map(x=>x.value);const comfort=section.querySelector('[data-comfort]').value;if(!semantic||!structure||!usable||!comfort||unwanted.length===0){{alert('请完成每条的全部结构标签');return}}if(unwanted.includes('none')&&unwanted.length>1){{alert('none 不能与其它错误内容同时选择');return}}decisions.push({{token,semantic_identity:semantic.value,event_structure:structure.value,unwanted_content:unwanted,timbre_comfort:Number(comfort),production_usable:usable.value==='yes',notes:section.querySelector('textarea').value.trim()}})}}const result={{schema_version:'1.0.0',package_id:'sfx-model-quality-learning-v1',purpose:'calibration_only_not_qualification',reviewer:{{kind:'human',reviewed_at_utc:new Date().toISOString()}},decisions,human_review_complete:true,qualification_granted:false}};const blob=new Blob([JSON.stringify(result,null,2)+'\\n'],{{type:'application/json'}});const a=document.createElement('a');a.href=URL.createObjectURL(blob);a.download='sfx-model-quality-learning-review.json';a.click();URL.revokeObjectURL(a.href)}};
</script></html>"""
    (output / "review.html").write_text(page, encoding="utf-8")
    return manifest


def index_label(item: dict[str, Any]) -> str:
    labels = {"ui": "UI", "impact": "冲击", "foley": "拟音", "ambience": "环境"}
    return f"{labels[item['category']]} · {item['scenario_id']}"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--plan", type=Path, required=True)
    parser.add_argument("--generation", type=Path, required=True)
    parser.add_argument("--score", type=Path, required=True)
    parser.add_argument("--audio-root", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    manifest = build_package(args.plan.resolve(), args.generation.resolve(), args.score.resolve(), args.audio_root.resolve(), args.output.resolve())
    print(json.dumps({"output": str(args.output.resolve()), "itemCount": manifest["item_count"], "purpose": manifest["purpose"], "qualificationGranted": False}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

