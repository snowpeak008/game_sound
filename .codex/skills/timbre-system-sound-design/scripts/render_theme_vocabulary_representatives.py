#!/usr/bin/env python3
from __future__ import annotations

import argparse
import hashlib
import html
import json
import math
import shutil
import sys
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parents[3]
sys.path.insert(0, str(SCRIPT_DIR))

from engines.common import SAMPLE_RATE, implementation_sha, master_stereo, write_pcm24  # noqa: E402
from theme_engines_v1 import clean_digital_theme, dry_tactile_theme, soft_resonant_theme, warm_analog_theme  # noqa: E402


VOCABULARY_PATH = SCRIPT_DIR.parent / "references" / "theme-vocabularies.v1.json"
THEMES = (
    {
        "theme_id": "soft_resonant",
        "module": soft_resonant_theme,
        "render": soft_resonant_theme.render_quiet_message_received,
        "anchor_source": REPO_ROOT / "outputs" / "sfx-batch50" / "product-conventional-style-anchor-v1" / "01-soft_resonant-setting-applied.wav",
        "anchor_name": "anchor-soft-resonant-setting-applied.wav",
    },
    {
        "theme_id": "clean_digital",
        "module": clean_digital_theme,
        "render": clean_digital_theme.render_data_sync_completed,
        "anchor_source": REPO_ROOT / "outputs" / "sfx-batch51" / "clean-digital-pacing-repair-v1" / "01-clean-digital-pacing-repair.wav",
        "anchor_name": "anchor-clean-digital-setting-applied.wav",
    },
    {
        "theme_id": "dry_tactile",
        "module": dry_tactile_theme,
        "render": dry_tactile_theme.render_item_docked,
        "anchor_source": REPO_ROOT / "outputs" / "sfx-batch50" / "product-conventional-style-anchor-v1" / "03-dry_tactile-setting-applied.wav",
        "anchor_name": "anchor-dry-tactile-setting-applied.wav",
    },
    {
        "theme_id": "warm_analog",
        "module": warm_analog_theme,
        "render": warm_analog_theme.render_session_ready,
        "anchor_source": REPO_ROOT / "outputs" / "sfx-batch50" / "product-conventional-style-anchor-v1" / "04-warm_analog-setting-applied.wav",
        "anchor_name": "anchor-warm-analog-setting-applied.wav",
    },
)


