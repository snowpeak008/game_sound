#!/usr/bin/env python3
"""Generate the frozen Batch 20 Medium category suite and build its blind review."""

from __future__ import annotations

import argparse
import hashlib
import html
import importlib.util
import json
from pathlib import Path
import shutil
import sys
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
PACKAGE_ID = "sfx-batch20-stable-audio-3-medium-category-blind-v1"
PURPOSE = "bounded_medium_category_capability_blind_review"
MODEL_ROOT = ROOT / "offline-cache" / "staging" / "stable-audio-3-medium"
DEFAULT_OUTPUT = ROOT / "outputs" / "sfx-batch20" / "stable-audio-3-medium-category-blind-v1"
STEPS = 8
CFG_MILLI = 1000

SCENARIOS: tuple[dict[str, Any], ...] = (
    {
        "pair_id": "simple-foley-mug-on-wood",
        "category": "simple_single_source_foley",
        "label_zh": "简单拟音：陶瓷杯放到木桌",
        "expectation_zh": "一个陶瓷杯只放下一次；应听到清晰杯底接触、短促木桌共振和极轻杯把振动，不应出现滑动、重复敲击或其他餐具。",
        "prompt": (
            "TrackType: SFX, One ceramic coffee mug is set down once on a solid dry wooden "
            "tabletop, producing a crisp ceramic contact, a short warm wooden resonance, and a "
            "tiny handle rattle. Close-miked realistic dry Foley in a quiet room, no sliding, no "
            "repeated taps, no other dishes. Length: 2 seconds"
        ),
        "duration_seconds": 2.0,
        "mastering_profile": "foley_natural",
        "seeds": (2_026_082_001, 2_026_082_002),
    },
    {
        "pair_id": "single-electric-arc-pulse",
        "category": "single_energy_skill",
        "label_zh": "一次性技能：电弧脉冲",
        "expectation_zh": "同一设备完成一次短暂蓄能、一次清晰电弧爆裂和短促电流衰减；应有开始、主体、结束，不应变成警报、音乐或连续重复射击。",
        "prompt": (
            "TrackType: SFX, One compact science-fiction device releases a single electrical arc "
            "pulse: a brief tight rising charge, one broad high-voltage crack with a firm low "
            "pressure hit, and a short controlled buzzing decay. Isolated clean game sound effect, "
            "one discharge only, no alarm, no music. Length: 3 seconds"
        ),
        "duration_seconds": 3.0,
        "mastering_profile": "general_transparent",
        "seeds": (2_026_082_003, 2_026_082_004),
    },
    {
        "pair_id": "steady-wind-through-pines",
        "category": "continuous_natural_ambience",
        "label_zh": "持续声景：风吹松林",
        "expectation_zh": "中等强度自然风持续穿过松针和树枝，强度整体稳定；应有宽阔风噪和不规则松针摩擦，不应出现雨、人声、鸟叫或突然戏剧性增强。",
        "prompt": (
            "TrackType: SFX, Steady moderate natural wind passes continuously through dense pine "
            "needles and flexible evergreen branches, forming a soft broad air hiss with irregular "
            "fine needle rustle. Fixed close field recording, stable intensity throughout, no rain, "
            "no birds, no voices, no dramatic gust. Length: 8 seconds"
        ),
        "duration_seconds": 8.0,
        "mastering_profile": "ambience_natural",
        "seeds": (2_026_082_005, 2_026_082_006),
    },
    {
        "pair_id": "single-aluminum-can-crush",
        "category": "concrete_material_transformation",
        "label_zh": "材质事件：空铝罐被压扁",
        "expectation_zh": "同一个空铝饮料罐被一次连续压扁；应从初始凹陷进入薄金属连续折叠皱缩，并以压实弹响和极短金属余振结束，不应变成多次独立撞击。",
        "prompt": (
            "TrackType: SFX, One empty aluminum drink can is crushed once in a single continuous "
            "hand squeeze, beginning with one initial dent, continuing as the same thin metal body "
            "folds and crinkles inward, and ending with one compact snap and a very short metallic "
            "ring. Close-miked realistic dry Foley, no repeated impacts. Length: 3 seconds"
        ),
        "duration_seconds": 3.0,
        "mastering_profile": "foley_natural",
        "seeds": (2_026_082_007, 2_026_082_008),
    },
)


def canonical_bytes(value: Any) -> bytes:
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")


