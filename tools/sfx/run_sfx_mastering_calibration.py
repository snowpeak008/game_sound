"""Run Timbre's local 50-step SFX mastering calibration batch.

This is an audition harness, not a production approval path.  It loads the pinned
local Stable Audio 3 Small-SFX model once, generates the nine frozen content
scenarios, applies the matching software-owned mastering profile, and publishes a
blind A/B pack with hashes and a blank human score sheet.  No network client or
automatic subjective-quality decision exists in this module.
"""

from __future__ import annotations

import argparse
import contextlib
import copy
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile
import time
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
SHARED = ROOT / "workers" / "shared"
sys.path.insert(0, str(SHARED))

from engine_protocol import configure_offline_environment, inspect_pcm24_wav, sha256_file  # noqa: E402
from sfx_mastering import (  # noqa: E402
    EXPECTED_PROFILE_IDS,
    PROFILE_REGISTRY_PATH,
    apply_mastering,
    canonical_json,
    load_profile_registry,
    profile_by_id,
)


CALIBRATION_VERSION = "timbre-sfx-mastering-calibration-50step-v1"
CALIBRATION_STEPS = 50
CFG_SCALE = 1.0
SAMPLER_TYPE = "pingpong"
ENGINE = "stable_audio_3"
MODEL_REVISION = "ae12755283df9d62ca39a9b050a39a0b607b8c20"
RUNTIME_REVISION = "9ae61a0ae72fb22c80caf00378c61882fff25921"
MODEL_SHA256 = "ed9cf1b6172f1a8c2921a9560c21109ff3239524563ced9dce6dcdef41e2f515"
T5_SHA256 = "9b05ea5a4f211d023832f706fb2c0e83e4fc721b6da35ab69ceb0b55eb7800d3"
NEGATIVE_PROMPT = (
    "music, song, beat, rhythmic loop, repeated pulse, speech, voice, dialogue, "
    "multiple events, long reverb wash, piercing whistle, shrill high frequency, "
    "digital clipping, distortion, harsh resonance, background noise"
)


