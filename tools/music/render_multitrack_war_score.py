"""Render a deterministic multitrack war score without external samples."""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import wave
from dataclasses import dataclass
from pathlib import Path
from typing import Callable

import numpy as np


SAMPLE_RATE = 48_000
CHANNELS = 2
TASK_ID = "PX-082"
TITLE = "灰烬上的旌旗 - 多轨编曲版"


@dataclass(frozen=True)
class Section:
    section_id: str
    start: float
    end: float
    intent: str


SECTIONS = [
    Section("distant_tension", 0.0, 45.0, "low distant battlefield pressure"),
    Section("first_build", 45.0, 105.0, "first tension build"),
    Section("release_not_silence", 105.0, 135.0, "release with active quiet bed"),
    Section("second_build", 135.0, 225.0, "larger layered tension build"),
    Section("tragic_climax", 225.0, 270.0, "tense climax turning sorrowful"),
    Section("exhausted_ending", 270.0, 300.0, "tense sorrowful fade"),
]


TRACKS = [
    "low_drone",
    "low_strings_ostinato",
    "military_snare",
    "war_drums_timpani",
    "brass_swells",
    "cello_sorrow",
    "piano_bell",
    "metal_impacts",
]


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--output",
        type=Path,
        default=Path(".project-evidence/tests/PX-082-multitrack-war-score"),
    )
    parser.add_argument("--duration", type=float, default=300.0)
    parser.add_argument("--bpm", type=float, default=96.0)
    parser.add_argument("--seed", type=int, default=2026071983)
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    output = args.output.resolve()
    stems_dir = output / "stems"
    stems_dir.mkdir(parents=True, exist_ok=True)

    frames = int(round(args.duration * SAMPLE_RATE))
    mix = np.zeros((frames, CHANNELS), dtype=np.float32)
    stem_reports = []
    for track_id in TRACKS:
        audio = render_track(track_id, frames=frames, duration=args.duration, bpm=args.bpm, seed=args.seed)
        stem_path = stems_dir / f"{track_id}.wav"
        write_wav_pcm24(stem_path, normalize_peak(audio, -7.0))
        mix += audio
        stem_reports.append(
            {
                "track_id": track_id,
                "path": project_path(stem_path),
                "sha256": sha256_file(stem_path),
                "bytes": stem_path.stat().st_size,
                "stats": audio_stats(audio),
            }
        )

    mix = soft_limiter(mix * 0.86)
    mix = normalize_peak(mix, -3.0)
    mix_path = output / "multitrack-war-score-final.wav"
    write_wav_pcm24(mix_path, mix)

    analysis = structural_analysis(mix, args.duration)
    qa_path = output / "composition-qa.json"
    qa_path.write_text(json.dumps(analysis, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")

    manifest = {
        "schema_version": 1,
        "task": TASK_ID,
        "id": "multitrack-war-score-300s",
        "title": TITLE,
        "status": "generated_multitrack_arrangement_for_human_listening",
        "request": {
            "duration_seconds": args.duration,
            "bpm": args.bpm,
            "keyscale": "D minor",
            "timesignature": "4",
            "instrumental": True,
            "caption": (
                "Deterministic multitrack instrumental war score: distant tension, first build, "
                "quiet release without silence, second build, tragic tense climax, exhausted sorrowful ending."
            ),
            "lyrics": "[Instrumental]",
        },
        "composition": {
            "sections": [section.__dict__ for section in SECTIONS],
            "tracks": [
                {
                    "track_id": "low_drone",
                    "role": "continuous pressure bed and anti-silence anchor",
                    "loop_seconds": 30.0,
                },
                {
                    "track_id": "low_strings_ostinato",
                    "role": "repeating two-bar tension motor",
                    "loop_seconds": 5.0,
                },
                {
                    "track_id": "military_snare",
                    "role": "threat rhythm and build density",
                    "loop_seconds": 2.5,
                },
                {
                    "track_id": "war_drums_timpani",
                    "role": "large battlefield pulses and section impacts",
                    "loop_seconds": 5.0,
                },
                {
                    "track_id": "brass_swells",
                    "role": "scale, dread and wounded heroic harmony",
                    "loop_seconds": 20.0,
                },
                {
                    "track_id": "cello_sorrow",
                    "role": "falling minor melody for release and final tragedy",
                    "loop_seconds": 30.0,
                },
                {
                    "track_id": "piano_bell",
                    "role": "fragile release and ending color",
                    "loop_seconds": 15.0,
                },
                {
                    "track_id": "metal_impacts",
                    "role": "transition markers and distant battle hits",
                    "loop_seconds": None,
                },
            ],
        },
        "selected_seed": args.seed,
        "selected_audio": {
            "path": project_path(mix_path),
            "bytes": mix_path.stat().st_size,
            "sha256": sha256_file(mix_path),
        },
        "selected_score": analysis["summary"]["arrangement_score"],
        "candidates": [
            {
                "seed": args.seed,
                "qa": {
                    "schema_version": 1,
                    "source": {
                        "path": project_path(mix_path),
                        "codec_name": "pcm_s24le",
                        "sample_rate_hz": SAMPLE_RATE,
                        "channels": CHANNELS,
                        "duration_seconds": args.duration,
                        "peak_dbfs": audio_stats(mix)["peak_dbfs"],
                        "rms_dbfs": audio_stats(mix)["rms_dbfs"],
                        "bytes": mix_path.stat().st_size,
                    },
                    "assertions": {
                        "source_is_48khz": True,
                        "source_duration_at_least_60s": args.duration >= 60,
                        "source_peak_below_full_scale": audio_stats(mix)["peak_dbfs"] < -0.2,
                        "no_long_near_silence_gap": analysis["summary"]["max_near_silence_gap_seconds"] <= 1.0,
                    },
                },
                "composition_qa": analysis,
            }
        ],
        "outputs": {
            "full_mix": project_path(mix_path),
            "composition_qa": project_path(qa_path),
            "stems": stem_reports,
        },
        "boundaries": {
            "source_stage_local_generation": True,
            "external_samples_used": False,
            "network_required": False,
            "model_required": False,
            "final_quality_claim": False,
            "legal_clearance_claim": False,
            "human_listening_required": True,
        },
    }
    manifest_path = output / "manifest.json"
    manifest_path.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"status": manifest["status"], "selected_audio": manifest["selected_audio"], "qa": analysis["summary"]}, ensure_ascii=False, indent=2))
    return 0


