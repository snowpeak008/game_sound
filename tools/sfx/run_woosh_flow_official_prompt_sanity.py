#!/usr/bin/env python3
"""Run one frozen Woosh-Flow sanity check using Sony's official example prompt."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import sys
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "sfx"))

import run_woosh_flow_smoke as flow  # noqa: E402


RUNNER_VERSION = "timbre-sfx-woosh-flow-official-prompt-sanity-v1"
OFFICIAL_PROMPT = "sportscar engine revving and driving away quickly"
OFFICIAL_EXAMPLE_PATH = "test_Woosh-Flow.py"
CASE = {
    "case_id": "woosh-flow-official-sportscar-engine-sanity-v1",
    "scenario_id": "sportscar-engine-revving-driving-away",
    "prompt_text": OFFICIAL_PROMPT,
    "seed": 401_287,
    "latent_frames": 501,
    "duration_ms": 5_000,
    "cfg_milli": 4_500,
    "rtol_millionths": 1_000,
    "atol_millionths": 1_000,
    "ode_method": "dopri5",
    "mastering_profile": "general_transparent",
}


def require(condition: bool, message: str) -> None:
    if not condition:
        raise flow.WooshFlowSmokeError(message)


def validate_case(case: dict[str, Any]) -> None:
    require(set(case) == {
        "case_id", "scenario_id", "prompt_text", "seed", "latent_frames", "duration_ms",
        "cfg_milli", "rtol_millionths", "atol_millionths", "ode_method", "mastering_profile",
    }, "official sanity case shape drift")
    require(case["case_id"] == "woosh-flow-official-sportscar-engine-sanity-v1", "case identity drift")
    require(case["scenario_id"] == "sportscar-engine-revving-driving-away", "scenario drift")
    require(case["prompt_text"] == OFFICIAL_PROMPT, "official prompt drift")
    require(case["seed"] == 401_287, "seed drift")
    require(case["latent_frames"] == 501 and case["duration_ms"] == 5_000, "shape/duration drift")
    require(case["cfg_milli"] == 4_500, "CFG drift")
    require(case["rtol_millionths"] == case["atol_millionths"] == 1_000, "tolerance drift")
    require(case["ode_method"] == "dopri5", "ODE method drift")
    require(case["mastering_profile"] == "general_transparent", "mastering drift")


def verify_official_prompt(runtime_root: Path) -> dict[str, Any]:
    example = runtime_root / OFFICIAL_EXAMPLE_PATH
    require(example.is_file(), "official Woosh-Flow example is missing")
    source = example.read_text(encoding="utf-8")
    require(
        f'description = "{OFFICIAL_PROMPT}"' in source,
        "official Woosh-Flow example prompt drift",
    )
    return {
        "path": OFFICIAL_EXAMPLE_PATH,
        "sha256": flow.sha256_file(example),
        "prompt_text": OFFICIAL_PROMPT,
    }


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runtime-root", type=Path, required=True)
    parser.add_argument("--archive", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    runtime_root = args.runtime_root.resolve()
    archive = args.archive.resolve()
    output = args.output.resolve()
    require(args.output.is_absolute() and output.parent.is_dir(), "output must be absolute and parent must exist")
    require(not output.exists(), "official prompt sanity output already exists")
    validate_case(CASE)
    official_example = verify_official_prompt(runtime_root)
    provenance = flow.verify_runtime(runtime_root, archive)
    output.mkdir()
    result = flow.run_smoke(runtime_root, output, provenance, CASE, RUNNER_VERSION)
    result["purpose"] = "single_official_prompt_model_capability_sanity_check"
    result["official_example"] = official_example
    result["human_quality_reviewed"] = False
    result["internal_stable_quality_granted"] = False
    result["result_payload_sha256"] = hashlib.sha256(flow.canonical_json({
        key: value for key, value in result.items() if key != "result_payload_sha256"
    })).hexdigest()
    (output / "result.json").write_text(
        json.dumps(result, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )
    (output / "review.html").write_text(
        """<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Woosh 官方目标单条检查</title><style>:root{color-scheme:dark}body{font:17px system-ui;max-width:760px;margin:48px auto;padding:0 22px;background:#101217;color:#eef1f5}.card{padding:22px;border:1px solid #414956;border-radius:14px;background:#171a21}audio{display:block;width:100%;margin:22px 0}.target{color:#b9cbe3}</style></head><body><div class="card"><h1>单条原生能力检查</h1><p class="target">目标：一辆跑车发动机轰鸣，然后快速驶离。应当听到明确的发动机转速上升、运动和距离衰减；不能有人声或音乐。</p><audio controls preload="metadata" src="mastered.wav"></audio><p>这不是资格测试，也不会追加 seed。请只判断：它是否像目标声音，以及是否达到可用程度。</p></div></body></html>""",
        encoding="utf-8",
    )
    print(json.dumps({
        "status": "ready_for_single_human_sanity_check",
        "output": str(output),
        "technicalPassed": result["technical_passed"],
        "internalStableQualityGranted": False,
    }, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