SCENARIOS: tuple[dict[str, Any], ...] = (
    {
        "scenario_id": "inventory-confirmation",
        "profile": "general_transparent",
        "seed": 86101,
        "duration_seconds": 2.0,
        "prompt": (
            "Single isolated game inventory item acquired sound effect, one compact warm wooden click "
            "followed by a soft glass confirmation tone, clean readable transient, neutral pitch, close "
            "dry perspective, no melody, no repetition, professional game UI asset"
        ),
    },
    {
        "scenario_id": "system-ui-enter",
        "profile": "ui_tonal_soft",
        "seed": 86102,
        "duration_seconds": 2.0,
        "prompt": (
            "Single isolated system UI enter confirmation, exactly two short connected rounded tones "
            "rising a small interval, lower note then higher note, soft glass and warm synth timbre, "
            "compact gentle tail, calm premium operating-system interaction, no click burst, no piercing bell"
        ),
    },
    {
        "scenario_id": "arcane-shield-activation",
        "profile": "magic_energy",
        "seed": 86103,
        "duration_seconds": 3.0,
        "prompt": (
            "Single isolated fantasy arcane shield activation sound effect, compact energy ignition, "
            "layered crystalline shimmer and smooth magical bloom, clear onset and controlled decay, "
            "protective rather than explosive, close game-camera perspective, no voice, no repeated casting"
        ),
    },
    {
        "scenario_id": "fireball-launch",
        "profile": "projectile_whoosh",
        "seed": 86104,
        "duration_seconds": 3.0,
        "prompt": (
            "Single isolated fireball projectile launch only, one compact ignition burst immediately "
            "accelerating into a fast fiery air whoosh, clear forward motion, hot turbulent flame body, "
            "close game-camera perspective, no impact, no explosion, no second projectile, no magic melody"
        ),
    },
    {
        "scenario_id": "stone-golem-impact",
        "profile": "impact_heavy",
        "seed": 86105,
        "duration_seconds": 3.0,
        "prompt": (
            "Single isolated massive stone golem fist impact on a stone floor, one forceful transient, "
            "dense rock body, short low-frequency weight, a few compact stone fragments, close dry game "
            "perspective, no preceding swing, no repeated hits, no cinematic music"
        ),
    },
    {
        "scenario_id": "steel-sword-parry",
        "profile": "material_bright",
        "seed": 86106,
        "duration_seconds": 2.0,
        "prompt": (
            "Single isolated steel sword parry sound effect, one precise metal-on-metal clash, crisp "
            "transient, convincing tempered steel resonance with a short controlled ring, close game "
            "perspective, no repeated strikes, no brittle glass, no piercing whistle"
        ),
    },
    {
        "scenario_id": "quiet-forest-ambience",
        "profile": "ambience_natural",
        "seed": 86107,
        "duration_seconds": 6.0,
        "prompt": (
            "Natural quiet temperate forest ambience, soft leaves moving in a light breeze, sparse distant "
            "small birds, realistic open-air depth, stable environmental bed, no human activity, no music, "
            "no dramatic event, clean documentary field-recording character"
        ),
    },
    {
        "scenario_id": "leather-boot-wood-step",
        "profile": "foley_natural",
        "seed": 86108,
        "duration_seconds": 2.0,
        "prompt": (
            "Single isolated leather boot footstep on a dry wooden floor, one natural heel-to-toe contact, "
            "subtle leather movement and short wood resonance, close foley studio perspective, realistic "
            "weight, no second step, no room echo, no music"
        ),
    },
    {
        "scenario_id": "dark-portal-pulse",
        "profile": "low_frequency_cinematic",
        "seed": 86109,
        "duration_seconds": 4.0,
        "prompt": (
            "Single isolated dark fantasy portal activation pulse, controlled low-frequency swell into one "
            "deep energy thump, textured ominous body and smooth short decay, powerful but not distorted, "
            "close game-camera perspective, no repeated pulse, no trailer music, no subwoofer overload"
        ),
    },
)


class CalibrationError(RuntimeError):
    """A deterministic calibration precondition or technical-gate failure."""


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Generate the offline Timbre 50-step SFX mastering blind pack")
    parser.add_argument("--model-root", required=True, type=Path, help="Pinned local SA3 Small-SFX model root")
    parser.add_argument("--output", required=True, type=Path, help="New output directory; existing paths are rejected")
    parser.add_argument("--seeds-per-scenario", type=int, default=1, choices=range(1, 9))
    return parser.parse_args()


def validate_calibration_plan(scenarios: tuple[dict[str, Any], ...] = SCENARIOS) -> None:
    if len(scenarios) != len(EXPECTED_PROFILE_IDS):
        raise CalibrationError("the calibration plan must contain exactly nine scenarios")
    profiles = tuple(item.get("profile") for item in scenarios)
    if profiles != EXPECTED_PROFILE_IDS:
        raise CalibrationError("the calibration plan must cover the frozen profile order exactly once")
    scenario_ids = [item.get("scenario_id") for item in scenarios]
    if len(set(scenario_ids)) != len(scenario_ids):
        raise CalibrationError("scenario ids must be unique")
    for item in scenarios:
        if not isinstance(item.get("prompt"), str) or not 20 <= len(item["prompt"]) <= 1200:
            raise CalibrationError(f"invalid prompt for {item.get('scenario_id')}")
        if not isinstance(item.get("seed"), int) or not 1 <= item["seed"] <= 2_147_483_640:
            raise CalibrationError(f"invalid seed for {item.get('scenario_id')}")
        if not isinstance(item.get("duration_seconds"), (int, float)) or not 0.05 <= float(item["duration_seconds"]) <= 30:
            raise CalibrationError(f"invalid duration for {item.get('scenario_id')}")