def render_track(track_id: str, *, frames: int, duration: float, bpm: float, seed: int) -> np.ndarray:
    audio = np.zeros((frames, CHANNELS), dtype=np.float32)
    rng = np.random.default_rng(seed + stable_int(track_id))
    if track_id == "low_drone":
        render_low_drone(audio, duration=duration, rng=rng)
    elif track_id == "low_strings_ostinato":
        render_low_strings_ostinato(audio, duration=duration, bpm=bpm)
    elif track_id == "military_snare":
        render_military_snare(audio, duration=duration, bpm=bpm, rng=rng)
    elif track_id == "war_drums_timpani":
        render_war_drums(audio, duration=duration, bpm=bpm, rng=rng)
    elif track_id == "brass_swells":
        render_brass_swells(audio, duration=duration, bpm=bpm)
    elif track_id == "cello_sorrow":
        render_cello_sorrow(audio, duration=duration, bpm=bpm)
    elif track_id == "piano_bell":
        render_piano_bell(audio, duration=duration, bpm=bpm)
    elif track_id == "metal_impacts":
        render_metal_impacts(audio, rng=rng)
    else:
        raise ValueError(f"unknown track: {track_id}")
    return audio


def render_low_drone(audio: np.ndarray, *, duration: float, rng: np.random.Generator) -> None:
    times = frame_times(len(audio))
    env = automation(
        times,
        [
            (0, 0.30),
            (45, 0.42),
            (105, 0.28),
            (135, 0.44),
            (225, 0.52),
            (270, 0.38),
            (300, 0.18),
        ],
    )
    tremolo = 0.88 + 0.12 * np.sin(2 * np.pi * 0.08 * times)
    rumble = lowpass_noise(rng.normal(0, 1, len(audio)).astype(np.float32), 0.002)
    left = (
        0.050 * np.sin(2 * np.pi * 36.71 * times)
        + 0.036 * np.sin(2 * np.pi * 55.00 * times + 0.4)
        + 0.018 * np.sin(2 * np.pi * 73.42 * times + 1.2)
        + 0.010 * rumble
    )
    right = (
        0.048 * np.sin(2 * np.pi * 36.71 * times + 0.12)
        + 0.034 * np.sin(2 * np.pi * 55.00 * times + 0.6)
        + 0.019 * np.sin(2 * np.pi * 73.42 * times + 1.0)
        + 0.010 * np.roll(rumble, 367)
    )
    audio[:, 0] += (left * env * tremolo).astype(np.float32)
    audio[:, 1] += (right * env * tremolo).astype(np.float32)


