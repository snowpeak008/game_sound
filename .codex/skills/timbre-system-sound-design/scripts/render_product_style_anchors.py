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
from engines_product_v2 import clean_digital, dry_tactile, soft_resonant, warm_analog  # noqa: E402


STYLES = (
    {
        "style_id": "soft_resonant",
        "label": "柔和共鸣",
        "module": soft_resonant,
        "causal_phases": ["柔和接触", "圆润收稳"],
        "mechanism": "绒面般的短触发进入单组阻尼共振；没有扫描、旋律或长尾。",
        "identity": "安静、柔和、有实体触感，适合高频设置反馈。",
        "forbidden": "玻璃敲击、提示铃、弹珠、长时间回响。",
    },
    {
        "style_id": "clean_digital",
        "label": "清晰数字",
        "module": clean_digital,
        "causal_phases": ["数字确认", "快速稳定"],
        "mechanism": "低调制深度的双算子 FM 单次确认；没有两次扫描或高频结晶尾音。",
        "identity": "精确、克制、数字化，但不能刺耳或像游戏技能。",
        "forbidden": "扫描器、魔法、激光、警报、旋律片段。",
    },
    {
        "style_id": "dry_tactile",
        "label": "干爽触感",
        "module": dry_tactile,
        "causal_phases": ["控件触点", "闩锁落定"],
        "mechanism": "阻尼聚合物触点加一次很轻的闩锁收束；没有滑轨和散落碰撞。",
        "identity": "短、干、可触摸，像可靠控件而不是具体大型机械。",
        "forbidden": "翅膀、陶瓷、抽屉、枪械、金属掉落、连续杂物声。",
    },
    {
        "style_id": "warm_analog",
        "label": "温暖模拟",
        "module": warm_analog,
        "causal_phases": ["圆润确认", "温和消退"],
        "mechanism": "带限谐波脉冲经过单次减法滤波收稳；没有连续开合扫频。",
        "identity": "温暖、平静、像产品反馈而不是音乐演奏。",
        "forbidden": "嗡声、合成器旋律、科幻扫频、低频浑浊长尾。",
    },
)


def structure_metrics(samples: list[float]) -> dict[str, float | int | list[int]]:
    frame = round(0.020 * SAMPLE_RATE)
    hop = round(0.005 * SAMPLE_RATE)
    rms_values: list[float] = []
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
    onset_indices: list[int] = []
    for index in range(1, len(novelty) - 1):
        if db_values[index] < threshold or novelty[index] < floor:
            continue
        if novelty[index] >= novelty[index - 1] and novelty[index] > novelty[index + 1]:
            if not onset_indices or index - onset_indices[-1] >= 14:
                onset_indices.append(index)
            elif novelty[index] > novelty[onset_indices[-1]]:
                onset_indices[-1] = index
    return {
        "active_duration_ms": active_ms,
        "onset_count": len(onset_indices),
        "onset_times_ms": [index * 5 for index in onset_indices],
    }