def blind_assignment(case_id: str) -> tuple[str, str]:
    digest = hashlib.sha256(f"{CALIBRATION_VERSION}:{case_id}".encode("utf-8")).digest()
    return ("raw", "mastered") if digest[0] % 2 == 0 else ("mastered", "raw")


def build_review_template(batch_id: str, pairs: list[dict[str, Any]]) -> dict[str, Any]:
    return {
        "schema_version": "1.0.0",
        "batch_id": batch_id,
        "quality_gate": "human_only",
        "instructions_zh": (
            "先只听 blind 目录的 A/B，不查看 answer-key.json。每组选择更自然、更清晰、更舒适且更符合事件需求的版本；"
            "机器频谱指标不能替代本表结论。"
        ),
        "items": [
            {
                "pair_id": pair["pair_id"],
                "scenario_id": pair["scenario_id"],
                "preferred": None,
                "content_match_score_1_to_5": None,
                "clarity_score_1_to_5": None,
                "listening_comfort_score_1_to_5": None,
                "commercial_readiness": None,
                "notes": None,
            }
            for pair in pairs
        ],
    }


def main() -> int:
    args = parse_args()
    validate_calibration_plan()
    if args.seeds_per_scenario < 1 or args.seeds_per_scenario > 8:
        raise CalibrationError("seeds-per-scenario must be in 1..8")
    model_root = args.model_root.resolve()
    output = args.output.resolve()
    if not args.output.is_absolute() or not output.parent.is_dir():
        raise CalibrationError("output must be an absolute path under an existing parent directory")
    if output.exists():
        raise CalibrationError(f"output path already exists: {output}")
    _verify_model_root(model_root)

    stage = Path(tempfile.mkdtemp(prefix=f".{output.name}.stage-", dir=output.parent))
    try:
        _run_batch(model_root, stage, output.name, args.seeds_per_scenario)
        os.replace(stage, output)
    except Exception:
        shutil.rmtree(stage, ignore_errors=True)
        raise
    print(json.dumps({"status": "complete", "output": str(output), "manifest": str(output / "manifest.json")}, ensure_ascii=False))
    return 0


def _verify_model_root(model_root: Path) -> None:
    required = (
        model_root / "model_config.json",
        model_root / "model.safetensors",
        model_root / "t5gemma-b-b-ul2" / "model.safetensors",
    )
    if not model_root.is_dir() or any(not path.is_file() for path in required):
        raise CalibrationError("pinned local SA3 model root is incomplete")
    print("[calibration] verifying pinned model hashes", flush=True)
    if sha256_file(required[1]) != MODEL_SHA256 or sha256_file(required[2]) != T5_SHA256:
        raise CalibrationError("local SA3 model hashes do not match the frozen revisions")