def render_low_strings_ostinato(audio: np.ndarray, *, duration: float, bpm: float) -> None:
    beat = 60.0 / bpm
    step = beat / 2.0
    pattern = [
        (0, "D2", 0.95),
        (1, "D2", 0.60),
        (2, "F2", 0.75),
        (3, "D2", 0.58),
        (4, "A1", 0.82),
        (5, "D2", 0.62),
        (6, "C2", 0.70),
        (7, "A1", 0.58),
        (8, "D2", 0.85),
        (9, "F2", 0.62),
        (10, "E2", 0.70),
        (11, "D2", 0.62),
        (12, "Bb1", 0.76),
        (13, "C2", 0.60),
        (14, "A1", 0.72),
        (15, "D2", 0.56),
    ]
    total_steps = int(math.ceil(duration / step))
    for index in range(total_steps):
        t = index * step
        amp = track_gain("low_strings_ostinato", t) * pattern[index % len(pattern)][2]
        if amp <= 0.002:
            continue
        _, note, _ = pattern[index % len(pattern)]
        add_note(
            audio,
            t,
            step * 0.86,
            note_hz(note),
            0.090 * amp,
            pan=-0.18 if index % 2 == 0 else 0.16,
            tone=string_ostinato_wave,
            attack=0.025,
            release=0.18,
        )


def render_military_snare(audio: np.ndarray, *, duration: float, bpm: float, rng: np.random.Generator) -> None:
    beat = 60.0 / bpm
    step = beat / 4.0
    total_steps = int(math.ceil(duration / step))
    for index in range(total_steps):
        t = index * step
        gain = track_gain("military_snare", t)
        if gain <= 0.002:
            continue
        is_main = index % 8 in {0, 4}
        is_roll = section_id_at(t) in {"first_build", "second_build", "tragic_climax"} and index % 2 == 0
        if is_main or is_roll:
            add_snare(audio, t, 0.16 if is_main else 0.11, 0.038 * gain * (1.4 if is_main else 0.75), rng, pan=0.10 if index % 4 == 0 else -0.10)
        if section_id_at(t) == "tragic_climax" and index % 16 in {14, 15}:
            add_snare(audio, t, 0.10, 0.020 * gain, rng, pan=0.0)


def render_war_drums(audio: np.ndarray, *, duration: float, bpm: float, rng: np.random.Generator) -> None:
    beat = 60.0 / bpm
    total_beats = int(math.ceil(duration / beat))
    for beat_index in range(total_beats):
        t = beat_index * beat
        gain = track_gain("war_drums_timpani", t)
        if gain <= 0.002:
            continue
        if beat_index % 4 in {0, 2}:
            add_war_drum(audio, t, 0.62, 0.16 * gain, root_hz=55.0 if beat_index % 8 == 0 else 73.42, rng=rng)
        if section_id_at(t) in {"second_build", "tragic_climax"} and beat_index % 4 == 3:
            add_war_drum(audio, t + beat * 0.52, 0.42, 0.075 * gain, root_hz=49.0, rng=rng)


def render_brass_swells(audio: np.ndarray, *, duration: float, bpm: float) -> None:
    del bpm
    events = [
        (28, 17, ["D3", "A3"], 0.20),
        (45, 28, ["D3", "F3", "A3"], 0.34),
        (74, 24, ["Bb2", "F3", "D4"], 0.32),
        (94, 12, ["A2", "E3", "C4"], 0.26),
        (138, 28, ["D3", "A3", "D4"], 0.34),
        (168, 30, ["F3", "C4", "A4"], 0.36),
        (198, 28, ["A2", "E3", "C4"], 0.38),
        (226, 34, ["D3", "F3", "A3", "D4"], 0.42),
        (252, 18, ["Bb2", "F3", "D4"], 0.34),
        (274, 19, ["D3", "A3"], 0.18),
    ]
    for start, length, notes, amp in events:
        for note_index, note in enumerate(notes):
            add_note(
                audio,
                start + note_index * 0.04,
                length,
                note_hz(note),
                amp * track_gain("brass_swells", start) * (1 - note_index * 0.10),
                pan=-0.22 + note_index * 0.16,
                tone=brass_wave,
                attack=0.22,
                release=0.28,
            )


