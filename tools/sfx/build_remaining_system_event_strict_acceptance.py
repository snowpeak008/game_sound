#!/usr/bin/env python3
"""Build the fixed ten-item Batch 42 strict review from real production Rust outputs."""

from __future__ import annotations

import hashlib
import html
import json
import math
from pathlib import Path
from typing import Any
import wave


ROOT = Path(__file__).resolve().parents[2]
RUN_A = ROOT / "outputs/sfx-batch42/remaining-core-run-a"
RUN_B = ROOT / "outputs/sfx-batch42/remaining-core-run-b"
PACKAGE_ID = "sfx-batch42-remaining-system-event-strict-acceptance-v1"
PURPOSE = "single_bounded_remaining_system_event_strict_acceptance"
EXPECTED_EVENTS = [
    "toggle_on", "toggle_off", "panel_open", "panel_close", "hover",
    "progress_increment", "workflow_step_advanced", "delete_commit", "denied", "achievement",
]


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def write_json_atomic(path: Path, value: Any) -> None:
    temporary = path.with_suffix(path.suffix + ".tmp")
    temporary.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    temporary.replace(path)


def pcm24_metrics(path: Path) -> dict[str, Any]:
    with wave.open(str(path), "rb") as stream:
        channels = stream.getnchannels()
        sample_width = stream.getsampwidth()
        sample_rate = stream.getframerate()
        frames = stream.getnframes()
        raw = stream.readframes(frames)
    require(channels == 2, f"{path.name}: channels drift")
    require(sample_width == 3, f"{path.name}: sample width drift")
    require(sample_rate == 48_000, f"{path.name}: sample rate drift")
    require(frames > 0 and len(raw) == frames * channels * sample_width, f"{path.name}: frame closure drift")
    peak = 0
    square_sum = 0.0
    clip_count = 0
    sample_count = len(raw) // 3
    for offset in range(0, len(raw), 3):
        value = raw[offset] | (raw[offset + 1] << 8) | (raw[offset + 2] << 16)
        if value & 0x800000:
            value -= 0x1000000
        absolute = abs(value)
        peak = max(peak, absolute)
        square_sum += (value / 8_388_608.0) ** 2
        clip_count += int(absolute >= 8_388_607)
    require(peak > 8_388, f"{path.name}: signal is silent or negligible")
    require(clip_count == 0, f"{path.name}: signal clips")
    rms = math.sqrt(square_sum / sample_count)
    return {
        "frames": frames,
        "duration_ms": round(frames * 1000 / sample_rate, 6),
        "peak_dbfs": round(20 * math.log10(peak / 8_388_608.0), 6),
        "rms_dbfs": round(20 * math.log10(max(rms, 1e-12)), 6),
        "clip_sample_count": clip_count,
        "sample_rate_hz": sample_rate,
        "channels": channels,
        "sample_width_bits": sample_width * 8,
    }


def build(run_a: Path = RUN_A, run_b: Path = RUN_B) -> dict[str, Any]:
    require(not (run_a / "review-manifest.json").exists(), "review package already exists")
    index_a_path = run_a / "rust-index.json"
    index_b_path = run_b / "rust-index.json"
    index = json.loads(index_a_path.read_text(encoding="utf-8"))
    require(index == json.loads(index_b_path.read_text(encoding="utf-8")), "production index is not deterministic")
    require(index["package_id"] == PACKAGE_ID and index["purpose"] == PURPOSE, "package identity drift")
    require(index["generation_backend"] == "system_interaction_template_service_rust_production", "renderer route drift")
    require(index["model_generation_used"] is False, "model generation must not be used")
    require(index["external_asset_used"] is False, "external assets must not be used")
    require(index["candidate_generation_used"] is False, "candidate generation must not be used")
    require(index["style_id"] == "neutral_clear--balanced", "style scope drift")
    require(index["item_count"] == 10 and len(index["items"]) == 10, "fixed denominator drift")
    require([item["event_id"] for item in index["items"]] == EXPECTED_EVENTS, "event identity/order drift")

    public_items = []
    analysis_items = []
    hashes = set()
    for item in index["items"]:
        require(item["production_ready"] is True and item["raw_dsp_controls_exposed"] is False, "production admission drift")
        require(item["sample_rate_hz"] == 48_000 and item["channels"] == 2 and item["sample_width_bits"] == 24, "render metadata drift")
        path_a = run_a / item["relative_path"]
        path_b = run_b / item["relative_path"]
        media_sha256 = sha256_file(path_a)
        require(media_sha256 == sha256_file(path_b), f"{item['event_id']}: production bytes are not stable")
        require(media_sha256 not in hashes, f"{item['event_id']}: duplicate audio identity")
        hashes.add(media_sha256)
        metrics = pcm24_metrics(path_a)
        public_items.append({
            "item_id": item["item_id"],
            "event_id": item["event_id"],
            "label_zh": item["label_zh"],
            "purpose_zh": item["purpose_zh"],
            "trigger_zh": item["trigger_zh"],
            "sound_logic_zh": item["sound_logic_zh"],
            "must_not_zh": item["must_not_zh"],
            "audio_path": item["relative_path"],
            "audio_sha256": media_sha256,
            "technical_passed": True,
        })
        analysis_items.append({**item, "audio_sha256": media_sha256, "metrics": metrics, "byte_stable": True, "technical_passed": True})

    automatic = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "run_a_index_sha256": sha256_file(index_a_path),
        "run_b_index_sha256": sha256_file(index_b_path),
        "item_count": 10,
        "items": analysis_items,
        "summary": {
            "production_route_pass_count": 10,
            "byte_stable_count": 10,
            "unique_audio_count": 10,
            "pcm24_contract_pass_count": 10,
            "signal_safety_pass_count": 10,
            "semantic_quality_granted_by_machine": False,
        },
        "human_review_complete": False,
        "qualification_granted": False,
    }
    write_json_atomic(run_a / "automatic-analysis.json", automatic)
    manifest = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "selection_rule": "all_ten_remaining_public_core_events_once_in_canonical_order_no_extension",
        "automatic_analysis_sha256": sha256_file(run_a / "automatic-analysis.json"),
        "item_count": 10,
        "items": public_items,
        "human_review_complete": False,
        "qualification_granted": False,
    }
    write_json_atomic(run_a / "review-manifest.json", manifest)
    (run_a / "review.html").write_text(review_html(manifest), encoding="utf-8")
    return manifest


