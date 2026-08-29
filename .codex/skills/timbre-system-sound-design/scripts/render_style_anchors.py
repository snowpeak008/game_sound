#!/usr/bin/env python3
from __future__ import annotations

import argparse
import hashlib
import html
import json
import sys
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parents[3]
sys.path.insert(0, str(SCRIPT_DIR))

from engines import crystal_fm, mechanical_physical, soft_modal, warm_subtractive  # noqa: E402
from engines.common import SAMPLE_RATE, implementation_sha, master_stereo, write_pcm24  # noqa: E402


STYLES = (
    {
        "style_id": "soft_modal",
        "label": "柔和模态",
        "module": soft_modal,
        "purpose": "以柔和触发和逐步展开的共振表示设备被系统接纳并稳定存在。",
        "causal_phases": ["柔和到达", "共振展开", "稳定消散"],
        "forbidden": "不能像普通提示铃、上行音阶、玻璃敲击或加了混响的旧音效。",
    },
    {
        "style_id": "crystal_fm",
        "label": "晶体 FM",
        "module": crystal_fm,
        "purpose": "以两次数字扫描和一次结晶收束表示设备被识别并完成数字绑定。",
        "causal_phases": ["第一次扫描", "第二次确认", "结晶锁定"],
        "forbidden": "不能只是高音提示铃，不能刺耳，也不能与柔和模态共享同一音符骨架。",
    },
    {
        "style_id": "mechanical_physical",
        "label": "机械物理",
        "module": mechanical_physical,
        "purpose": "以导轨滑入、触点接触和闩锁稳定表示设备完成物理接入。",
        "causal_phases": ["导轨滑入", "触点接触", "闩锁稳定"],
        "forbidden": "不能出现无法解释的杂物碰撞、重复弹跳、摩托/武器感或长金属振铃。",
    },
    {
        "style_id": "warm_subtractive",
        "label": "温暖减法",
        "module": warm_subtractive,
        "purpose": "以一个连续的模拟握手动作从收拢到打开再稳定，表示连接已被温和接纳。",
        "causal_phases": ["握手建立", "谐波打开", "温暖稳定"],
        "forbidden": "不能靠单纯降低滤波器伪装温暖，不能有底噪、嗡声或普通升降调提示。",
    },
)