def render(output: Path) -> dict:
    output.mkdir(parents=True, exist_ok=True)
    items = []
    for order, style in enumerate(STYLES, start=1):
        module = style["module"]
        first_left, first_right = module.render_setting_applied()
        second_left, second_right = module.render_setting_applied()
        byte_stable_source = first_left == second_left and first_right == second_right
        left, right, delivery = master_stereo(first_left, first_right)
        structure = structure_metrics([(a + b) * 0.5 for a, b in zip(left, right, strict=True)])
        wav_name = f"{order:02d}-{style['style_id']}-setting-applied.wav"
        module_path = Path(module.__file__).resolve()
        item = {
            "order": order,
            "item_id": f"setting_applied--{style['style_id']}",
            "event_id": "setting_applied",
            "event_outcome": "用户提交的设置已被接受，并且现在已经生效。",
            "trigger": "设置页中的一次明确提交；属于可能重复发生的普通产品反馈。",
            "style_id": style["style_id"],
            "style_label": style["label"],
            "engine_id": module.ENGINE_ID,
            "graph_id": module.GRAPH_ID,
            "engine_implementation_sha256": implementation_sha(module_path),
            "causal_phases": style["causal_phases"],
            "mechanism": style["mechanism"],
            "intended_identity": style["identity"],
            "forbidden": style["forbidden"],
            "wav": wav_name,
            "wav_sha256": write_pcm24(output / wav_name, left, right),
            "duration_ms": round(len(left) / SAMPLE_RATE * 1000),
            "sample_rate_hz": SAMPLE_RATE,
            "channels": 2,
            "sample_width_bits": 24,
            "byte_stable_source": byte_stable_source,
            "technical_metrics": {**{key: round(value, 9) for key, value in delivery.items()}, **structure},
            "technical_passed": byte_stable_source
            and delivery["sample_peak_dbfs"] <= -4.5
            and abs(delivery["dc_offset"]) < 0.0001
            and 250 <= round(len(left) / SAMPLE_RATE * 1000) <= 650
            and structure["onset_count"] <= 2,
            "production_qualified": False,
        }
        items.append(item)
    manifest = {
        "contract": "timbre_product_style_anchor_review_v2",
        "status": "development_only_pending_human",
        "common_event_id": "setting_applied",
        "event_score_policy": "one_or_two_familiar_causal_actions",
        "reference_calibration": {
            "reference_count": 12,
            "audio_copied": False,
            "observed_median_duration_ms": 530.1,
            "observed_median_active_duration_ms": 394.1,
            "observed_onset_count_range": [0, 2],
        },
        "candidate_count": len(items),
        "production_reachable": False,
        "automatic_aesthetic_qualification_granted": False,
        "shared_identity_renderer": False,
        "shared_delivery_utilities_only": ["pcm24_wav", "dc_removal", "boundary_fade", "peak_and_rms_safety"],
        "items": items,
    }
    encoded = json.dumps(manifest, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")
    manifest["content_sha256"] = hashlib.sha256(encoded).hexdigest()
    (output / "manifest.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    (output / "review.html").write_text(review_html(manifest), encoding="utf-8")
    return manifest


def _field(item_id: str, key: str, title: str, choices: tuple[tuple[str, str], ...]) -> str:
    options = "".join(
        f'<label><input type="radio" name="{html.escape(item_id)}--{key}" value="{value}"> {html.escape(label)}</label>'
        for value, label in choices
    )
    return f'<fieldset data-key="{key}"><legend>{html.escape(title)}</legend>{options}</fieldset>'


def review_html(manifest: dict) -> str:
    cards = []
    for item in manifest["items"]:
        item_id = html.escape(item["item_id"])
        fields = "".join((
            _field(item["item_id"], "event_clarity", "1. 功能是否清楚？", (("clear", "清楚"), ("unclear", "不清楚"), ("uncertain", "不确定"))),
            _field(item["item_id"], "causal_coherence", "2. 从开始到结束是否顺畅？", (("coherent", "顺畅"), ("incoherent", "不顺畅"), ("uncertain", "不确定"))),
            _field(item["item_id"], "theme_identity", "3. 与另外三条相比是否真正独立？", (("distinct", "独立"), ("same_family", "仍像换皮"), ("uncertain", "不确定"))),
            _field(item["item_id"], "comfort", "4. 声音是否舒适、无污染？", (("comfortable", "舒适"), ("uncomfortable", "不舒适/有污染"), ("uncertain", "不确定"))),
            _field(item["item_id"], "repetition", "5. 反复出现是否可以接受？", (("suitable", "可以"), ("unsuitable", "不可以"), ("uncertain", "不确定"))),
            _field(item["item_id"], "production_usability", "6. 这一条现在能否用于产品？", (("usable", "可用"), ("not_usable", "不可用"), ("uncertain", "不确定"))),
        ))
        phases = " → ".join(html.escape(value) for value in item["causal_phases"])
        cards.append(f"""
        <article class="card" data-item-id="{item_id}">
          <div class="number">{item['order']:02d}</div><h2>{html.escape(item['style_label'])}</h2>
          <p><strong>功能：</strong>{html.escape(item['event_outcome'])}</p>
          <p><strong>声音逻辑：</strong>{phases}</p>
          <p><strong>生成机制：</strong>{html.escape(item['mechanism'])}</p>
          <p><strong>风格目标：</strong>{html.escape(item['intended_identity'])}</p>
          <p class="forbidden"><strong>不能听成：</strong>{html.escape(item['forbidden'])}</p>
          <audio controls preload="metadata" src="{html.escape(item['wav'])}"></audio>
          <div class="fields">{fields}</div>
          <textarea maxlength="1000" placeholder="若任一项为负面或不确定，必须写明是哪一段、像什么；六项全通过时可不填。"></textarea>
        </article>""")
    item_ids = json.dumps([item["item_id"] for item in manifest["items"]], ensure_ascii=False)
    return f"""<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Batch 50 产品化独立风格验收</title><style>
:root{{--bg:#101216;--panel:#1a1e25;--line:#343b48;--text:#edf0f5;--muted:#aeb7c6;--accent:#85d1c4;--bad:#efb0a8}}
*{{box-sizing:border-box}}body{{margin:0;background:var(--bg);color:var(--text);font:15px/1.5 system-ui,"Microsoft YaHei",sans-serif}}main{{max-width:1120px;margin:auto;padding:30px 18px 80px}}
h1{{margin-bottom:8px}}.intro{{max-width:900px;color:var(--muted)}}.notice{{border-left:4px solid var(--accent);background:#16201f;padding:14px 16px;margin:22px 0}}
.grid{{display:grid;grid-template-columns:repeat(auto-fit,minmax(480px,1fr));gap:18px}}.card{{position:relative;background:var(--panel);border:1px solid var(--line);border-radius:14px;padding:22px}}
.number{{position:absolute;right:18px;top:14px;color:#657083;font-size:27px;font-weight:700}}h2{{margin:0 0 12px}}p{{margin:7px 0}}.forbidden{{color:var(--bad)}}audio{{width:100%;margin:14px 0}}
.fields{{display:grid;grid-template-columns:1fr 1fr;gap:9px}}fieldset{{border:1px solid var(--line);border-radius:9px;padding:9px}}legend{{color:#dce4ef}}label{{display:block;margin:5px 0}}
textarea{{width:100%;min-height:86px;margin-top:12px;background:#11141a;color:var(--text);border:1px solid var(--line);border-radius:8px;padding:10px}}
#submit{{margin-top:26px;padding:12px 22px;border:0;border-radius:9px;background:var(--accent);color:#10201d;font-weight:700;cursor:pointer}}#status{{margin-left:12px;color:var(--muted)}}
@media(max-width:620px){{.grid{{grid-template-columns:1fr}}.fields{{grid-template-columns:1fr}}}}
</style></head><body><main><h1>产品化独立风格验收</h1>
<p class="intro">四条都表达“设置已应用”。这次不只判断是否独立，还分别判断功能、逻辑、舒适度、重复使用和产品可用性。每条只含 1–2 个熟悉动作；当前通过不代表整套主题已经通过。</p>
<div class="notice">请先听，再看“不能听成”。备注必须写你实际听到什么；这能区分设计错误、机制错误和单纯偏好。</div><section class="grid">{''.join(cards)}</section>
<button id="submit">提交这一轮评审</button><span id="status"></span><script>
const itemIds={item_ids};const keys=['event_clarity','causal_coherence','theme_identity','comfort','repetition','production_usability'];
const positive={{event_clarity:'clear',causal_coherence:'coherent',theme_identity:'distinct',comfort:'comfortable',repetition:'suitable',production_usability:'usable'}};
document.querySelector('#submit').addEventListener('click',async()=>{{const responses=[];for(const itemId of itemIds){{const card=document.querySelector(`[data-item-id="${{itemId}}"]`);const values={{}};for(const key of keys){{const chosen=card.querySelector(`input[name="${{itemId}}--${{key}}"]:checked`);if(!chosen){{document.querySelector('#status').textContent='每条的六项都必须判断。';card.scrollIntoView({{behavior:'smooth'}});return}}values[key]=chosen.value}}const notes=card.querySelector('textarea').value.trim();const needsExplanation=keys.some(key=>values[key]!==positive[key]);if(needsExplanation&&[...notes].length<4){{document.querySelector('#status').textContent='存在负面或不确定判断时，备注至少写四个字说明原因。';card.scrollIntoView({{behavior:'smooth'}});return}}responses.push({{item_id:itemId,...values,notes}})}}
const status=document.querySelector('#status');status.textContent='正在提交…';try{{const response=await fetch('/submit',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify({{contract:'timbre_product_style_anchor_review_v2',responses}})}});const result=await response.json();if(!response.ok)throw new Error(result.error||'提交失败');status.textContent='已保存，可以告诉我“已提交”。'}}catch(error){{status.textContent='提交失败：'+error.message}}}});
</script></main></body></html>"""


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, default=REPO_ROOT / "outputs" / "sfx-batch50" / "product-conventional-style-anchor-v1")
    args = parser.parse_args()
    manifest = render(args.output.resolve())
    print(json.dumps({"output": str(args.output.resolve()), "candidate_count": manifest["candidate_count"], "technical_pass_count": sum(item["technical_passed"] for item in manifest["items"]), "content_sha256": manifest["content_sha256"]}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
