"""Build the offline, strategy-blind Batch 6 Stage A listening package.

The public package contains 24 same-intent/same-seed A/B pairs and no prompt,
strategy, seed, provider, model, runtime, source path, or technical-pass signal.
The private answer key remains in the separately approved evidence directory.
"""

from __future__ import annotations

import argparse
import copy
import hashlib
import html
import json
import os
from pathlib import Path
import shutil
import sys
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
SFX_TOOLS = ROOT / "tools" / "sfx"
SHARED = ROOT / "workers" / "shared"
sys.path.insert(0, str(SFX_TOOLS))
sys.path.insert(0, str(SHARED))

from engine_protocol import sha256_file  # noqa: E402
from sfx_mastering import canonical_json  # noqa: E402
from run_sfx_stage_a_qualification import (  # noqa: E402
    EXPECTED_TRIAL_COUNT,
    PLAN_SHA256,
    SUITE_SHA256,
    StageARunError,
    validate_run_plan,
)


PACKAGE_VERSION = "timbre-sfx-stage-a-blind-review-v1"
EXPECTED_PAIR_COUNT = 24
STRATEGIES = ("official_caption_short", "structured_physical_event")
CATEGORY_LABELS = {
    "ui": "界面提示音",
    "impact": "撞击音",
    "foley": "拟音",
    "ambience": "环境音",
}


