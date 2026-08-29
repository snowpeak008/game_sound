#!/usr/bin/env python3
"""Build the frozen provider-blind Woosh-Flow versus Woosh-DFlow six-pair review."""

from __future__ import annotations

import argparse
import hashlib
import html
import json
from pathlib import Path
import shutil
from typing import Any


SELECTED_ORDINALS = (1, 3, 5, 7, 9, 11)
SIDE_SALT = "timbre-sfx-batch13-flow-dflow-blind-side-v1"
PACKAGE_ID = "sfx-batch13-model-blind-six-v1"
FLOW_COMPARISON_ID = "sfx-batch13-woosh-flow-vs-dflow-six-v1"

TARGETS = {
    "arcane-spell-cast": (
        "奥术施法",
        "一次清晰的奥术能量聚集、绽放并干净衰减；不能有人声、音乐或重复循环。",
    ),
    "teleport-rift": (
        "传送裂隙",
        "空间裂隙打开、穿越并关闭，具有吸入和空间扭曲感；不能只是爆炸或连续噪声。",
    ),
    "ui-positive-notification": (
        "UI 正向提示",
        "短促、友好、两音上行的正向 UI 提示；不能刺耳、音乐化或重复。",
    ),
    "rule-violation-warning": (
        "规则违规警报",
        "两次受控的低电子警示音并以短促停止音结束；严肃但不刺耳，不能成为长警笛。",
    ),
    "wood-fire-burning": (
        "木材持续燃烧",
        "自然木柴稳定燃烧，带不规则细小爆裂和余烬声；不能变成爆炸、机械噪声或节奏。",
    ),
    "strong-natural-wind": (
        "强劲自然风",
        "强风持续吹过高草和稀疏树枝，阵风自然起伏；不能变成引擎或合成掠过声。",
    ),
}


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def read_json(path: Path) -> dict[str, Any]:
    value = json.loads(path.read_text(encoding="utf-8"))
    require(isinstance(value, dict), f"JSON root must be an object: {path.name}")
    return value


def write_json(path: Path, value: dict[str, Any]) -> None:
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def side_map_for_flow(scenario_ids: list[str]) -> dict[str, str]:
    require(len(scenario_ids) == 6, "blind package requires exactly six scenarios")
    require(len(set(scenario_ids)) == len(scenario_ids), "blind scenario identity duplicated")
    ranked = sorted(
        scenario_ids,
        key=lambda value: hashlib.sha256(f"{SIDE_SALT}:{value}".encode("utf-8")).digest(),
    )
    return {scenario_id: ("A" if index < 3 else "B") for index, scenario_id in enumerate(ranked)}


def validate_dflow_manifest(manifest: dict[str, Any]) -> dict[int, dict[str, Any]]:
    generation = manifest.get("generation", {})
    require(generation.get("expected_trial_count") == 12, "DFlow denominator drift")
    require(generation.get("terminal_trial_count") == 12, "DFlow generation incomplete")
    require(generation.get("allow_seed_extension") is False, "DFlow allowed seed extension")
    require(manifest.get("qualification_granted") is False, "DFlow input grants qualification")
    items = manifest.get("items")
    require(isinstance(items, list) and len(items) == 12, "DFlow item denominator drift")
    by_ordinal = {item.get("ordinal"): item for item in items if isinstance(item, dict)}
    require(len(by_ordinal) == 12 and set(by_ordinal) == set(range(1, 13)), "DFlow ordinal drift")
    for ordinal in SELECTED_ORDINALS:
        item = by_ordinal[ordinal]
        require(item.get("state") == "generated", f"DFlow ordinal {ordinal} not generated")
        require(item.get("technical_passed") is True, f"DFlow ordinal {ordinal} failed technical QA")
    return by_ordinal


