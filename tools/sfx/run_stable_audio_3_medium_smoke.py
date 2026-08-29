"""Run one bounded direct Medium diagnostic before ModelPack qualification."""

from __future__ import annotations

import argparse
import importlib.util
import json
from pathlib import Path
import sys
from typing import Any


SCENARIOS: dict[str, dict[str, Any]] = {
    "official_sfx_closed_hihat": {
        "prompt": (
            "TrackType: SFX, A classic, natural recording of 14-inch hi-hats played tightly "
            "closed. Zero ring and a very fast decay."
        ),
        "negative_prompt": "",
        "duration_seconds": 1.0,
        "mastering_profile": "general_transparent",
    },
    "ceramic_ui_exit_natural": {
        "prompt": (
            "A short UI sound for closing the current screen. It begins with a crisp, gentle "
            "porcelain tap, followed by a brief, smooth descending tail that quickly fades and "
            "ends cleanly. Refined, dry, and restrained, with no chime, melody, second hit, or "
            "long reverb. About 0.4 seconds."
        ),
        "negative_prompt": "",
        "duration_seconds": 0.4,
        "mastering_profile": "general_transparent",
    },
    "ceramic_ui_exit_slide": {
        "prompt": (
            "TrackType: SFX, one light glazed-porcelain click starts a short ceramic sliding "
            "retreat. The sound moves away, becomes quieter and darker, and ends in a soft "
            "damped stop. One continuous UI exit gesture, no second hit, no melody. Length: 1 "
            "second."
        ),
        "negative_prompt": "",
        "duration_seconds": 1.0,
        "mastering_profile": "general_transparent",
    },
    "ceramic_ui_exit_withdraw": {
        "prompt": (
            "TrackType: SFX, one small glazed porcelain tile is tapped once close to the "
            "microphone, then immediately pulled away while its ring audibly recedes and is softly "
            "damped to silence. One continuous action, no second hit. Length: 1 second."
        ),
        "negative_prompt": "",
        "duration_seconds": 1.0,
        "mastering_profile": "general_transparent",
    },
    "ceramic_ui_exit_ring": {
        "prompt": (
            "TrackType: SFX, one clear glazed porcelain tile tap for dismissing a UI panel, with "
            "a short audible ceramic ring. Length: 1 second."
        ),
        "negative_prompt": "",
        "duration_seconds": 1.0,
        "mastering_profile": "general_transparent",
    },
    "ceramic_ui_exit_simple": {
        "prompt": (
            "TrackType: SFX, one clear dry porcelain tap for closing a UI screen. "
            "Short decay. Length: 1 second."
        ),
        "negative_prompt": "",
        "duration_seconds": 1.0,
        "mastering_profile": "general_transparent",
    },
    "ceramic_ui_exit": {
        "prompt": (
            "Create a single polished one-shot UI sound for dismissing the current screen and "
            "returning to the previous interface layer. Duration 0.25–0.40 seconds.\n\n"
            "Source: a small, dense glazed porcelain tile, recorded close-up. Action: one "
            "restrained edge tap with a felt-tipped striker, immediately followed by rapid damping "
            "of the same porcelain body. The energy should recede and stop cleanly, expressing "
            "closure and withdrawal.\n\n"
            "Use a rounded but clearly ceramic transient, a short non-musical porcelain resonance, "
            "low prominence, refined detail, and a calm final character. It must remain comfortable "
            "during repeated UI use. Centered mono image in a stereo file, dry and intimate, with no "
            "audible room tail."
        ),
        "negative_prompt": (
            "No bell, chime, notification, success confirmation, error alert, coin sound, glass "
            "breaking, cup or tableware sound, musical interval, melody, double hit, button click, "
            "whoosh, sparkle, bass thump, background ambience, speech, music, reverb, long ringing "
            "tail, or piercing 3–8 kHz resonance."
        ),
        "duration_seconds": 0.4,
        "mastering_profile": "general_transparent",
    },
    "official_sfx": {
        "prompt": (
            'TrackType: SFX, A blunt, powerful "thud" made by slamming a wooden desk drawer '
            "shut. It has a pronounced low-mid body, making it feel heavy, and is given a "
            "touch of analog distortion for aggressive character."
        ),
        "negative_prompt": "",
        "duration_seconds": 2.0,
        "mastering_profile": "foley_natural",
    },
    "wooden_drawer_slide": {
        "prompt": (
            "TrackType: SFX, close-miked natural Foley of one wooden desk drawer being pushed "
            "closed. The sound begins with a clearly audible continuous dry wood-on-wood sliding "
            "scrape and rail friction lasting about one and a half seconds, then ends with exactly "
            "one solid blunt wooden closing thud. Detailed grainy friction texture, realistic "
            "medium-weight drawer, recorded in a quiet dead room, no music."
        ),
        "negative_prompt": "",
        "duration_seconds": 3.0,
        "mastering_profile": "foley_natural",
    },
    "skill": {
        "prompt": (
            "A single isolated science-fiction energy skill activation, sharp electrical onset, "
            "dense rising plasma body, decisive clean energy discharge, short controlled tail, "
            "close dry game sound effect, no music and no voice."
        ),
        "negative_prompt": "music, melody, speech, voice, ambience bed, repeated sequence",
        "duration_seconds": 3.0,
        "mastering_profile": "magic_energy",
    },
    "snow_footstep": {
        "prompt": (
            "TrackType: SFX, close-miked natural Foley of exactly one heavy insulated winter boot "
            "stepping down into deep, cold, dry powder snow. A crisp granular surface crunch leads "
            "into dense snow compression and a soft packed-snow thump, followed by a tiny loose "
            "powder scatter and a short natural decay. Clean outdoor recording with no background."
        ),
        "negative_prompt": "",
        "duration_seconds": 2.0,
        "mastering_profile": "foley_natural",
    },
    "snow_footstep_planted": {
        "prompt": (
            "TrackType: SFX, stationary close-miked natural Foley of one human winter boot sole "
            "pressing straight downward into deep cold dry powder snow and remaining planted there. "
            "One downward weight-bearing action only: the snow crust breaks with a crisp granular "
            "crunch, deeper snow compresses densely under the sole, and the body weight settles with "
            "a soft packed-snow thump. The recording ends while the boot remains still in the snow, "
            "with a short natural decay and no background."
        ),
        "negative_prompt": "",
        "duration_seconds": 1.5,
        "mastering_profile": "foley_natural",
    },
    "ice_shield": {
        "prompt": (
            "TrackType: SFX, a single fantasy ice shield spell activating. It begins with a focused "
            "cold magical inhale and fine crystalline particles gathering for one second, rises into "
            "a bright frozen shimmer, then locks into place with one solid glassy ice formation "
            "impact and a short sparkling frost tail. Isolated cinematic game sound effect, detailed "
            "crystal texture, close and clean, no music."
        ),
        "negative_prompt": "",
        "duration_seconds": 4.0,
        "mastering_profile": "general_transparent",
    },
    "ice_shield_stationary": {
        "prompt": (
            "TrackType: SFX, a stationary fantasy ice barrier materializes at one fixed position "
            "directly in front of the listener and remains active. Fine frost crystals gather in "
            "place, a cold shimmering texture rises for one second, then one broad solid sheet of "
            "ice locks into place with a single dense glassy formation impact. A quiet frozen "
            "resonance and sparse crystal sparkle remain audible through the end. Fixed close "
            "perspective, stable center position, cinematic game sound effect, no music."
        ),
        "negative_prompt": "",
        "duration_seconds": 4.5,
        "mastering_profile": "general_transparent",
    },
    "skill_fireball_release": {
        "prompt": (
            "TrackType: SFX, a single fantasy fireball spell launched from the caster. A compact "
            "fiery ignition snaps into a dense pressurized flame burst, followed immediately by one "
            "fast projectile release with a hot rushing whoosh, bright ember scatter, and a short "
            "smoky flame tail fading away. Powerful close cinematic game sound effect with clear "
            "attack and release, one cast only, no music."
        ),
        "negative_prompt": "",
        "duration_seconds": 3.0,
        "mastering_profile": "general_transparent",
    },
    "skill_emp_release": {
        "prompt": (
            "TrackType: SFX, a single science-fiction electromagnetic stun pulse discharged from a "
            "compact device. A tight electronic charge rises quickly, snaps into one broad powerful "
            "electrical pulse with a clean low-frequency pressure hit and crisp high-voltage crack, "
            "then ends in a short decaying digital shimmer. Precise isolated game ability sound, "
            "one discharge only, no alarm and no music."
        ),
        "negative_prompt": "",
        "duration_seconds": 3.0,
        "mastering_profile": "general_transparent",
    },
    "skill_ice_burst": {
        "prompt": (
            "TrackType: SFX, a single fantasy ice burst ability released at close range. Fine frost "
            "crystals gather with a brief cold inhale, then explode once into a sharp layered burst "
            "of cracking ice, glassy shards, and frozen powder, followed by a short sparkling crystal "
            "decay. Clear detailed cinematic game sound effect, one explosive release only, no music."
        ),
        "negative_prompt": "",
        "duration_seconds": 3.0,
        "mastering_profile": "general_transparent",
    },
    "skill_void_slash": {
        "prompt": (
            "TrackType: SFX, a single dark void slash ability cutting through space. It begins with "
            "a brief deep gravitational pull, releases as one fast heavy spatial tear with a sharp "
            "cutting transient and dense sub-bass impact, then collapses into a short reversed airy "
            "vacuum tail. Focused ominous cinematic game sound effect, one slash only, no music."
        ),
        "negative_prompt": "",
        "duration_seconds": 3.0,
        "mastering_profile": "general_transparent",
    },
    "skill_air_blade_collapse": {
        "prompt": (
            "TrackType: SFX, a single heavy steel sword makes one complete fast swing through open "
            "air, recorded close beside the moving blade. The sound begins quietly as the blade "
            "accelerates, grows into one broad heavy air swish, reaches one crisp cutting edge as the "
            "blade passes the microphone, and falls away into a short low airy decay caused by that "
            "same swing. The sword continues through empty air without striking an object. One sword, "
            "one continuous swing, one fixed close microphone, natural physical motion and clear detail."
        ),
        "negative_prompt": "",
        "duration_seconds": 2.5,
        "mastering_profile": "general_transparent",
    },
    "sword_strike_wood": {
        "prompt": (
            "TrackType: SFX, close-miked heavy steel sword chopping once into a thick dry wooden log, "
            "a broad low-pitched blade sweep lasting one second that ends in one heavy wood-splitting "
            "chop with short steel resonance, realistic dry Foley. Length: 3 seconds"
        ),
        "negative_prompt": "",
        "duration_seconds": 3.0,
        "mastering_profile": "foley_natural",
    },
    "flame_burst_forward": {
        "prompt": (
            "TrackType: SFX, one compact mass of burning gas ignites once in open air and immediately "
            "rushes forward past a fixed close microphone. The same flame begins with one dry ignition "
            "snap, expands into a dense forceful fire roar, moves forward as one short hot rushing "
            "burst, and dies into a few soft ember crackles. One continuous flame event with a clear "
            "beginning, motion, and ending."
        ),
        "negative_prompt": "",
        "duration_seconds": 3.0,
        "mastering_profile": "general_transparent",
    },
    "ice_block_fracture": {
        "prompt": (
            "TrackType: SFX, one thick solid block of clear ice suddenly fractures from its center in "
            "a cold quiet room. A brief deep stress creak grows into one decisive central crack, the "
            "same block splits apart into several heavy ice pieces with crisp crystalline detail, and "
            "the pieces settle with a short dull frozen clatter. One continuous physical fracture, "
            "fixed close microphone, natural ice rather than thin glass."
        ),
        "negative_prompt": "",
        "duration_seconds": 3.0,
        "mastering_profile": "foley_natural",
    },
    "steel_plate_footstep": {
        "prompt": (
            "TrackType: SFX, close-miked natural Foley of exactly one heavy work boot stepping straight "
            "down onto one thick steel floor plate and remaining planted. The rubber heel makes one "
            "firm contact, body weight rolls once onto the sole, and the same plate answers with one "
            "short low metallic ring that decays naturally. One human step only in a quiet industrial "
            "space, fixed microphone beside the plate."
        ),
        "negative_prompt": "",
        "duration_seconds": 2.5,
        "mastering_profile": "foley_natural",
    },
    "rain_on_leaves": {
        "prompt": (
            "TrackType: SFX, a steady natural rain shower falling continuously onto broad green leaves "
            "in a quiet forest. Many small raindrops make a dense soft patter across the leaf surfaces, "
            "with occasional larger drops rolling off and landing below. Fixed close field recording, "
            "stable medium intensity from beginning to end, one continuous rain scene."
        ),
        "negative_prompt": "",
        "duration_seconds": 8.0,
        "mastering_profile": "ambience_natural",
    },
    "fire": {
        "prompt": (
            "TrackType: SFX, a clean close field recording of a steady outdoor campfire. Continuous "
            "soft flame movement and warm low fire roar form the bed, with detailed dry wood crackles "
            "and occasional small ember pops at irregular intervals. Natural intimate perspective, "
            "stable intensity, only fire and faint outdoor air, no dramatic flare-up."
        ),
        "negative_prompt": "",
        "duration_seconds": 8.0,
        "mastering_profile": "ambience_natural",
    },
}


