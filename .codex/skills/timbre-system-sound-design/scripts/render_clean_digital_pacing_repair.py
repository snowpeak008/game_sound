#!/usr/bin/env python3
from __future__ import annotations

import argparse
import hashlib
import html
import json
import math
import sys
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parents[3]
sys.path.insert(0, str(SCRIPT_DIR))

from engines.common import SAMPLE_RATE, implementation_sha, master_stereo, write_pcm24  # noqa: E402
from engines_product_v3 import clean_digital_pacing  # noqa: E402


def structure_metrics(samples: list[float]) -> dict[str, float | int | list[int]]:
    frame = round(0.020 * SAMPLE_RATE)
    hop = round(0.005 * SAMPLE_RATE)
    rms_values = []
    for start in range(0, max(1, len(samples) - frame + 1), hop):
        chunk = samples[start : start + frame]
        rms_values.append(math.sqrt(sum(value * value for value in chunk) / max(1, len(chunk))))
    db_values = [20.0 * math.log10(max(value, 1e-12)) for value in rms_values]
    threshold = max(-52.0, max(db_values) - 34.0)
    active = [index for index, value in enumerate(db_values) if value >= threshold]
    active_ms = 0 if not active else (active[-1] - active[0]) * 5 + 20
    smooth = [sum(db_values[max(0, index - 1) : min(len(db_values), index + 2)]) / len(db_values[max(0, index - 1) : min(len(db_values), index + 2)]) for index in range(len(db_values))]
    novelty = [0.0] + [max(0.0, smooth[index] - smooth[index - 1]) for index in range(1, len(smooth))]
    sorted_novelty = sorted(novelty)
    floor = max(1.8, sorted_novelty[min(len(sorted_novelty) - 1, round(0.88 * (len(sorted_novelty) - 1)))])
    onset_indices = []
    for index in range(1, len(novelty) - 1):
        if db_values[index] < threshold or novelty[index] < floor:
            continue
        if novelty[index] >= novelty[index - 1] and novelty[index] > novelty[index + 1]:
            if not onset_indices or index - onset_indices[-1] >= 14:
                onset_indices.append(index)
            elif novelty[index] > novelty[onset_indices[-1]]:
                onset_indices[-1] = index
    return {"active_duration_ms": active_ms, "onset_count": len(onset_indices), "onset_times_ms": [index * 5 for index in onset_indices]}


