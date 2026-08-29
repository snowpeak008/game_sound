#!/usr/bin/env python3
"""Build the single bounded Batch 37 warning architecture review."""

from __future__ import annotations

import json
from pathlib import Path
import sys
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

from tools.sfx.analyze_system_interaction_warning_architecture_redesign import (  # noqa: E402
    GUARDRAILS,
    RUN_A,
    RUN_B,
    analyze,
)
from tools.sfx.build_system_interaction_warning_semantic_review import (  # noqa: E402
    sha256_file,
    write_json_atomic,
)


PACKAGE_ID = "sfx-batch37-warning-semantic-architecture-review-v1"
PURPOSE = "single_bounded_warning_architecture_review_after_material_difference_gate"


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def build(run_a: Path = RUN_A, run_b: Path = RUN_B) -> dict[str, Any]:
    require(not (run_a / "review-manifest.json").exists(), "review package already built")
    automatic = analyze(run_a, run_b)
    require(automatic["summary"]["architecture_difference_gate_passed"] is True, "difference gate failed")
    require(automatic["summary"]["parameter_only_candidate_count"] == 0, "parameter-only candidate present")
    write_json_atomic(run_a / "automatic-analysis.json", automatic)
    labels = ("架构候选甲", "架构候选乙", "架构候选丙")
    items = [
        {
            "item_id": item["candidate_id"],
            "label_zh": labels[index],
            "expectation_zh": "只判断它是否明确表达系统警告，并且不是过去版本的简单降调、加速或响度变化。",
            "audio_path": item["relative_path"],
            "audio_sha256": item["audio_sha256"],
            "technical_passed": True,
            "architecture_difference_gate_passed": True,
        }
        for index, item in enumerate(automatic["items"])
    ]
    manifest = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "selection_rule": "exact_three_materially_distinct_architectures_no_parameter_variants",
        "guardrail_sha256": sha256_file(GUARDRAILS),
        "source_batch36_human_analysis_sha256": "f035c527b2031cc6f39dc5c920802509b54ae458ad153b0788a990d971eb8b1a",
        "automatic_analysis_sha256": sha256_file(run_a / "automatic-analysis.json"),
        "item_count": 3,
        "items": items,
        "automatic_retry_allowed": False,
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
        cards.append(
            f'''<article data-item="{item_id}"><h2>{item["label_zh"]}</h2><p>{item["expectation_zh"]}</p><audio controls preload="metadata" src="{item["audio_path"]}"></audio>
<fieldset><legend>它是否明确像系统警告，而不是通知、完成、设备停止或其他事件？</legend><label><input type="radio" name="{item_id}-semantic" value="pass">是</label><label><input type="radio" name="{item_id}-semantic" value="fail">否</label></fieldset>
<fieldset><legend>它是否形成一个完整、清楚的声音事件，而不是杂乱声音或简单调音？</legend><label><input type="radio" name="{item_id}-structure" value="pass">是</label><label><input type="radio" name="{item_id}-structure" value="fail">否</label></fieldset>
<label>音色舒适度（1 差—5 好）<select data-field="comfort"><option value="">请选择</option><option>1</option><option>2</option><option>3</option><option>4</option><option>5</option></select></label>
<fieldset><legend>作为中性系统警告能否直接使用？</legend><label><input type="radio" name="{item_id}-usable" value="true">能</label><label><input type="radio" name="{item_id}-usable" value="false">不能</label></fieldset>
<label>请描述你实际听到的声音逻辑；若仍像旧版本，请明确指出<textarea data-field="notes" maxlength="500"></textarea></label></article>'''
        )
    payload = json.dumps(manifest, ensure_ascii=False).replace("</", "<\\/")
    return f'''<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>系统警告架构重设计验收</title><style>body{{font-family:system-ui,sans-serif;background:#101318;color:#eef2f7;max-width:920px;margin:auto;padding:28px}}article{{background:#1a2029;border:1px solid #364152;border-radius:12px;padding:20px;margin:18px 0}}audio{{width:100%;margin:10px 0}}fieldset,label{{display:block;margin:12px 0}}fieldset label{{display:inline-block;margin-right:24px}}select,textarea,button{{font:inherit}}textarea{{display:block;width:100%;min-height:74px;background:#0e1116;color:#eef2f7;border:1px solid #4b586b;border-radius:6px}}button{{padding:12px 20px;border:0;border-radius:8px;background:#4f86f7;color:white;font-weight:700}}#status{{margin-left:12px}}</style></head><body><h1>系统警告架构重设计（固定 3 条）</h1><p>上一轮同骨架调参已经退役。本页三条分别使用不同事件与声源结构，不是音高、速度或响度版本；仍允许全部拒绝，提交后不会自动追加。</p>{''.join(cards)}<button id="submit">提交并保存到项目</button><span id="status"></span><script>const manifest={payload};document.querySelector('#submit').addEventListener('click',async()=>{{const decisions=[];for(const item of manifest.items){{const card=document.querySelector(`[data-item="${{item.item_id}}"]`);const semantic=card.querySelector(`input[name="${{item.item_id}}-semantic"]:checked`);const structure=card.querySelector(`input[name="${{item.item_id}}-structure"]:checked`);const comfort=card.querySelector('[data-field="comfort"]').value;const usable=card.querySelector(`input[name="${{item.item_id}}-usable"]:checked`);if(!semantic||!structure||!comfort||!usable){{document.querySelector('#status').textContent='请完成全部必填项';return}}decisions.push({{item_id:item.item_id,semantic_identity:semantic.value,event_structure:structure.value,timbre_comfort:Number(comfort),production_usable:usable.value==='true',notes:card.querySelector('[data-field="notes"]').value}})}}const body={{schema_version:'1.0.0',package_id:manifest.package_id,purpose:manifest.purpose,reviewer:{{kind:'human',reviewed_at_utc:new Date().toISOString()}},decisions,human_review_complete:true,qualification_granted:false}};try{{const response=await fetch('/submit',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify(body)}});const result=await response.json();document.querySelector('#status').textContent=response.ok?'已保存到项目':`保存失败：${{result.message||result.error}}`;}}catch(error){{document.querySelector('#status').textContent=`保存失败：${{error instanceof Error?error.message:String(error)}}`;}}}});</script></body></html>'''


def main() -> int:
    manifest = build()
    print(
        json.dumps(
            {
                "status": "ready_for_single_bounded_warning_architecture_review",
                "output": str(RUN_A),
                "itemCount": manifest["item_count"],
                "qualificationGranted": False,
            },
            ensure_ascii=False,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
