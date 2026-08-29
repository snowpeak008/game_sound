#!/usr/bin/env python3
"""Analyze Batch 35 warning candidates and build one bounded human review page."""

from __future__ import annotations

import hashlib
import json
import math
from pathlib import Path
import wave
from typing import Any

import numpy as np


ROOT = Path(__file__).resolve().parents[2]
RUN_A = ROOT / "outputs/sfx-batch35/warning-semantic-run-a"
RUN_B = ROOT / "outputs/sfx-batch35/warning-semantic-run-b"
PACKAGE_ID = "sfx-batch35-warning-semantic-anchor-repair-v1"
PURPOSE = "single_bounded_neutral_warning_semantic_anchor_review"
LABELS = ("候选甲", "候选乙", "候选丙")
EXPECTATIONS = (
    "快速三段注意提示：应一听就像需要立即关注的系统警告，不能像确认成功、普通通知或游戏技能音。",
    "高低交替报警提示：应明确表达风险或异常，不能像旋律、来电铃声或严重警报器。",
    "短、短、长注意节奏：应明确表达请立即注意，不能像操作完成、按键反馈或错误落位。",
)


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


def read_pcm24(path: Path) -> tuple[np.ndarray, dict[str, Any]]:
    with wave.open(str(path), "rb") as source:
        channels = source.getnchannels()
        sample_width = source.getsampwidth()
        sample_rate = source.getframerate()
        frames = source.getnframes()
        payload = source.readframes(frames)
    require(channels == 2 and sample_width == 3 and sample_rate == 48_000, "WAV contract drift")
    raw = np.frombuffer(payload, dtype=np.uint8).reshape(-1, 3)
    values = (
        raw[:, 0].astype(np.int32)
        | (raw[:, 1].astype(np.int32) << 8)
        | (raw[:, 2].astype(np.int32) << 16)
    )
    values = np.where(values & 0x800000, values - 0x1000000, values)
    samples = values.astype(np.float64).reshape(-1, channels) / 8_388_608.0
    return samples, {
        "sample_rate_hz": sample_rate,
        "channels": channels,
        "sample_width_bits": sample_width * 8,
        "frames": frames,
        "duration_ms": round(frames * 1000.0 / sample_rate, 6),
    }


def dbfs(value: float) -> float:
    return round(20.0 * math.log10(max(value, 1e-12)), 6)


def analyze(run_a: Path = RUN_A, run_b: Path = RUN_B) -> dict[str, Any]:
    index_a_path = run_a / "rust-index.json"
    index_b_path = run_b / "rust-index.json"
    index = json.loads(index_a_path.read_text(encoding="utf-8"))
    require(index == json.loads(index_b_path.read_text(encoding="utf-8")), "Rust index is not deterministic")
    require(index["package_id"] == PACKAGE_ID and index["purpose"] == PURPOSE, "package identity drift")
    require(index["renderer_version"] == "warning-semantic-anchor-dsp-v1", "renderer version drift")
    require(index["generation_backend"] == "deterministic_rust_dsp", "generation backend drift")
    require(index["model_generation_used"] is False and index["external_asset_used"] is False, "generation boundary drift")
    require(index["candidate_count"] == 3 and len(index["items"]) == 3, "candidate denominator drift")
    require(index["machine_scores_can_promote"] is False and index["qualification_granted"] is False, "authority drift")

    analyzed = []
    audio_hashes: set[str] = set()
    for item in index["items"]:
        path_a = run_a / item["relative_path"]
        path_b = run_b / item["relative_path"]
        audio_hash = sha256_file(path_a)
        require(audio_hash == sha256_file(path_b), "candidate WAV is not byte-stable")
        require(audio_hash not in audio_hashes, "candidate WAV duplicate")
        audio_hashes.add(audio_hash)
        samples, contract = read_pcm24(path_a)
        require(contract["duration_ms"] == float(item["target_ms"]), "duration drift")
        peak = float(np.max(np.abs(samples)))
        rms = float(np.sqrt(np.mean(samples * samples)))
        dc = float(np.max(np.abs(np.mean(samples, axis=0))))
        require(-9.05 <= dbfs(peak) <= -8.95, "peak target drift")
        require(-31.0 <= dbfs(rms) <= -14.0, "whole-file RMS out of bounds")
        require(dc <= 0.001 and peak < 1.0, "signal safety failed")
        onsets = item["onsets_ms"]
        require(len(onsets) == item["expected_onset_count"], "onset denominator drift")
        onset_rms = []
        for onset_ms in onsets:
            start = onset_ms * 48
            window = samples[start : start + 60 * 48]
            require(window.size > 0, "onset window missing")
            value = dbfs(float(np.sqrt(np.mean(window * window))))
            require(value >= -25.0, "onset is not audible")
            onset_rms.append(value)
        analyzed.append({
            **item,
            "audio_sha256": audio_hash,
            "byte_stable": True,
            "technical_passed": True,
            "audio_contract": contract,
            "peak_dbfs": dbfs(peak),
            "whole_file_rms_dbfs": dbfs(rms),
            "dc_offset_max": round(dc, 9),
            "onset_window_rms_dbfs": onset_rms,
        })
    return {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "run_a_index_sha256": sha256_file(index_a_path),
        "run_b_index_sha256": sha256_file(index_b_path),
        "candidate_count": 3,
        "items": analyzed,
        "summary": {
            "byte_stable_count": 3,
            "unique_audio_count": 3,
            "pcm24_contract_pass_count": 3,
            "signal_safety_pass_count": 3,
            "structure_window_pass_count": 3,
            "automatic_gate_passed": True,
            "semantic_identity_machine_proven": False,
        },
        "machine_scores_can_promote": False,
        "human_review_complete": False,
        "qualification_granted": False,
    }