def sha256_bytes(value: bytes) -> str:
    return hashlib.sha256(value).hexdigest()


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def write_json_atomic(path: Path, value: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(path.suffix + ".tmp")
    temporary.write_bytes(json.dumps(value, ensure_ascii=False, indent=2, sort_keys=True).encode("utf-8") + b"\n")
    temporary.replace(path)


def load_worker():
    shared = ROOT / "workers" / "shared"
    sys.path.insert(0, str(shared))
    worker_path = ROOT / "workers" / "sfx" / "worker.py"
    spec = importlib.util.spec_from_file_location("timbre_batch20_medium_worker", worker_path)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot load Stable Audio worker")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def build_plan(identity: dict[str, str]) -> dict[str, Any]:
    trials = []
    ordinal = 0
    for scenario in SCENARIOS:
        for seed in scenario["seeds"]:
            ordinal += 1
            parameters = {
                "prompt": scenario["prompt"],
                "negative_prompt": "",
                "duration_seconds": scenario["duration_seconds"],
                "seed": seed,
                "steps": STEPS,
                "cfg_scale": CFG_MILLI / 1000,
                "mastering_profile": scenario["mastering_profile"],
            }
            trials.append(
                {
                    "trial_id": f"batch20-trial-{ordinal:02d}",
                    "ordinal": ordinal,
                    "pair_id": scenario["pair_id"],
                    "category": scenario["category"],
                    "seed": seed,
                    "parameters": parameters,
                    "request_fingerprint": sha256_bytes(canonical_bytes(parameters)),
                }
            )
    plan = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "selection_rule": "four_predeclared_categories_two_frozen_seeds_each_no_extension",
        "model_identity": identity,
        "steps": STEPS,
        "cfg_milli": CFG_MILLI,
        "negative_prompt": "",
        "expected_trial_count": 8,
        "trials": trials,
        "qualification_granted": False,
    }
    plan["plan_payload_sha256"] = sha256_bytes(canonical_bytes(plan))
    return plan


def freeze_plan(output: Path, plan: dict[str, Any]) -> Path:
    path = output / "frozen-plan.json"
    if path.exists():
        existing = json.loads(path.read_text(encoding="utf-8"))
        if canonical_bytes(existing) != canonical_bytes(plan):
            raise RuntimeError("existing frozen plan does not match the current Batch 20 matrix")
    else:
        write_json_atomic(path, plan)
    return path


def run_trials(output: Path, plan: dict[str, Any], worker: Any) -> dict[str, Any]:
    generation = output / "generation"
    generation.mkdir(parents=True, exist_ok=True)
    items = []
    for trial in plan["trials"]:
        trial_id = trial["trial_id"]
        wav_path = generation / f"{trial_id}.wav"
        result_path = generation / f"{trial_id}.result.json"
        request_path = generation / f"{trial_id}.request.json"
        request = {
            "schema_version": "1.0.0",
            "package_id": PACKAGE_ID,
            "trial_id": trial_id,
            "model_identity": plan["model_identity"],
            "parameters": trial["parameters"],
            "request_fingerprint": trial["request_fingerprint"],
            "network": "disabled_during_inference",
            "qualification_granted": False,
        }
        write_json_atomic(request_path, request)
        print(f"BATCH20_START {trial_id} ordinal={trial['ordinal']}/8", flush=True)
        try:
            if result_path.is_file() and wav_path.is_file():
                result = json.loads(result_path.read_text(encoding="utf-8"))
                if result.get("mastering", {}).get("masteredSha256") != sha256_file(wav_path):
                    raise RuntimeError(f"resume hash mismatch for {trial_id}")
                print(f"BATCH20_REUSE {trial_id}", flush=True)
            else:
                result = worker.run_job(
                    f"batch20-medium-{trial_id}",
                    wav_path,
                    {"model_root": MODEL_ROOT.resolve(), "verify_model_hashes": True},
                    trial["parameters"],
                    plan["model_identity"],
                )
                result.update(
                    {
                        "package_id": PACKAGE_ID,
                        "trial_id": trial_id,
                        "request_fingerprint": trial["request_fingerprint"],
                        "purpose": PURPOSE,
                        "qualification_granted": False,
                    }
                )
                write_json_atomic(result_path, result)
            items.append(
                {
                    "trial_id": trial_id,
                    "ordinal": trial["ordinal"],
                    "pair_id": trial["pair_id"],
                    "category": trial["category"],
                    "seed": trial["seed"],
                    "request_fingerprint": trial["request_fingerprint"],
                    "state": "generated",
                    "mastered_path": str(wav_path.relative_to(output)).replace("\\", "/"),
                    "mastered_sha256": sha256_file(wav_path),
                    "result_path": str(result_path.relative_to(output)).replace("\\", "/"),
                    "technical_passed": bool(result.get("mastering", {}).get("passed")),
                    "qualification_granted": False,
                }
            )
            print(f"BATCH20_OK {trial_id}", flush=True)
        except Exception as error:  # keep every failure in the frozen denominator
            failure = {
                "trial_id": trial_id,
                "ordinal": trial["ordinal"],
                "pair_id": trial["pair_id"],
                "category": trial["category"],
                "seed": trial["seed"],
                "request_fingerprint": trial["request_fingerprint"],
                "state": "runtime_failed",
                "error_type": type(error).__name__,
                "error_message": str(error)[:500],
                "technical_passed": False,
                "qualification_granted": False,
            }
            items.append(failure)
            write_json_atomic(generation / f"{trial_id}.failure.json", failure)
            print(f"BATCH20_FAILED {trial_id} {type(error).__name__}: {error}", flush=True)
    manifest = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "frozen_plan_sha256": sha256_file(output / "frozen-plan.json"),
        "expected_trial_count": 8,
        "terminal_trial_count": len(items),
        "generated_count": sum(item["state"] == "generated" for item in items),
        "runtime_failed_count": sum(item["state"] == "runtime_failed" for item in items),
        "items": items,
        "qualification_granted": False,
    }
    manifest["manifest_payload_sha256"] = sha256_bytes(canonical_bytes(manifest))
    write_json_atomic(output / "generation-manifest.json", manifest)
    return manifest