def render(output: Path) -> dict:
    output.mkdir(parents=True, exist_ok=True)
    module = clean_digital_pacing
    first_left, first_right = module.render_setting_applied()
    second_left, second_right = module.render_setting_applied()
    byte_stable_source = first_left == second_left and first_right == second_right
    left, right, delivery = master_stereo(first_left, first_right)
    structure = structure_metrics([(a + b) * 0.5 for a, b in zip(left, right, strict=True)])
    wav_name = "01-clean-digital-pacing-repair.wav"
    item = {
        "item_id": "setting_applied--clean_digital--pacing_v3",
        "event_id": "setting_applied",
        "style_id": "clean_digital",
        "style_label": "清晰数字 · 节奏修复",
        "event_outcome": "用户提交的设置已被接受，并且现在已经生效。",
        "preserved_human_passes": ["event_clarity", "causal_coherence", "theme_identity", "comfort"],
        "repair_scope": module.REPAIR_SCOPE,
        "parent_engine_id": module.PARENT_ENGINE_ID,
        "engine_id": module.ENGINE_ID,
        "graph_id": module.GRAPH_ID,
        "engine_implementation_sha256": implementation_sha(Path(module.__file__).resolve()),
        "causal_phases": ["数字确认", "较慢稳定"],
        "mechanism": "仍为同一低调制双算子 FM 单次确认；只延长主体与衰减，没有增加扫描、旋律或装饰动作。",
        "human_issue_repaired": "声音太短，太快",
        "wav": wav_name,
        "wav_sha256": write_pcm24(output / wav_name, left, right),
        "duration_ms": round(len(left) / SAMPLE_RATE * 1000),
        "sample_rate_hz": SAMPLE_RATE,
        "channels": 2,
        "sample_width_bits": 24,
        "byte_stable_source": byte_stable_source,
        "technical_metrics": {**{key: round(value, 9) for key, value in delivery.items()}, **structure},
        "technical_passed": byte_stable_source and delivery["sample_peak_dbfs"] <= -4.5 and abs(delivery["dc_offset"]) < 0.0001 and 280 <= structure["active_duration_ms"] <= 380 and structure["onset_count"] == 1,
        "production_qualified": False,
    }
    manifest = {
        "contract": "timbre_clean_digital_pacing_repair_review_v1",
        "status": "single_targeted_repair_pending_human",
        "candidate_count": 1,
        "retry_budget_remaining_after_this_pack": 0,
        "other_accepted_anchors_retested": False,
        "automatic_qualification_granted": False,
        "item": item,
    }
    encoded = json.dumps(manifest, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")
    manifest["content_sha256"] = hashlib.sha256(encoded).hexdigest()
    (output / "manifest.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    (output / "review.html").write_text(review_html(manifest), encoding="utf-8")
    return manifest


def _radio(name: str, value: str, label: str) -> str:
    return f'<label><input type="radio" name="{html.escape(name)}" value="{html.escape(value)}"> {html.escape(label)}</label>'


def review_html(manifest: dict) -> str:
    item = manifest["item"]
    return f"""<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Batch 51 清晰数字节奏修复</title>
<style>:root{{--bg:#101216;--panel:#1a1e25;--line:#343b48;--text:#edf0f5;--muted:#aeb7c6;--accent:#85d1c4}}*{{box-sizing:border-box}}body{{margin:0;background:var(--bg);color:var(--text);font:16px/1.55 system-ui,"Microsoft YaHei",sans-serif}}main{{max-width:720px;margin:auto;padding:34px 18px 80px}}.card{{background:var(--panel);border:1px solid var(--line);border-radius:14px;padding:24px}}.intro{{color:var(--muted)}}audio{{width:100%;margin:18px 0}}fieldset{{border:1px solid var(--line);border-radius:9px;margin:10px 0;padding:11px}}label{{display:block;margin:7px 0}}textarea{{width:100%;min-height:88px;margin-top:12px;background:#11141a;color:var(--text);border:1px solid var(--line);border-radius:8px;padding:10px}}button{{margin-top:20px;padding:12px 22px;border:0;border-radius:9px;background:var(--accent);color:#10201d;font-weight:700}}#status{{margin-left:12px;color:var(--muted)}}</style></head><body><main>
<h1>清晰数字 · 单条节奏修复</h1><p class="intro">上一轮的功能、逻辑、独立性和舒适度已经通过，不再重复验收。本页只判断延长后的速度、重复使用和产品可用性。</p>
<article class="card" data-item-id="{html.escape(item['item_id'])}"><h2>设置已应用</h2><p><strong>保留：</strong>单次低调制 FM 数字确认、原有音高与风格身份。</p><p><strong>只修改：</strong>主体和自然衰减更长；没有新增扫描、旋律或第二个装饰动作。</p>
<audio controls preload="metadata" src="{html.escape(item['wav'])}"></audio>
<fieldset><legend>1. 现在的速度如何？</legend>{_radio('pacing','right','合适')}{_radio('pacing','too_fast','仍太快')}{_radio('pacing','too_slow','变得太慢')}{_radio('pacing','uncertain','不确定')}</fieldset>
<fieldset><legend>2. 反复出现是否可以接受？</legend>{_radio('repetition','suitable','可以')}{_radio('repetition','unsuitable','不可以')}{_radio('repetition','uncertain','不确定')}</fieldset>
<fieldset><legend>3. 这一条现在能否用于产品？</legend>{_radio('production_usability','usable','可用')}{_radio('production_usability','not_usable','不可用')}{_radio('production_usability','uncertain','不确定')}</fieldset>
<textarea maxlength="1000" placeholder="若存在负面或不确定判断，请说明实际听到的问题；三项全通过时可不填。"></textarea></article>
<button id="submit">提交单条复验</button><span id="status"></span><script>
document.querySelector('#submit').addEventListener('click',async()=>{{const card=document.querySelector('.card');const fields={{}};for(const key of ['pacing','repetition','production_usability']){{const chosen=card.querySelector(`input[name="${{key}}"]:checked`);if(!chosen){{document.querySelector('#status').textContent='三项都需要判断。';return}}fields[key]=chosen.value}}const notes=card.querySelector('textarea').value.trim();const positive=fields.pacing==='right'&&fields.repetition==='suitable'&&fields.production_usability==='usable';if(!positive&&[...notes].length<4){{document.querySelector('#status').textContent='存在负面或不确定判断时，请至少写四个字说明原因。';return}}const payload={{contract:'timbre_clean_digital_pacing_repair_review_v1',response:{{item_id:card.dataset.itemId,...fields,notes}}}};const status=document.querySelector('#status');status.textContent='正在提交…';try{{const response=await fetch('/submit',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify(payload)}});const result=await response.json();if(!response.ok)throw new Error(result.error||'提交失败');status.textContent='已保存，可以告诉我“已提交”。'}}catch(error){{status.textContent='提交失败：'+error.message}}}});
</script></main></body></html>"""


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, default=REPO_ROOT / "outputs" / "sfx-batch51" / "clean-digital-pacing-repair-v1")
    args = parser.parse_args()
    manifest = render(args.output.resolve())
    print(json.dumps({"output": str(args.output.resolve()), "technical_passed": manifest["item"]["technical_passed"], "metrics": manifest["item"]["technical_metrics"], "content_sha256": manifest["content_sha256"]}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