def build(run_a: Path = RUN_A, run_b: Path = RUN_B) -> dict[str, Any]:
    require(not (run_a / "review-manifest.json").exists(), "review package already built")
    automatic = analyze(run_a, run_b)
    write_json_atomic(run_a / "automatic-analysis.json", automatic)
    items = []
    for index, item in enumerate(automatic["items"]):
        items.append({
            "item_id": item["candidate_id"],
            "label_zh": LABELS[index],
            "expectation_zh": EXPECTATIONS[index],
            "audio_path": item["relative_path"],
            "audio_sha256": item["audio_sha256"],
            "technical_passed": True,
        })
    manifest = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "selection_rule": "exact_three_distinct_warning_grammars_no_extension",
        "automatic_analysis_sha256": sha256_file(run_a / "automatic-analysis.json"),
        "item_count": 3,
        "items": items,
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
        cards.append(f'''<article data-item="{item_id}"><h2>{item["label_zh"]}</h2><p>{item["expectation_zh"]}</p>
<audio controls preload="metadata" src="{item["audio_path"]}"></audio>
<fieldset><legend>不看名称，仅凭声音，是否明确具有“系统警告、需要立即注意”的语义？</legend><label><input type="radio" name="{item_id}-semantic" value="pass">是</label><label><input type="radio" name="{item_id}-semantic" value="fail">否</label></fieldset>
<fieldset><legend>提示次数、节奏与结束是否清楚？</legend><label><input type="radio" name="{item_id}-structure" value="pass">清楚</label><label><input type="radio" name="{item_id}-structure" value="fail">不清楚</label></fieldset>
<label>听感舒适度（1 差—5 好）<select data-field="comfort"><option value="">请选择</option><option>1</option><option>2</option><option>3</option><option>4</option><option>5</option></select></label>
<fieldset><legend>在“中性系统警告”这个用途下能否直接使用？</legend><label><input type="radio" name="{item_id}-usable" value="true">能</label><label><input type="radio" name="{item_id}-usable" value="false">不能</label></fieldset>
<label>可选：它更像什么，或哪里需要改<textarea data-field="notes" maxlength="500"></textarea></label></article>''')
    payload = json.dumps(manifest, ensure_ascii=False).replace("</", "<\\/")
    return f'''<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>中性系统警告语义修复验收</title><style>
body{{font-family:system-ui,sans-serif;background:#101318;color:#eef2f7;max-width:920px;margin:auto;padding:28px}}article{{background:#1a2029;border:1px solid #364152;border-radius:12px;padding:20px;margin:18px 0}}audio{{width:100%;margin:10px 0}}fieldset,label{{display:block;margin:12px 0}}fieldset label{{display:inline-block;margin-right:24px}}select,textarea,button{{font:inherit}}textarea{{display:block;width:100%;min-height:64px;background:#0e1116;color:#eef2f7;border:1px solid #4b586b;border-radius:6px}}button{{padding:12px 20px;border:0;border-radius:8px;background:#4f86f7;color:white;font-weight:700}}#status{{margin-left:12px}}
</style></head><body><h1>中性系统警告语义修复（固定 3 条）</h1><p>这次只验证“是否真的像系统警告”，不验证风格。三条都可以判失败；本页不会自动恢复生产资格，也不会继续追加候选。</p>{''.join(cards)}<button id="submit">提交并保存到项目</button><span id="status"></span><script>
const manifest={payload};
document.querySelector('#submit').addEventListener('click',async()=>{{
 const decisions=[];
 for(const item of manifest.items){{const card=document.querySelector(`[data-item="${{item.item_id}}"]`);const semantic=card.querySelector(`input[name="${{item.item_id}}-semantic"]:checked`);const structure=card.querySelector(`input[name="${{item.item_id}}-structure"]:checked`);const comfort=card.querySelector('[data-field="comfort"]').value;const usable=card.querySelector(`input[name="${{item.item_id}}-usable"]:checked`);if(!semantic||!structure||!comfort||!usable){{document.querySelector('#status').textContent='请完成全部必填项';return}}decisions.push({{item_id:item.item_id,semantic_identity:semantic.value,event_structure:structure.value,timbre_comfort:Number(comfort),production_usable:usable.value==='true',notes:card.querySelector('[data-field="notes"]').value}})}}
 const body={{schema_version:'1.0.0',package_id:manifest.package_id,purpose:manifest.purpose,reviewer:{{kind:'human',reviewed_at_utc:new Date().toISOString()}},decisions,human_review_complete:true,qualification_granted:false}};
 try{{const response=await fetch('/submit',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify(body)}});const result=await response.json();document.querySelector('#status').textContent=response.ok?'已保存到项目':`保存失败：${{result.message||result.error}}`;}}catch(error){{document.querySelector('#status').textContent=`保存失败：${{error instanceof Error?error.message:String(error)}}`;}}
}});</script></body></html>'''


def main() -> int:
    manifest = build()
    print(json.dumps({"status": "ready_for_warning_semantic_review", "output": str(RUN_A), "itemCount": manifest["item_count"], "qualificationGranted": False}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
