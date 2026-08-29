#!/usr/bin/env python3
from __future__ import annotations

import argparse
import hashlib
import html
import json
import shutil
import sys
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parents[3]
sys.path.insert(0, str(SCRIPT_DIR))

from engines.common import SAMPLE_RATE, implementation_sha, master_stereo, write_pcm24  # noqa: E402
from render_theme_vocabulary_representatives import file_sha, structure_metrics  # noqa: E402
from theme_engines_v2 import clean_digital_anchor_replacement, soft_resonant_material_repair, warm_analog_causal_repair  # noqa: E402


DEFINITIONS = (
    {
        "order": 1,
        "review_kind": "full_repair",
        "item_id": "soft_resonant--quiet_message_received--material_v2",
        "theme_id": "soft_resonant",
        "theme_label": "柔和共鸣 · 材料重构",
        "event_id": "quiet_message_received",
        "event_outcome": "一条不要求立即处理的新消息已经到达。",
        "repair": "移除双触发和两组近邻重叠模态；改为单次绒面到达和一组间隔更大的短衰减共振。",
        "reference_source": REPO_ROOT / "outputs" / "sfx-batch50" / "product-conventional-style-anchor-v1" / "01-soft_resonant-setting-applied.wav",
        "reference_name": "reference-soft-resonant-anchor.wav",
        "reference_role": "已听风格锚点",
        "module": soft_resonant_material_repair,
        "render": soft_resonant_material_repair.render_quiet_message_received,
        "wav_name": "01-soft-resonant-material-repair.wav",
        "structural_gate": {"single_modal_bank": True, "minimum_modal_spacing_hz": 428, "overlapping_low_mid_bank_count": 0, "excitation_low_cut_hz": 260},
    },
    {
        "order": 2,
        "review_kind": "full_replacement",
        "item_id": "clean_digital--setting_applied--anchor_v4",
        "theme_id": "clean_digital",
        "theme_label": "清晰数字 · 新公共锚点",
        "event_id": "setting_applied",
        "event_outcome": "用户提交的设置已被接受，并且现在已经生效。",
        "repair": "不再微调 marginal 旧锚点；从 exceptional 数据同步词汇重新设计配置登记与稳定确认。",
        "reference_source": REPO_ROOT / "outputs" / "sfx-batch52" / "theme-vocabulary-representative-v1" / "02-clean_digital-data_sync_completed.wav",
        "reference_name": "reference-clean-digital-exceptional-native.wav",
        "reference_role": "exceptional/high 原生事件",
        "module": clean_digital_anchor_replacement,
        "render": clean_digital_anchor_replacement.render_setting_applied,
        "wav_name": "02-clean-digital-anchor-replacement.wav",
        "structural_gate": {"source_evidence_preserved": True, "scan_count": 0, "melody_phrase_count": 0},
    },
    {
        "order": 3,
        "review_kind": "quality_only_existing_anchor",
        "item_id": "dry_tactile--setting_applied--quality_only",
        "theme_id": "dry_tactile",
        "theme_label": "干爽触感 · 旧锚点质量补录",
        "event_id": "setting_applied",
        "event_outcome": "用户提交的设置已被接受，并且现在已经生效。",
        "repair": "不生成新声音；旧六维已通过，本次只补录真实质量档位和判断信心。",
        "reference_source": REPO_ROOT / "outputs" / "sfx-batch50" / "product-conventional-style-anchor-v1" / "03-dry_tactile-setting-applied.wav",
        "reference_name": "03-dry-tactile-existing-anchor.wav",
        "reference_role": "原始已听锚点",
    },
    {
        "order": 4,
        "review_kind": "full_repair",
        "item_id": "warm_analog--session_ready--causal_v2",
        "theme_id": "warm_analog",
        "theme_label": "温暖模拟 · 因果收束",
        "event_id": "session_ready",
        "event_outcome": "应用会话已经完成准备，可以开始操作。",
        "repair": "保留温暖渐入材料，在末段加入一次同材料、克制的就绪收束，明确完成边界。",
        "reference_source": REPO_ROOT / "outputs" / "sfx-batch50" / "product-conventional-style-anchor-v1" / "04-warm_analog-setting-applied.wav",
        "reference_name": "reference-warm-analog-anchor.wav",
        "reference_role": "已听风格锚点",
        "module": warm_analog_causal_repair,
        "render": warm_analog_causal_repair.render_session_ready,
        "wav_name": "04-warm-analog-causal-repair.wav",
        "structural_gate": {"explicit_ready_closure": True, "melody_phrase_count": 0, "success_chime_fallback": False},
    },
)


