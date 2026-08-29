#!/usr/bin/env python3
"""Build the bounded two-item human terminal review for procedural UI synthesis."""

from __future__ import annotations

import argparse
import hashlib
import html
import json
from pathlib import Path
import shutil
from typing import Any


SELECTED_SEED = 130363
EXPECTED_SCENARIOS = ["ui-confirm-rising-pair", "ui-error-soft-double"]
DISPLAY = {
    "ui-confirm-rising-pair": ("确认提示音", "一次温和上行的双音确认手势；清晰、柔和、不刺耳。"),
    "ui-error-soft-double": ("错误提示音", "一次克制的双脉冲下降错误手势；明确但不像警报。"),
}


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def build_package(score_path: Path, generation_path: Path, audio_root: Path, output: Path) -> dict[str, Any]:
    score = json.loads(score_path.read_text(encoding="utf-8"))
    generation = json.loads(generation_path.read_text(encoding="utf-8"))
    require(score["category"] == "ui", "score category drift")
    require(score["trial_count"] == 6, "score denominator drift")
    require(score["automatic_gate_accept_count"] == 6, "automatic gate is not 6/6")
    require(score["category_passed"] is True, "UI category did not pass")
    require(score["qualification_granted"] is False, "score cannot grant qualification")
    require(score["generation_manifest_sha256"] == sha256_file(generation_path), "generation binding drift")
    by_trial = {item["trial_id"]: item for item in generation["items"]}
    selected_scores = [
        item for item in score["items"]
        if item["scenario_id"] in EXPECTED_SCENARIOS and item["seed"] == SELECTED_SEED
    ]
    require(len(selected_scores) == 2, "terminal selection must contain exactly two items")
    require([item["scenario_id"] for item in selected_scores] == EXPECTED_SCENARIOS, "scenario order drift")
    output.mkdir(parents=True, exist_ok=True)
    items = []
    for index, scored in enumerate(selected_scores, start=1):
        generated = by_trial[scored["trial_id"]]
        source = audio_root / generated["audio"]["path"]
        require(source.is_file(), "selected audio is missing")
        require(sha256_file(source) == generated["audio"]["sha256"], "selected audio hash drift")
        token = f"ui-terminal-{index:02d}"
        destination = output / f"{token}.wav"
        shutil.copyfile(source, destination)
        title, expectation = DISPLAY[scored["scenario_id"]]
        items.append({
            "token": token,
            "scenario_id": scored["scenario_id"],
            "seed": SELECTED_SEED,
            "title": title,
            "expectation": expectation,
            "audio_path": destination.name,
            "audio_sha256": sha256_file(destination),
            "source_trial_id": scored["trial_id"],
        })
    manifest = {
        "schema_version": "1.0.0",
        "package_id": "sfx-procedural-ui-terminal-review-v1",
        "selection_rule": "middle_frozen_seed_130363_per_scenario",
        "score_report_sha256": sha256_file(score_path),
        "generation_manifest_sha256": sha256_file(generation_path),
        "item_count": 2,
        "items": items,
        "human_review_complete": False,
        "qualification_granted": False,
    }
    (output / "review-manifest.json").write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    cards = []
    for item in items:
        cards.append(f"""
<section data-token="{html.escape(item['token'])}">
  <h2>{html.escape(item['title'])}</h2><p>{html.escape(item['expectation'])}</p>
  <audio controls preload="metadata" src="{html.escape(item['audio_path'])}"></audio>
  <label><input type="radio" name="{item['token']}" value="pass"> 合格</label>
  <label><input type="radio" name="{item['token']}" value="fail"> 不合格</label>
  <textarea maxlength="500" placeholder="不合格时请简述问题（可选）"></textarea>
</section>""")
    page = f"""<!doctype html><html lang="zh-CN"><meta charset="utf-8">
<title>UI 音效终校准（2 条）</title><style>
body{{font:16px system-ui;max-width:780px;margin:32px auto;padding:0 20px;background:#111;color:#eee}}
section{{border:1px solid #444;border-radius:12px;padding:18px;margin:18px 0}}audio,textarea{{display:block;width:100%;margin:12px 0}}label{{margin-right:22px}}button{{padding:10px 18px}}
</style><h1>UI 音效一次性终校准</h1><p>只需判断这两个代表场景。这里不显示模型、自动分数或其它 seed；每次正常生产不需要重复此流程。</p>
{''.join(cards)}<button id="export">导出审核结果</button><script>
document.querySelector('#export').onclick=()=>{{const decisions=[];for(const section of document.querySelectorAll('section')){{const checked=section.querySelector('input:checked');if(!checked){{alert('请完成两项判断');return}}decisions.push({{token:section.dataset.token,decision:checked.value,notes:section.querySelector('textarea').value.trim()}})}}const result={{schema_version:'1.0.0',package_id:'{manifest['package_id']}',reviewer:{{kind:'human',reviewed_at_utc:new Date().toISOString()}},decisions,human_review_complete:true,qualification_granted:false}};const blob=new Blob([JSON.stringify(result,null,2)+'\\n'],{{type:'application/json'}});const a=document.createElement('a');a.href=URL.createObjectURL(blob);a.download='procedural-ui-human-review.json';a.click();URL.revokeObjectURL(a.href)}};
</script></html>"""
    (output / "review.html").write_text(page, encoding="utf-8")
    return manifest


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--score", type=Path, required=True)
    parser.add_argument("--generation", type=Path, required=True)
    parser.add_argument("--audio-root", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    manifest = build_package(
        args.score.resolve(), args.generation.resolve(), args.audio_root.resolve(), args.output.resolve()
    )
    print(json.dumps({"output": str(args.output.resolve()), "itemCount": manifest["item_count"], "qualificationGranted": False}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