def _run_batch(model_root: Path, stage: Path, batch_id_suffix: str, seeds_per_scenario: int) -> None:
    configure_offline_environment()
    os.environ.setdefault("CUBLAS_WORKSPACE_CONFIG", ":4096:8")
    with contextlib.redirect_stdout(sys.stderr):
        import numpy as np
        import soundfile as sf
        import torch
        import torchaudio.functional as audio_functional
        from stable_audio_3.loading_utils import load_diffusion_cond
        from stable_audio_3.model import StableAudioModel

    if not torch.cuda.is_available():
        raise CalibrationError("CUDA is required for the local calibration batch")
    torch.backends.cudnn.benchmark = False
    torch.backends.cudnn.deterministic = True
    torch.use_deterministic_algorithms(True, warn_only=True)
    torch.cuda.empty_cache()

    config = copy.deepcopy(json.loads((model_root / "model_config.json").read_text(encoding="utf-8")))
    prompt_configs = [
        item
        for item in config["model"]["conditioning"]["configs"]
        if item.get("id") == "prompt" and item.get("type") == "t5gemma"
    ]
    if len(prompt_configs) != 1:
        raise CalibrationError("expected exactly one local t5gemma prompt conditioner")
    conditioner = prompt_configs[0]["config"]
    conditioner.pop("repo_id", None)
    conditioner.pop("subfolder", None)
    conditioner["model_path"] = str((model_root / "t5gemma-b-b-ul2").resolve())

    print("[calibration] loading model once", flush=True)
    with contextlib.redirect_stdout(sys.stderr):
        model = load_diffusion_cond(config, str((model_root / "model.safetensors").resolve()), device="cuda", model_half=True)
        wrapper = StableAudioModel(model, config, "cuda", True)
        torch.cuda.synchronize()
    source_sample_rate = int(wrapper.model.sample_rate)

    for directory in ("raw", "mastered", "audits", "blind"):
        (stage / directory).mkdir()
    batch_id = f"sfx-mastering-calibration-{_safe_slug(batch_id_suffix)}"
    items: list[dict[str, Any]] = []
    answer_entries: list[dict[str, str]] = []
    review_pairs: list[dict[str, str]] = []
    case_number = 0
    for scenario in SCENARIOS:
        for seed_offset in range(seeds_per_scenario):
            case_number += 1
            seed = int(scenario["seed"]) + seed_offset
            case_id = f"{scenario['scenario_id']}-seed-{seed}"
            print(f"[calibration] {case_number}/{len(SCENARIOS) * seeds_per_scenario} {case_id} (50 steps)", flush=True)
            torch.cuda.empty_cache()
            torch.cuda.reset_peak_memory_stats()
            started = time.perf_counter()
            with torch.inference_mode(), contextlib.redirect_stdout(sys.stderr):
                generated = wrapper.generate(
                    prompt=scenario["prompt"],
                    negative_prompt=NEGATIVE_PROMPT,
                    duration=float(scenario["duration_seconds"]),
                    seed=seed,
                    steps=CALIBRATION_STEPS,
                    cfg_scale=CFG_SCALE,
                    batch_size=1,
                    chunked_decode=True,
                    sampler_type=SAMPLER_TYPE,
                )
            torch.cuda.synchronize()
            generation_seconds = time.perf_counter() - started
            waveform = generated[0].detach().to(torch.float32).cpu()
            del generated
            if waveform.ndim != 2 or waveform.shape[0] not in (1, 2) or waveform.shape[1] < 2:
                raise CalibrationError(f"unexpected generated waveform shape for {case_id}: {tuple(waveform.shape)}")
            if not bool(torch.isfinite(waveform).all()):
                raise CalibrationError(f"non-finite generated waveform for {case_id}")
            if waveform.shape[0] == 1:
                waveform = waveform.repeat(2, 1)
            if source_sample_rate != 48_000:
                waveform = audio_functional.resample(waveform, source_sample_rate, 48_000)

            mastered = apply_mastering(
                waveform,
                48_000,
                scenario["profile"],
                torch_module=torch,
                audio_functional=audio_functional,
            )
            if not mastered.passed:
                print(
                    f"[calibration] technical rejection retained for listening: {case_id}: "
                    f"{', '.join(mastered.failure_reasons)}",
                    flush=True,
                )
            raw_path = stage / "raw" / f"{case_id}.raw.wav"
            mastered_path = stage / "mastered" / f"{case_id}.mastered.wav"
            sf.write(raw_path, waveform.T.numpy(), 48_000, format="WAV", subtype="PCM_24")
            sf.write(mastered_path, mastered.waveform.T.cpu().numpy(), 48_000, format="WAV", subtype="PCM_24")
            raw_artifact = _audio_artifact(stage, raw_path)
            mastered_artifact = _audio_artifact(stage, mastered_path)

            request = {
                "prompt": scenario["prompt"],
                "negative_prompt": NEGATIVE_PROMPT,
                "duration_seconds": float(scenario["duration_seconds"]),
                "seed": seed,
                "steps": CALIBRATION_STEPS,
                "cfg_scale": CFG_SCALE,
                "sampler_type": SAMPLER_TYPE,
                "mastering_profile": scenario["profile"],
            }
            request_fingerprint = hashlib.sha256(canonical_json(request)).hexdigest()
            audit = {
                "schema_version": "1.0.0",
                "audit_type": "calibration_only",
                "policy_version": mastered.policy_version,
                "profile": mastered.profile_id,
                "profile_fingerprint": mastered.profile_fingerprint,
                "engine": ENGINE,
                "runtime_revision": RUNTIME_REVISION,
                "model_revision": MODEL_REVISION,
                "request_fingerprint": request_fingerprint,
                "raw_file_name": raw_path.name,
                "raw_sha256": raw_artifact["sha256"],
                "raw_audio": raw_artifact["audio"],
                "mastered_file_name": mastered_path.name,
                "mastered_sha256": mastered_artifact["sha256"],
                "mastered_audio": mastered_artifact["audio"],
                "raw_metrics": mastered.raw_metrics,
                "final_metrics": mastered.final_metrics,
                "actions": list(mastered.actions),
                "passed": mastered.passed,
                "failure_reasons": list(mastered.failure_reasons),
            }
            audit_path = stage / "audits" / f"{case_id}.mastering.json"
            _write_json(audit_path, audit)
            audit_artifact = _file_artifact(stage, audit_path)

            pair_id = f"{case_number:02d}-{scenario['scenario_id']}-seed-{seed}"
            assignment = blind_assignment(case_id)
            source_by_name = {"raw": raw_path, "mastered": mastered_path}
            blind_a = stage / "blind" / f"{pair_id}-A.wav"
            blind_b = stage / "blind" / f"{pair_id}-B.wav"
            shutil.copyfile(source_by_name[assignment[0]], blind_a)
            shutil.copyfile(source_by_name[assignment[1]], blind_b)
            blind_pair = {
                "pair_id": pair_id,
                "a": _audio_artifact(stage, blind_a),
                "b": _audio_artifact(stage, blind_b),
            }
            answer_entries.append({"pair_id": pair_id, "A": assignment[0], "B": assignment[1]})
            review_pairs.append({"pair_id": pair_id, "scenario_id": scenario["scenario_id"]})
            items.append(
                {
                    "case_id": case_id,
                    "scenario_id": scenario["scenario_id"],
                    "profile": scenario["profile"],
                    "profile_fingerprint": mastered.profile_fingerprint,
                    "prompt": scenario["prompt"],
                    "negative_prompt": NEGATIVE_PROMPT,
                    "duration_seconds": float(scenario["duration_seconds"]),
                    "seed": seed,
                    "request_fingerprint": request_fingerprint,
                    "generation_seconds": round(generation_seconds, 3),
                    "raw": raw_artifact,
                    "mastered": mastered_artifact,
                    "audit": audit_artifact,
                    "blind_pair": blind_pair,
                    "mastering_action_count": len(mastered.actions),
                    "mastering_passed": mastered.passed,
                    "mastering_failure_reasons": list(mastered.failure_reasons),
                }
            )
            del waveform
            del mastered

    answer_path = stage / "answer-key.json"
    _write_json(
        answer_path,
        {
            "schema_version": "1.0.0",
            "batch_id": batch_id,
            "warning": "Do not open before blind scoring is complete.",
            "entries": answer_entries,
        },
    )
    review_path = stage / "review-template.zh.json"
    _write_json(review_path, build_review_template(batch_id, review_pairs))
    readme_path = stage / "README.md"
    readme_path.write_text(_readme(batch_id, len(items)), encoding="utf-8", newline="\n")

    registry = load_profile_registry()
    manifest = {
        "schema_version": "1.0.0",
        "calibration_version": CALIBRATION_VERSION,
        "batch_id": batch_id,
        "created_at_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "purpose": "human_calibration_only",
        "quality_status": "awaiting_human_review",
        "technical_status": "all_passed" if all(item["mastering_passed"] for item in items) else "contains_rejections",
        "model": {
            "engine": ENGINE,
            "model_revision": MODEL_REVISION,
            "runtime_revision": RUNTIME_REVISION,
            "model_sha256": MODEL_SHA256,
            "t5_sha256": T5_SHA256,
            "local_hashes_verified": True,
        },
        "generation": {
            "steps": CALIBRATION_STEPS,
            "cfg_scale": CFG_SCALE,
            "sampler_type": SAMPLER_TYPE,
            "batch_size": 1,
            "chunked_decode": True,
            "source_sample_rate_hz": source_sample_rate,
            "delivery_sample_rate_hz": 48_000,
            "delivery_format": "wav_pcm24_stereo",
            "seeds_per_scenario": seeds_per_scenario,
            "scenario_count": len(SCENARIOS),
        },
        "mastering": {
            "policy_version": registry["policy_version"],
            "profile_registry_sha256": sha256_file(PROFILE_REGISTRY_PATH),
            "automatic_approval": False,
        },
        "items": items,
        "answer_key": _file_artifact(stage, answer_path),
        "review_template": _file_artifact(stage, review_path),
        "readme": _file_artifact(stage, readme_path),
    }
    manifest["batch_fingerprint"] = hashlib.sha256(_batch_canonical_json(manifest)).hexdigest()
    _write_json(stage / "manifest.json", manifest)