def blind_sides(pair_id: str, seeds: tuple[int, int]) -> dict[str, int]:
    digest = hashlib.sha256(f"{PACKAGE_ID}:{pair_id}:blind-v1".encode("ascii")).digest()
    return {"A": seeds[1], "B": seeds[0]} if digest[0] & 1 else {"A": seeds[0], "B": seeds[1]}


def build_review(output: Path, generation: dict[str, Any]) -> Path:
    if generation["terminal_trial_count"] != 8 or generation["generated_count"] != 8:
        raise RuntimeError("all eight frozen trials must generate before the blind page is built")
    if not all(item["technical_passed"] for item in generation["items"]):
        raise RuntimeError("all eight frozen trials must pass the technical gate before human review")
    review = output / "review"
    review.mkdir(exist_ok=True)
    by_pair_seed = {(item["pair_id"], item["seed"]): item for item in generation["items"]}
    pairs = []
    private_pairs = []
    cards = []
    for scenario in SCENARIOS:
        pair_id = scenario["pair_id"]
        sides = blind_sides(pair_id, scenario["seeds"])
        variants = {}
        private_variants = {}
        audio_blocks = []
        for side in ("A", "B"):
            seed = sides[side]
            item = by_pair_seed[(pair_id, seed)]
            source = output / item["mastered_path"]
            destination = review / f"{pair_id}-{side.lower()}.wav"
            shutil.copyfile(source, destination)
            variants[side] = {
                "token": f"{pair_id}-{side.lower()}",
                "audio_path": destination.name,
                "audio_sha256": sha256_file(destination),
                "technical_passed": True,
            }
            private_variants[side] = {
                "trial_id": item["trial_id"],
                "seed": seed,
                "request_fingerprint": item["request_fingerprint"],
                "audio_sha256": variants[side]["audio_sha256"],
            }
            audio_blocks.append(variant_html(pair_id, side, destination.name))
        pairs.append(
            {
                "pair_id": pair_id,
                "label_zh": scenario["label_zh"],
                "expectation_zh": scenario["expectation_zh"],
                "variants": variants,
            }
        )
        private_pairs.append(
            {
                "pair_id": pair_id,
                "category": scenario["category"],
                "prompt_sha256": sha256_bytes(scenario["prompt"].encode("utf-8")),
                "variants": private_variants,
            }
        )
        cards.append(card_html(scenario, "".join(audio_blocks)))
    public = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "selection_rule": "four_predeclared_categories_two_frozen_seeds_each_no_extension",
        "generation_manifest_sha256": sha256_file(output / "generation-manifest.json"),
        "pair_count": 4,
        "pairs": pairs,
        "human_review_complete": False,
        "qualification_granted": False,
    }
    private = {
        "schema_version": "1.0.0",
        "package_id": PACKAGE_ID,
        "purpose": PURPOSE,
        "public_manifest_payload_sha256": sha256_bytes(canonical_bytes(public)),
        "pairs": private_pairs,
        "qualification_granted": False,
    }
    private["answer_key_payload_sha256"] = sha256_bytes(canonical_bytes(private))
    write_json_atomic(review / "review-manifest.json", public)
    write_json_atomic(output / "private-answer-key.json", private)
    page = REVIEW_HTML.replace("__CARDS__", "".join(cards)).replace(
        "__MANIFEST__", json.dumps(public, ensure_ascii=False).replace("</", "<\\/")
    )
    (review / "review.html").write_text(page, encoding="utf-8")
    return review