class BlindPackageError(RuntimeError):
    """Fail-closed blind-package construction or evidence error."""


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Build the fixed Stage A 24-pair blind review package")
    parser.add_argument("--plan", required=True, type=Path)
    parser.add_argument("--generation-root", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--evidence-output", required=True, type=Path)
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    paths = [args.plan, args.generation_root, args.output, args.evidence_output]
    if any(not path.is_absolute() for path in paths):
        raise BlindPackageError("all paths must be absolute")
    plan_path = args.plan.resolve()
    generation_root = args.generation_root.resolve()
    output = args.output.resolve()
    evidence_output = args.evidence_output.resolve()
    if not plan_path.is_file() or not generation_root.is_dir():
        raise BlindPackageError("plan and generation root must exist")
    if output.exists() or not output.parent.is_dir():
        raise BlindPackageError("public output must be absent and its parent must exist")
    if not evidence_output.is_dir():
        raise BlindPackageError("approved evidence output must already exist")
    private_path = evidence_output / "blind-answer-key.json"
    if private_path.exists():
        raise BlindPackageError("private answer key already exists")

    plan = read_json(plan_path)
    try:
        validate_run_plan(plan)
    except StageARunError as error:
        raise BlindPackageError(str(error)) from error
    state, manifest = verify_generation(generation_root, plan_path, plan)
    suite = read_json(ROOT / "schemas" / "sfx" / "qualification" / "stage-a-core-suite.v1.json")
    scenario_summaries = build_scenario_summaries(suite)
    pairs = build_pairs(plan)

    output.mkdir()
    audio_root = output / "audio"
    audio_root.mkdir()
    public_pairs: list[dict[str, Any]] = []
    private_pairs: list[dict[str, Any]] = []
    for ordinal, pair in enumerate(pairs, start=1):
        pair_id = f"stage-a-pair-{ordinal:02d}"
        a_case, b_case = blind_order(pair)
        public_variants = []
        private_variants = []
        for label, case in (("A", a_case), ("B", b_case)):
            record = state["items"][case["trial_id"]]
            if record["state"] != "generated":
                raise BlindPackageError(f"{case['trial_id']} is unavailable; this package requires all 48 WAVs")
            source = generation_root / record["mastered"]["path"]
            destination_name = f"{pair_id}-{label}.wav"
            destination = audio_root / destination_name
            shutil.copyfile(source, destination)
            copied_sha256 = sha256_file(destination)
            if copied_sha256 != record["mastered"]["sha256"]:
                raise BlindPackageError(f"copied audio hash drift for {pair_id} {label}")
            public_variants.append(
                {
                    "label": label,
                    "audio": f"audio/{destination_name}",
                    "sha256": copied_sha256,
                }
            )
            private_variants.append(
                {
                    "label": label,
                    "trial_id": case["trial_id"],
                    "prompt_strategy": case["prompt_strategy"],
                    "seed": case["seed"],
                    "intent_sha256": case["intent_sha256"],
                    "prompt_sha256": case["prompt_sha256"],
                    "technical_passed": record["technical_passed"],
                    "technical_failure_reasons": record["technical_failure_reasons"],
                    "generation_artifact_sha256": record["mastered"]["sha256"],
                }
            )
        summary = scenario_summaries[pair[0]["scenario_id"]]
        public_pairs.append(
            {
                "pair_id": pair_id,
                "ordinal": ordinal,
                "category": pair[0]["category"],
                "category_label": CATEGORY_LABELS[pair[0]["category"]],
                "scenario_id": pair[0]["scenario_id"],
                "target": summary,
                "duration_ms": pair[0]["duration_ms"],
                "loop_expected": summary["loop_expected"],
                "variants": public_variants,
                "human_review_required": True,
            }
        )
        private_pairs.append(
            {
                "pair_id": pair_id,
                "scenario_id": pair[0]["scenario_id"],
                "variants": private_variants,
            }
        )

    public_manifest = {
        "schema_version": "1.0.0",
        "package_version": PACKAGE_VERSION,
        "package_id": "sfx-stage-a-blind-review-v1",
        "suite_sha256": SUITE_SHA256,
        "plan_sha256": PLAN_SHA256,
        "source_generation_manifest_sha256": sha256_file(generation_root / "generation-manifest.json"),
        "expected_pair_count": EXPECTED_PAIR_COUNT,
        "expected_audio_count": EXPECTED_TRIAL_COUNT,
        "pairs": public_pairs,
        "review_policy": {
            "reviewer_kind": "human",
            "one_decision_per_pair": True,
            "preferences": ["A", "B", "tie", "neither"],
            "score_range": [1, 5],
            "all_48_audio_members_remain_in_denominator": True,
            "ai_may_approve": False,
            "qualification_granted": False,
        },
        "qualification_granted": False,
    }
    public_manifest["package_sha256"] = canonical_hash(public_manifest)
    response_template = build_response_template(public_manifest)
    private_key = {
        "schema_version": "1.0.0",
        "package_version": PACKAGE_VERSION,
        "package_sha256": public_manifest["package_sha256"],
        "run_plan_file_sha256": sha256_file(plan_path),
        "generation_manifest_sha256": sha256_file(generation_root / "generation-manifest.json"),
        "technical_summary": technical_summary(state),
        "pairs": private_pairs,
        "human_review_required": True,
        "qualification_granted": False,
    }
    private_key["answer_key_sha256"] = canonical_hash(private_key)

    write_json(output / "manifest.json", public_manifest)
    write_json(output / "human-review-response-template.json", response_template)
    write_json(private_path, private_key)
    (output / "README.md").write_text(build_readme(public_manifest), encoding="utf-8")
    (output / "review.html").write_text(build_html(public_manifest), encoding="utf-8")
    print(
        json.dumps(
            {
                "status": "ready_for_human_blind_review",
                "pairCount": len(public_pairs),
                "audioCount": len(public_pairs) * 2,
                "publicOutput": str(output),
                "privateAnswerKey": str(private_path),
                "packageSha256": public_manifest["package_sha256"],
                "qualificationGranted": False,
            },
            ensure_ascii=False,
        )
    )
    return 0


def verify_generation(
    generation_root: Path, plan_path: Path, plan: dict[str, Any]
) -> tuple[dict[str, Any], dict[str, Any]]:
    state = read_json(generation_root / "run-state.json")
    manifest_path = generation_root / "generation-manifest.json"
    manifest = read_json(manifest_path)
    if (
        state.get("status") != "generation_complete"
        or state.get("expected_trial_count") != EXPECTED_TRIAL_COUNT
        or state.get("terminal_trial_count") != EXPECTED_TRIAL_COUNT
        or len(state.get("items", {})) != EXPECTED_TRIAL_COUNT
        or state.get("plan_file_sha256") != sha256_file(plan_path)
        or state.get("qualification_granted") is not False
    ):
        raise BlindPackageError("generation state is not the frozen complete 48-trial run")
    manifest_identity = copy.deepcopy(manifest)
    bound_hash = manifest_identity.pop("manifest_sha256", None)
    if (
        bound_hash != canonical_hash(manifest_identity)
        or manifest.get("plan_file_sha256") != sha256_file(plan_path)
        or manifest.get("suite_sha256") != SUITE_SHA256
        or manifest.get("plan_sha256") != PLAN_SHA256
        or manifest.get("qualification_granted") is not False
    ):
        raise BlindPackageError("generation manifest identity or canonical hash is invalid")
    manifest_by_trial = {item["trial_id"]: item for item in manifest.get("items", [])}
    if len(manifest_by_trial) != EXPECTED_TRIAL_COUNT:
        raise BlindPackageError("generation manifest does not contain 48 unique trials")
    for case in plan["cases"]:
        trial_id = case["trial_id"]
        record = state["items"].get(trial_id)
        if not isinstance(record, dict) or manifest_by_trial.get(trial_id) != record:
            raise BlindPackageError(f"state/manifest mismatch for {trial_id}")
        if record["state"] != "generated":
            continue
        for artifact_name in ("raw", "mastered", "audit"):
            artifact = record[artifact_name]
            artifact_path = generation_root / artifact["path"]
            if not artifact_path.is_file() or sha256_file(artifact_path) != artifact["sha256"]:
                raise BlindPackageError(f"artifact hash mismatch for {trial_id} {artifact_name}")
        audit = read_json(generation_root / record["audit"]["path"])
        if (
            audit.get("trial_id") != trial_id
            or audit.get("intent_sha256") != case["intent_sha256"]
            or audit.get("prompt_sha256") != case["prompt_sha256"]
            or audit.get("seed") != case["seed"]
            or audit.get("qualification_granted") is not False
        ):
            raise BlindPackageError(f"audit lineage mismatch for {trial_id}")
    return state, manifest


def build_pairs(plan: dict[str, Any]) -> list[list[dict[str, Any]]]:
    grouped: dict[tuple[str, int], list[dict[str, Any]]] = {}
    for case in plan["cases"]:
        grouped.setdefault((case["scenario_id"], case["seed"]), []).append(case)
    pairs = list(grouped.values())
    if len(pairs) != EXPECTED_PAIR_COUNT:
        raise BlindPackageError("run plan does not produce exactly 24 scenario/seed pairs")
    for pair in pairs:
        if len(pair) != 2 or {case["prompt_strategy"] for case in pair} != set(STRATEGIES):
            raise BlindPackageError("pair does not contain the two exact frozen strategies")
        if len({case["intent_sha256"] for case in pair}) != 1:
            raise BlindPackageError("pair members do not share one canonical intent")
    pairs.sort(key=lambda pair: min(case["ordinal"] for case in pair))
    return pairs


def blind_order(pair: list[dict[str, Any]]) -> tuple[dict[str, Any], dict[str, Any]]:
    identity = f"{PLAN_SHA256}:{pair[0]['scenario_id']}:{pair[0]['seed']}:blind-v1".encode("ascii")
    swap = hashlib.sha256(identity).digest()[0] & 1
    ordered = sorted(pair, key=lambda case: STRATEGIES.index(case["prompt_strategy"]))
    return (ordered[1], ordered[0]) if swap else (ordered[0], ordered[1])


def build_scenario_summaries(suite: dict[str, Any]) -> dict[str, dict[str, Any]]:
    summaries = {}
    for category in suite["categories"]:
        for scenario in category["scenarios"]:
            intent = scenario["intent"]
            design = intent["design"]
            summaries[scenario["scenario_id"]] = {
                "source": design["source"],
                "action": design["action"],
                "object": design["object"],
                "recognition_cues": design["recognition_cues"],
                "forbidden_artifacts": intent["constraints"]["forbidden_artifacts"],
                "loop_expected": design["temporal"]["loop"],
            }
    if len(summaries) != 8:
        raise BlindPackageError("canonical suite must contain exactly eight scenarios")
    return summaries


def technical_summary(state: dict[str, Any]) -> dict[str, int]:
    records = list(state["items"].values())
    return {
        "generated_count": sum(item["state"] == "generated" for item in records),
        "runtime_failed_count": sum(item["state"] == "runtime_failed" for item in records),
        "technical_pass_count": sum(item["technical_passed"] is True for item in records),
        "technical_fail_count": sum(item["technical_passed"] is False for item in records),
        "fixed_denominator": EXPECTED_TRIAL_COUNT,
    }


def build_response_template(manifest: dict[str, Any]) -> dict[str, Any]:
    return {
        "schema_version": "1.0.0",
        "package_id": manifest["package_id"],
        "package_sha256": manifest["package_sha256"],
        "reviewer": {"kind": "human", "display_name": "", "reviewed_at_utc": ""},
        "decisions": [blank_decision(pair) for pair in manifest["pairs"]],
        "human_review_complete": False,
        "qualification_granted": False,
    }


def blank_decision(pair: dict[str, Any]) -> dict[str, Any]:
    return {
        "pair_id": pair["pair_id"],
        "preference": None,
        "target_match_a_1_to_5": None,
        "target_match_b_1_to_5": None,
        "audio_quality_a_1_to_5": None,
        "audio_quality_b_1_to_5": None,
        "unwanted_artifact_a": False,
        "unwanted_artifact_b": False,
        "notes": "",
    }


def build_readme(manifest: dict[str, Any]) -> str:
    return f"""# SFX Stage A 双盲听审包

- 打开 `review.html`；
- 共 {manifest['expected_pair_count']} 组，每组 A/B 两条，共 {manifest['expected_audio_count']} 条；
- 每组 A/B 的场景和随机 seed 相同，仅 Prompt 编译策略不同，身份已隐藏；
- 请戴耳机，先读目标，再听 A/B，选择偏好并分别打分；
- 可以随时保存浏览器进度，完成后点击“导出 JSON”；
- 技术 QA 结果未显示，以免影响主观判断；全部 48 条仍保留在固定分母；
- 本包只能形成 Stage A 诊断，不会授予 production qualification。

Package SHA-256: `{manifest['package_sha256']}`
"""


def build_html(manifest: dict[str, Any]) -> str:
    data = json.dumps(manifest, ensure_ascii=False).replace("</", "<\\/")
    rows = []
    for pair in manifest["pairs"]:
        target = pair["target"]
        cues = "、".join(html.escape(value) for value in target["recognition_cues"])
        forbidden = "、".join(html.escape(value) for value in target["forbidden_artifacts"])
        rows.append(
            f'''<section class="pair" data-pair="{pair['pair_id']}">
  <h2>{pair['ordinal']:02d}. {html.escape(pair['category_label'])} · {html.escape(pair['scenario_id'])}</h2>
  <p><b>目标：</b>{html.escape(target['source'])}；{html.escape(target['action'])}；对象：{html.escape(target['object'])}</p>
  <p><b>识别线索：</b>{cues}　<b>禁止：</b>{forbidden}　<b>循环：</b>{'是' if pair['loop_expected'] else '否'}</p>
  <div class="players"><label>A<audio controls preload="metadata" src="{pair['variants'][0]['audio']}"></audio></label><label>B<audio controls preload="metadata" src="{pair['variants'][1]['audio']}"></audio></label></div>
  <fieldset><legend>偏好</legend>{radio_group(pair['pair_id'], 'preference', [('A','A'),('B','B'),('tie','相当'),('neither','都不合格')])}</fieldset>
  <div class="scores">{score_select(pair['pair_id'], 'target_match_a_1_to_5', 'A 目标匹配')}{score_select(pair['pair_id'], 'target_match_b_1_to_5', 'B 目标匹配')}{score_select(pair['pair_id'], 'audio_quality_a_1_to_5', 'A 音质')}{score_select(pair['pair_id'], 'audio_quality_b_1_to_5', 'B 音质')}</div>
  <label><input type="checkbox" data-field="unwanted_artifact_a"> A 有明显杂音/语音/音乐/断裂</label>
  <label><input type="checkbox" data-field="unwanted_artifact_b"> B 有明显杂音/语音/音乐/断裂</label>
  <label class="notes">备注<textarea data-field="notes" rows="2"></textarea></label>
</section>'''
        )
    body = "\n".join(rows)
    return f'''<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>SFX Stage A 双盲听审</title><style>
body{{font:15px/1.5 system-ui,sans-serif;background:#111827;color:#e5e7eb;max-width:1050px;margin:auto;padding:24px}}h1{{margin-bottom:4px}}.muted{{color:#9ca3af}}.toolbar{{position:sticky;top:0;background:#111827ee;padding:12px 0;z-index:2}}button{{padding:9px 14px;margin-right:8px}}.pair{{background:#1f2937;border:1px solid #374151;border-radius:10px;padding:16px;margin:16px 0}}.pair.done{{border-color:#22c55e}}.players{{display:grid;grid-template-columns:1fr 1fr;gap:16px}}audio{{display:block;width:100%;margin-top:6px}}fieldset{{border:0;padding:8px 0}}fieldset label{{margin-right:18px}}.scores{{display:grid;grid-template-columns:repeat(4,1fr);gap:8px;margin:8px 0}}select,textarea{{background:#111827;color:#e5e7eb;border:1px solid #4b5563;border-radius:5px;padding:6px}}.scores label select{{display:block;width:100%}}.notes{{display:block;margin-top:8px}}textarea{{display:block;width:98%}}@media(max-width:700px){{.players,.scores{{grid-template-columns:1fr}}}}
</style></head><body><h1>SFX Stage A 双盲听审</h1><p class="muted">24 组 / 48 条。每组只提交一次；身份与技术 QA 已隐藏。评分 1=很差，5=很好。</p><div class="toolbar"><b id="progress">0/24</b>　<button id="save">保存进度</button><button id="export">完成并导出 JSON</button><span id="message"></span></div>{body}<script>
const manifest={data};const key='sfx-stage-a-review:'+manifest.package_sha256;const sections=[...document.querySelectorAll('.pair')];
function collect(){{return sections.map(s=>{{const get=f=>s.querySelector(`[data-field="${{f}}"]`);return{{pair_id:s.dataset.pair,preference:s.querySelector('input[data-field="preference"]:checked')?.value??null,target_match_a_1_to_5:num(get('target_match_a_1_to_5').value),target_match_b_1_to_5:num(get('target_match_b_1_to_5').value),audio_quality_a_1_to_5:num(get('audio_quality_a_1_to_5').value),audio_quality_b_1_to_5:num(get('audio_quality_b_1_to_5').value),unwanted_artifact_a:get('unwanted_artifact_a').checked,unwanted_artifact_b:get('unwanted_artifact_b').checked,notes:get('notes').value.trim()}}}})}}
function num(v){{return v?Number(v):null}}function complete(d){{return d.preference&&d.target_match_a_1_to_5&&d.target_match_b_1_to_5&&d.audio_quality_a_1_to_5&&d.audio_quality_b_1_to_5&&(d.preference!=='neither'||d.notes.length>0)}}
function refresh(){{const ds=collect();sections.forEach((s,i)=>s.classList.toggle('done',complete(ds[i])));document.querySelector('#progress').textContent=`${{ds.filter(complete).length}}/24`;return ds}}
function save(){{localStorage.setItem(key,JSON.stringify(collect()));document.querySelector('#message').textContent=' 已保存'}}
function restore(){{const raw=localStorage.getItem(key);if(!raw)return;for(const d of JSON.parse(raw)){{const s=document.querySelector(`[data-pair="${{d.pair_id}}"]`);if(!s)continue;for(const [f,v] of Object.entries(d)){{if(f==='pair_id'||v===null)continue;if(f==='preference'){{const el=s.querySelector(`input[data-field="preference"][value="${{v}}"]`);if(el)el.checked=true}}else{{const el=s.querySelector(`[data-field="${{f}}"]`);if(el)el.type==='checkbox'?el.checked=Boolean(v):el.value=v}}}}}}}}
document.addEventListener('change',()=>{{refresh();save()}});document.querySelector('#save').onclick=()=>{{save();refresh()}};document.querySelector('#export').onclick=()=>{{const decisions=refresh();const missing=decisions.filter(d=>!complete(d));if(missing.length){{alert(`还有 ${{missing.length}} 组未完成；选择“都不合格”时必须写备注。`);return}}const response={{schema_version:'1.0.0',package_id:manifest.package_id,package_sha256:manifest.package_sha256,reviewer:{{kind:'human',display_name:'',reviewed_at_utc:new Date().toISOString()}},decisions,human_review_complete:true,qualification_granted:false}};const blob=new Blob([JSON.stringify(response,null,2)+'\\n'],{{type:'application/json'}});const a=document.createElement('a');a.href=URL.createObjectURL(blob);a.download='sfx-stage-a-human-review.json';a.click();URL.revokeObjectURL(a.href)}};restore();refresh();
</script></body></html>'''


def radio_group(pair_id: str, field: str, values: list[tuple[str, str]]) -> str:
    return "".join(
        f'<label><input type="radio" name="{pair_id}-{field}" data-field="{field}" value="{value}"> {label}</label>'
        for value, label in values
    )


def score_select(pair_id: str, field: str, label: str) -> str:
    options = '<option value="">未评分</option>' + "".join(
        f'<option value="{score}">{score}</option>' for score in range(1, 6)
    )
    return f'<label>{label}<select name="{pair_id}-{field}" data-field="{field}">{options}</select></label>'


def canonical_hash(value: Any) -> str:
    return hashlib.sha256(canonical_json(value)).hexdigest()


def read_json(path: Path) -> Any:
    if not path.is_file():
        raise BlindPackageError(f"missing JSON file: {path}")
    return json.loads(path.read_text(encoding="utf-8"))


def write_json(path: Path, value: Any) -> None:
    temporary = path.with_name(f".{path.name}.tmp")
    temporary.write_bytes(
        json.dumps(value, ensure_ascii=False, indent=2, sort_keys=True).encode("utf-8") + b"\n"
    )
    os.replace(temporary, path)


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (BlindPackageError, StageARunError) as error:
        print(f"STAGE_A_BLIND_PACKAGE_ERROR: {error}", file=sys.stderr)
        raise SystemExit(2) from error
