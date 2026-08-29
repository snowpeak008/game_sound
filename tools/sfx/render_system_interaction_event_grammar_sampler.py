#!/usr/bin/env python3
"""Render the bounded Batch 21 system-interaction event grammar review package."""

from __future__ import annotations

import argparse
import hashlib
import html
import importlib.util
import json
import math
from pathlib import Path
import shutil
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
PLAN_PATH = ROOT / "schemas/sfx/qualification/system-interaction-event-grammar-expansion.v1.json"
FORMAL_RENDERER_PATH = ROOT / "tools/sfx/render_system_interaction_formal_matrix.py"
FORMAL_MANIFEST_PATH = (
    ROOT / "outputs/sfx-batch16/system-interaction-formal-event-matrix-v1/generation-manifest.json"
)
DEFAULT_OUTPUT = ROOT / "outputs/sfx-batch21/system-interaction-event-grammar-v1"
PACKAGE_ID = "sfx-batch21-system-interaction-event-grammar-v1"
PURPOSE = "bounded_system_interaction_event_grammar_human_review"
PLAN_ID = "sfx-system-interaction-event-grammar-expansion-v1"
RENDERER_VERSION = "system-interaction-event-grammar-renderer-v1"
STYLE_ID = "neutral_clear--balanced"
EXPECTED_PAIR_IDS = (
    "pointer-hover-vs-select",
    "toggle-on-vs-off",
    "panel-open-vs-close",
    "progress-vs-complete",
    "delete-vs-denied",
    "achievement-vs-notification",
)
EXPECTED_EVENT_IDS = (
    "hover",
    "select",
    "toggle_on",
    "toggle_off",
    "panel_open",
    "panel_close",
    "progress_tick",
    "confirm",
    "delete_commit",
    "denied",
    "achievement",
    "notification",
)
ANCHOR_EVENT_IDS = ("confirm", "notification")