def render_cello_sorrow(audio: np.ndarray, *, duration: float, bpm: float) -> None:
    del duration, bpm
    phrases = [
        (104, [("D3", 5.0), ("C3", 4.0), ("A2", 5.0), ("F2", 4.0), ("E2", 4.0), ("D2", 6.0)], 0.18),
        (226, [("D3", 6.0), ("C3", 5.0), ("A2", 6.0), ("Bb2", 5.0), ("F2", 6.0), ("E2", 5.0), ("D2", 8.0)], 0.25),
        (270, [("A2", 5.0), ("F2", 6.0), ("E2", 5.0), ("D2", 10.0)], 0.18),
    ]
    for start, notes, base_amp in phrases:
        t = start
        for note, length in notes:
            add_note(
                audio,
                t,
                length,
                note_hz(note),
                base_amp * track_gain("cello_sorrow", t),
                pan=-0.08,
                tone=cello_wave,
                attack=0.16,
                release=0.30,
                vibrato=True,
            )
            t += length * 0.82


def render_piano_bell(audio: np.ndarray, *, duration: float, bpm: float) -> None:
    del duration
    beat = 60.0 / bpm
    events = []
    for t in np.arange(108.0, 135.0, beat * 2):
        events.append((float(t), "D4", 0.080))
        events.append((float(t + beat), "A3", 0.052))
    for t in np.arange(242.0, 299.0, beat * 4):
        events.append((float(t), "F4", 0.060))
        events.append((float(t + beat * 1.5), "E4", 0.046))
        events.append((float(t + beat * 3.0), "D4", 0.050))
    for t, note, amp in events:
        add_note(
            audio,
            t,
            2.4,
            note_hz(note),
            amp * track_gain("piano_bell", t),
            pan=0.26,
            tone=piano_bell_wave,
            attack=0.012,
            release=0.72,
        )


def render_metal_impacts(audio: np.ndarray, *, rng: np.random.Generator) -> None:
    events = [
        (45.0, 0.080),
        (86.0, 0.045),
        (105.0, 0.055),
        (135.0, 0.070),
        (182.0, 0.050),
        (225.0, 0.090),
        (252.0, 0.052),
        (270.0, 0.060),
        (292.0, 0.038),
    ]
    for t, amp in events:
        add_metal(audio, t, 3.6, amp * track_gain("metal_impacts", t), rng)


def track_gain(track_id: str, time_seconds: float) -> float:
    points_by_track = {
        "low_strings_ostinato": [(0, 0.0), (12, 0.22), (45, 0.48), (105, 0.12), (135, 0.52), (225, 0.78), (270, 0.42), (300, 0.05)],
        "military_snare": [(0, 0.0), (20, 0.08), (45, 0.38), (105, 0.02), (135, 0.28), (225, 0.70), (270, 0.38), (292, 0.14), (300, 0.0)],
        "war_drums_timpani": [(0, 0.0), (42, 0.12), (65, 0.38), (105, 0.04), (135, 0.22), (185, 0.58), (235, 0.78), (270, 0.42), (300, 0.02)],
        "brass_swells": [(0, 0.0), (45, 0.36), (105, 0.08), (135, 0.26), (225, 0.58), (270, 0.32), (300, 0.04)],
        "cello_sorrow": [(0, 0.0), (95, 0.10), (115, 0.65), (135, 0.25), (210, 0.18), (235, 0.74), (270, 0.82), (300, 0.35)],
        "piano_bell": [(0, 0.0), (104, 0.56), (135, 0.15), (225, 0.18), (270, 0.45), (300, 0.12)],
        "metal_impacts": [(0, 0.3), (45, 0.8), (105, 0.45), (135, 0.75), (225, 0.85), (270, 0.58), (300, 0.25)],
    }
    return interp_points(time_seconds, points_by_track[track_id])