def file_sha(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def structure_metrics(samples: list[float]) -> dict[str, int | list[int]]:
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


def abs_correlation(first: list[float], second: list[float]) -> float:
    size = max(len(first), len(second))
    a = first + [0.0] * (size - len(first))
    b = second + [0.0] * (size - len(second))
    mean_a = sum(a) / size
    mean_b = sum(b) / size
    numerator = sum((x - mean_a) * (y - mean_b) for x, y in zip(a, b, strict=True))
    energy_a = sum((x - mean_a) ** 2 for x in a)
    energy_b = sum((y - mean_b) ** 2 for y in b)
    return abs(numerator / math.sqrt(max(1e-20, energy_a * energy_b)))


def render(output: Path) -> dict:
    output.mkdir(parents=True, exist_ok=True)
    vocabulary = json.loads(VOCABULARY_PATH.read_text(encoding="utf-8"))
    vocab_by_id = {theme["theme_id"]: theme for theme in vocabulary["themes"]}
    items = []
    mono_signals: dict[str, list[float]] = {}
    for order, definition in enumerate(THEMES, start=1):
        theme = vocab_by_id[definition["theme_id"]]
        anchor_source = definition["anchor_source"]
        if file_sha(anchor_source) != theme["anchor_evidence"]["wav_sha256"]:
            raise ValueError(f"anchor hash mismatch: {definition['theme_id']}")
        shutil.copyfile(anchor_source, output / definition["anchor_name"])
        first_left, first_right = definition["render"]()
        second_left, second_right = definition["render"]()
        stable = first_left == second_left and first_right == second_right
        left, right, delivery = master_stereo(first_left, first_right)
        mono = [(a + b) * 0.5 for a, b in zip(left, right, strict=True)]
        mono_signals[definition["theme_id"]] = mono
        structure = structure_metrics(mono)
        event = theme["representative_native_event"]
        wav_name = f"{order:02d}-{definition['theme_id']}-{event['event_id']}.wav"
        module_path = Path(definition["module"].__file__).resolve()
        duration_ms = round(len(left) / SAMPLE_RATE * 1000)
        items.append({
            "order": order,
            "item_id": f"{definition['theme_id']}--{event['event_id']}",
            "theme_id": definition["theme_id"],
            "theme_label": theme["display_name"],
            "event_id": event["event_id"],
            "event_outcome": event["outcome"],
            "causal_score": event["score"],
            "why_theme_native": event["why_native"],
            "material_palette": theme["material_palette"],
            "pollution_boundaries": theme["pollution_boundaries"],
            "anchor": {
                "event_id": theme["anchor_evidence"]["event_id"],
                "wav": definition["anchor_name"],
                "wav_sha256": theme["anchor_evidence"]["wav_sha256"],
                "quality_tier": theme["anchor_evidence"]["quality_tier"],
                "decision_confidence": theme["anchor_evidence"]["decision_confidence"],
            },
            "engine_id": definition["module"].ENGINE_ID,
            "graph_id": definition["module"].GRAPH_ID,
            "engine_implementation_sha256": implementation_sha(module_path),
            "wav": wav_name,
            "wav_sha256": write_pcm24(output / wav_name, left, right),
            "duration_ms": duration_ms,
            "sample_rate_hz": SAMPLE_RATE,
            "channels": 2,
            "sample_width_bits": 24,
            "byte_stable_source": stable,
            "technical_metrics": {**{key: round(value, 9) for key, value in delivery.items()}, **structure},
            "technical_passed": stable and delivery["sample_peak_dbfs"] <= -4.5 and abs(delivery["dc_offset"]) < 0.0001 and 300 <= duration_ms <= 950 and structure["onset_count"] <= 2,
            "production_qualified": False,
        })
    correlations = []
    theme_ids = [item["theme_id"] for item in items]
    for first_index, first_id in enumerate(theme_ids):
        for second_id in theme_ids[first_index + 1 :]:
            correlations.append({"first_theme_id": first_id, "second_theme_id": second_id, "absolute_waveform_correlation": round(abs_correlation(mono_signals[first_id], mono_signals[second_id]), 6)})
    manifest = {
        "contract": "timbre_theme_vocabulary_representative_review_v1",
        "status": "bounded_four_item_pack_pending_human",
        "vocabulary_contract": vocabulary["contract"],
        "vocabulary_sha256": file_sha(VOCABULARY_PATH),
        "candidate_count": len(items),
        "new_candidate_count_per_theme": 1,
        "existing_anchors_rejudged": False,
        "production_reachable": False,
        "automatic_quality_qualification_granted": False,
        "pairwise_diagnostics_not_qualification": correlations,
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
    for item in manifest["items"]:
        item_id = item["item_id"]
        fields = "".join((
            _field(item_id, "event_clarity", "1. 新功能是否听得清楚？", (("clear", "清楚"), ("unclear", "不清楚"), ("uncertain", "不确定"))),
            _field(item_id, "causal_coherence", "2. 声音逻辑是否顺畅？", (("coherent", "顺畅"), ("incoherent", "不顺畅"), ("uncertain", "不确定"))),
            _field(item_id, "comfort", "3. 是否舒适、无污染？", (("comfortable", "舒适"), ("uncomfortable", "不舒适/有污染"), ("uncertain", "不确定"))),
            _field(item_id, "repetition", "4. 反复出现是否可以接受？", (("suitable", "可以"), ("unsuitable", "不可以"), ("uncertain", "不确定"))),
            _field(item_id, "production_usability", "5. 新功能音现在能否用于产品？", (("usable", "可用"), ("not_usable", "不可用"), ("uncertain", "不确定"))),
            _field(item_id, "theme_cohesion", "6. 与上方旧锚点是否属于同一风格？", (("cohesive", "属于同一风格"), ("incohesive", "不像同一风格"), ("uncertain", "不确定"))),
            _field(item_id, "quality_tier", "7. 真实质量档位？", (("reject", "拒绝"), ("marginal", "勉强可用"), ("solid", "扎实合格"), ("exceptional", "优秀"))),
            _field(item_id, "decision_confidence", "8. 你对判断有多确定？", (("low", "低"), ("medium", "中"), ("high", "高"))),
        ))
        materials = "、".join(html.escape(value) for value in item["material_palette"])
        forbidden = "、".join(html.escape(value) for value in item["pollution_boundaries"])
        score = " → ".join(html.escape(value) for value in item["causal_score"])
        cards.append(f"""<article class="card" data-item-id="{html.escape(item_id)}"><div class="number">{item['order']:02d}</div><h2>{html.escape(item['theme_label'])}</h2>
<section class="audio-block anchor"><h3>旧锚点 · 只作风格参照</h3><p>设置已应用。不要重新评价旧功能，只记住它的材料身份。</p><audio controls preload="metadata" src="{html.escape(item['anchor']['wav'])}"></audio></section>
<section class="audio-block native"><h3>新原生功能 · {html.escape(item['event_outcome'])}</h3><p><strong>声音逻辑：</strong>{score}</p><p><strong>主题材料：</strong>{materials}</p><p><strong>不能听成：</strong>{forbidden}</p><audio controls preload="metadata" src="{html.escape(item['wav'])}"></audio></section>
<div class="fields">{fields}</div><textarea maxlength="1000" placeholder="若不是扎实/优秀且高信心，必须说明实际听到什么、哪一段有问题。"></textarea></article>""")
    ids = json.dumps([item["item_id"] for item in manifest["items"]], ensure_ascii=False)
    return f"""<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Batch 52 主题词汇代表验收</title><style>
:root{{--bg:#0f1115;--panel:#191d24;--line:#353d4a;--text:#edf1f6;--muted:#aeb8c7;--accent:#82d4c4;--warm:#e7c58f}}*{{box-sizing:border-box}}body{{margin:0;background:var(--bg);color:var(--text);font:15px/1.5 system-ui,"Microsoft YaHei",sans-serif}}main{{max-width:1180px;margin:auto;padding:30px 18px 80px}}.intro{{max-width:930px;color:var(--muted)}}.notice{{border-left:4px solid var(--accent);background:#15201e;padding:13px 16px;margin:20px 0 26px}}.grid{{display:grid;grid-template-columns:repeat(auto-fit,minmax(520px,1fr));gap:18px}}.card{{position:relative;background:var(--panel);border:1px solid var(--line);border-radius:14px;padding:22px}}.number{{position:absolute;right:18px;top:12px;font-size:28px;color:#647081;font-weight:700}}h2{{margin-top:0}}h3{{margin:0 0 7px;font-size:17px}}.audio-block{{border:1px solid var(--line);border-radius:10px;padding:12px;margin:10px 0}}.anchor{{background:#171a20;color:var(--muted)}}.native{{border-color:#49695f}}audio{{width:100%;margin-top:8px}}.fields{{display:grid;grid-template-columns:1fr 1fr;gap:8px;margin-top:12px}}fieldset{{border:1px solid var(--line);border-radius:8px;padding:9px}}legend{{color:#dde5ee}}label{{display:block;margin:4px 0}}textarea{{width:100%;min-height:92px;margin-top:12px;background:#101319;color:var(--text);border:1px solid var(--line);border-radius:8px;padding:10px}}button{{margin-top:24px;padding:12px 22px;border:0;border-radius:9px;background:var(--accent);color:#10201d;font-weight:700}}#status{{margin-left:12px;color:var(--muted)}}@media(max-width:650px){{.grid,.fields{{grid-template-columns:1fr}}}}</style></head><body><main>
<h1>主题词汇代表验收</h1><p class="intro">每套主题只新增一个最适合它的原生功能。先听旧锚点记住风格，再听新功能。这里第一次明确区分“勉强可用、扎实合格、优秀”，不会把你的宽容当成高质量。</p>
<div class="notice">共 4 条新声音，不是大矩阵。任何 `marginal` 都不会晋级；只有 `solid/exceptional + high confidence` 才能成为后续主题证据。</div><section class="grid">{''.join(cards)}</section>
<button id="submit">提交四套主题评审</button><span id="status"></span><script>
const ids={ids};const keys=['event_clarity','causal_coherence','comfort','repetition','production_usability','theme_cohesion','quality_tier','decision_confidence'];
const positive={{event_clarity:'clear',causal_coherence:'coherent',comfort:'comfortable',repetition:'suitable',production_usability:'usable',theme_cohesion:'cohesive'}};
document.querySelector('#submit').addEventListener('click',async()=>{{const responses=[];for(const id of ids){{const card=document.querySelector(`[data-item-id="${{id}}"]`);const values={{}};for(const key of keys){{const selected=card.querySelector(`input[name="${{id}}--${{key}}"]:checked`);if(!selected){{document.querySelector('#status').textContent='每条的八项都必须判断。';card.scrollIntoView({{behavior:'smooth'}});return}}values[key]=selected.value}}const notes=card.querySelector('textarea').value.trim();const basePass=Object.entries(positive).every(([key,value])=>values[key]===value);const qualityPass=['solid','exceptional'].includes(values.quality_tier)&&values.decision_confidence==='high';if((!basePass||!qualityPass)&&[...notes].length<4){{document.querySelector('#status').textContent='非扎实高信心通过时，必须写明实际听感。';card.scrollIntoView({{behavior:'smooth'}});return}}responses.push({{item_id:id,...values,notes}})}}const status=document.querySelector('#status');status.textContent='正在提交…';try{{const response=await fetch('/submit',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify({{contract:'timbre_theme_vocabulary_representative_review_v1',responses}})}});const result=await response.json();if(!response.ok)throw new Error(result.error||'提交失败');status.textContent='已保存，可以告诉我“已提交”。'}}catch(error){{status.textContent='提交失败：'+error.message}}}});
</script></main></body></html>"""


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, default=REPO_ROOT / "outputs" / "sfx-batch52" / "theme-vocabulary-representative-v1")
    args = parser.parse_args()
    manifest = render(args.output.resolve())
    print(json.dumps({"output": str(args.output.resolve()), "candidate_count": manifest["candidate_count"], "technical_pass_count": sum(item["technical_passed"] for item in manifest["items"]), "content_sha256": manifest["content_sha256"]}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