def variant_html(pair_id: str, side: str, audio_name: str) -> str:
    return (
        f'<div class="variant"><h3>版本 {side}</h3><audio controls preload="metadata" '
        f'src="{html.escape(audio_name)}"></audio>'
        f'<fieldset><legend>目标声音能否一听识别？</legend>'
        f'<label><input type="radio" name="{pair_id}-{side}-semantic" value="pass">能</label>'
        f'<label><input type="radio" name="{pair_id}-{side}-semantic" value="fail">不能</label></fieldset>'
        f'<fieldset><legend>事件次数、顺序与起落结构是否正确？</legend>'
        f'<label><input type="radio" name="{pair_id}-{side}-structure" value="pass">正确</label>'
        f'<label><input type="radio" name="{pair_id}-{side}-structure" value="fail">错误</label></fieldset>'
        f'<label>听感舒适度（1 差—5 好）<select data-side="{side}" data-kind="comfort">'
        '<option value="">请选择</option>'
        + "".join(f'<option value="{value}">{value}</option>' for value in range(1, 6))
        + '</select></label>'
        f'<fieldset><legend>是否准确满足当前需求，无需重做即可作为候选？</legend>'
        f'<label><input type="radio" name="{pair_id}-{side}-usable" value="yes">能</label>'
        f'<label><input type="radio" name="{pair_id}-{side}-usable" value="no">不能</label></fieldset>'
        f'<fieldset><legend>如果不满足当前需求，声音本身能否转作其他资产？</legend>'
        f'<label><input type="radio" name="{pair_id}-{side}-reusable" value="yes">可以转用</label>'
        f'<label><input type="radio" name="{pair_id}-{side}-reusable" value="no">完全不可用</label></fieldset>'
        f'<input data-side="{side}" data-kind="reuse-description" maxlength="200" '
        f'placeholder="若可以转用，请写明更像什么声音或适合什么用途"></div>'
    )


def card_html(scenario: dict[str, Any], variants: str) -> str:
    pair_id = scenario["pair_id"]
    preferences = "".join(
        f'<label><input type="radio" name="{pair_id}-preference" value="{value}">{label}</label>'
        for value, label in (("A", "A 更好"), ("B", "B 更好"), ("both", "两者都可用"), ("neither", "两者都不可用"))
    )
    return (
        f'<section data-pair="{pair_id}"><h2>{html.escape(scenario["label_zh"])}</h2>'
        f'<p class="expectation">目标：{html.escape(scenario["expectation_zh"])}</p>'
        f'<div class="grid">{variants}</div><fieldset><legend>总体结论</legend>{preferences}</fieldset>'
        '<textarea maxlength="500" placeholder="可选：记录最明显的问题"></textarea></section>'
    )


