#!/usr/bin/env python3
"""Build the frozen 12-item Woosh-DFlow basic-capability acceptance plan."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
from typing import Any


PLAN_ID = "sfx-woosh-dflow-basic-acceptance-v1"
SOURCE_REVISION = "f6ff658efc6d63dee9959964cd75c63415910a19"
MODEL_RELEASE = "v1.0.0"
SEEDS = [104729, 130363, 155921, 181081, 205019, 229939, 254047, 279121, 304253, 329387, 354541, 379667]

SCENARIOS: list[dict[str, Any]] = [
    {
        "group": "fantasy_scifi_skill",
        "scenario_id": "arcane-spell-cast",
        "label_zh": "奥术施法",
        "prompt": "A single isolated arcane magic spell cast: a compact crystalline shimmer gathers, blooms into one bright magical burst, then decays cleanly. Dry studio sound effect, no voice, no speech, no music, no rhythmic loop, no background ambience.",
        "expectation_zh": "一次清晰的奥术能量聚集、爆发并干净衰减；不能有人声、音乐或重复循环。",
        "mastering_profile": "magic_energy",
    },
    {
        "group": "fantasy_scifi_skill",
        "scenario_id": "scifi-energy-shield",
        "label_zh": "科幻能量护盾启动",
        "prompt": "A single science-fiction energy shield activation: a fast electronic charge rises into a solid protective energy lock with a short luminous tail. Isolated game sound effect, no voice, no speech, no music, no alarm, no repeated pulses, no ambience.",
        "expectation_zh": "一次电子充能上升并锁定成护盾，尾音短；不能变成警报、音乐或连续脉冲。",
        "mastering_profile": "magic_energy",
    },
    {
        "group": "fantasy_scifi_skill",
        "scenario_id": "teleport-rift",
        "label_zh": "传送裂隙",
        "prompt": "A single teleportation rift opens and closes: space tears open with an airy electric suction, one deep dimensional warp passes through, then the portal snaps shut. Isolated cinematic game sound effect, no voice, no music, no explosion, no repeating loop.",
        "expectation_zh": "空间裂隙打开、穿越并关闭，具有吸入和空间扭曲感；不能只是爆炸或连续噪声。",
        "mastering_profile": "magic_energy",
    },
    {
        "group": "fantasy_scifi_skill",
        "scenario_id": "charged-attack-release",
        "label_zh": "蓄力攻击释放",
        "prompt": "A single charged special attack release: concentrated energy rapidly builds, reaches a tense peak, and launches forward in one powerful clean discharge with a short impact tail. Isolated game ability sound, no voice, no music, no gunshot, no repeated attacks.",
        "expectation_zh": "一次明确的蓄力、峰值和向前释放，具有力量感；不能变成枪声或多次攻击。",
        "mastering_profile": "projectile_whoosh",
    },
    {
        "group": "ui_electronic_alarm",
        "scenario_id": "ui-positive-notification",
        "label_zh": "UI 正向提示",
        "prompt": "A single short positive user-interface notification: two soft clean digital tones rising gently, compact and friendly, with a very short tail. Isolated dry UI sound, no voice, no speech, no music, no ambience, no harsh high pitch, no repetition.",
        "expectation_zh": "短促、友好、两音上行的正向 UI 提示；不能刺耳、音乐化或重复。",
        "mastering_profile": "ui_tonal_soft",
    },
    {
        "group": "ui_electronic_alarm",
        "scenario_id": "electronic-scanner-pulse",
        "label_zh": "电子扫描脉冲",
        "prompt": "A single compact electronic scanner pulse: one precise synthetic ping sweeps quickly across frequency and ends cleanly, like a futuristic sensor confirming a scan. Isolated dry sound effect, no voice, no music, no alarm sequence, no repeated beeps, no background hum.",
        "expectation_zh": "一次精确的电子扫描脉冲和快速频率扫过；不能成为连续蜂鸣或背景电流。",
        "mastering_profile": "ui_tonal_soft",
    },
    {
        "group": "ui_electronic_alarm",
        "scenario_id": "rule-violation-warning",
        "label_zh": "规则违规警报",
        "prompt": "A concise game-system rule violation warning: two controlled low electronic warning beeps followed by a firm short stop tone. Clear and serious but not painfully loud. Isolated UI alert, no voice, no spoken message, no music, no siren, no long repetition.",
        "expectation_zh": "两次受控的低电子警示音并以短促停止音结束；严肃但不刺耳，不能成为长警笛。",
        "mastering_profile": "ui_tonal_soft",
    },
    {
        "group": "ui_electronic_alarm",
        "scenario_id": "hazard-lock-alarm",
        "label_zh": "危险锁定警报",
        "prompt": "A short science-fiction hazard lock alarm: three evenly spaced urgent electronic pulses with a dark mechanical tone, then silence. Isolated game alert, clear urgency without extreme loudness, no voice, no music, no continuous siren, no ambience.",
        "expectation_zh": "三次均匀、紧急、偏暗的电子警报脉冲后停止；不能成为连续警笛或音乐。",
        "mastering_profile": "ui_tonal_soft",
    },
    {
        "group": "sustained_soundscape",
        "scenario_id": "wood-fire-burning",
        "label_zh": "木柴持续燃烧",
        "prompt": "A steady close recording of a natural wood fire burning, warm flames with irregular small crackles and occasional soft ember pops. Continuous realistic environmental soundscape, no voice, no music, no explosion, no mechanical noise, no rhythmic pattern.",
        "expectation_zh": "自然木柴稳定燃烧，带不规则细小爆裂和余烬声；不能变成爆炸、机械噪声或节奏。",
        "mastering_profile": "ambience_natural",
    },
    {
        "group": "sustained_soundscape",
        "scenario_id": "steady-rain",
        "label_zh": "稳定降雨",
        "prompt": "Steady natural rainfall outdoors, dense fine raindrops falling continuously onto leaves and soft ground, even depth with subtle variation. Clean realistic weather ambience, no thunder, no voice, no music, no traffic, no indoor room tone.",
        "expectation_zh": "细密雨滴持续落在树叶和软地面上，稳定且有自然变化；不能有雷、交通或室内混响。",
        "mastering_profile": "ambience_natural",
    },
    {
        "group": "sustained_soundscape",
        "scenario_id": "strong-natural-wind",
        "label_zh": "强风",
        "prompt": "Strong natural wind moving continuously through tall grass and sparse tree branches, broad gusts rising and falling organically without clipping. Realistic outdoor ambience, no rain, no thunder, no voice, no music, no engine, no synthetic whoosh.",
        "expectation_zh": "强风持续吹过高草和稀疏树枝，阵风自然起伏；不能变成引擎或合成掠过声。",
        "mastering_profile": "ambience_natural",
    },
    {
        "group": "sustained_soundscape",
        "scenario_id": "wind-rain-storm",
        "label_zh": "风雨雷暴",
        "prompt": "A sustained outdoor storm soundscape with heavy rain and powerful wind, one distant low thunder roll, natural continuous movement and realistic depth. No voice, no music, no siren, no close explosion, no traffic, no artificial noise.",
        "expectation_zh": "大雨和强风构成持续风暴，远处仅一次低沉雷声；不能像近距离爆炸、警笛或合成噪声。",
        "mastering_profile": "ambience_natural",
    },
]


def canonical_json(value: Any) -> bytes:
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")


def build_plan() -> dict[str, Any]:
    cases = []
    for ordinal, (scenario, seed) in enumerate(zip(SCENARIOS, SEEDS, strict=True), start=1):
        prompt = scenario["prompt"]
        cases.append({
            "trial_id": f"woosh-dflow-acceptance-{ordinal:02d}",
            "ordinal": ordinal,
            "group": scenario["group"],
            "scenario_id": scenario["scenario_id"],
            "label_zh": scenario["label_zh"],
            "prompt_text": prompt,
            "prompt_sha256": hashlib.sha256(canonical_json(prompt)).hexdigest(),
            "expectation_zh": scenario["expectation_zh"],
            "seed": seed,
            "latent_frames": 501,
            "duration_ms": 5_000,
            "mastering_profile": scenario["mastering_profile"],
            "qualification_granted": False,
        })
    plan = {
        "schema_version": "1.0.0",
        "plan_id": PLAN_ID,
        "provider": "sony-woosh-dflow-public",
        "model_release": MODEL_RELEASE,
        "source_revision": SOURCE_REVISION,
        "weight_license": "CC-BY-NC-4.0",
        "purpose": "noncommercial_source_development_basic_capability_acceptance",
        "steps": 4,
        "cfg_milli": 4_500,
        "renoise_milli": [0, 500, 500, 300],
        "expected_trial_count": 12,
        "allow_seed_extension": False,
        "human_review_item_count": 12,
        "qualification_granted": False,
        "cases": cases,
    }
    plan["plan_payload_sha256"] = hashlib.sha256(canonical_json(plan)).hexdigest()
    return plan


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    plan = build_plan()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(plan, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"output": str(args.output.resolve()), "trialCount": 12, "planPayloadSha256": plan["plan_payload_sha256"]}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
