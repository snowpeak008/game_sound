"""Run a controlled prompt-versus-seed SFX stability pilot.

The first round holds model, sampler, step count, mastering profile, duration and
four seeds constant while varying only the prompt structure. A bounded confirmation
mode tests one winning structure against eight fresh frozen seeds. Both modes publish
mastered listening copies in deterministic blind order, retain raw/audit evidence,
and never convert technical metrics into a subjective pass.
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
from sfx_mastering import PROFILE_REGISTRY_PATH, apply_mastering, canonical_json, load_profile_registry  # noqa: E402

import run_sfx_mastering_calibration as calibration  # noqa: E402


PILOT_VERSION = "timbre-sfx-prompt-stability-pilot-50step-v1"
SHARED_SEEDS = (87201, 87202, 87203, 87204)
CONFIRMATION_SEEDS = (87301, 87302, 87303, 87304, 87305, 87306, 87307, 87308)
DECOMPOSITION_SEEDS = (87401, 87402, 87403, 87404)
PROMPT_TEMPLATE_IDS = ("minimal_objective", "temporal_envelope", "layered_physical")
PILOT_SCENARIO_IDS = (
    "system-ui-enter",
    "fireball-launch",
    "stone-golem-impact",
    "steel-sword-parry",
    "leather-boot-wood-step",
)
GENERALIZATION_SCENARIO_IDS = (
    "wooden-door-close",
    "metal-zipper-pull",
    "cloth-cape-swish",
)
FIREBALL_PRIMITIVE_SCENARIO_IDS = (
    "fireball-ignition-puff",
    "fireball-flame-body",
    "fireball-air-launch",
)


SCENARIOS: dict[str, dict[str, Any]] = {
    "system-ui-enter": {
        "profile": "ui_tonal_soft",
        "duration_seconds": 2.0,
        "negative_prompt": (
            "music, melody, chord, arpeggio, bell, glass, chime, alarm, notification trill, repeated notes, "
            "click noise, hiss, piercing high frequency, shrill resonance, distortion, speech, reverb wash"
        ),
        "prompts": {
            "minimal_objective": (
                "One isolated game system UI enter sound: exactly two soft rounded electronic tones, the second "
                "slightly higher than the first, calm positive confirmation, short and dry, no other sound."
            ),
            "temporal_envelope": (
                "Isolated UI enter event lasting under 0.7 seconds. First: one warm rounded tone with a gentle "
                "attack and 90 ms body. After a 35 ms gap: one equally soft tone pitched a small interval upward. "
                "Both decay quickly into silence; centered, dry, restrained, no additional transient or tail."
            ),
            "layered_physical": (
                "Premium game menu enter confirmation built from two controlled components only: a muted warm "
                "polymer tap supplies a soft tactile onset, followed by two connected low-mid electronic tones "
                "moving upward by a small interval. Smooth sine-like body, dark rounded timbre, compact 180 ms tail, "
                "no bright metal, no glass, no sparkle, no third note."
            ),
        },
    },
    "fireball-launch": {
        "profile": "projectile_whoosh",
        "duration_seconds": 3.0,
        "negative_prompt": (
            "impact, collision, landing, explosion, boom, thud, rock, debris, repeated projectile, music, speech, "
            "long ambience, piercing whistle, distortion"
        ),
        "prompts": {
            "minimal_objective": (
                "One isolated fireball launch with no impact: a brief flame ignition immediately accelerating into "
                "a fast forward fiery air whoosh, clear departure and short fading flight tail."
            ),
            "temporal_envelope": (
                "Isolated fireball firing event lasting about 1.2 seconds. At time zero a compact 80 ms flame "
                "ignition; then a continuous rising air-and-fire acceleration whoosh moves away from the listener; "
                "the final 250 ms is only a receding hot wind tail. No hit, drop, landing or explosion."
            ),
            "layered_physical": (
                "Game fireball launch assembled from three audible layers: a tight dry combustion puff for release, "
                "a broadband turbulent flame body, and a directional air rush that accelerates forward and recedes. "
                "Energy moves away from the camera; low frequencies remain light; absolutely no terminal impact."
            ),
        },
    },
    "stone-golem-impact": {
        "profile": "impact_heavy",
        "duration_seconds": 3.0,
        "negative_prompt": (
            "small pebble, loose gravel pour, single dropped rock, light object, footsteps, repeated hits, music, "
            "speech, metallic clang, piercing high frequency"
        ),
        "prompts": {
            "minimal_objective": (
                "One isolated colossal stone golem fist slam into a massive stone floor, extremely heavy scale, one "
                "deep forceful impact with dense rock body and a short controlled fracture tail."
            ),
            "temporal_envelope": (
                "Isolated giant stone-fist impact. A single sharp contact transient is followed immediately by a "
                "large low-mid stone compression body and short floor resonance; only a few heavy fragments settle "
                "afterward. The event must feel several tons in scale, not like a dropped loose rock."
            ),
            "layered_physical": (
                "Massive game golem attack impact with three layers: one dense granite contact crack, one broad "
                "low-frequency floor shock carrying enormous weight, and a brief cluster of large stone fractures. "
                "Close camera, dry and powerful, one hit only, no small-pebble rattle as the main sound."
            ),
        },
    },
    "steel-sword-parry": {
        "profile": "material_bright",
        "duration_seconds": 2.0,
        "negative_prompt": (
            "thin sheet metal, tin can, aluminum plate, cymbal, glass, bell, long ringing drone, repeated strikes, "
            "music, speech, piercing whistle"
        ),
        "prompts": {
            "minimal_objective": (
                "One isolated heavy forged-steel sword parry: two thick blades collide once with a dense hard clang, "
                "clear weight, strong low-mid metal body and a short controlled steel ring."
            ),
            "temporal_envelope": (
                "Isolated sword parry under 0.8 seconds. One immediate sharp blade contact, followed by a compact "
                "dense forged-steel body and a rapidly damped resonance. The blades sound thick, rigid and heavy, "
                "never like flexible sheet metal."
            ),
            "layered_physical": (
                "Game sword parry made of three components: a precise hardened-steel edge transient, a weighty "
                "low-mid blade collision body, and one short damped metallic resonance. Close dry perspective, one "
                "collision only, thick medieval weapons rather than a thin plate."
            ),
        },
    },
    "leather-boot-wood-step": {
        "profile": "foley_natural",
        "duration_seconds": 2.0,
        "negative_prompt": (
            "second footstep, walking sequence, rhythm, music, speech, stone, metal, wet surface, long room echo, "
            "piercing high frequency, distortion"
        ),
        "prompts": {
            "minimal_objective": (
                "One isolated leather boot step on a dry wooden floor, natural human weight, clear heel-to-toe "
                "contact, subtle leather movement and short wood resonance."
            ),
            "temporal_envelope": (
                "Isolated single boot footstep lasting under 0.6 seconds. A firm heel contact starts the event, the "
                "sole rolls forward across dry wood, then a compact wooden resonance and tiny leather creak decay "
                "into silence. One step only, close dry foley perspective."
            ),
            "layered_physical": (
                "Natural game foley footstep using three restrained layers: a weighted leather heel transient, a "
                "short sole scrape conveying surface contact, and a warm dry floorboard body. Realistic adult weight, "
                "one event only, no exaggerated cinematic impact."
            ),
        },
    },
    "wooden-door-close": {
        "profile": "foley_natural",
        "duration_seconds": 2.5,
        "negative_prompt": (
            "door opening, repeated knocks, repeated closing, footsteps, metal gate, glass break, long echo, "
            "music, speech, piercing high frequency, distortion"
        ),
        "prompts": {
            "minimal_objective": (
                "One isolated solid wooden interior door closing once into its wooden frame, natural hand-driven "
                "weight, clear wood contact and a short dry room tail."
            ),
            "temporal_envelope": (
                "One wooden interior door close: a brief natural swing, one firm wood-on-frame contact, then a "
                "short dry decay into silence. One closure only, close recording, no repeated impact."
            ),
            "layered_physical": (
                "One realistic wooden door closure with restrained swing movement, a dense wooden frame contact, "
                "and a compact dry room tail. Solid household door, one action only, no cinematic slam."
            ),
        },
    },
    "metal-zipper-pull": {
        "profile": "foley_natural",
        "duration_seconds": 2.0,
        "negative_prompt": (
            "second pull, repeated zipper, fabric tearing, velcro, chain, loose coins, footsteps, music, speech, "
            "piercing high frequency, distortion"
        ),
        "prompts": {
            "minimal_objective": (
                "One isolated metal zipper pulled once across dry medium-weight fabric, clear small metal teeth, "
                "steady hand motion and a short natural stop, close dry recording."
            ),
            "temporal_envelope": (
                "One zipper action: a small metal pull starts, travels steadily across dry fabric, then stops once "
                "without reversal. Compact close foley, no second pull and no fabric tear."
            ),
            "layered_physical": (
                "One realistic zipper pull combining restrained metal-teeth texture, subtle dry fabric friction, "
                "and one clean mechanical stop. Single continuous hand motion, close and natural."
            ),
        },
    },
    "cloth-cape-swish": {
        "profile": "foley_natural",
        "duration_seconds": 2.0,
        "negative_prompt": (
            "wind gust, repeated flapping, footsteps, paper, plastic bag, leather, impact, music, speech, long room "
            "echo, piercing high frequency, distortion"
        ),
        "prompts": {
            "minimal_objective": (
                "One isolated medium-weight cloth cape swish from a single quick body turn, clear woven fabric "
                "movement, natural weight and a short soft decay, close dry recording."
            ),
            "temporal_envelope": (
                "One cloth cape movement: a compact fabric onset, one smooth weighted swish through the air, then "
                "a short soft settling tail. Single motion only, close dry foley."
            ),
            "layered_physical": (
                "One realistic cape swish with woven cloth texture, medium fabric weight and a restrained air "
                "movement tail. One body turn only, no repeated flapping and no wind ambience."
            ),
        },
    },
    "fireball-ignition-puff": {
        "profile": "foley_natural",
        "duration_seconds": 2.0,
        "negative_prompt": (
            "air whoosh, projectile, impact, explosion, boom, gunshot, blast wave, sustained fire, bonfire, "
            "repeated ignition, music, speech, long reverb, piercing whistle, distortion"
        ),
        "prompts": {
            "minimal_objective": (
                "One isolated close-recorded ignition of a small handheld propane torch: one compact dry "
                "gas-and-flame puff with a crisp low-mid onset and a very short turbulent flame tail."
            ),
            "temporal_envelope": (
                "One small propane torch ignition. A brief gas release immediately catches as one compact flame "
                "puff, followed by a tiny turbulent burn tail that stops cleanly. Close dry recording, one event."
            ),
            "layered_physical": (
                "One realistic handheld torch ignition made only from a tight gas onset and a compact flame bloom. "
                "Small physical source, close microphone, dry controlled tail, no later launch or collision."
            ),
        },
    },
    "fireball-flame-body": {
        "profile": "foley_natural",
        "duration_seconds": 2.0,
        "negative_prompt": (
            "ignition click, explosion, boom, impact, projectile, air whoosh, wind gust, crackling bonfire, large "
            "fire, repeated bursts, music, speech, long reverb, piercing whistle, distortion"
        ),
        "prompts": {
            "minimal_objective": (
                "One isolated close recording of a small forceful propane torch flame burning steadily for about "
                "three quarters of a second, with dense turbulent gas texture, controlled body and a clean stop."
            ),
            "temporal_envelope": (
                "One short steady torch-flame burn: a soft start enters a dense continuous turbulent flame body, "
                "holds briefly without pulsing, then stops cleanly. Close dry recording, no separate ignition."
            ),
            "layered_physical": (
                "One realistic compact gas-torch flame body, combining a restrained low-mid pressure texture with "
                "fine broadband turbulence. Short steady burn, close microphone, no launch, impact or explosion."
            ),
        },
    },
    "fireball-air-launch": {
        "profile": "projectile_whoosh",
        "duration_seconds": 2.0,
        "negative_prompt": (
            "fire, flame, ignition, impact, explosion, boom, hit, landing, weapon swing, stick swing, repeated "
            "whooshes, music, speech, long ambience, piercing whistle, distortion"
        ),
        "prompts": {
            "minimal_objective": (
                "One isolated fast air displacement from a hand-sized object launching straight away from a close "
                "microphone: one compact forward whoosh with clear acceleration and a short receding tail."
            ),
            "temporal_envelope": (
                "One small object launch through air. A compact pressure onset accelerates forward into one smooth "
                "broadband pass, then recedes quickly into silence. Close origin, no return and no collision."
            ),
            "layered_physical": (
                "One realistic launch-motion air sound with a tight forward pressure onset, controlled broadband "
                "movement and a short receding tail. Hand-sized scale, one direction, no swing arc or impact."
            ),
        },
    },
}


class PilotError(RuntimeError):
    """A fail-closed pilot configuration or runtime failure."""


def validate_plan() -> None:
    if tuple(SCENARIOS) != PILOT_SCENARIO_IDS + GENERALIZATION_SCENARIO_IDS + FIREBALL_PRIMITIVE_SCENARIO_IDS:
        raise PilotError("the frozen pilot, generalization or decomposition scenarios changed")
    if len(set(SHARED_SEEDS)) != 4 or any(not 1 <= seed <= 2_147_483_647 for seed in SHARED_SEEDS):
        raise PilotError("the pilot requires four unique bounded shared seeds")
    if (
        len(set(CONFIRMATION_SEEDS)) != 8
        or set(CONFIRMATION_SEEDS) & set(SHARED_SEEDS)
        or any(not 1 <= seed <= 2_147_483_647 for seed in CONFIRMATION_SEEDS)
    ):
        raise PilotError("confirmation requires eight fresh unique bounded seeds")
    if (
        len(set(DECOMPOSITION_SEEDS)) != 4
        or set(DECOMPOSITION_SEEDS) & (set(SHARED_SEEDS) | set(CONFIRMATION_SEEDS))
        or any(not 1 <= seed <= 2_147_483_647 for seed in DECOMPOSITION_SEEDS)
    ):
        raise PilotError("decomposition requires four fresh unique bounded seeds")
    for scenario_id, scenario in SCENARIOS.items():
        if tuple(scenario["prompts"]) != PROMPT_TEMPLATE_IDS:
            raise PilotError(f"{scenario_id} must contain the frozen prompt-template order")
        if any(not 80 <= len(prompt) <= 1200 for prompt in scenario["prompts"].values()):
            raise PilotError(f"{scenario_id} contains an invalid prompt")


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Run the local 50-step SFX prompt stability pilot")
    parser.add_argument("--model-root", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    scenario_group = parser.add_mutually_exclusive_group(required=True)
    scenario_group.add_argument("--scenario", choices=tuple(SCENARIOS))
    scenario_group.add_argument(
        "--fireball-decomposition-suite",
        action="store_true",
        help="Generate the three frozen physical fireball primitives with four fresh seeds each.",
    )
    parser.add_argument(
        "--confirmation-template",
        choices=PROMPT_TEMPLATE_IDS,
        help="Test one winning template against the eight frozen fresh confirmation seeds.",
    )
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    validate_plan()
    model_root = args.model_root.resolve()
    output = args.output.resolve()
    if not args.output.is_absolute() or not output.parent.is_dir():
        raise PilotError("output must be absolute and its parent must already exist")
    if output.exists():
        raise PilotError(f"output path already exists: {output}")
    calibration._verify_model_root(model_root)
    stage = Path(tempfile.mkdtemp(prefix=f".{output.name}.stage-", dir=output.parent))
    try:
        if args.fireball_decomposition_suite:
            if args.confirmation_template is not None:
                raise PilotError("fireball decomposition uses its frozen minimal-objective template")
            scenario_ids = FIREBALL_PRIMITIVE_SCENARIO_IDS
            template_ids = ("minimal_objective",)
            seeds = DECOMPOSITION_SEEDS
            purpose = "single_acoustic_primitive_decomposition_human_test"
        elif args.confirmation_template is None:
            scenario_ids = (args.scenario,)
            template_ids = PROMPT_TEMPLATE_IDS
            seeds = SHARED_SEEDS
            purpose = "prompt_and_seed_stability_human_test"
        else:
            scenario_ids = (args.scenario,)
            template_ids = (args.confirmation_template,)
            seeds = CONFIRMATION_SEEDS
            purpose = (
                "single_prompt_fresh_seed_generalization_human_test"
                if args.scenario in GENERALIZATION_SCENARIO_IDS
                else "winning_prompt_fresh_seed_confirmation_human_test"
            )
        _run(model_root, stage, output.name, scenario_ids, template_ids, seeds, purpose)
        os.replace(stage, output)
    except Exception:
        shutil.rmtree(stage, ignore_errors=True)
        raise
    print(json.dumps({"status": "complete", "output": str(output)}, ensure_ascii=False))
    return 0


def _run(
    model_root: Path,
    stage: Path,
    batch_suffix: str,
    scenario_ids: tuple[str, ...],
    template_ids: tuple[str, ...],
    seeds: tuple[int, ...],
    purpose: str,
) -> None:
    configure_offline_environment()
    os.environ.setdefault("CUBLAS_WORKSPACE_CONFIG", ":4096:8")
    with contextlib.redirect_stdout(sys.stderr):
        import soundfile as sf
        import torch
        import torchaudio.functional as audio_functional
        from stable_audio_3.loading_utils import load_diffusion_cond
        from stable_audio_3.model import StableAudioModel

    if not torch.cuda.is_available():
        raise PilotError("CUDA is required")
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
        raise PilotError("expected exactly one local prompt conditioner")
    conditioner = prompt_configs[0]["config"]
    conditioner.pop("repo_id", None)
    conditioner.pop("subfolder", None)
    conditioner["model_path"] = str((model_root / "t5gemma-b-b-ul2").resolve())

    print("[pilot] loading model once", flush=True)
    with contextlib.redirect_stdout(sys.stderr):
        model = load_diffusion_cond(
            config,
            str((model_root / "model.safetensors").resolve()),
            device="cuda",
            model_half=True,
        )
        wrapper = StableAudioModel(model, config, "cuda", True)
        torch.cuda.synchronize()
    source_sample_rate = int(wrapper.model.sample_rate)

    for directory in ("raw", "mastered", "audits", "blind"):
        (stage / directory).mkdir()
    cases: list[dict[str, Any]] = []
    for scenario_id in scenario_ids:
        scenario = SCENARIOS[scenario_id]
        for template_id in template_ids:
            prompt = scenario["prompts"][template_id]
            for seed in seeds:
                case_id = f"{scenario_id}-{template_id}-seed-{seed}"
                cases.append(
                    {
                        "case_id": case_id,
                        "scenario_id": scenario_id,
                        "template_id": template_id,
                        "seed": seed,
                        "prompt": prompt,
                    }
                )
    blind_order = sorted(cases, key=lambda item: hashlib.sha256(f"{PILOT_VERSION}:{item['case_id']}".encode()).hexdigest())
    blind_number_by_case = {item["case_id"]: index + 1 for index, item in enumerate(blind_order)}

    items: list[dict[str, Any]] = []
    for index, case in enumerate(cases, start=1):
        scenario = SCENARIOS[case["scenario_id"]]
        print(
            f"[pilot] {index}/{len(cases)} {case['scenario_id']} {case['template_id']} seed {case['seed']}",
            flush=True,
        )
        torch.cuda.empty_cache()
        started = time.perf_counter()
        with torch.inference_mode(), contextlib.redirect_stdout(sys.stderr):
            generated = wrapper.generate(
                prompt=case["prompt"],
                negative_prompt=scenario["negative_prompt"],
                duration=float(scenario["duration_seconds"]),
                seed=case["seed"],
                steps=calibration.CALIBRATION_STEPS,
                cfg_scale=calibration.CFG_SCALE,
                batch_size=1,
                chunked_decode=True,
                sampler_type=calibration.SAMPLER_TYPE,
            )
        torch.cuda.synchronize()
        generation_seconds = time.perf_counter() - started
        waveform = generated[0].detach().to(torch.float32).cpu()
        del generated
        runtime_failure = None
        if waveform.ndim != 2 or waveform.shape[0] not in (1, 2) or waveform.shape[1] < 2:
            runtime_failure = "unexpected_waveform_shape"
        elif not bool(torch.isfinite(waveform).all()):
            runtime_failure = "non_finite_waveform"
        if runtime_failure is not None:
            print(f"[pilot] runtime rejection: {case['case_id']}: {runtime_failure}", flush=True)
            items.append(
                {
                    **case,
                    "negative_prompt": scenario["negative_prompt"],
                    "duration_seconds": float(scenario["duration_seconds"]),
                    "profile": scenario["profile"],
                    "generation_seconds": round(generation_seconds, 3),
                    "state": "runtime_rejected",
                    "technical_passed": False,
                    "technical_failure_reasons": [runtime_failure],
                    "blind_number": blind_number_by_case[case["case_id"]],
                }
            )
            del waveform
            continue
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
            print(f"[pilot] technical rejection: {case['case_id']}: {', '.join(mastered.failure_reasons)}", flush=True)

        raw_path = stage / "raw" / f"{case['case_id']}.raw.wav"
        mastered_path = stage / "mastered" / f"{case['case_id']}.mastered.wav"
        sf.write(raw_path, waveform.T.numpy(), 48_000, format="WAV", subtype="PCM_24")
        sf.write(mastered_path, mastered.waveform.T.cpu().numpy(), 48_000, format="WAV", subtype="PCM_24")
        raw_artifact = calibration._audio_artifact(stage, raw_path)
        mastered_artifact = calibration._audio_artifact(stage, mastered_path)
        request = {
            "scenario_id": case["scenario_id"],
            "template_id": case["template_id"],
            "prompt": case["prompt"],
            "negative_prompt": scenario["negative_prompt"],
            "duration_seconds": float(scenario["duration_seconds"]),
            "seed": case["seed"],
            "steps": calibration.CALIBRATION_STEPS,
            "cfg_scale": calibration.CFG_SCALE,
            "sampler_type": calibration.SAMPLER_TYPE,
            "mastering_profile": scenario["profile"],
        }
        audit = {
            "schema_version": "1.0.0",
            "audit_type": "calibration_only",
            "policy_version": mastered.policy_version,
            "profile": mastered.profile_id,
            "profile_fingerprint": mastered.profile_fingerprint,
            "engine": calibration.ENGINE,
            "runtime_revision": calibration.RUNTIME_REVISION,
            "model_revision": calibration.MODEL_REVISION,
            "request_fingerprint": hashlib.sha256(canonical_json(request)).hexdigest(),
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
        audit_path = stage / "audits" / f"{case['case_id']}.mastering.json"
        calibration._write_json(audit_path, audit)
        blind_number = blind_number_by_case[case["case_id"]]
        blind_path = stage / "blind" / f"{blind_number:02d}.wav"
        shutil.copyfile(mastered_path, blind_path)
        items.append(
            {
                **case,
                "negative_prompt": scenario["negative_prompt"],
                "duration_seconds": float(scenario["duration_seconds"]),
                "profile": scenario["profile"],
                "generation_seconds": round(generation_seconds, 3),
                "state": "generated",
                "technical_passed": mastered.passed,
                "technical_failure_reasons": list(mastered.failure_reasons),
                "raw": raw_artifact,
                "mastered": mastered_artifact,
                "audit": calibration._file_artifact(stage, audit_path),
                "blind": calibration._audio_artifact(stage, blind_path),
                "blind_number": blind_number,
            }
        )

    batch_id = f"sfx-prompt-stability-{calibration._safe_slug(batch_suffix)}"
    answer_path = stage / "answer-key.json"
    calibration._write_json(
        answer_path,
        {
            "schema_version": "1.0.0",
            "batch_id": batch_id,
            "entries": [
                {
                    "blind_number": item["blind_number"],
                    "case_id": item["case_id"],
                    "template_id": item["template_id"],
                    "seed": item["seed"],
                    "state": item["state"],
                    "technical_passed": item["technical_passed"],
                    "technical_failure_reasons": item["technical_failure_reasons"],
                }
                for item in sorted(items, key=lambda value: value["blind_number"])
            ],
        },
    )
    review_path = stage / "review-template.zh.json"
    calibration._write_json(
        review_path,
        {
            "schema_version": "1.0.0",
            "batch_id": batch_id,
            "quality_gate": "human_only",
            "instructions_zh": "只试听 blind 目录，不查看 answer-key；逐条判断内容匹配、听感安全与商业可用性。",
            "unavailable_blind_numbers": [
                item["blind_number"] for item in sorted(items, key=lambda value: value["blind_number"])
                if item["state"] != "generated"
            ],
            "items": [
                {
                    "blind_number": item["blind_number"],
                    "content_matches_requested_event": None,
                    "has_unwanted_noise_or_piercing_sound": None,
                    "listening_comfort_score_1_to_5": None,
                    "commercial_readiness": None,
                    "notes": None,
                }
                for item in sorted(items, key=lambda value: value["blind_number"])
                if item["state"] == "generated"
            ],
        },
    )
    readme_path = stage / "README.md"
    readme_path.write_text(
        "# SFX prompt stability pilot\n\n"
        f"- Scenario(s): {', '.join(f'`{value}`' for value in scenario_ids)}\n"
        f"- {len(scenario_ids)} scenario(s) x {len(template_ids)} prompt structure(s) x "
        f"{len(seeds)} frozen seed(s) = {len(cases)} blind samples\n"
        "- 50 steps, CFG 1.0, pingpong sampler, local/offline\n"
        "- Listen to every WAV present in `blind/`; a missing number is a deterministic runtime rejection, not a silent placeholder.\n"
        "- A technical rejection remains diagnostic only and is never a production approval.\n",
        encoding="utf-8",
        newline="\n",
    )
    registry = load_profile_registry()
    manifest = {
        "schema_version": "1.0.0",
        "pilot_version": PILOT_VERSION,
        "batch_id": batch_id,
        "created_at_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "purpose": purpose,
        "quality_status": "awaiting_human_review",
        "technical_status": "all_passed" if all(item["technical_passed"] for item in items) else "contains_rejections",
        "scenario_id": scenario_ids[0] if len(scenario_ids) == 1 else "fireball-primitive-decomposition",
        "scenario_ids": list(scenario_ids),
        "prompt_template_ids": list(template_ids),
        "shared_seeds": list(seeds),
        "generation": {
            "steps": calibration.CALIBRATION_STEPS,
            "cfg_scale": calibration.CFG_SCALE,
            "sampler_type": calibration.SAMPLER_TYPE,
            "source_sample_rate_hz": source_sample_rate,
            "delivery_sample_rate_hz": 48_000,
        },
        "model": {
            "engine": calibration.ENGINE,
            "model_revision": calibration.MODEL_REVISION,
            "runtime_revision": calibration.RUNTIME_REVISION,
            "model_sha256": calibration.MODEL_SHA256,
            "t5_sha256": calibration.T5_SHA256,
            "local_hashes_verified": True,
        },
        "mastering": {
            "policy_version": registry["policy_version"],
            "profile_registry_sha256": sha256_file(PROFILE_REGISTRY_PATH),
            "automatic_approval": False,
        },
        "items": items,
        "answer_key": calibration._file_artifact(stage, answer_path),
        "review_template": calibration._file_artifact(stage, review_path),
        "readme": calibration._file_artifact(stage, readme_path),
    }
    manifest["batch_fingerprint"] = hashlib.sha256(calibration._batch_canonical_json(manifest)).hexdigest()
    calibration._write_json(stage / "manifest.json", manifest)


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except PilotError as error:
        print(f"PILOT_ERROR: {error}", file=sys.stderr)
        raise SystemExit(2) from error