REVIEW_HTML = r'''<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>类别能力盲听</title><style>
:root{color-scheme:dark}body{font:16px system-ui;max-width:1100px;margin:30px auto;padding:0 20px;background:#0d1015;color:#edf1f7}.notice{padding:16px;border:1px solid #53647a;border-radius:12px;background:#171d26}.expectation{color:#c7d2df}.grid{display:grid;grid-template-columns:1fr 1fr;gap:14px}.variant,section{border:1px solid #394452;border-radius:12px;background:#151a21;padding:16px}section{margin:22px 0}.variant h3{margin-top:0}audio,textarea,input[data-kind="reuse-description"]{display:block;width:100%;box-sizing:border-box;margin:10px 0}fieldset{margin:12px 0;border-color:#3c4653}label{display:inline-block;margin:6px 16px 6px 0}select{margin-left:8px}textarea{min-height:64px}button{padding:12px 22px;font-weight:700}#progress{position:sticky;top:0;background:#0d1015;padding:10px 0;color:#9fc5ef}@media(max-width:760px){.grid{grid-template-columns:1fr}}
</style></head><body><h1>类别能力盲听（固定 8 条）</h1><div class="notice"><p>请听完全部四组 A/B。页面不会显示模型参数、Prompt 或 seed，本轮不会自动授予生产资格，也不会追加样本。</p><p>请分别判断“是否满足当前需求”和“跑题后能否转作其他资产”。</p></div><div id="progress">已完成 0 / 4</div>__CARDS__<button id="submit">提交并保存到项目</button><script>
const manifest=__MANIFEST__;const sections=[...document.querySelectorAll('section')];
function variant(section,side){const id=section.dataset.pair;const semantic=section.querySelector(`input[name="${id}-${side}-semantic"]:checked`);const structure=section.querySelector(`input[name="${id}-${side}-structure"]:checked`);const usable=section.querySelector(`input[name="${id}-${side}-usable"]:checked`);const reusable=section.querySelector(`input[name="${id}-${side}-reusable"]:checked`);const comfort=section.querySelector(`select[data-side="${side}"]`).value;const reuseDescription=section.querySelector(`input[data-side="${side}"][data-kind="reuse-description"]`).value.trim();return{semantic_identity:semantic?.value||'',event_structure:structure?.value||'',timbre_comfort:comfort?Number(comfort):0,production_usable:usable?usable.value==='yes':null,off_target_reusable:reusable?reusable.value==='yes':null,reuse_description:reuseDescription}}
function decision(section){const id=section.dataset.pair;return{pair_id:id,variants:{A:variant(section,'A'),B:variant(section,'B')},preference:section.querySelector(`input[name="${id}-preference"]:checked`)?.value||'',notes:section.querySelector('textarea').value.trim()}}
function complete(value){return['A','B'].every(side=>{const item=value.variants[side];return['pass','fail'].includes(item.semantic_identity)&&['pass','fail'].includes(item.event_structure)&&item.timbre_comfort>=1&&typeof item.production_usable==='boolean'&&typeof item.off_target_reusable==='boolean'&&(!item.off_target_reusable||item.reuse_description.length>0)})&&['A','B','both','neither'].includes(value.preference)}
function update(){document.querySelector('#progress').textContent=`已完成 ${sections.map(decision).filter(complete).length} / ${sections.length}`}
document.addEventListener('change',update);document.querySelector('#submit').onclick=async()=>{const decisions=sections.map(decision);const missing=decisions.findIndex(value=>!complete(value));if(missing>=0){alert('请完成全部 4 组必选项');sections[missing].scrollIntoView();return}if(!['http:','https:'].includes(location.protocol)){alert('请使用项目提供的本地评审地址，不能直接打开 file 页面提交。');return}const payload={schema_version:'1.0.0',package_id:manifest.package_id,purpose:manifest.purpose,reviewer:{kind:'human',reviewed_at_utc:new Date().toISOString()},decisions,human_review_complete:true,qualification_granted:false};const button=document.querySelector('#submit');button.disabled=true;button.textContent='正在保存…';try{const response=await fetch('/submit',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(payload)});const body=await response.json();if(!response.ok)throw new Error(body.message||body.error||'保存失败');button.textContent='已保存到项目';alert('验收结果已保存：'+body.responseFile)}catch(error){button.disabled=false;button.textContent='提交并保存到项目';alert('保存失败：'+error.message)}};
</script></body></html>'''


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=DEFAULT_OUTPUT)
    parser.add_argument("--prepare-only", action="store_true")
    args = parser.parse_args()
    output = args.output.resolve()
    worker = load_worker()
    identity = worker._load_model_identity(MODEL_ROOT.resolve(), "medium")
    plan = build_plan(identity)
    output.mkdir(parents=True, exist_ok=True)
    freeze_plan(output, plan)
    print(f"BATCH20_PLAN_FROZEN sha256={plan['plan_payload_sha256']} trials=8", flush=True)
    if args.prepare_only:
        return 0
    generation = run_trials(output, plan, worker)
    review = build_review(output, generation)
    print(json.dumps({"status": "ready_for_human_blind_review", "review": str(review), "trialCount": 8, "qualificationGranted": False}, ensure_ascii=False), flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