def load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    if not spec or not spec.loader:
        raise ValueError(f"cannot load module: {name}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


FORMAL = load_module("batch21_formal_renderer", FORMAL_RENDERER_PATH)


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def canonical_json(value: Any) -> bytes:
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def write_json_atomic(path: Path, value: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(path.suffix + ".tmp")
    temporary.write_bytes(json.dumps(value, ensure_ascii=False, indent=2).encode("utf-8") + b"\n")
    temporary.replace(path)


def load_plan(path: Path = PLAN_PATH) -> dict[str, Any]:
    plan = json.loads(path.read_text(encoding="utf-8"))
    require(
        set(plan)
        == {
            "schema_version",
            "plan_id",
            "renderer_version",
            "base_formal_plan_file",
            "style_id",
            "sample_rate_hz",
            "channels",
            "sample_width_bits",
            "target_peak_dbfs",
            "expected_pair_count",
            "expected_event_count",
            "pairs",
            "qualification_granted",
        },
        "Batch 21 plan fields drift",
    )
    require(plan["schema_version"] == "1.0.0" and plan["plan_id"] == PLAN_ID, "plan identity drift")
    require(plan["renderer_version"] == RENDERER_VERSION, "renderer version drift")
    require(
        plan["base_formal_plan_file"]
        == "schemas/sfx/qualification/system-interaction-formal-event-matrix.v1.json",
        "formal plan binding drift",
    )
    require(plan["style_id"] == STYLE_ID, "event grammar review must isolate neutral balanced style")
    require(
        plan["sample_rate_hz"] == 48_000
        and plan["channels"] == 2
        and plan["sample_width_bits"] == 24
        and plan["target_peak_dbfs"] == -8.0,
        "audio contract drift",
    )
    require(plan["expected_pair_count"] == 6 and plan["expected_event_count"] == 12, "denominator drift")
    require(plan["qualification_granted"] is False, "plan cannot pre-grant qualification")
    require([pair.get("pair_id") for pair in plan["pairs"]] == list(EXPECTED_PAIR_IDS), "pair identity/order drift")
    events: list[dict[str, Any]] = []
    for pair in plan["pairs"]:
        require(set(pair) == {"pair_id", "label_zh", "variants"}, "pair fields drift")
        require(isinstance(pair["label_zh"], str) and pair["label_zh"].strip(), "pair label missing")
        require(
            isinstance(pair["variants"], list)
            and [variant.get("side") for variant in pair["variants"]] == ["A", "B"],
            "pair variants must be ordered A/B",
        )
        for variant in pair["variants"]:
            require(
                set(variant)
                == {
                    "side",
                    "event_id",
                    "label_zh",
                    "expectation_zh",
                    "semantic_pattern",
                    "render_peak_dbfs",
                    "target_ms",
                    "pulses",
                },
                "event fields drift",
            )
            require(
                isinstance(variant["label_zh"], str)
                and variant["label_zh"].strip()
                and isinstance(variant["expectation_zh"], str)
                and variant["expectation_zh"].strip(),
                "event review text missing",
            )
            require(300 <= variant["target_ms"] <= 1_500, "event duration outside bounded UI range")
            require(-13.0 <= variant["render_peak_dbfs"] <= -8.0, "event peak hierarchy unsafe")
            require(1 <= len(variant["pulses"]) <= 4, "pulse denominator invalid")
            previous_start = -1
            for pulse in variant["pulses"]:
                require(
                    set(pulse)
                    == {
                        "start_ms",
                        "duration_ms",
                        "frequency_start_hz",
                        "frequency_end_hz",
                        "amplitude_milli",
                    },
                    "pulse fields drift",
                )
                require(pulse["start_ms"] > previous_start, "pulse order drift")
                require(40 <= pulse["duration_ms"] <= 350, "pulse duration unsafe")
                require(
                    180.0 <= pulse["frequency_start_hz"] <= 1_100.0
                    and 180.0 <= pulse["frequency_end_hz"] <= 1_100.0,
                    "pulse frequency unsafe",
                )
                require(250 <= pulse["amplitude_milli"] <= 700, "pulse amplitude unsafe")
                require(
                    pulse["start_ms"] + pulse["duration_ms"] <= variant["target_ms"] - 100,
                    "event tail margin drift",
                )
                previous_start = pulse["start_ms"]
            events.append(variant)
    require([event["event_id"] for event in events] == list(EXPECTED_EVENT_IDS), "event identity/order drift")
    require(len({event["event_id"] for event in events}) == 12, "event identity must be unique")
    return plan


def formal_anchor_hashes() -> dict[str, str]:
    manifest = json.loads(FORMAL_MANIFEST_PATH.read_text(encoding="utf-8"))
    values = {
        item["event_id"]: item["audio"]["sha256"]
        for item in manifest["items"]
        if item["style_id"] == STYLE_ID and item["event_id"] in ANCHOR_EVENT_IDS
    }
    require(set(values) == set(ANCHOR_EVENT_IDS), "Batch 16 anchor closure missing")
    return values


def neutral_profile() -> dict[str, Any]:
    registry = FORMAL.SAMPLER.REGISTRY.build_registry()
    profiles = [profile for profile in registry["profiles"] if profile["style_id"] == STYLE_ID]
    require(len(profiles) == 1, "neutral balanced style registry identity drift")
    return profiles[0]


def correlation(left: tuple[list[float], list[float]], right: tuple[list[float], list[float]]) -> float:
    left_mono = [(a + b) * 0.5 for a, b in zip(*left, strict=True)][::4]
    right_mono = [(a + b) * 0.5 for a, b in zip(*right, strict=True)][::4]
    denominator = max(len(left_mono), len(right_mono))
    left_mono.extend([0.0] * (denominator - len(left_mono)))
    right_mono.extend([0.0] * (denominator - len(right_mono)))
    return FORMAL.SAMPLER.normalized_correlation(left_mono, right_mono)


def render_package(plan_path: Path, output: Path) -> dict[str, Any]:
    require(not output.exists(), "Batch 21 output already exists")
    plan = load_plan(plan_path)
    profile = neutral_profile()
    anchor_hashes = formal_anchor_hashes()
    output.mkdir(parents=True)
    audio_dir = output / "audio"
    audio_dir.mkdir()
    items: list[dict[str, Any]] = []
    waveforms: dict[str, tuple[list[float], list[float]]] = {}
    ordinal = 0
    for pair in plan["pairs"]:
        for event in pair["variants"]:
            ordinal += 1
            event_plan = dict(plan)
            event_plan["target_peak_dbfs"] = event["render_peak_dbfs"]
            left, right = FORMAL.render_event_style(
                event_plan,
                event,
                "neutral_clear",
                profile["resolved_controls"],
                ordinal,
            )
            waveforms[event["event_id"]] = (left, right)
            relative_path = Path("audio") / f"{ordinal:02d}-{event['event_id']}.wav"
            audio_path = output / relative_path
            FORMAL.SAMPLER.BASE_RENDERER.write_wav_atomic(audio_path, left, right, plan["sample_rate_hz"])
            metrics = FORMAL.SAMPLER.BASE_RENDERER.metrics(left, right, plan["sample_rate_hz"])
            audio_hash = sha256_file(audio_path)
            anchor_expected = anchor_hashes.get(event["event_id"])
            anchor_matches = anchor_expected is None or anchor_expected == audio_hash
            technical_passed = bool(
                abs(metrics["peak_dbfs"] - event["render_peak_dbfs"]) <= 0.01
                and metrics["clip_sample_count"] == 0
                and metrics["dc_offset_max"] <= 0.00001
                and FORMAL.onset_windows_pass(left, right, event, plan["sample_rate_hz"])
                and anchor_matches
            )
            items.append(
                {
                    "ordinal": ordinal,
                    "pair_id": pair["pair_id"],
                    "side": event["side"],
                    "event_id": event["event_id"],
                    "label_zh": event["label_zh"],
                    "semantic_pattern": event["semantic_pattern"],
                    "render_peak_dbfs": event["render_peak_dbfs"],
                    "style_id": STYLE_ID,
                    "effective_design_fingerprint": profile["effective_design_fingerprint"],
                    "audio": {
                        "path": relative_path.as_posix(),
                        "sha256": audio_hash,
                        "frames": len(left),
                        "sample_rate_hz": plan["sample_rate_hz"],
                        "channels": plan["channels"],
                        "sample_width_bits": plan["sample_width_bits"],
                    },
                    "metrics": metrics,
                    "anchor_expected_sha256": anchor_expected,
                    "anchor_matches": anchor_matches,
                    "technical_passed": technical_passed,
                }
            )
    pair_correlations = []
    for pair in plan["pairs"]:
        left_event, right_event = pair["variants"]
        pair_correlations.append(
            {
                "pair_id": pair["pair_id"],
                "left_event_id": left_event["event_id"],
                "right_event_id": right_event["event_id"],
                "correlation": correlation(
                    waveforms[left_event["event_id"]], waveforms[right_event["event_id"]]
                ),
            }
        )
    technical_pass_count = sum(item["technical_passed"] for item in items)
    unique_audio_count = len({item["audio"]["sha256"] for item in items})
    maximum_pair_correlation = max(abs(item["correlation"]) for item in pair_correlations)
    automatic_passed = (
        technical_pass_count == 12 and unique_audio_count == 12 and maximum_pair_correlation < 0.97
    )
    manifest = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "renderer_version": RENDERER_VERSION,
        "plan_file_sha256": sha256_file(plan_path),
        "base_formal_manifest_sha256": sha256_file(FORMAL_MANIFEST_PATH),
        "style_id": STYLE_ID,
        "expected_event_count": 12,
        "items": items,
        "automatic_evaluation": {
            "technical_pass_count": technical_pass_count,
            "unique_audio_count": unique_audio_count,
            "anchor_match_count": sum(
                item["event_id"] in ANCHOR_EVENT_IDS and item["anchor_matches"] for item in items
            ),
            "maximum_absolute_pair_correlation": maximum_pair_correlation,
            "pair_correlations": pair_correlations,
            "automatic_gate_passed": automatic_passed,
        },
        "human_review_complete": False,
        "qualification_granted": False,
    }
    manifest["manifest_payload_sha256"] = hashlib.sha256(canonical_json(manifest)).hexdigest()
    write_json_atomic(output / "generation-manifest.json", manifest)
    if not automatic_passed:
        raise RuntimeError("Batch 21 automatic gate failed; human review package was not built")
    build_review(plan, manifest, output)
    return manifest


def build_review(plan: dict[str, Any], generation: dict[str, Any], output: Path) -> None:
    review = output / "review"
    review.mkdir()
    item_by_event = {item["event_id"]: item for item in generation["items"]}
    pairs = []
    cards = []
    for pair in plan["pairs"]:
        public_variants: dict[str, Any] = {}
        variant_cards = []
        for event in pair["variants"]:
            side = event["side"]
            item = item_by_event[event["event_id"]]
            source = output / item["audio"]["path"]
            destination = review / source.name
            shutil.copyfile(source, destination)
            public_variants[side] = {
                "token": f"{pair['pair_id']}-{side.lower()}",
                "event_id": event["event_id"],
                "label_zh": event["label_zh"],
                "expectation_zh": event["expectation_zh"],
                "audio_path": destination.name,
                "audio_sha256": sha256_file(destination),
                "technical_passed": True,
            }
            variant_cards.append(variant_html(pair["pair_id"], side, event, destination.name))
        pairs.append(
            {
                "pair_id": pair["pair_id"],
                "label_zh": pair["label_zh"],
                "variants": public_variants,
            }
        )
        cards.append(pair_html(pair, "".join(variant_cards)))
    public = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "selection_rule": "six_frozen_semantic_pairs_twelve_events_neutral_balanced_no_extension",
        "generation_manifest_sha256": sha256_file(output / "generation-manifest.json"),
        "pair_count": 6,
        "pairs": pairs,
        "human_review_complete": False,
        "qualification_granted": False,
    }
    write_json_atomic(review / "review-manifest.json", public)
    page = REVIEW_HTML.replace("__CARDS__", "".join(cards)).replace(
        "__MANIFEST__", json.dumps(public, ensure_ascii=False).replace("</", "<\\/")
    )
    (review / "review.html").write_text(page, encoding="utf-8")


