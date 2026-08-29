#!/usr/bin/env python3
"""Build the bounded seven-pair human palette calibration package."""

from __future__ import annotations

import argparse
import hashlib
import html
import json
import shutil
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
REGISTRY_PATH = ROOT / "outputs/sfx-batch16/system-interaction-style-registry-v1.json"


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def review_html(manifest: dict[str, Any]) -> str:
    cards = []
    for pair in manifest["pairs"]:
        pair_id = html.escape(pair["pair_id"])
        cards.append(f"""
<section class="card" data-pair="{pair_id}">
  <h2>{html.escape(pair['palette_label_zh'])} <small>校准目标：{html.escape(pair['palette_definition_zh'])}</small></h2>
  <p>事件：{html.escape(pair['event_label_zh'])}　原型：{html.escape(pair['archetype_label_zh'])}</p>
  <div class="audios">
    <label>A · 已批准均衡基准<audio controls preload="metadata" src="{html.escape(pair['balanced']['relative_path'])}"></audio></label>
    <label>B · 候选 palette<audio controls preload="metadata" src="{html.escape(pair['candidate']['relative_path'])}"></audio></label>
  </div>
  <div class="checks">
    <label><input type="checkbox" data-field="palette_difference_clear"> A/B 差异清楚，不只是微小音调变化</label>
    <label><input type="checkbox" data-field="palette_character_match"> B 符合“{html.escape(pair['palette_label_zh'])}”定义</label>
    <label><input type="checkbox" data-field="event_semantics_preserved"> B 仍能清楚表达该系统事件</label>
    <label><input type="checkbox" data-field="harmful_side_effects_absent"> B 没有刺耳、浑浊、拖尾或空间副作用</label>
    <label><input type="checkbox" data-field="candidate_production_usable"> B 可作为正式系统互动音效使用</label>
  </div>
  <textarea data-field="notes" maxlength="500" placeholder="可选备注；若未通过，请写最直接的原因"></textarea>
</section>""")
    package_json = json.dumps({
        "schema_version": "1.0.0",
        "package_id": manifest["package_id"],
        "purpose": manifest["purpose"],
    }, ensure_ascii=False)
    return f"""<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>系统互动音效 Palette 有界校准</title><style>
body{{font-family:system-ui,sans-serif;background:#101318;color:#edf2f7;margin:0}}main{{max-width:980px;margin:auto;padding:28px}}h1{{margin-bottom:8px}}.notice{{background:#18202b;border:1px solid #334155;padding:14px;border-radius:10px}}.card{{background:#171c24;border:1px solid #303846;border-radius:14px;padding:18px;margin:18px 0}}h2 small{{display:block;color:#a9b6c8;font-size:14px;margin-top:6px}}.audios{{display:grid;grid-template-columns:1fr 1fr;gap:14px}}audio{{display:block;width:100%;margin-top:8px}}.checks label{{display:block;margin:11px 0}}textarea{{width:100%;min-height:72px;box-sizing:border-box;background:#0e1117;color:#fff;border:1px solid #3c4758;border-radius:8px;padding:10px}}button{{background:#4f8cff;color:white;border:0;border-radius:9px;padding:12px 22px;font-size:16px;cursor:pointer}}#status{{margin-left:12px}}@media(max-width:700px){{.audios{{grid-template-columns:1fr}}}}
</style></head><body><main><h1>7 组 Palette 最终校准</h1><p class="notice">这里只比较已批准 balanced 基准 A 与候选 B。必须听完 7 组；未勾选即记为不通过。保存会直接写回项目，不会下载到浏览器下载目录。</p>
{''.join(cards)}
<button id="save">保存并提交</button><span id="status"></span>
<script>
const base={package_json};
document.getElementById('save').addEventListener('click',async()=>{{
 const decisions=[...document.querySelectorAll('.card')].map(card=>({{
  pair_id:card.dataset.pair,
  palette_difference_clear:card.querySelector('[data-field=palette_difference_clear]').checked,
  palette_character_match:card.querySelector('[data-field=palette_character_match]').checked,
  event_semantics_preserved:card.querySelector('[data-field=event_semantics_preserved]').checked,
  harmful_side_effects_absent:card.querySelector('[data-field=harmful_side_effects_absent]').checked,
  candidate_production_usable:card.querySelector('[data-field=candidate_production_usable]').checked,
  notes:card.querySelector('[data-field=notes]').value.trim()
 }}));
 const response={{...base,reviewer:{{kind:'human',reviewed_at_utc:new Date().toISOString()}},decisions,human_review_complete:true,qualification_granted:false}};
 const status=document.getElementById('status'); status.textContent='正在保存…';
 try{{const result=await fetch('/submit',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify(response)}}); const body=await result.json(); if(!result.ok)throw new Error(body.message||body.error); status.textContent='已保存到项目：'+body.responseFile; status.style.color='#72e0a5';}}
 catch(error){{status.textContent='保存失败：请确认从本地审核服务器打开页面。'+error; status.style.color='#ff8a8a';}}
}});
</script></main></body></html>"""