def render(output: Path) -> dict:
    output.mkdir(parents=True, exist_ok=True)
    items = []
    for order, style in enumerate(STYLES, start=1):
        module = style["module"]
        first_left, first_right = module.render_device_added()
        second_left, second_right = module.render_device_added()
        byte_stable_source = first_left == second_left and first_right == second_right
        left, right, metrics = master_stereo(first_left, first_right)
        wav_name = f"{order:02d}-{style['style_id']}-device-added.wav"
        wav_sha = write_pcm24(output / wav_name, left, right)
        module_path = Path(module.__file__).resolve()
        items.append({
            "order": order,
            "item_id": f"device_added--{style['style_id']}",
            "event_id": "device_added",
            "event_outcome": "一个此前不存在的设备已经被系统接入并可被识别。",
            "style_id": style["style_id"],
            "style_label": style["label"],
            "engine_id": module.ENGINE_ID,
            "graph_id": module.GRAPH_ID,
            "engine_module": module_path.name,
            "engine_implementation_sha256": implementation_sha(module_path),
            "purpose": style["purpose"],
            "causal_phases": style["causal_phases"],
            "forbidden": style["forbidden"],
            "wav": wav_name,
            "wav_sha256": wav_sha,
            "duration_ms": round(len(left) / SAMPLE_RATE * 1000),
            "sample_rate_hz": SAMPLE_RATE,
            "channels": 2,
            "sample_width_bits": 24,
            "byte_stable_source": byte_stable_source,
            "technical_metrics": {key: round(value, 9) for key, value in metrics.items()},
            "technical_passed": byte_stable_source and metrics["sample_peak_dbfs"] <= -4.5 and abs(metrics["dc_offset"]) < 0.0001,
            "human_theme_identity": "pending",
            "production_qualified": False,
        })

    manifest = {
        "contract": "timbre_system_style_anchor_review_v1",
        "status": "development_only_pending_human",
        "common_event_id": "device_added",
        "candidate_count": len(items),
        "production_reachable": False,
        "automatic_theme_qualification_granted": False,
        "shared_identity_renderer": False,
        "shared_delivery_utilities_only": ["pcm24_wav", "dc_removal", "boundary_fade", "peak_and_rms_safety"],
        "items": items,
    }
    encoded = json.dumps(manifest, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")
    manifest["content_sha256"] = hashlib.sha256(encoded).hexdigest()
    (output / "manifest.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    (output / "review.html").write_text(review_html(manifest), encoding="utf-8")
    return manifest


def review_html(manifest: dict) -> str:
    cards = []
    for item in manifest["items"]:
        phases = " → ".join(html.escape(value) for value in item["causal_phases"])
        cards.append(f"""
        <article class="card" data-item-id="{html.escape(item['item_id'])}">
          <div class="number">{item['order']:02d}</div>
          <h2>{html.escape(item['style_label'])}</h2>
          <p><strong>共同功能：</strong>设备已接入</p>
          <p><strong>声音逻辑：</strong>{phases}</p>
          <p><strong>设计目的：</strong>{html.escape(item['purpose'])}</p>
          <p class="forbidden"><strong>不能听成：</strong>{html.escape(item['forbidden'])}</p>
          <audio controls preload="metadata" src="{html.escape(item['wav'])}"></audio>
          <fieldset>
            <legend>与其他风格相比，这是一套独立声音语言吗？</legend>
            <label><input type="radio" name="{html.escape(item['item_id'])}" value="distinct"> 是，明显独立</label>
            <label><input type="radio" name="{html.escape(item['item_id'])}" value="same_family"> 否，仍像同一家族换皮</label>
            <label><input type="radio" name="{html.escape(item['item_id'])}" value="uncertain"> 不确定</label>
          </fieldset>
          <textarea maxlength="1000" placeholder="写下你实际听到的声音、逻辑问题、污染或舒适度问题"></textarea>
        </article>""")
    item_ids = json.dumps([item["item_id"] for item in manifest["items"]], ensure_ascii=False)
    return f"""<!doctype html>
<html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Batch 49 独立声音主题锚点试听</title>
<style>
:root{{--bg:#101216;--panel:#1a1e25;--line:#343b48;--text:#edf0f5;--muted:#aeb7c6;--accent:#85d1c4;--bad:#e7a59d}}
*{{box-sizing:border-box}} body{{margin:0;background:var(--bg);color:var(--text);font:16px/1.55 system-ui,"Microsoft YaHei",sans-serif}}
main{{max-width:980px;margin:auto;padding:32px 20px 80px}} h1{{font-size:30px;margin-bottom:8px}} .intro{{color:var(--muted);max-width:820px}}
.notice{{border-left:4px solid var(--accent);background:#16201f;padding:14px 16px;margin:22px 0 30px}}
.grid{{display:grid;grid-template-columns:repeat(auto-fit,minmax(360px,1fr));gap:18px}} .card{{position:relative;background:var(--panel);border:1px solid var(--line);border-radius:14px;padding:22px}}
.number{{position:absolute;right:18px;top:14px;color:#667184;font-size:26px;font-weight:700}} h2{{margin:0 0 14px}} p{{margin:8px 0}} .forbidden{{color:var(--bad)}} audio{{width:100%;margin:15px 0}}
fieldset{{border:1px solid var(--line);border-radius:10px;padding:12px}} label{{display:block;margin:7px 0}} textarea{{width:100%;min-height:96px;margin-top:12px;background:#11141a;color:var(--text);border:1px solid var(--line);border-radius:8px;padding:10px}}
#submit{{margin-top:26px;padding:12px 22px;border:0;border-radius:9px;background:var(--accent);color:#10201d;font-weight:700;cursor:pointer}} #status{{margin-left:14px;color:var(--muted)}}
</style></head><body><main>
<h1>独立声音主题锚点试听</h1>
<p class="intro">四条全部表达同一个功能“设备已接入”，但分别来自四种不同合成机制。本轮只验证声音世界是否真正独立，以及每条自身逻辑是否成立；不批准整套主题。</p>
<div class="notice">请先分别描述你听到了什么，再判断是否独立。若任意两条仍像同一声音稍改音色，请直接判“同一家族换皮”，我们会停止并返回引擎设计。</div>
<section class="grid">{''.join(cards)}</section>
<button id="submit">提交这一轮评审</button><span id="status"></span>
<script>
const itemIds={item_ids};
document.querySelector('#submit').addEventListener('click', async () => {{
  const responses=[];
  for (const itemId of itemIds) {{
    const card=document.querySelector(`[data-item-id="${{itemId}}"]`);
    const selected=card.querySelector('input[type=radio]:checked');
    if (!selected) {{ document.querySelector('#status').textContent='每条都需要选择一个判断。'; card.scrollIntoView({{behavior:'smooth'}}); return; }}
    responses.push({{item_id:itemId,verdict:selected.value,notes:card.querySelector('textarea').value.trim()}});
  }}
  const status=document.querySelector('#status'); status.textContent='正在提交…';
  try {{
    const response=await fetch('/submit',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify({{contract:'timbre_system_style_anchor_review_v1',responses}})}});
    const result=await response.json();
    if (!response.ok) throw new Error(result.error||'提交失败');
    status.textContent='已保存，可以告诉我“已提交”。';
  }} catch(error) {{ status.textContent='提交失败：'+error.message; }}
}});
</script></main></body></html>"""


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, default=REPO_ROOT / "outputs" / "sfx-batch49" / "independent-engine-anchor-v1")
    args = parser.parse_args()
    manifest = render(args.output.resolve())
    print(json.dumps({
        "output": str(args.output.resolve()),
        "candidate_count": manifest["candidate_count"],
        "technical_pass_count": sum(item["technical_passed"] for item in manifest["items"]),
        "content_sha256": manifest["content_sha256"],
    }, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