def parse_args() -> argparse.Namespace:
    root = Path(__file__).resolve().parents[2]
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scenario", choices=sorted(SCENARIOS))
    parser.add_argument("--seed", type=int, default=2_026_081_601)
    parser.add_argument("--steps", type=int, default=8, choices=range(1, 101))
    parser.add_argument("--cfg", type=float, default=1.0)
    parser.add_argument(
        "--model-root",
        type=Path,
        default=root / "offline-cache" / "staging" / "stable-audio-3-medium",
    )
    parser.add_argument(
        "--output-root",
        type=Path,
        default=root / "outputs" / "sfx-batch19" / "stable-audio-3-medium-smoke-v1",
    )
    return parser.parse_args()


def load_worker(root: Path):
    worker_path = root / "workers" / "sfx" / "worker.py"
    spec = importlib.util.spec_from_file_location("timbre_sa3_medium_worker", worker_path)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot load the Timbre Stable Audio worker")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def main() -> int:
    args = parse_args()
    if not (1 <= args.seed <= 2_147_483_647):
        raise ValueError("seed must remain within the Stable Audio worker contract")
    if not (0.0 <= args.cfg <= 30.0):
        raise ValueError("cfg must remain in 0..30")
    root = Path(__file__).resolve().parents[2]
    shared = root / "workers" / "shared"
    sys.path.insert(0, str(shared))
    worker = load_worker(root)
    model_root = args.model_root.resolve()
    identity = worker._load_model_identity(model_root, "medium")
    scenario = SCENARIOS[args.scenario]
    output_root = args.output_root.resolve()
    output_root.mkdir(parents=True, exist_ok=True)
    output_path = output_root / f"{args.scenario}-seed-{args.seed}.wav"
    parameters = {
        **scenario,
        "seed": args.seed,
        "steps": args.steps,
        "cfg_scale": args.cfg,
    }
    request = {
        "schema_version": "1.0.0",
        "purpose": "diagnostic_smoke_only_not_qualification",
        "scenario": args.scenario,
        "model_identity": identity,
        "parameters": parameters,
        "network": "disabled_during_inference",
        "qualification_granted": False,
    }
    request_path = output_root / f"{args.scenario}-seed-{args.seed}.request.json"
    request_path.write_text(
        json.dumps(request, ensure_ascii=False, indent=2, sort_keys=True) + "\n",
        encoding="utf-8",
    )
    result = worker.run_job(
        f"medium-smoke-{args.scenario}-{args.seed}",
        output_path,
        {"model_root": model_root, "verify_model_hashes": True},
        parameters,
        identity,
    )
    result["purpose"] = "diagnostic_smoke_only_not_qualification"
    result["qualification_granted"] = False
    result_path = output_root / f"{args.scenario}-seed-{args.seed}.result.json"
    result_path.write_text(
        json.dumps(result, ensure_ascii=False, indent=2, sort_keys=True) + "\n",
        encoding="utf-8",
    )
    print(f"MEDIUM_SMOKE_OK wav={output_path} result={result_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