def add_note(
    audio: np.ndarray,
    start_seconds: float,
    length_seconds: float,
    freq: float,
    amplitude: float,
    *,
    pan: float,
    tone: Callable[[np.ndarray, float], np.ndarray],
    attack: float,
    release: float,
    vibrato: bool = False,
) -> None:
    if amplitude <= 0 or length_seconds <= 0:
        return
    start = int(round(start_seconds * SAMPLE_RATE))
    length = int(round(length_seconds * SAMPLE_RATE))
    end = min(len(audio), start + length)
    if end <= 0 or start >= len(audio):
        return
    local_start = max(0, -start)
    start = max(0, start)
    samples = end - start
    times = (np.arange(local_start, local_start + samples, dtype=np.float32) / SAMPLE_RATE)
    env = adsr(samples, attack_seconds=attack * length_seconds, release_seconds=release * length_seconds)
    if vibrato:
        phase = 2 * np.pi * freq * times + 0.010 * np.sin(2 * np.pi * 5.2 * times)
        wave_data = tone_from_phase(phase, tone)
    else:
        phase = 2 * np.pi * freq * times
        wave_data = tone_from_phase(phase, tone)
    left, right = pan_gains(pan)
    note = (wave_data * env * amplitude).astype(np.float32)
    audio[start:end, 0] += note * left
    audio[start:end, 1] += note * right


def add_snare(audio: np.ndarray, start_seconds: float, length_seconds: float, amplitude: float, rng: np.random.Generator, *, pan: float) -> None:
    start = int(round(start_seconds * SAMPLE_RATE))
    length = int(round(length_seconds * SAMPLE_RATE))
    end = min(len(audio), start + length)
    if end <= 0 or start >= len(audio):
        return
    start = max(0, start)
    samples = end - start
    times = np.arange(samples, dtype=np.float32) / SAMPLE_RATE
    noise = rng.normal(0, 1, samples).astype(np.float32)
    noise = noise - np.concatenate(([0], noise[:-1])) * 0.72
    body = np.sin(2 * np.pi * 182 * times) * np.exp(-times * 18)
    env = np.exp(-times * 32)
    value = (noise * 0.62 + body * 0.38) * env * amplitude
    left, right = pan_gains(pan)
    audio[start:end, 0] += value * left
    audio[start:end, 1] += value * right


def add_war_drum(audio: np.ndarray, start_seconds: float, length_seconds: float, amplitude: float, *, root_hz: float, rng: np.random.Generator) -> None:
    start = int(round(start_seconds * SAMPLE_RATE))
    length = int(round(length_seconds * SAMPLE_RATE))
    end = min(len(audio), start + length)
    if end <= 0 or start >= len(audio):
        return
    start = max(0, start)
    samples = end - start
    times = np.arange(samples, dtype=np.float32) / SAMPLE_RATE
    sweep = root_hz * (1.34 - 0.32 * np.minimum(1, times / max(0.001, length_seconds)))
    phase = 2 * np.pi * sweep * times
    env = np.exp(-times * 5.2)
    noise = lowpass_noise(rng.normal(0, 1, samples).astype(np.float32), 0.028)
    value = (np.sin(phase) * 0.78 + noise * 0.22) * env * amplitude
    audio[start:end, 0] += value * 0.72
    audio[start:end, 1] += value * 0.72


def add_metal(audio: np.ndarray, start_seconds: float, length_seconds: float, amplitude: float, rng: np.random.Generator) -> None:
    start = int(round(start_seconds * SAMPLE_RATE))
    length = int(round(length_seconds * SAMPLE_RATE))
    end = min(len(audio), start + length)
    if end <= 0 or start >= len(audio):
        return
    start = max(0, start)
    samples = end - start
    times = np.arange(samples, dtype=np.float32) / SAMPLE_RATE
    partials = (
        np.sin(2 * np.pi * 401 * times)
        + 0.58 * np.sin(2 * np.pi * 777 * times + 0.4)
        + 0.40 * np.sin(2 * np.pi * 1190 * times + 0.9)
        + 0.25 * np.sin(2 * np.pi * 1618 * times + 1.2)
    )
    noise = rng.normal(0, 1, samples).astype(np.float32)
    noise = noise - np.concatenate(([0], noise[:-1])) * 0.84
    env = np.exp(-times * 2.2)
    value = (partials * 0.64 + noise * 0.22) * env * amplitude
    audio[start:end, 0] += value * 0.52
    audio[start:end, 1] += np.roll(value, 43) * 0.52


def tone_from_phase(phase: np.ndarray, tone: Callable[[np.ndarray, float], np.ndarray]) -> np.ndarray:
    return tone(phase, 1.0)


