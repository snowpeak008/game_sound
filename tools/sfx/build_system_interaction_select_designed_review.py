#!/usr/bin/env python3
"""Validate Batch 39 outputs and build one fixed three-item human review."""

from __future__ import annotations

import hashlib
import json
import math
from pathlib import Path
import wave
from typing import Any

import numpy as np


ROOT = Path(__file__).resolve().parents[2]
RUN_A = ROOT / "outputs/sfx-batch39/select-designed-run-a"
RUN_B = ROOT / "outputs/sfx-batch39/select-designed-run-b"
PACKAGE_ID = "sfx-batch39-select-designed-earcon-reopening-v1"
PURPOSE = "single_bounded_select_designed_earcon_review"
HISTORY = (
    ROOT / "outputs/sfx-batch23/system-interaction-material-first-diagnostic-v1/02-select-A-tone-first.wav",
    ROOT / "outputs/sfx-batch23/system-interaction-material-first-diagnostic-v1/02-select-B-material-first.wav",
    ROOT / "outputs/sfx-batch25/non-regression-run-e/03-select-A.wav",
    ROOT / "outputs/sfx-batch25/non-regression-run-e/04-select-B.wav",
    ROOT / "outputs/sfx-batch26/select-timbre-run-a/02-select-B.wav",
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
        width = source.getsampwidth()
        rate = source.getframerate()
        frames = source.getnframes()
        payload = source.readframes(frames)
    require((channels, width, rate) == (2, 3, 48_000), f"WAV contract drift: {path}")
    packed = np.frombuffer(payload, dtype=np.uint8).reshape(-1, 3)
    values = packed[:, 0].astype(np.int32) | (packed[:, 1].astype(np.int32) << 8) | (packed[:, 2].astype(np.int32) << 16)
    values = np.where(values & 0x800000, values - 0x1000000, values)
    stereo = values.astype(np.float64).reshape(-1, 2) / 8_388_608.0
    return stereo, {"sample_rate_hz": rate, "channels": channels, "sample_width_bits": 24, "frames": frames, "duration_ms": frames * 1000 / rate}


def mono(path: Path) -> np.ndarray:
    samples, _ = read_pcm24(path)
    return samples.mean(axis=1)


def correlation(left: np.ndarray, right: np.ndarray) -> float:
    length = min(left.size, right.size)
    left = left[:length] - float(np.mean(left[:length]))
    right = right[:length] - float(np.mean(right[:length]))
    denominator = float(np.linalg.norm(left) * np.linalg.norm(right))
    return 0.0 if denominator == 0.0 else abs(float(np.dot(left, right) / denominator))


def dbfs(value: float) -> float:
    return 20.0 * math.log10(max(value, 1e-12))


def analyze(run_a: Path = RUN_A, run_b: Path = RUN_B) -> dict[str, Any]:
    index_a_path = run_a / "rust-index.json"
    index_b_path = run_b / "rust-index.json"
    index = json.loads(index_a_path.read_text(encoding="utf-8"))
    require(index == json.loads(index_b_path.read_text(encoding="utf-8")), "Rust index is not deterministic")
    require(index["package_id"] == PACKAGE_ID and index["purpose"] == PURPOSE, "package identity drift")
    require(index["renderer_version"] == "select-designed-earcon-dsp-v1", "renderer drift")
    require(index["candidate_count"] == 3 and len(index["items"]) == 3, "fixed denominator drift")
    require(index["generation_backend"] == "deterministic_rust_dsp", "backend drift")
    require(not any((index["model_generation_used"], index["python_renderer_used"], index["cuda_used"], index["external_asset_used"])), "generation boundary drift")
    require(index["machine_scores_can_promote"] is False and index["qualification_granted"] is False, "authority drift")
    require(len(index["retired_architectures"]) == 3, "retired architecture boundary drift")
    history_hashes = {sha256_file(path) for path in HISTORY}
    history_audio = [(path.name, mono(path)) for path in HISTORY]
    signature_keys = {"source_layer_topology", "pitch_topology", "envelope_topology", "ending_behavior"}
    signatures = []
    analyzed = []
    current_audio = []
    hashes: set[str] = set()
    for item in index["items"]:
        require(set(item["architecture_signature"]) == signature_keys, "architecture signature drift")
        signature = tuple(item["architecture_signature"][key] for key in sorted(signature_keys))
        require(signature not in signatures, "architecture signature duplicate")
        signatures.append(signature)
        path_a = run_a / item["relative_path"]
        path_b = run_b / item["relative_path"]
        digest = sha256_file(path_a)
        require(digest == sha256_file(path_b), "candidate WAV is not byte-stable")
        require(digest not in hashes and digest not in history_hashes, "candidate duplicates current or historical WAV")
        hashes.add(digest)
        samples, contract = read_pcm24(path_a)
        require(abs(contract["duration_ms"] - item["target_ms"]) < 1e-6, "duration drift")
        peak = float(np.max(np.abs(samples)))
        rms = float(np.sqrt(np.mean(samples * samples)))
        dc = float(np.max(np.abs(np.mean(samples, axis=0))))
        require(-11.02 <= dbfs(peak) <= -10.98, "peak target drift")
        require(-36.0 <= dbfs(rms) <= -15.0, "RMS out of bounds")
        require(dc <= 0.001 and peak < 1.0, "signal safety failed")
        audio = samples.mean(axis=1)
        historical_correlations = {name: round(correlation(audio, other), 6) for name, other in history_audio}
        require(max(historical_correlations.values()) < 0.75, "candidate is too close to a retired select waveform")
        current_audio.append(audio)
        analyzed.append({**item, "audio_sha256": digest, "audio_contract": contract, "peak_dbfs": round(dbfs(peak), 6), "whole_file_rms_dbfs": round(dbfs(rms), 6), "dc_offset_max": round(dc, 9), "historical_zero_lag_correlations": historical_correlations, "technical_passed": True, "byte_stable": True})
    pairwise = []
    for left in range(3):
        for right in range(left + 1, 3):
            value = correlation(current_audio[left], current_audio[right])
            require(value < 0.95, "candidate waveforms collapsed to parameter-only variants")
            differences = sum(a != b for a, b in zip(signatures[left], signatures[right]))
            require(differences >= 3, "candidate architecture distance is too small")
            pairwise.append({"left": index["items"][left]["candidate_id"], "right": index["items"][right]["candidate_id"], "architecture_dimension_differences": differences, "zero_lag_correlation": round(value, 6)})
    return {"schema_version":"1.0.0", "package_id":PACKAGE_ID, "purpose":PURPOSE, "run_a_index_sha256":sha256_file(index_a_path), "run_b_index_sha256":sha256_file(index_b_path), "historical_select_count":len(HISTORY), "candidate_count":3, "items":analyzed, "pairwise_differences":pairwise, "summary":{"byte_stable_count":3,"unique_audio_count":3,"historical_non_duplicate_count":3,"architecture_distinct_count":3,"technical_pass_count":3,"automatic_gate_passed":True,"semantic_identity_machine_proven":False,"timbre_quality_machine_proven":False}, "machine_scores_can_promote":False, "human_review_complete":False, "qualification_granted":False}


def build(run_a: Path = RUN_A, run_b: Path = RUN_B) -> dict[str, Any]:
    require(not (run_a / "review-manifest.json").exists(), "review package already built")
    automatic = analyze(run_a, run_b)
    write_json_atomic(run_a / "automatic-analysis.json", automatic)
    labels = ("候选甲", "候选乙", "候选丙")
    items = []
    for label, item in zip(labels, automatic["items"]):
        items.append({"item_id":item["candidate_id"], "label_zh":label, "audio_path":item["relative_path"], "audio_sha256":item["audio_sha256"], "technical_passed":True})
    manifest = {"schema_version":"1.0.0","package_id":PACKAGE_ID,"purpose":PURPOSE,"selection_rule":"exact_three_new_designed_earcon_architectures_no_extension","automatic_analysis_sha256":sha256_file(run_a / "automatic-analysis.json"),"item_count":3,"items":items,"human_review_complete":False,"qualification_granted":False}
    write_json_atomic(run_a / "review-manifest.json", manifest)
    (run_a / "review.html").write_text(review_html(manifest), encoding="utf-8")
    return manifest


def review_html(manifest: dict[str, Any]) -> str:
    cards = []
    for item in manifest["items"]:
        item_id = item["item_id"]
        cards.append(f'''<article data-item="{item_id}"><h2>{item["label_zh"]}</h2><p>目标：一次轻量、柔和、清楚的系统“按下选择”。不能像否定、确认成功、普通通知、乐器、鼓击或双击。</p><audio controls preload="metadata" src="{item["audio_path"]}"></audio><fieldset><legend>只凭声音，是否像一次系统选择动作？</legend><label><input type="radio" name="{item_id}-semantic" value="pass">是</label><label><input type="radio" name="{item_id}-semantic" value="fail">否</label></fieldset><fieldset><legend>是否只有一次完整动作，开始和结束清楚？</legend><label><input type="radio" name="{item_id}-structure" value="pass">是</label><label><input type="radio" name="{item_id}-structure" value="fail">否</label></fieldset><label>听感舒适度（1 差—5 好）<select data-field="comfort"><option value="">请选择</option><option>1</option><option>2</option><option>3</option><option>4</option><option>5</option></select></label><fieldset><legend>能否直接用于系统按下/选择？</legend><label><input type="radio" name="{item_id}-usable" value="true">能</label><label><input type="radio" name="{item_id}-usable" value="false">不能</label></fieldset><label>请描述它更像什么，或哪里不对<textarea data-field="notes" maxlength="500"></textarea></label></article>''')
    payload = json.dumps(manifest, ensure_ascii=False).replace("</", "<\\/")
    return f'''<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>select 设计型耳标验收</title><style>body{{font-family:system-ui,sans-serif;background:#101318;color:#eef2f7;max-width:920px;margin:auto;padding:28px}}article{{background:#1a2029;border:1px solid #364152;border-radius:12px;padding:20px;margin:18px 0}}audio{{width:100%;margin:10px 0}}fieldset,label{{display:block;margin:12px 0}}fieldset label{{display:inline-block;margin-right:24px}}select,textarea,button{{font:inherit}}textarea{{display:block;width:100%;min-height:64px;background:#0e1116;color:#eef2f7;border:1px solid #4b586b;border-radius:6px}}button{{padding:12px 20px;border:0;border-radius:8px;background:#4f86f7;color:white;font-weight:700}}#status{{margin-left:12px}}</style></head><body><h1>系统选择音效：固定 3 条</h1><p>旧的鼓击/刷子式骨架已停用。这三条改用不同的设计型耳标架构；三条都可以判失败，提交后不会自动追加候选，也不会自动获得生产资格。</p>{''.join(cards)}<button id="submit">提交并保存到项目</button><span id="status"></span><script>const manifest={payload};document.querySelector('#submit').addEventListener('click',async()=>{{const decisions=[];for(const item of manifest.items){{const card=document.querySelector(`[data-item="${{item.item_id}}"]`);const semantic=card.querySelector(`input[name="${{item.item_id}}-semantic"]:checked`);const structure=card.querySelector(`input[name="${{item.item_id}}-structure"]:checked`);const comfort=card.querySelector('[data-field="comfort"]').value;const usable=card.querySelector(`input[name="${{item.item_id}}-usable"]:checked`);if(!semantic||!structure||!comfort||!usable){{document.querySelector('#status').textContent='请完成全部必填项';return}}decisions.push({{item_id:item.item_id,semantic_identity:semantic.value,event_structure:structure.value,timbre_comfort:Number(comfort),production_usable:usable.value==='true',notes:card.querySelector('[data-field="notes"]').value}})}}const body={{schema_version:'1.0.0',package_id:manifest.package_id,purpose:manifest.purpose,reviewer:{{kind:'human',reviewed_at_utc:new Date().toISOString()}},decisions,human_review_complete:true,qualification_granted:false}};try{{const response=await fetch('/submit',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify(body)}});const result=await response.json();document.querySelector('#status').textContent=response.ok?'已保存到项目':`保存失败：${{result.message||result.error}}`;}}catch(error){{document.querySelector('#status').textContent=`保存失败：${{error instanceof Error?error.message:String(error)}}`;}}}});</script></body></html>'''


def main() -> int:
    manifest = build()
    print(json.dumps({"status":"ready_for_fixed_select_designed_review","output":str(RUN_A),"itemCount":manifest["item_count"],"qualificationGranted":False}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