def _audio_artifact(stage: Path, path: Path) -> dict[str, Any]:
    audio = inspect_pcm24_wav(path)
    relative = path.relative_to(stage).as_posix()
    return {"path": relative, "sha256": audio["sha256"], "bytes": audio["bytes"], "audio": audio}


def _file_artifact(stage: Path, path: Path) -> dict[str, Any]:
    return {"path": path.relative_to(stage).as_posix(), "sha256": sha256_file(path), "bytes": path.stat().st_size}


def _write_json(path: Path, value: Any) -> None:
    path.write_bytes(json.dumps(value, ensure_ascii=False, indent=2, sort_keys=True).encode("utf-8") + b"\n")


def _batch_canonical_json(value: Any) -> bytes:
    """Canonicalize the bounded manifest consistently with JSON.stringify numbers.

    Calibration numbers are finite and deliberately bounded.  Normalizing integral
    floats before sorted compact JSON removes Python's ``1.0`` versus JavaScript's
    ``1`` mismatch without changing request fingerprints used by the worker contract.
    """

    def normalize(item: Any) -> Any:
        if isinstance(item, dict):
            return {key: normalize(nested) for key, nested in item.items()}
        if isinstance(item, list):
            return [normalize(nested) for nested in item]
        if isinstance(item, float) and item.is_integer():
            return int(item)
        return item

    return json.dumps(normalize(value), ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")


def _safe_slug(value: str) -> str:
    lowered = value.lower()
    result = "".join(character if character.isalnum() else "-" for character in lowered)
    return "-".join(part for part in result.split("-") if part)[:80]


def _readme(batch_id: str, item_count: int) -> str:
    return f"""# Timbre 音效母带 50 步盲听校准

- 批次：`{batch_id}`
- 数量：{item_count} 组 A/B
- 推理：Stable Audio 3 Small-SFX，本地离线，50 steps，CFG 1.0，pingpong sampler
- 交付：48 kHz、立体声、PCM24
- 状态：仅等待人工试听；没有自动质量通过。技术拒绝项仍保留用于诊断，但绝不是正式可交付音效。

## 试听顺序

1. 只打开 `blind/`，逐组比较 `A` 与 `B`。
2. 在 `review-template.zh.json` 记录偏好、内容匹配、清晰度、听感舒适度与商业可用性。
3. 全部填写后才查看 `answer-key.json`，确认偏好是 raw 还是 mastered；再结合 `audits/` 查看哪些组被技术门禁拒绝。
4. `raw/`、`mastered/` 和 `audits/` 用于追溯，不要在盲听前比对哈希。

机器频谱门禁只证明文件与安全边界成立，不能证明音效好听，也不能替代人工结论。
"""


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except CalibrationError as error:
        print(f"CALIBRATION_ERROR: {error}", file=sys.stderr)
        raise SystemExit(2) from error