def string_ostinato_wave(phase: np.ndarray, _: float) -> np.ndarray:
    return (
        0.78 * np.sin(phase)
        + 0.18 * np.sin(phase * 2.01)
        + 0.08 * np.sin(phase * 3.0)
        + 0.04 * triangle(phase)
    )


def brass_wave(phase: np.ndarray, _: float) -> np.ndarray:
    return np.tanh(1.2 * (0.74 * np.sin(phase) + 0.26 * np.sin(phase * 2.0) + 0.13 * np.sin(phase * 3.0)))


def cello_wave(phase: np.ndarray, _: float) -> np.ndarray:
    return 0.86 * np.sin(phase) + 0.22 * np.sin(phase * 2.0) + 0.08 * np.sin(phase * 3.01)


def piano_bell_wave(phase: np.ndarray, _: float) -> np.ndarray:
    return 0.82 * np.sin(phase) + 0.12 * np.sin(phase * 2.02) + 0.05 * np.sin(phase * 3.98)


def triangle(phase: np.ndarray) -> np.ndarray:
    return (2 / np.pi) * np.arcsin(np.sin(phase))


def adsr(samples: int, *, attack_seconds: float, release_seconds: float) -> np.ndarray:
    env = np.ones(samples, dtype=np.float32)
    attack = max(1, min(samples, int(round(attack_seconds * SAMPLE_RATE))))
    release = max(1, min(samples, int(round(release_seconds * SAMPLE_RATE))))
    env[:attack] *= np.linspace(0, 1, attack, dtype=np.float32)
    release_curve = np.linspace(1, 0, release, dtype=np.float32) ** 1.7
    env[-release:] *= release_curve
    return env


def automation(times: np.ndarray, points: list[tuple[float, float]]) -> np.ndarray:
    x = np.array([point[0] for point in points], dtype=np.float32)
    y = np.array([point[1] for point in points], dtype=np.float32)
    return np.interp(times, x, y).astype(np.float32)


def interp_points(time_seconds: float, points: list[tuple[float, float]]) -> float:
    if time_seconds <= points[0][0]:
        return points[0][1]
    for index in range(1, len(points)):
        start_t, start_v = points[index - 1]
        end_t, end_v = points[index]
        if time_seconds <= end_t:
            amount = (time_seconds - start_t) / max(1e-9, end_t - start_t)
            amount = amount * amount * (3 - 2 * amount)
            return start_v + (end_v - start_v) * amount
    return points[-1][1]


def section_id_at(time_seconds: float) -> str:
    for section in SECTIONS:
        if section.start <= time_seconds < section.end:
            return section.section_id
    return SECTIONS[-1].section_id


def frame_times(frames: int) -> np.ndarray:
    return np.arange(frames, dtype=np.float32) / SAMPLE_RATE


def lowpass_noise(noise: np.ndarray, alpha: float) -> np.ndarray:
    out = np.empty_like(noise)
    state = np.float32(0)
    for index, sample in enumerate(noise):
        state += np.float32(alpha) * (sample - state)
        out[index] = state
    return out


def pan_gains(pan: float) -> tuple[float, float]:
    clamped = max(-1.0, min(1.0, pan))
    return math.sqrt((1 - clamped) / 2), math.sqrt((1 + clamped) / 2)


def note_hz(note: str) -> float:
    names = {"C": 0, "C#": 1, "Db": 1, "D": 2, "D#": 3, "Eb": 3, "E": 4, "F": 5, "F#": 6, "Gb": 6, "G": 7, "G#": 8, "Ab": 8, "A": 9, "A#": 10, "Bb": 10, "B": 11}
    name = note[:-1]
    octave = int(note[-1])
    midi = 12 * (octave + 1) + names[name]
    return 440.0 * 2 ** ((midi - 69) / 12)


def soft_limiter(audio: np.ndarray) -> np.ndarray:
    return (np.tanh(audio * 1.15) / math.tanh(1.15)).astype(np.float32)


def normalize_peak(audio: np.ndarray, target_dbfs: float) -> np.ndarray:
    peak = float(np.max(np.abs(audio)))
    if peak <= 1e-9:
        return audio.astype(np.float32)
    target = 10 ** (target_dbfs / 20)
    return (audio * (target / peak)).astype(np.float32)