def variant_html(pair_id: str, side: str, event: dict[str, Any], audio_name: str) -> str:
    return (
        f'<div class="variant"><h3>{side} · {html.escape(event["label_zh"])}</h3>'
        f'<p>{html.escape(event["expectation_zh"])}</p>'
        f'<audio controls preload="metadata" src="{html.escape(audio_name)}"></audio>'
        f'<fieldset><legend>声音含义能否识别为“{html.escape(event["label_zh"])}”？</legend>'
        f'<label><input type="radio" name="{pair_id}-{side}-semantic" value="pass">能</label>'
        f'<label><input type="radio" name="{pair_id}-{side}-semantic" value="fail">不能</label></fieldset>'
        f'<fieldset><legend>次数、顺序、起落结构是否正确？</legend>'
        f'<label><input type="radio" name="{pair_id}-{side}-structure" value="pass">正确</label>'
        f'<label><input type="radio" name="{pair_id}-{side}-structure" value="fail">错误</label></fieldset>'
        f'<label>听感舒适度（1 差—5 好）<select data-side="{side}" data-kind="comfort">'
        '<option value="">请选择</option>'
        + "".join(f'<option value="{value}">{value}</option>' for value in range(1, 6))
        + '</select></label>'
        f'<fieldset><legend>能否直接作为“{html.escape(event["label_zh"])}”候选？</legend>'
        f'<label><input type="radio" name="{pair_id}-{side}-usable" value="yes">能</label>'
        f'<label><input type="radio" name="{pair_id}-{side}-usable" value="no">不能</label></fieldset></div>'
    )