def render(output: Path) -> dict:
    output.mkdir(parents=True, exist_ok=True)
    items = []
    new_count = 0
    for definition in DEFINITIONS:
        source = definition["reference_source"]
        shutil.copyfile(source, output / definition["reference_name"])
        item = {
            "order": definition["order"],
            "review_kind": definition["review_kind"],
            "item_id": definition["item_id"],
            "theme_id": definition["theme_id"],
            "theme_label": definition["theme_label"],
            "event_id": definition["event_id"],
            "event_outcome": definition["event_outcome"],
            "repair_summary": definition["repair"],
            "reference": {"role": definition["reference_role"], "wav": definition["reference_name"], "wav_sha256": file_sha(source)},
            "production_qualified": False,
        }
        if definition["review_kind"] == "quality_only_existing_anchor":
            item.update({
                "wav": definition["reference_name"],
                "wav_sha256": file_sha(source),
                "new_audio_generated": False,
                "preserved_prior_passes": ["event_clarity", "causal_coherence", "comfort", "repetition", "production_usability", "theme_cohesion"],
            })
        else:
            new_count += 1
            first_left, first_right = definition["render"]()
            second_left, second_right = definition["render"]()
            stable = first_left == second_left and first_right == second_right
            left, right, delivery = master_stereo(first_left, first_right)
            structure = structure_metrics([(a + b) * 0.5 for a, b in zip(left, right, strict=True)])
            wav_path = output / definition["wav_name"]
            module_path = Path(definition["module"].__file__).resolve()
            duration_ms = round(len(left) / SAMPLE_RATE * 1000)
            onset_requirement = structure["onset_count"] >= (1 if definition["theme_id"] == "warm_analog" else 0)
            item.update({
                "wav": definition["wav_name"],
                "wav_sha256": write_pcm24(wav_path, left, right),
                "new_audio_generated": True,
                "engine_id": definition["module"].ENGINE_ID,
                "graph_id": definition["module"].GRAPH_ID,
                "engine_implementation_sha256": implementation_sha(module_path),
                "repair_scope": definition["module"].REPAIR_SCOPE,
                "structural_gate": definition["structural_gate"],
                "duration_ms": duration_ms,
                "sample_rate_hz": SAMPLE_RATE,
                "channels": 2,
                "sample_width_bits": 24,
                "byte_stable_source": stable,
                "technical_metrics": {**{key: round(value, 9) for key, value in delivery.items()}, **structure},
                "technical_passed": stable and delivery["sample_peak_dbfs"] <= -4.5 and abs(delivery["dc_offset"]) < 0.0001 and 300 <= duration_ms <= 950 and structure["onset_count"] <= 2 and onset_requirement,
            })
        items.append(item)
    manifest = {
        "contract": "timbre_theme_blocker_closure_review_v1",
        "status": "bounded_blocker_closure_pack_pending_human",
        "item_count": len(items),
        "new_audio_count": new_count,
        "unchanged_existing_audio_count": len(items) - new_count,
        "accepted_native_events_regenerated": False,
        "automatic_quality_qualification_granted": False,
        "production_reachable": False,
        "items": items,
    }
    encoded = json.dumps(manifest, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")
    manifest["content_sha256"] = hashlib.sha256(encoded).hexdigest()
    (output / "manifest.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    (output / "review.html").write_text(review_html(manifest), encoding="utf-8")
    return manifest


def _field(item_id: str, key: str, legend: str, choices: tuple[tuple[str, str], ...]) -> str:
    options = "".join(f'<label><input type="radio" name="{html.escape(item_id)}--{key}" value="{value}"> {html.escape(label)}</label>' for value, label in choices)
    return f'<fieldset><legend>{html.escape(legend)}</legend>{options}</fieldset>'


def review_html(manifest: dict) -> str:
    cards = []
    full_keys = ["event_clarity", "causal_coherence", "comfort", "repetition", "production_usability", "theme_cohesion", "quality_tier", "decision_confidence"]
    for item in manifest["items"]:
        item_id = item["item_id"]
        quality_fields = _field(item_id, "quality_tier", "真实质量档位？", (("reject", "拒绝"), ("marginal", "勉强可用"), ("solid", "扎实合格"), ("exceptional", "优秀"))) + _field(item_id, "decision_confidence", "判断信心？", (("low", "低"), ("medium", "中"), ("high", "高")))
        if item["review_kind"] == "quality_only_existing_anchor":
            fields = quality_fields
            intro = "这不是新声音。旧六维已经通过，本次只补录质量档位与判断信心。"
            reference_html = ""
        else:
            fields = "".join((
                _field(item_id, "event_clarity", "功能是否清楚？", (("clear", "清楚"), ("unclear", "不清楚"), ("uncertain", "不确定"))),
                _field(item_id, "causal_coherence", "声音逻辑是否顺畅？", (("coherent", "顺畅"), ("incoherent", "不顺畅"), ("uncertain", "不确定"))),
                _field(item_id, "comfort", "是否舒适、无污染？", (("comfortable", "舒适"), ("uncomfortable", "不舒适/有污染"), ("uncertain", "不确定"))),
                _field(item_id, "repetition", "反复出现是否可以接受？", (("suitable", "可以"), ("unsuitable", "不可以"), ("uncertain", "不确定"))),
                _field(item_id, "production_usability", "现在能否用于产品？", (("usable", "可用"), ("not_usable", "不可用"), ("uncertain", "不确定"))),
                _field(item_id, "theme_cohesion", "与参照是否属于同一风格？", (("cohesive", "属于"), ("incohesive", "不属于"), ("uncertain", "不确定"))),
                quality_fields,
            ))
            intro = "先听参照，再听本次新声音；只按真实结果判断，不要求修复必须通过。"
            reference_html = f'<section class="audio-block reference"><h3>风格参照 · {html.escape(item["reference"]["role"])}</h3><audio controls preload="metadata" src="{html.escape(item["reference"]["wav"]) }"></audio></section>'
        cards.append(f"""<article class="card" data-item-id="{html.escape(item_id)}" data-review-kind="{html.escape(item['review_kind'])}"><div class="number">{item['order']:02d}</div><h2>{html.escape(item['theme_label'])}</h2><p>{html.escape(intro)}</p><p><strong>目标：</strong>{html.escape(item['event_outcome'])}</p><p><strong>本次处理：</strong>{html.escape(item['repair_summary'])}</p>{reference_html}<section class="audio-block candidate"><h3>{'旧锚点' if item['review_kind']=='quality_only_existing_anchor' else '本次候选'}</h3><audio controls preload="metadata" src="{html.escape(item['wav'])}"></audio></section><div class="fields">{fields}</div><textarea maxlength="1000" placeholder="若不是扎实/优秀且高信心，必须说明实际听到的问题。"></textarea></article>""")
    ids = json.dumps([{"item_id": item["item_id"], "review_kind": item["review_kind"]} for item in manifest["items"]], ensure_ascii=False)
    return f"""<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Batch 53 主题阻塞闭合</title><style>:root{{--bg:#0f1115;--panel:#191d24;--line:#353d4a;--text:#edf1f6;--muted:#aeb8c7;--accent:#82d4c4}}*{{box-sizing:border-box}}body{{margin:0;background:var(--bg);color:var(--text);font:15px/1.5 system-ui,"Microsoft YaHei",sans-serif}}main{{max-width:1180px;margin:auto;padding:30px 18px 80px}}.intro{{color:var(--muted);max-width:920px}}.grid{{display:grid;grid-template-columns:repeat(auto-fit,minmax(520px,1fr));gap:18px}}.card{{position:relative;background:var(--panel);border:1px solid var(--line);border-radius:14px;padding:22px}}.number{{position:absolute;right:18px;top:12px;font-size:28px;color:#647081;font-weight:700}}h2{{margin-top:0}}.audio-block{{border:1px solid var(--line);border-radius:9px;padding:10px;margin:9px 0}}.reference{{color:var(--muted)}}.candidate{{border-color:#49695f}}audio{{width:100%}}.fields{{display:grid;grid-template-columns:1fr 1fr;gap:8px}}fieldset{{border:1px solid var(--line);border-radius:8px;padding:9px}}label{{display:block;margin:4px 0}}textarea{{width:100%;min-height:88px;margin-top:12px;background:#101319;color:var(--text);border:1px solid var(--line);border-radius:8px;padding:10px}}button{{margin-top:24px;padding:12px 22px;border:0;border-radius:9px;background:var(--accent);color:#10201d;font-weight:700}}#status{{margin-left:12px;color:var(--muted)}}@media(max-width:650px){{.grid,.fields{{grid-template-columns:1fr}}}}</style></head><body><main><h1>主题阻塞闭合验收</h1><p class="intro">共三条新声音和一条旧锚点质量补录。已经通过的清晰数字数据同步、干爽对象停靠完全没有重新生成。任何 marginal 都不晋级。</p><section class="grid">{''.join(cards)}</section><button id="submit">提交本轮评审</button><span id="status"></span><script>
const definitions={ids};const fullKeys={json.dumps(full_keys)};const basePositive={{event_clarity:'clear',causal_coherence:'coherent',comfort:'comfortable',repetition:'suitable',production_usability:'usable',theme_cohesion:'cohesive'}};
document.querySelector('#submit').addEventListener('click',async()=>{{const responses=[];for(const definition of definitions){{const card=document.querySelector(`[data-item-id="${{definition.item_id}}"]`);const keys=definition.review_kind==='quality_only_existing_anchor'?['quality_tier','decision_confidence']:fullKeys;const values={{}};for(const key of keys){{const selected=card.querySelector(`input[name="${{definition.item_id}}--${{key}}"]:checked`);if(!selected){{document.querySelector('#status').textContent='每条显示的判断都必须填写。';card.scrollIntoView({{behavior:'smooth'}});return}}values[key]=selected.value}}const notes=card.querySelector('textarea').value.trim();const basePass=definition.review_kind==='quality_only_existing_anchor'||Object.entries(basePositive).every(([key,value])=>values[key]===value);const qualityPass=['solid','exceptional'].includes(values.quality_tier)&&values.decision_confidence==='high';if((!basePass||!qualityPass)&&[...notes].length<4){{document.querySelector('#status').textContent='非扎实高信心通过时，必须写明实际问题。';card.scrollIntoView({{behavior:'smooth'}});return}}responses.push({{item_id:definition.item_id,review_kind:definition.review_kind,...values,notes}})}}const status=document.querySelector('#status');status.textContent='正在提交…';try{{const response=await fetch('/submit',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify({{contract:'timbre_theme_blocker_closure_review_v1',responses}})}});const result=await response.json();if(!response.ok)throw new Error(result.error||'提交失败');status.textContent='已保存，可以告诉我“已提交”。'}}catch(error){{status.textContent='提交失败：'+error.message}}}});
</script></main></body></html>"""


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, default=REPO_ROOT / "outputs" / "sfx-batch53" / "theme-blocker-closure-v1")
    args = parser.parse_args()
    manifest = render(args.output.resolve())
    print(json.dumps({"output": str(args.output.resolve()), "new_audio_count": manifest["new_audio_count"], "technical_pass_count": sum(item.get("technical_passed", False) for item in manifest["items"]), "content_sha256": manifest["content_sha256"]}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