def review_html(manifest: dict[str, Any]) -> str:
    cards = []
    for index, item in enumerate(manifest["items"], start=1):
        item_id = item["item_id"]
        cards.append(f'''<article data-item="{html.escape(item_id)}"><h2>{index}. {html.escape(item["label_zh"])}</h2>
<dl><dt>音效内容与目的</dt><dd>{html.escape(item["purpose_zh"])}</dd><dt>播放时机</dt><dd>{html.escape(item["trigger_zh"])}</dd><dt>应有声音逻辑</dt><dd>{html.escape(item["sound_logic_zh"])}</dd><dt>禁止误读</dt><dd>{html.escape(item["must_not_zh"])}</dd></dl>
<audio controls preload="metadata" src="{html.escape(item["audio_path"])}"></audio>
<fieldset><legend>音效内容是否能准确表达上述用途？</legend><label><input type="radio" name="{item_id}-semantic" value="pass">准确</label><label><input type="radio" name="{item_id}-semantic" value="fail">不准确</label></fieldset>
<fieldset><legend>声音动作的起因、过程、结束是否顺畅闭合？</legend><label><input type="radio" name="{item_id}-structure" value="pass">顺畅闭合</label><label><input type="radio" name="{item_id}-structure" value="fail">逻辑断裂/多余</label></fieldset>
<label>听感舒适度（1差—5好）<select data-field="comfort"><option value="">请选择</option><option>1</option><option>2</option><option>3</option><option>4</option><option>5</option></select></label>
<fieldset><legend>能否直接用于正式软件中的这个事件？</legend><label><input type="radio" name="{item_id}-usable" value="true">能</label><label><input type="radio" name="{item_id}-usable" value="false">不能</label></fieldset>
<label>请描述你实际听到了什么，以及与目标不符之处<textarea data-field="notes" maxlength="500"></textarea></label></article>''')
    payload = json.dumps(manifest, ensure_ascii=False).replace("</", "<\\/")
    return f'''<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>剩余系统事件严格验收</title><style>
body{{font-family:system-ui,sans-serif;background:#0f1319;color:#eef2f7;max-width:960px;margin:auto;padding:28px}}.notice{{background:#192534;border-left:4px solid #62a4ff;padding:14px 18px}}article{{background:#1a2029;border:1px solid #3b4657;border-radius:12px;padding:20px;margin:20px 0}}h2{{margin-top:0}}dl{{display:grid;grid-template-columns:150px 1fr;gap:8px 14px}}dt{{font-weight:700;color:#a9c9ff}}dd{{margin:0}}audio{{width:100%;margin:16px 0}}fieldset,label{{display:block;margin:13px 0}}fieldset label{{display:inline-block;margin-right:26px}}select,textarea,button{{font:inherit}}textarea{{display:block;box-sizing:border-box;width:100%;min-height:78px;background:#0d1117;color:#eef2f7;border:1px solid #526176;border-radius:7px;padding:8px}}button{{padding:12px 22px;border:0;border-radius:8px;background:#4f86f7;color:white;font-weight:700}}#status{{margin-left:12px}}
</style></head><body><h1>剩余系统事件严格验收（固定10条）</h1><div class="notice">这些声音全部直接来自当前软件的正式 Rust renderer，不是新候选。请按每张卡公开的用途与声音逻辑严格判断。任何一条失败都会单独记录，不用照顾总体通过率；本轮不会自动追加。</div>{''.join(cards)}<button id="submit">提交固定10条评审</button><span id="status"></span><script>
const manifest={payload};
document.querySelector('#submit').addEventListener('click',async()=>{{
 const decisions=[];
 for(const item of manifest.items){{const card=document.querySelector(`[data-item="${{item.item_id}}"]`);const semantic=card.querySelector(`input[name="${{item.item_id}}-semantic"]:checked`);const structure=card.querySelector(`input[name="${{item.item_id}}-structure"]:checked`);const comfort=card.querySelector('[data-field="comfort"]').value;const usable=card.querySelector(`input[name="${{item.item_id}}-usable"]:checked`);if(!semantic||!structure||!comfort||!usable){{document.querySelector('#status').textContent='请完成全部10条必填项';return}}decisions.push({{item_id:item.item_id,semantic_identity:semantic.value,event_structure:structure.value,timbre_comfort:Number(comfort),production_usable:usable.value==='true',notes:card.querySelector('[data-field="notes"]').value}})}}
 const body={{schema_version:'1.0.0',package_id:manifest.package_id,purpose:manifest.purpose,reviewer:{{kind:'human',reviewed_at_utc:new Date().toISOString()}},decisions,human_review_complete:true,qualification_granted:false}};
 const response=await fetch('/submit',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify(body)}});const result=await response.json();document.querySelector('#status').textContent=response.ok?'已保存，本轮结束':`保存失败：${{result.message||result.error}}`;
}});</script></body></html>'''


def main() -> int:
    manifest = build()
    print(json.dumps({"status": "ready_for_strict_human_acceptance", "output": str(RUN_A), "itemCount": manifest["item_count"], "qualificationGranted": False}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