def validate_flow_manifest(manifest: dict[str, Any]) -> dict[int, dict[str, Any]]:
    require(manifest.get("comparison_id") == FLOW_COMPARISON_ID, "Flow comparison identity drift")
    require(manifest.get("selected_ordinals") == list(SELECTED_ORDINALS), "Flow selection drift")
    require(manifest.get("expected_trial_count") == 6, "Flow denominator drift")
    require(manifest.get("terminal_trial_count") == 6, "Flow generation incomplete")
    require(manifest.get("allow_seed_extension") is False, "Flow allowed seed extension")
    require(manifest.get("technical_passed") is True, "Flow technical QA failed")
    require(manifest.get("human_quality_reviewed") is False, "Flow input already claims human review")
    require(manifest.get("internal_stable_quality_granted") is False, "Flow input grants quality")
    items = manifest.get("items")
    require(isinstance(items, list) and len(items) == 6, "Flow item denominator drift")
    by_ordinal = {item.get("source_ordinal"): item for item in items if isinstance(item, dict)}
    require(set(by_ordinal) == set(SELECTED_ORDINALS), "Flow ordinal closure drift")
    require(all(item.get("technical_passed") is True for item in by_ordinal.values()), "Flow item technical failure")
    return by_ordinal


def copy_bound_audio(source: Path, expected_sha256: str, destination: Path) -> str:
    require(source.is_file(), f"missing bound audio: {source}")
    require(sha256_file(source) == expected_sha256, f"source audio hash drift: {source.name}")
    shutil.copyfile(source, destination)
    copied_sha256 = sha256_file(destination)
    require(copied_sha256 == expected_sha256, f"copied audio hash drift: {destination.name}")
    return copied_sha256


def build_package(
    source_plan_path: Path,
    dflow_manifest_path: Path,
    dflow_root: Path,
    flow_manifest_path: Path,
    flow_root: Path,
    output: Path,
    private_mapping_path: Path,
) -> dict[str, Any]:
    require(not output.exists(), "blind review output already exists")
    plan = read_json(source_plan_path)
    cases = {case.get("ordinal"): case for case in plan.get("cases", []) if isinstance(case, dict)}
    require(set(cases) == set(range(1, 13)), "source plan case closure drift")
    dflow_items = validate_dflow_manifest(read_json(dflow_manifest_path))
    flow_items = validate_flow_manifest(read_json(flow_manifest_path))
    scenario_ids = [cases[ordinal]["scenario_id"] for ordinal in SELECTED_ORDINALS]
    flow_sides = side_map_for_flow(scenario_ids)

    output.mkdir()
    audio_dir = output / "audio"
    audio_dir.mkdir()
    public_pairs: list[dict[str, Any]] = []
    private_pairs: list[dict[str, Any]] = []
    for pair_ordinal, source_ordinal in enumerate(SELECTED_ORDINALS, start=1):
        case = cases[source_ordinal]
        scenario_id = case["scenario_id"]
        require(scenario_id in TARGETS, f"missing public target: {scenario_id}")
        label_zh, expectation_zh = TARGETS[scenario_id]
        flow_side = flow_sides[scenario_id]
        side_sources = {
            flow_side: ("flow", flow_items[source_ordinal], flow_root),
            "B" if flow_side == "A" else "A": ("dflow", dflow_items[source_ordinal], dflow_root),
        }
        public_variants: list[dict[str, Any]] = []
        private_variants: list[dict[str, Any]] = []
        for side in ("A", "B"):
            model_key, item, root = side_sources[side]
            artifact = item["mastered"]
            destination_name = f"pair-{pair_ordinal:02d}-{side.lower()}.wav"
            copied_sha256 = copy_bound_audio(
                root / artifact["path"], artifact["sha256"], audio_dir / destination_name
            )
            public_variants.append({
                "side": side,
                "audio": f"audio/{destination_name}",
                "sha256": copied_sha256,
            })
            private_variants.append({
                "side": side,
                "model_key": model_key,
                "source_trial_id": item.get("comparison_trial_id", item.get("trial_id")),
                "artifact_sha256": copied_sha256,
            })
        pair_id = f"pair-{pair_ordinal:02d}"
        public_pairs.append({
            "pair_id": pair_id,
            "source_ordinal": source_ordinal,
            "scenario_id": scenario_id,
            "label_zh": label_zh,
            "expectation_zh": expectation_zh,
            "variants": public_variants,
        })
        private_pairs.append({
            "pair_id": pair_id,
            "source_ordinal": source_ordinal,
            "scenario_id": scenario_id,
            "variants": private_variants,
        })

    public_manifest = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": "bounded_same_input_model_blind_quality_comparison",
        "selection_rule": "canonical_ordinals_1_and_3_per_group",
        "selected_ordinals": list(SELECTED_ORDINALS),
        "pair_count": len(public_pairs),
        "pairs": public_pairs,
        "human_review_complete": False,
        "internal_stable_quality_granted": False,
    }
    private_mapping = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "side_rule": f"rank sha256('{SIDE_SALT}:' + scenario_id); first three Flow=A, remaining Flow=B",
        "source_plan_sha256": sha256_file(source_plan_path),
        "dflow_generation_manifest_sha256": sha256_file(dflow_manifest_path),
        "flow_generation_manifest_sha256": sha256_file(flow_manifest_path),
        "decision_rule": {
            "challenger": "flow",
            "baseline": "dflow",
            "minimum_production_usable_delta": 2,
            "minimum_preference_win_delta": 2,
            "semantic_pass_count_must_not_regress": True,
            "event_structure_pass_count_must_not_regress": True,
            "on_pass": "advance_flow_only_to_category_stability_pilot",
            "on_fail": "do_not_expand_flow_and_move_to_next_model_candidate",
            "automatic_stable_quality_grant": False,
        },
        "pairs": private_pairs,
        "internal_stable_quality_granted": False,
    }
    write_json(output / "review-manifest.json", public_manifest)
    write_json(private_mapping_path, private_mapping)
    (output / "review.html").write_text(build_html(public_manifest), encoding="utf-8")
    return public_manifest


