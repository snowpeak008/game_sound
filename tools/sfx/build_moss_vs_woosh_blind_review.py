#!/usr/bin/env python3
"""Build the frozen six-pair provider-blind MOSS-v2 versus Woosh review."""

from __future__ import annotations

import argparse
import hashlib
import html
import json
from pathlib import Path
import shutil
from typing import Any


SELECTED_ORDINALS = (1, 3, 5, 7, 9, 11)
SIDE_SALT = "timbre-sfx-batch12-provider-blind-side-v1"
PACKAGE_ID = "sfx-batch12-provider-blind-direct-comparison-v1"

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
        "木柴持续燃烧",
        "自然木柴稳定燃烧，带不规则细小爆裂和余烬声；不能变成爆炸、机械噪声或节奏。",
    ),
    "strong-natural-wind": (
        "强风",
        "强风持续吹过高草和稀疏树枝，阵风自然起伏；不能变成引擎或合成掠过声。",
    ),
}


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def read_json(path: Path) -> dict[str, Any]:
    return json.loads(path.read_text(encoding="utf-8"))


def write_json(path: Path, value: dict[str, Any]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def side_map_for_moss(scenario_ids: list[str]) -> dict[str, str]:
    """Return a deterministic, audio-independent and position-balanced side map."""
    require(len(scenario_ids) % 2 == 0, "balanced side map requires an even scenario count")
    require(len(set(scenario_ids)) == len(scenario_ids), "side-map scenario identity duplicated")
    ranked = sorted(
        scenario_ids,
        key=lambda value: hashlib.sha256(f"{SIDE_SALT}:{value}".encode("utf-8")).digest(),
    )
    midpoint = len(ranked) // 2
    return {scenario_id: ("A" if index < midpoint else "B") for index, scenario_id in enumerate(ranked)}


def validate_generation(manifest: dict[str, Any], expected_plan_id: str | None = None) -> dict[int, dict[str, Any]]:
    generation = manifest.get("generation", {})
    require(generation.get("expected_trial_count") == 12, "generation denominator drift")
    require(generation.get("terminal_trial_count") == 12, "generation is incomplete")
    require(manifest.get("qualification_granted") is False, "comparison input cannot grant qualification")
    if expected_plan_id is not None:
        require(manifest.get("plan_id") == expected_plan_id, "MOSS plan identity drift")
    items = manifest.get("items", [])
    require(len(items) == 12, "generation item denominator drift")
    require(all(item.get("state") == "generated" for item in items), "runtime failures block blind review")
    by_ordinal = {item.get("ordinal"): item for item in items}
    require(len(by_ordinal) == 12 and set(by_ordinal) == set(range(1, 13)), "generation ordinal identity drift")
    return by_ordinal


def build_package(
    moss_plan_path: Path,
    moss_generation_path: Path,
    moss_root: Path,
    woosh_generation_path: Path,
    woosh_root: Path,
    output: Path,
    private_mapping_path: Path,
) -> dict[str, Any]:
    moss_plan = read_json(moss_plan_path)
    require(moss_plan.get("expected_trial_count") == 12, "MOSS plan denominator drift")
    require(moss_plan.get("allow_seed_extension") is False, "MOSS seed extension drift")
    cases = {case.get("ordinal"): case for case in moss_plan.get("cases", [])}
    require(len(cases) == 12 and set(cases) == set(range(1, 13)), "MOSS plan ordinal identity drift")

    moss_manifest = read_json(moss_generation_path)
    woosh_manifest = read_json(woosh_generation_path)
    moss_items = validate_generation(moss_manifest, moss_plan.get("plan_id"))
    woosh_items = validate_generation(woosh_manifest)

    output.mkdir(parents=True, exist_ok=True)
    audio_dir = output / "audio"
    audio_dir.mkdir(parents=True, exist_ok=True)
    public_pairs: list[dict[str, Any]] = []
    private_pairs: list[dict[str, Any]] = []
    selected_scenarios = [cases[ordinal]["scenario_id"] for ordinal in SELECTED_ORDINALS]
    moss_sides = side_map_for_moss(selected_scenarios)

    for pair_ordinal, source_ordinal in enumerate(SELECTED_ORDINALS, start=1):
        case = cases[source_ordinal]
        scenario_id = case["scenario_id"]
        require(scenario_id in TARGETS, f"missing public target for {scenario_id}")
        require(case.get("ordinal") == source_ordinal, "case ordinal drift")
        label_zh, expectation_zh = TARGETS[scenario_id]
        moss_side = moss_sides[scenario_id]
        side_sources = {
            moss_side: ("moss", moss_items[source_ordinal], moss_root),
            "B" if moss_side == "A" else "A": ("woosh", woosh_items[source_ordinal], woosh_root),
        }
        public_variants: list[dict[str, Any]] = []
        private_variants: list[dict[str, Any]] = []
        for side in ("A", "B"):
            provider_key, item, root = side_sources[side]
            mastered = item.get("mastered", {})
            source = root / mastered.get("path", "")
            require(source.is_file(), f"missing {side} audio for pair {pair_ordinal}")
            require(sha256_file(source) == mastered.get("sha256"), f"source audio hash drift for pair {pair_ordinal} {side}")
            destination_name = f"pair-{pair_ordinal:02d}-{side.lower()}.wav"
            destination = audio_dir / destination_name
            shutil.copyfile(source, destination)
            copied_hash = sha256_file(destination)
            require(copied_hash == mastered["sha256"], f"copied audio hash drift for pair {pair_ordinal} {side}")
            public_variants.append({"side": side, "audio": f"audio/{destination_name}", "sha256": copied_hash})
            private_variants.append({
                "side": side,
                "provider_key": provider_key,
                "trial_id": item["trial_id"],
                "technical_passed": item["technical_passed"],
                "technical_failure_reasons": item["technical_failure_reasons"],
                "artifact_sha256": copied_hash,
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
        private_pairs.append({"pair_id": pair_id, "scenario_id": scenario_id, "variants": private_variants})

    public_manifest = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": "bounded_same_input_provider_blind_direct_comparison",
        "selection_rule": "canonical_ordinals_1_and_3_per_group",
        "selected_ordinals": list(SELECTED_ORDINALS),
        "pair_count": len(public_pairs),
        "pairs": public_pairs,
        "human_review_complete": False,
        "qualification_granted": False,
    }
    private_mapping = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "side_rule": f"rank sha256('{SIDE_SALT}:' + scenario_id); first half A, second half B",
        "moss_plan_sha256": sha256_file(moss_plan_path),
        "moss_generation_manifest_sha256": sha256_file(moss_generation_path),
        "woosh_generation_manifest_sha256": sha256_file(woosh_generation_path),
        "pairs": private_pairs,
        "qualification_granted": False,
    }
    write_json(output / "review-manifest.json", public_manifest)
    write_json(private_mapping_path, private_mapping)
    (output / "review.html").write_text(build_html(public_manifest), encoding="utf-8")
    return public_manifest


def binary_field(pair_id: str, side: str, suffix: str, pass_label: str, fail_label: str) -> str:
    name = f"{pair_id}-{side}-{suffix}"
    return (
        f'<label><input type="radio" name="{name}" value="pass"> {pass_label}</label>'
        f'<label><input type="radio" name="{name}" value="fail"> {fail_label}</label>'
    )


def build_html(manifest: dict[str, Any]) -> str:
    cards: list[str] = []
    comfort_options = "".join(f'<option value="{n}">{n}</option>' for n in range(1, 6))
    for pair in manifest["pairs"]:
        pair_id = pair["pair_id"]
        variants = []
        for variant in pair["variants"]:
            side = variant["side"]
            variants.append(f"""
<div class="variant" data-side="{side}"><h4>音频 {side}</h4>
<audio controls preload="metadata" src="{html.escape(variant['audio'])}"></audio>
<fieldset><legend>语义是否符合目标？</legend>{binary_field(pair_id, side, 'semantic', '符合', '不符合')}</fieldset>
<fieldset><legend>起落、次数或持续结构是否正确？</legend>{binary_field(pair_id, side, 'structure', '正确', '错误')}</fieldset>
<label>听感舒适度（1 差—5 好）<select name="{pair_id}-{side}-comfort"><option value="">请选择</option>{comfort_options}</select></label>
<fieldset><legend>无需重做，能否作为项目候选？</legend>{binary_field(pair_id, side, 'usable', '能', '不能')}</fieldset></div>""")
        preference = "".join(
            f'<label><input type="radio" name="{pair_id}-preference" value="{value}"> {label}</label>'
            for value, label in (("A", "A 更好"), ("B", "B 更好"), ("both", "两者都可用"), ("neither", "两者都不可用"))
        )
        cards.append(f"""
<section data-pair="{pair_id}"><h2>{pair['source_ordinal']:02d}. {html.escape(pair['label_zh'])}</h2>
<p class="expectation">目标：{html.escape(pair['expectation_zh'])}</p><div class="variants">{''.join(variants)}</div>
<fieldset><legend>总体结论</legend>{preference}</fieldset>
<textarea maxlength="500" placeholder="可选：最明显的差异或问题"></textarea></section>""")

    manifest_json = json.dumps(manifest, ensure_ascii=False).replace("</", "<\\/")
    return f"""<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>音效模型匿名 A/B 对比（固定 6 组）</title><style>
:root{{color-scheme:dark}}body{{font:16px system-ui;max-width:1180px;margin:28px auto;padding:0 20px;background:#0e1014;color:#edf0f5}}.notice,section{{border:1px solid #3a414c;background:#15181e;border-radius:12px;padding:18px;margin:16px 0}}.variants{{display:grid;grid-template-columns:1fr 1fr;gap:16px}}.variant{{border:1px solid #505966;border-radius:10px;padding:14px}}audio,textarea{{display:block;width:100%;margin:12px 0}}fieldset{{margin:12px 0;border-color:#3a414c}}label{{display:inline-block;margin:6px 16px 6px 0}}button{{padding:12px 22px;font-weight:700}}textarea{{min-height:60px}}#progress{{position:sticky;top:0;background:#0e1014;padding:10px 0;color:#9fc1ea;z-index:2}}@media(max-width:760px){{.variants{{grid-template-columns:1fr}}}}
</style></head><body><h1>音效模型匿名 A/B 对比（固定 6 组）</h1><div class="notice"><p>两侧使用相同需求、Prompt、seed、时长与后处理目标。页面不显示模型身份，也不按技术分数筛选。</p><p>这是一次封顶验证：完成 6 组后直接形成结论，不追加样本。请按实际项目可用性判断。</p><p>请通过项目本地评审地址打开本页；提交后结果会直接保存到项目输出目录，不经过浏览器下载。</p></div><div id="progress">已完成 0 / 6</div>{''.join(cards)}<button id="export">提交并保存到项目</button>
<script>const manifest={manifest_json};const sections=[...document.querySelectorAll('section')];
function readRadio(name){{return document.querySelector(`input[name="${{name}}"]:checked`)?.value||null}}
function decision(section){{const id=section.dataset.pair;const variants={{}};for(const side of ['A','B']){{variants[side]={{semantic_identity:readRadio(`${{id}}-${{side}}-semantic`),event_structure:readRadio(`${{id}}-${{side}}-structure`),timbre_comfort:Number(document.querySelector(`select[name="${{id}}-${{side}}-comfort"]`).value)||null,production_usable:readRadio(`${{id}}-${{side}}-usable`)==='pass'}}}}return {{pair_id:id,variants,preference:readRadio(`${{id}}-preference`),notes:section.querySelector('textarea').value.trim()}}}}
function complete(d){{return ['A','B'].every(s=>d.variants[s].semantic_identity&&d.variants[s].event_structure&&d.variants[s].timbre_comfort&&readRadio(`${{d.pair_id}}-${{s}}-usable`))&&d.preference}}
function update(){{document.querySelector('#progress').textContent=`已完成 ${{sections.map(decision).filter(complete).length}} / 6`}}document.addEventListener('change',update);
document.querySelector('#export').onclick=async()=>{{const decisions=sections.map(decision);const missing=decisions.findIndex(d=>!complete(d));if(missing>=0){{alert('请完成全部 6 组的必选项');sections[missing].scrollIntoView();return}}if(!['http:','https:'].includes(location.protocol)){{alert('当前是错误的文件页面。请使用项目提供的 http://127.0.0.1 本地评审地址。');return}}const result={{schema_version:'1.0.0',package_id:manifest.package_id,purpose:manifest.purpose,reviewer:{{kind:'human',reviewed_at_utc:new Date().toISOString()}},decisions,human_review_complete:true,qualification_granted:false}};const button=document.querySelector('#export');button.disabled=true;button.textContent='正在保存…';try{{const response=await fetch('/submit',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify(result)}});const body=await response.json();if(!response.ok)throw new Error(body.message||body.error||'保存失败');button.textContent='已保存到项目';alert('验收结果已直接保存到项目：'+body.responseFile)}}catch(error){{button.disabled=false;button.textContent='提交并保存到项目';alert('保存失败：'+error.message)}}}};</script></body></html>"""


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--moss-plan", type=Path, required=True)
    parser.add_argument("--moss-generation", type=Path, required=True)
    parser.add_argument("--moss-root", type=Path, required=True)
    parser.add_argument("--woosh-generation", type=Path, required=True)
    parser.add_argument("--woosh-root", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--private-mapping", type=Path, required=True)
    args = parser.parse_args()
    manifest = build_package(
        args.moss_plan.resolve(), args.moss_generation.resolve(), args.moss_root.resolve(),
        args.woosh_generation.resolve(), args.woosh_root.resolve(), args.output.resolve(),
        args.private_mapping.resolve(),
    )
    print(json.dumps({"status": "ready_for_human_blind_review", "pairCount": manifest["pair_count"], "output": str(args.output.resolve()), "qualificationGranted": False}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