def audio_stats(audio: np.ndarray) -> dict[str, float]:
    peak = float(np.max(np.abs(audio)))
    rms = float(np.sqrt(np.mean(audio.astype(np.float64) ** 2)))
    return {
        "peak_dbfs": round(linear_to_db(peak), 3),
        "rms_dbfs": round(linear_to_db(rms), 3),
        "peak": round(peak, 6),
        "rms": round(rms, 6),
    }


def structural_analysis(audio: np.ndarray, duration: float) -> dict:
    mono = audio.mean(axis=1).astype(np.float64)
    one_second = SAMPLE_RATE
    rms_db = []
    for start in range(0, len(mono), one_second):
        chunk = mono[start : start + one_second]
        rms = float(np.sqrt(np.mean(chunk * chunk))) if len(chunk) else 0.0
        rms_db.append(linear_to_db(rms))
    near_silence = [value < -45.0 for value in rms_db]
    max_gap = 0
    current = 0
    for quiet in near_silence:
        if quiet:
            current += 1
            max_gap = max(max_gap, current)
        else:
            current = 0
    section_rms = []
    for section in SECTIONS:
        start = int(section.start * SAMPLE_RATE)
        end = int(min(duration, section.end) * SAMPLE_RATE)
        chunk = mono[start:end]
        rms = float(np.sqrt(np.mean(chunk * chunk))) if len(chunk) else 0.0
        section_rms.append({"section_id": section.section_id, "rms_dbfs": round(linear_to_db(rms), 3)})
    release = next(item["rms_dbfs"] for item in section_rms if item["section_id"] == "release_not_silence")
    first = next(item["rms_dbfs"] for item in section_rms if item["section_id"] == "first_build")
    second = next(item["rms_dbfs"] for item in section_rms if item["section_id"] == "second_build")
    climax = next(item["rms_dbfs"] for item in section_rms if item["section_id"] == "tragic_climax")
    score = 100
    score -= max_gap * 15
    if not first > section_rms[0]["rms_dbfs"]:
        score -= 20
    if not release < first:
        score -= 15
    if release < -36:
        score -= 25
    if not second > release:
        score -= 20
    if not climax >= second - 2.0:
        score -= 10
    stats = audio_stats(audio)
    if stats["peak_dbfs"] > -0.2:
        score -= 30
    return {
        "schema_version": 1,
        "per_second_rms_dbfs": [round(value, 3) for value in rms_db],
        "section_rms": section_rms,
        "summary": {
            "duration_seconds": duration,
            "peak_dbfs": stats["peak_dbfs"],
            "rms_dbfs": stats["rms_dbfs"],
            "max_near_silence_gap_seconds": max_gap,
            "release_rms_dbfs": release,
            "first_build_rms_dbfs": first,
            "second_build_rms_dbfs": second,
            "tragic_climax_rms_dbfs": climax,
            "arrangement_score": round(max(0, min(100, score)), 3),
        },
    }


def linear_to_db(value: float) -> float:
    return 20 * math.log10(max(value, 1e-12))


def write_wav_pcm24(path: Path, audio: np.ndarray) -> None:
    clipped = np.clip(audio, -1.0, 1.0)
    pcm = np.where(clipped < 0, clipped * 8_388_608, clipped * 8_388_607).astype(np.int32)
    with wave.open(str(path), "wb") as handle:
        handle.setnchannels(CHANNELS)
        handle.setsampwidth(3)
        handle.setframerate(SAMPLE_RATE)
        handle.writeframes(pcm24_bytes(pcm))


def pcm24_bytes(pcm: np.ndarray) -> bytes:
    unsigned = pcm.astype(np.uint32)
    out = np.empty((pcm.shape[0], pcm.shape[1], 3), dtype=np.uint8)
    out[:, :, 0] = unsigned & 0xFF
    out[:, :, 1] = (unsigned >> 8) & 0xFF
    out[:, :, 2] = (unsigned >> 16) & 0xFF
    return out.tobytes()


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def stable_int(text: str) -> int:
    return int(hashlib.sha256(text.encode("utf-8")).hexdigest()[:8], 16)


def project_path(path: Path) -> str:
    root = Path.cwd().resolve()
    try:
        return path.resolve().relative_to(root).as_posix()
    except ValueError:
        return str(path.resolve())


if __name__ == "__main__":
    raise SystemExit(main())