def radio_group(name: str, positive: str, negative: str) -> str:
    return (
        f'<label><input type="radio" name="{name}" value="pass"> {positive}</label>'
        f'<label><input type="radio" name="{name}" value="fail"> {negative}</label>'
    )


def build_html(manifest: dict[str, Any]) -> str:
    cards: list[str] = []
    comfort_options = "".join(f'<option value="{number}">{number}</option>' for number in range(1, 6))
    for pair in manifest["pairs"]:
        pair_id = pair["pair_id"]
        variants: list[str] = []
        for variant in pair["variants"]:
            side = variant["side"]
            variants.append(f"""
<div class="variant"><h3>音频 {side}</h3>
<audio controls preload="metadata" src="{html.escape(variant['audio'])}"></audio>
<fieldset><legend>语义是否符合目标？</legend>{radio_group(f'{pair_id}-{side}-semantic', '符合', '不符合')}</fieldset>
<fieldset><legend>起落、次数或持续结构是否正确？</legend>{radio_group(f'{pair_id}-{side}-structure', '正确', '错误')}</fieldset>
<label>听感舒适度（1 差—5 好）<select name="{pair_id}-{side}-comfort"><option value="">请选择</option>{comfort_options}</select></label>
<fieldset><legend>无需重做，能否作为项目候选？</legend>{radio_group(f'{pair_id}-{side}-usable', '能', '不能')}</fieldset>
</div>""")
        preference = "".join(
            f'<label><input type="radio" name="{pair_id}-preference" value="{value}"> {label}</label>'
            for value, label in (("A", "A 更好"), ("B", "B 更好"), ("both", "两者都可用"), ("neither", "两者都不可用"))
        )
        cards.append(f"""
<section data-pair="{pair_id}"><h2>{pair['source_ordinal']:02d}. {html.escape(pair['label_zh'])}</h2>
<p><strong>目标：</strong>{html.escape(pair['expectation_zh'])}</p>
<div class="variants">{''.join(variants)}</div>
<fieldset><legend>总体结论</legend>{preference}</fieldset>
<textarea maxlength="500" placeholder="可选：最明显的差异或问题"></textarea></section>""")

    manifest_json = json.dumps(manifest, ensure_ascii=False).replace("</", "<\\/")
    return f"""<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Woosh 完整模型与蒸馏模型盲测（固定 6 组）</title><style>
:root{{color-scheme:dark}}body{{font:16px system-ui;max-width:1180px;margin:28px auto;padding:0 20px;background:#0e1014;color:#edf0f5}}.notice,section{{border:1px solid #3a414c;background:#15181e;border-radius:12px;padding:18px;margin:16px 0}}.variants{{display:grid;grid-template-columns:1fr 1fr;gap:16px}}.variant{{border:1px solid #505966;border-radius:10px;padding:14px}}audio,textarea{{display:block;width:100%;margin:12px 0}}fieldset{{margin:12px 0;border-color:#3a414c}}label{{display:inline-block;margin:6px 16px 6px 0}}button{{padding:12px 22px;font-weight:700}}textarea{{min-height:64px}}#progress{{position:sticky;top:0;background:#0e1014;padding:10px 0;color:#9fc1ea;z-index:2}}@media(max-width:760px){{.variants{{grid-template-columns:1fr}}}}
</style></head><body><h1>完整模型与蒸馏模型盲测（固定 6 组）</h1>
<div class="notice"><p>两侧使用完全相同的需求、prompt、seed、时长和 mastering。页面不显示模型身份，A/B 位置各三次。</p><p>这是一次封顶验证：完成 6 组后直接形成结论，不追 seed、不追加样本。请只按实际项目可用性判断。</p><p>提交会直接保存到项目输出目录，不经过浏览器下载。</p></div>
<div id="progress">已完成 0 / 6</div>{''.join(cards)}<button id="submit">提交并保存到项目</button>
<script>const manifest={manifest_json};const sections=[...document.querySelectorAll('section')];
function radio(name){{return document.querySelector(`input[name="${{name}}"]:checked`)?.value||null}}
function decision(section){{const id=section.dataset.pair;const variants={{}};for(const side of ['A','B']){{variants[side]={{semantic_identity:radio(`${{id}}-${{side}}-semantic`),event_structure:radio(`${{id}}-${{side}}-structure`),timbre_comfort:Number(document.querySelector(`select[name="${{id}}-${{side}}-comfort"]`).value)||null,production_usable:radio(`${{id}}-${{side}}-usable`)==='pass'}}}}return {{pair_id:id,variants,preference:radio(`${{id}}-preference`),notes:section.querySelector('textarea').value.trim()}}}}
function complete(value){{return ['A','B'].every(side=>value.variants[side].semantic_identity&&value.variants[side].event_structure&&value.variants[side].timbre_comfort&&radio(`${{value.pair_id}}-${{side}}-usable`))&&value.preference}}
function update(){{document.querySelector('#progress').textContent=`已完成 ${{sections.map(decision).filter(complete).length}} / 6`}}document.addEventListener('change',update);
document.querySelector('#submit').onclick=async()=>{{const decisions=sections.map(decision);const missing=decisions.findIndex(value=>!complete(value));if(missing>=0){{alert('请完成全部 6 组必选项');sections[missing].scrollIntoView();return}}if(!['http:','https:'].includes(location.protocol)){{alert('请使用项目提供的 http://127.0.0.1 本地评审地址，不能直接打开 file 页面提交。');return}}const payload={{schema_version:'1.0.0',package_id:manifest.package_id,purpose:manifest.purpose,reviewer:{{kind:'human',reviewed_at_utc:new Date().toISOString()}},decisions,human_review_complete:true,internal_stable_quality_granted:false}};const button=document.querySelector('#submit');button.disabled=true;button.textContent='正在保存…';try{{const response=await fetch('/submit',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify(payload)}});const body=await response.json();if(!response.ok)throw new Error(body.message||body.error||'保存失败');button.textContent='已保存到项目';alert('验收结果已直接保存到项目：'+body.responseFile)}}catch(error){{button.disabled=false;button.textContent='提交并保存到项目';alert('保存失败：'+error.message)}}}};</script></body></html>"""


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source-plan", type=Path, required=True)
    parser.add_argument("--dflow-manifest", type=Path, required=True)
    parser.add_argument("--dflow-root", type=Path, required=True)
    parser.add_argument("--flow-manifest", type=Path, required=True)
    parser.add_argument("--flow-root", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--private-mapping", type=Path, required=True)
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    manifest = build_package(
        args.source_plan.resolve(),
        args.dflow_manifest.resolve(),
        args.dflow_root.resolve(),
        args.flow_manifest.resolve(),
        args.flow_root.resolve(),
        args.output.resolve(),
        args.private_mapping.resolve(),
    )
    print(json.dumps({
        "status": "ready_for_one_time_human_blind_review",
        "output": str(args.output.resolve()),
        "pairCount": manifest["pair_count"],
        "internalStableQualityGranted": False,
    }, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