def build(analysis_path: Path, run_path: Path, output: Path) -> dict[str, Any]:
    require(not output.exists(), "review output already exists")
    analysis = json.loads(analysis_path.read_text(encoding="utf-8"))
    registry = json.loads(REGISTRY_PATH.read_text(encoding="utf-8"))
    require(analysis["automatic_summary"]["automatic_gate_passed"] is True, "automatic gate not passed")
    require(analysis["bounded_human_calibration_allowed"] is True, "human calibration not allowed")
    require(analysis["machine_scores_can_promote"] is False, "analysis permits machine promotion")
    require(
        all(item["event_id"] == "confirm" for item in analysis["calibration_selection"]),
        "palette calibration may only use the human-validated confirm semantic anchor",
    )
    profiles = {profile["style_id"]: profile for profile in registry["profiles"]}
    event_labels = {"confirm": "确认成功", "error": "操作错误", "warning": "系统警告"}
    palette_definitions = {
        "soft_color": ("柔化", "更圆润、更少硬边，保留清晰度"),
        "bright_color": ("明亮", "更明亮、更清脆，但不能刺耳"),
        "dark_color": ("深色", "更暗、更厚，不能浑浊"),
        "compact": ("紧凑", "更短、更窄、更利落"),
        "spacious": ("宽阔", "空间更宽、尾部更舒展，事件仍清楚"),
        "restrained": ("克制", "更低调、更少纹理与冲击，仍可识别"),
        "expressive": ("张扬", "更鲜明、更有冲击和空间，但不失控"),
    }
    output.mkdir()
    (output / "audio").mkdir()
    pairs = []
    for ordinal, selected in enumerate(analysis["calibration_selection"], start=1):
        palette_id = selected["palette_id"]
        label, definition = palette_definitions[palette_id]
        balanced_source = run_path / "audio" / f"{selected['event_id']}--{selected['balanced_style_id']}.wav"
        candidate_source = run_path / "audio" / f"{selected['event_id']}--{selected['candidate_style_id']}.wav"
        require(balanced_source.is_file() and candidate_source.is_file(), "selected audio missing")
        balanced_name = f"{ordinal:02d}-{palette_id}-A-balanced.wav"
        candidate_name = f"{ordinal:02d}-{palette_id}-B-candidate.wav"
        shutil.copyfile(balanced_source, output / "audio" / balanced_name)
        shutil.copyfile(candidate_source, output / "audio" / candidate_name)
        profile = profiles[selected["candidate_style_id"]]
        pairs.append({
            "pair_id": f"palette-{ordinal:02d}-{palette_id}",
            "palette_id": palette_id,
            "palette_label_zh": label,
            "palette_definition_zh": definition,
            "event_id": selected["event_id"],
            "event_label_zh": event_labels[selected["event_id"]],
            "archetype_id": selected["archetype_id"],
            "archetype_label_zh": profile["label_zh"].split(" / ", 1)[0],
            "selection_reason": "highest_automatic_similarity_risk_within_palette",
            "risk_absolute_correlation": selected["risk_absolute_correlation"],
            "risk_relative_rms_delta": selected["risk_relative_rms_delta"],
            "balanced": {"style_id": selected["balanced_style_id"], "relative_path": f"audio/{balanced_name}", "sha256": sha256_file(output / "audio" / balanced_name)},
            "candidate": {"style_id": selected["candidate_style_id"], "relative_path": f"audio/{candidate_name}", "sha256": sha256_file(output / "audio" / candidate_name)},
        })
    require(len(pairs) == 7, "review pair denominator drift")
    manifest = {
        "schema_version": "1.0.0",
        "package_id": "system-interaction-palette-calibration-review-v1",
        "purpose": "bounded_human_palette_calibration_after_complete_automatic_gate",
        "review_contract": "palette_calibration_v1",
        "analysis_file_sha256": sha256_file(analysis_path),
        "pair_count": 7,
        "audio_item_count": 14,
        "pairs": pairs,
        "human_review_complete": False,
        "qualification_granted": False,
        "machine_scores_can_promote": False,
    }
    (output / "review-manifest.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    (output / "review.html").write_text(review_html(manifest), encoding="utf-8")
    return manifest


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--analysis", type=Path, required=True)
    parser.add_argument("--run", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    analysis, run, output = args.analysis.resolve(), args.run.resolve(), args.output.resolve()
    require(args.analysis.is_absolute() and args.run.is_absolute() and args.output.is_absolute(), "paths must be absolute")
    require(analysis.is_file() and run.is_dir() and output.parent.is_dir(), "input/output parent missing")
    manifest = build(analysis, run, output)
    print(json.dumps({"status": "bounded_palette_review_ready", "output": str(output), "pairCount": manifest["pair_count"], "audioItemCount": manifest["audio_item_count"], "qualificationGranted": False}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
