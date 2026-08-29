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
from preflight_native_expansion import preflight  # noqa: E402
from theme_engines_v3 import clean_digital_credential, dry_tactile_toggle  # noqa: E402

VOCABULARY_PATH = SCRIPT_DIR.parent / "references" / "theme-vocabularies.v2.json"
EVENT_SCORE_ROOT = SCRIPT_DIR.parent / "references" / "event-scores"
ANCHOR_ROOT = REPO_ROOT / "outputs" / "sfx-batch52" / "theme-vocabulary-representative-v1"
DEFINITIONS = (
    {
        "theme_id": "clean_digital",
        "module": clean_digital_credential,
        "render": clean_digital_credential.render_credential_verified,
        "anchor_source": ANCHOR_ROOT / "02-clean_digital-data_sync_completed.wav",
        "anchor_name": "anchor-clean-digital-data-sync-completed.wav",
        "anchor_score": EVENT_SCORE_ROOT / "clean-digital-data-sync-completed.anchor.v1.json",
        "candidate_score": EVENT_SCORE_ROOT / "clean-digital-credential-verified.rejected.v1.json",
    },
    {
        "theme_id": "dry_tactile",
        "module": dry_tactile_toggle,
        "render": dry_tactile_toggle.render_toggle_engaged,
        "anchor_source": ANCHOR_ROOT / "03-dry_tactile-item_docked.wav",
        "anchor_name": "anchor-dry-tactile-item-docked.wav",
        "anchor_score": EVENT_SCORE_ROOT / "dry-tactile-item-docked.anchor.v1.json",
        "candidate_score": EVENT_SCORE_ROOT / "dry-tactile-toggle-engaged.rejected.v1.json",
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
    smooth = [
        sum(db_values[max(0, index - 1) : min(len(db_values), index + 2)])
        / len(db_values[max(0, index - 1) : min(len(db_values), index + 2)])
        for index in range(len(db_values))
    ]
    novelty = [0.0] + [max(0.0, smooth[index] - smooth[index - 1]) for index in range(1, len(smooth))]
    sorted_novelty = sorted(novelty)
    floor = max(1.8, sorted_novelty[min(len(sorted_novelty) - 1, round(0.88 * (len(sorted_novelty) - 1)))])
    onsets: list[int] = []
    for index in range(1, len(novelty) - 1):
        if db_values[index] < threshold or novelty[index] < floor:
            continue
        if novelty[index] >= novelty[index - 1] and novelty[index] > novelty[index + 1]:
            if not onsets or index - onsets[-1] >= 14:
                onsets.append(index)
            elif novelty[index] > novelty[onsets[-1]]:
                onsets[-1] = index
    return {
        "active_duration_ms": active_ms,
        "onset_count": len(onsets),
        "onset_times_ms": [index * 5 for index in onsets],
    }


def render(output: Path) -> dict:
    if output.exists():
        raise ValueError("output already exists; native expansion never overwrites evidence")
    output.mkdir(parents=True)
    vocabulary = json.loads(VOCABULARY_PATH.read_text(encoding="utf-8"))
    themes = {theme["theme_id"]: theme for theme in vocabulary["themes"]}
    items = []
    for order, definition in enumerate(DEFINITIONS, start=1):
        theme = themes[definition["theme_id"]]
        event = theme["next_event"]
        anchor = theme["native_anchor_evidence"]
        if file_sha(definition["anchor_source"]) != anchor["wav_sha256"]:
            raise ValueError(f"accepted native anchor drift: {definition['theme_id']}")
        shutil.copyfile(definition["anchor_source"], output / definition["anchor_name"])
        first_left, first_right = definition["render"]()
        second_left, second_right = definition["render"]()
        byte_stable_source = first_left == second_left and first_right == second_right
        left, right, delivery = master_stereo(first_left, first_right)
        mono = [(a + b) * 0.5 for a, b in zip(left, right, strict=True)]
        structure = structure_metrics(mono)
        duration_ms = round(len(left) / SAMPLE_RATE * 1000)
        duration_contract = event["duration_ms"]
        wav_name = f"{order:02d}-{definition['theme_id']}-{event['event_id']}.wav"
        wav_sha = write_pcm24(output / wav_name, left, right)
        technical_passed = (
            byte_stable_source
            and all(math.isfinite(value) for value in left + right)
            and delivery["sample_peak_dbfs"] <= -4.5
            and abs(delivery["dc_offset"]) < 0.0001
            and duration_contract["minimum"] <= duration_ms <= duration_contract["maximum"]
            and 1 <= structure["onset_count"] <= 2
            and wav_sha != anchor["wav_sha256"]
        )
        items.append(
            {
                "order": order,
                "item_id": f"{definition['theme_id']}--{event['event_id']}--native-expansion-v1",
                "theme_id": definition["theme_id"],
                "theme_label": theme["display_name"],
                "event_id": event["event_id"],
                "trigger": event["trigger"],
                "event_outcome": event["outcome"],
                "causal_score": event["causal_score"],
                "prominence": event["prominence"],
                "repetition_frequency": event["repetition_frequency"],
                "success_criteria": event["success_criteria"],
                "forbidden_interpretations": event["forbidden_interpretations"],
                "material_palette": theme["material_palette"],
                "pollution_boundaries": theme["pollution_boundaries"],
                "accepted_native_anchor": {
                    "event_id": anchor["event_id"],
                    "wav": definition["anchor_name"],
                    "wav_sha256": anchor["wav_sha256"],
                    "quality_tier": anchor["quality_tier"],
                    "decision_confidence": anchor["decision_confidence"],
                    "rejudged": False,
                },
                "engine_id": definition["module"].ENGINE_ID,
                "graph_id": definition["module"].GRAPH_ID,
                "engine_implementation_sha256": implementation_sha(Path(definition["module"].__file__).resolve()),
                "supported_events": list(definition["module"].SUPPORTED_EVENTS),
                "architectural_gates": definition["module"].ARCHITECTURAL_GATES,
                "wav": wav_name,
                "wav_sha256": wav_sha,
                "duration_ms": duration_ms,
                "sample_rate_hz": SAMPLE_RATE,
                "channels": 2,
                "sample_width_bits": 24,
                "byte_stable_source": byte_stable_source,
                "technical_metrics": {
                    **{key: round(value, 9) for key, value in delivery.items()},
                    **structure,
                },
                "technical_passed": technical_passed,
                "production_qualified": False,
            }
        )
    if not all(item["technical_passed"] for item in items):
        raise ValueError("native expansion technical gate failed")
    preflight_reports = []
    for definition, item in zip(DEFINITIONS, items, strict=True):
        report = preflight(
            definition["anchor_score"],
            definition["candidate_score"],
            output / definition["anchor_name"],
            output / item["wav"],
            Path(definition["module"].__file__).resolve(),
        )
        report_name = f"preflight-{definition['theme_id']}.json"
        (output / report_name).write_text(
            json.dumps(report, ensure_ascii=False, indent=2) + "\n",
            encoding="utf-8",
        )
        preflight_reports.append({"theme_id": definition["theme_id"], "report": report_name, "passed": report["passed"]})
    if not all(report["passed"] for report in preflight_reports):
        raise ValueError("native expansion architectural preflight failed; no listening pack may be created")
    raise ValueError(
        "legacy Python listening-pack creation is retired; route machine-passed candidates through "
        "SystemInteractionCandidatePipeline and SystemInteractionCandidateReviewPackV1"
    )
    manifest = {
        "contract": "timbre_theme_native_expansion_review_v1",
        "status": "bounded_two_native_events_ready_pending_human",
        "vocabulary_contract": vocabulary["contract"],
        "vocabulary_sha256": file_sha(VOCABULARY_PATH),
        "candidate_count": 2,
        "participating_theme_ids": ["clean_digital", "dry_tactile"],
        "paused_theme_ids": ["soft_resonant", "warm_analog"],
        "common_event_required": False,
        "accepted_native_anchors_rejudged": False,
        "hidden_retry_count": 0,
        "production_reachable": False,
        "automatic_quality_qualification_granted": False,
        "architectural_preflight_reports": preflight_reports,
        "items": items,
    }
    encoded = json.dumps(manifest, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")
    manifest["content_sha256"] = hashlib.sha256(encoded).hexdigest()
    (output / "manifest.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    (output / "review.html").write_text(review_html(manifest), encoding="utf-8")
    return manifest


def field(item_id: str, key: str, legend: str, choices: tuple[tuple[str, str], ...]) -> str:
    options = "".join(
        f'<label><input type="radio" name="{html.escape(item_id)}--{key}" value="{value}"> {html.escape(label)}</label>'
        for value, label in choices
    )
    return f"<fieldset><legend>{html.escape(legend)}</legend>{options}</fieldset>"


def review_html(manifest: dict) -> str:
    cards = []
    for item in manifest["items"]:
        item_id = item["item_id"]
        fields = "".join(
            (
                field(item_id, "event_clarity", "1. 目标功能是否听得清楚？", (("clear", "清楚"), ("unclear", "不清楚"), ("uncertain", "不确定"))),
                field(item_id, "causal_coherence", "2. 两个动作的声音逻辑是否顺畅？", (("coherent", "顺畅"), ("incoherent", "不顺畅"), ("uncertain", "不确定"))),
                field(item_id, "comfort", "3. 是否舒适、没有杂音或污染？", (("comfortable", "舒适"), ("uncomfortable", "不舒适/有污染"), ("uncertain", "不确定"))),
                field(item_id, "repetition", "4. 按页面说明的频率重复是否合适？", (("suitable", "合适"), ("unsuitable", "不合适"), ("uncertain", "不确定"))),
                field(item_id, "production_usability", "5. 现在能否用于对应系统交互？", (("usable", "可用"), ("not_usable", "不可用"), ("uncertain", "不确定"))),
                field(item_id, "theme_cohesion", "6. 与本主题已通过锚点是否属于同一声音世界？", (("cohesive", "同一主题"), ("incohesive", "不像同一主题"), ("uncertain", "不确定"))),
                field(item_id, "quality_tier", "7. 真实质量档位？", (("reject", "拒绝"), ("marginal", "勉强"), ("solid", "扎实"), ("exceptional", "优秀"))),
                field(item_id, "decision_confidence", "8. 判断信心？", (("low", "低"), ("medium", "中"), ("high", "高"))),
            )
        )
        causal = " → ".join(html.escape(value) for value in item["causal_score"])
        forbidden = "、".join(html.escape(value) for value in item["forbidden_interpretations"])
        cards.append(
            f'''<article class="card" data-item-id="{html.escape(item_id)}"><div class="number">{item['order']:02d}</div><h2>{html.escape(item['theme_label'])}</h2>
<section class="anchor"><h3>已通过的本主题原生锚点 · 只作风格参照</h3><p>{html.escape(item['accepted_native_anchor']['event_id'])}；不要重新评分。</p><audio controls preload="metadata" src="{html.escape(item['accepted_native_anchor']['wav'])}"></audio></section>
<section class="candidate"><h3>本轮新功能：{html.escape(item['event_outcome'])}</h3><p><b>触发：</b>{html.escape(item['trigger'])}</p><p><b>设计目的：</b>{html.escape(item['success_criteria'])}</p><p><b>声音动作：</b>{causal}</p><p><b>预计频率：</b>{html.escape(item['repetition_frequency'])}</p><p><b>不能听成：</b>{forbidden}</p><audio controls preload="metadata" src="{html.escape(item['wav'])}"></audio></section>
<div class="fields">{fields}</div><textarea maxlength="1000" placeholder="请写你实际听到的声音逻辑；若不是扎实/优秀且高信心，必须说明问题。"></textarea></article>'''
        )
    ids = json.dumps([item["item_id"] for item in manifest["items"]], ensure_ascii=False)
    return f'''<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>主题原生功能扩展验收</title><style>
:root{{--bg:#0f1115;--panel:#191d24;--line:#394351;--text:#edf1f6;--muted:#aeb8c7;--accent:#7fd5c2}}*{{box-sizing:border-box}}body{{margin:0;background:var(--bg);color:var(--text);font:15px/1.55 system-ui,"Microsoft YaHei",sans-serif}}main{{max-width:1180px;margin:auto;padding:28px 18px 80px}}.intro{{max-width:920px;color:var(--muted)}}.notice{{border-left:4px solid var(--accent);background:#15211f;padding:13px 16px;margin:20px 0}}.grid{{display:grid;grid-template-columns:repeat(auto-fit,minmax(520px,1fr));gap:18px}}.card{{position:relative;background:var(--panel);border:1px solid var(--line);border-radius:14px;padding:22px}}.number{{position:absolute;right:18px;top:12px;font-size:28px;color:#697686;font-weight:700}}h2{{margin-top:0}}.anchor,.candidate{{border:1px solid var(--line);border-radius:10px;padding:12px;margin:10px 0}}.anchor{{color:var(--muted)}}.candidate{{border-color:#4b7167}}audio{{width:100%}}.fields{{display:grid;grid-template-columns:1fr 1fr;gap:8px}}fieldset{{border:1px solid var(--line);border-radius:8px;padding:9px}}label{{display:block;margin:4px 0}}textarea{{width:100%;min-height:100px;margin-top:12px;background:#101319;color:var(--text);border:1px solid var(--line);border-radius:8px;padding:10px}}button{{margin-top:24px;padding:12px 22px;border:0;border-radius:9px;background:var(--accent);color:#10201d;font-weight:700}}#status{{margin-left:12px;color:var(--muted)}}@media(max-width:650px){{.grid,.fields{{grid-template-columns:1fr}}}}</style></head><body><main>
<h1>主题原生功能扩展验收</h1><p class="intro">本轮只有两个主题、两个不同功能。清晰数字不再生成通用设置提示，干爽触感也不复用同一内容；柔和共鸣和温暖模拟仍暂停。</p><div class="notice">只有扎实或优秀且高信心才形成主题扩展证据。提交后先分析，不自动追加。</div><section class="grid">{''.join(cards)}</section><button id="submit">提交两条评审</button><span id="status"></span><script>
const ids={ids};const keys=['event_clarity','causal_coherence','comfort','repetition','production_usability','theme_cohesion','quality_tier','decision_confidence'];const positive={{event_clarity:'clear',causal_coherence:'coherent',comfort:'comfortable',repetition:'suitable',production_usability:'usable',theme_cohesion:'cohesive'}};
document.querySelector('#submit').addEventListener('click',async()=>{{const responses=[];for(const id of ids){{const card=document.querySelector(`[data-item-id="${{id}}"]`);const values={{}};for(const key of keys){{const selected=card.querySelector(`input[name="${{id}}--${{key}}"]:checked`);if(!selected){{document.querySelector('#status').textContent='每条八项都必须判断。';card.scrollIntoView({{behavior:'smooth'}});return}}values[key]=selected.value}}const notes=card.querySelector('textarea').value.trim();const basePass=Object.entries(positive).every(([key,value])=>values[key]===value);const qualityPass=['solid','exceptional'].includes(values.quality_tier)&&values.decision_confidence==='high';if((!basePass||!qualityPass)&&[...notes].length<4){{document.querySelector('#status').textContent='非扎实高信心通过时，请写明实际听感。';card.scrollIntoView({{behavior:'smooth'}});return}}responses.push({{item_id:id,...values,notes}})}}const status=document.querySelector('#status');status.textContent='正在保存…';try{{const response=await fetch('/submit',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify({{contract:'timbre_theme_native_expansion_review_v1',responses}})}});const body=await response.json();if(!response.ok)throw new Error(body.error||'保存失败');status.textContent='已保存，可以告诉我“已提交”。'}}catch(error){{status.textContent='保存失败：'+error.message}}}});
</script></main></body></html>'''


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, default=REPO_ROOT / "outputs" / "sfx-batch54" / "theme-native-expansion-v1")
    args = parser.parse_args()
    manifest = render(args.output.resolve())
    print(json.dumps({"output": str(args.output.resolve()), "candidate_count": manifest["candidate_count"], "technical_pass_count": sum(item["technical_passed"] for item in manifest["items"]), "content_sha256": manifest["content_sha256"]}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