def pair_html(pair: dict[str, Any], variants: str) -> str:
    pair_id = pair["pair_id"]
    preferences = "".join(
        f'<label><input type="radio" name="{pair_id}-preference" value="{value}">{label}</label>'
        for value, label in (
            ("A", "只有 A 合格或 A 明显更好"),
            ("B", "只有 B 合格或 B 明显更好"),
            ("both", "两者都合格且区分清楚"),
            ("neither", "两者都不合格或无法区分"),
        )
    )
    return (
        f'<section data-pair="{pair_id}"><h2>{html.escape(pair["label_zh"])}</h2>'
        f'<div class="grid">{variants}</div><fieldset><legend>这一组的总体结论</legend>'
        f'{preferences}</fieldset><textarea maxlength="500" placeholder="可选：写下最明显的问题，例如太像、含义相反、刺耳或力度不对"></textarea></section>'
    )


REVIEW_HTML = r'''<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>系统交互事件语法验收</title><style>
:root{color-scheme:dark}body{font:16px system-ui;max-width:1120px;margin:28px auto;padding:0 20px;background:#0d1015;color:#edf1f7}.notice{padding:16px;border:1px solid #53647a;border-radius:12px;background:#171d26}.grid{display:grid;grid-template-columns:1fr 1fr;gap:14px}.variant,section{border:1px solid #394452;border-radius:12px;background:#151a21;padding:16px}section{margin:22px 0}.variant h3{margin-top:0}.variant p{min-height:68px;color:#c7d2df}audio,textarea{display:block;width:100%;box-sizing:border-box;margin:10px 0}fieldset{margin:12px 0;border-color:#3c4653}label{display:inline-block;margin:6px 16px 6px 0}select{margin-left:8px}textarea{min-height:70px}button{padding:12px 22px;font-weight:700}#progress{position:sticky;top:0;z-index:2;background:#0d1015;padding:10px 0;color:#9fc5ef}@media(max-width:760px){.grid{grid-template-columns:1fr}.variant p{min-height:0}}
</style></head><body><h1>系统交互事件语法验收（固定 6 组 / 12 条）</h1><div class="notice"><p>本轮全部使用同一个已经通过的“中性清晰”风格，只检查事件含义。完成确认和普通通知是回归锚点，其余 10 条是新语法。</p><p>这是一次有界验收：不追加随机版本，也不会因为本页提交自动授予生产资格。请重点判断不同操作是否容易区分。</p></div><div id="progress">已完成 0 / 6</div>__CARDS__<button id="submit">提交并保存到项目</button><script>
const manifest=__MANIFEST__;const sections=[...document.querySelectorAll('section')];
function variant(section,side){const id=section.dataset.pair;const semantic=section.querySelector(`input[name="${id}-${side}-semantic"]:checked`);const structure=section.querySelector(`input[name="${id}-${side}-structure"]:checked`);const usable=section.querySelector(`input[name="${id}-${side}-usable"]:checked`);const comfort=section.querySelector(`select[data-side="${side}"]`).value;return{semantic_identity:semantic?.value||'',event_structure:structure?.value||'',timbre_comfort:comfort?Number(comfort):0,production_usable:usable?usable.value==='yes':null}}
function decision(section){const id=section.dataset.pair;return{pair_id:id,variants:{A:variant(section,'A'),B:variant(section,'B')},preference:section.querySelector(`input[name="${id}-preference"]:checked`)?.value||'',notes:section.querySelector('textarea').value.trim()}}
function complete(value){return['A','B'].every(side=>{const item=value.variants[side];return['pass','fail'].includes(item.semantic_identity)&&['pass','fail'].includes(item.event_structure)&&item.timbre_comfort>=1&&typeof item.production_usable==='boolean'})&&['A','B','both','neither'].includes(value.preference)}
function update(){document.querySelector('#progress').textContent=`已完成 ${sections.map(decision).filter(complete).length} / ${sections.length}`}
document.addEventListener('change',update);document.querySelector('#submit').onclick=async()=>{const decisions=sections.map(decision);const missing=decisions.findIndex(value=>!complete(value));if(missing>=0){alert('请完成全部 6 组必选项');sections[missing].scrollIntoView();return}if(!['http:','https:'].includes(location.protocol)){alert('请使用项目提供的本地评审地址，不能直接打开 file 页面提交。');return}const payload={schema_version:'1.0.0',package_id:manifest.package_id,purpose:manifest.purpose,reviewer:{kind:'human',reviewed_at_utc:new Date().toISOString()},decisions,human_review_complete:true,qualification_granted:false};const button=document.querySelector('#submit');button.disabled=true;button.textContent='正在保存…';try{const response=await fetch('/submit',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(payload)});const body=await response.json();if(!response.ok)throw new Error(body.message||body.error||'保存失败');button.textContent='已保存到项目';alert('验收结果已保存：'+body.responseFile)}catch(error){button.disabled=false;button.textContent='提交并保存到项目';alert('保存失败：'+error.message)}};
</script></body></html>'''


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--plan", type=Path, default=PLAN_PATH)
    parser.add_argument("--output", type=Path, default=DEFAULT_OUTPUT)
    args = parser.parse_args()
    plan_path = args.plan.resolve()
    output = args.output.resolve()
    require(plan_path.is_file(), "Batch 21 plan missing")
    manifest = render_package(plan_path, output)
    evaluation = manifest["automatic_evaluation"]
    print(
        json.dumps(
            {
                "status": "ready_for_bounded_human_review",
                "output": str(output),
                "review": str(output / "review"),
                "eventCount": len(manifest["items"]),
                "technicalPassCount": evaluation["technical_pass_count"],
                "anchorMatchCount": evaluation["anchor_match_count"],
                "maximumAbsolutePairCorrelation": evaluation["maximum_absolute_pair_correlation"],
                "qualificationGranted": False,
            },
            ensure_ascii=False,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
