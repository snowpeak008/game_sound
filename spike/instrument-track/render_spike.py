"""Render the fixed-MIDI instrument-track spike.

This is deliberately not a composition engine. Every chord, arpeggio note,
melody note, onset, duration, and velocity is fixed below. There is no random
input, search, generation, or candidate selection.
"""

from __future__ import annotations

import array
import hashlib
import math
from pathlib import Path
import wave

import mido
from tinysoundfont import Sequencer, Synth


ROOT = Path(__file__).resolve().parent
SOUNDFONT = ROOT / "GeneralUser-GS.sf2"
SAMPLE_RATE = 44_100
CHANNELS = 2
SAMPLE_WIDTH = 2
DURATION_SECONDS = 20.0
TEMPO_BPM = 80
TICKS_PER_BEAT = 480
TOTAL_BEATS = 24.0  # Six 4/4 bars = 18 seconds, followed by a 2-second tail.


# Strong segment: fixed piano arpeggios over Dm - Bb - F - C - A - Dm.
# Tuple fields: (start beat, duration beats, MIDI note, velocity).
STRONG_PIANO_NOTES = [
    (0.0, 0.44, 62, 70), (0.5, 0.44, 65, 62), (1.0, 0.44, 69, 66), (1.5, 0.44, 74, 74),
    (2.0, 0.44, 69, 67), (2.5, 0.44, 65, 61), (3.0, 0.44, 62, 64), (3.5, 0.44, 57, 58),
    (4.0, 0.44, 58, 68), (4.5, 0.44, 62, 61), (5.0, 0.44, 65, 65), (5.5, 0.44, 70, 72),
    (6.0, 0.44, 65, 66), (6.5, 0.44, 62, 60), (7.0, 0.44, 58, 63), (7.5, 0.44, 53, 57),
    (8.0, 0.44, 57, 69), (8.5, 0.44, 60, 62), (9.0, 0.44, 65, 66), (9.5, 0.44, 69, 73),
    (10.0, 0.44, 65, 67), (10.5, 0.44, 60, 61), (11.0, 0.44, 57, 64), (11.5, 0.44, 53, 57),
    (12.0, 0.44, 60, 68), (12.5, 0.44, 64, 61), (13.0, 0.44, 67, 65), (13.5, 0.44, 72, 72),
    (14.0, 0.44, 67, 66), (14.5, 0.44, 64, 60), (15.0, 0.44, 60, 63), (15.5, 0.44, 55, 57),
    (16.0, 0.44, 57, 69), (16.5, 0.44, 61, 62), (17.0, 0.44, 64, 66), (17.5, 0.44, 69, 73),
    (18.0, 0.44, 64, 67), (18.5, 0.44, 61, 61), (19.0, 0.44, 57, 64), (19.5, 0.44, 52, 57),
    (20.0, 0.44, 62, 71), (20.5, 0.44, 65, 63), (21.0, 0.44, 69, 67), (21.5, 0.44, 74, 75),
    (22.0, 0.44, 69, 68), (22.5, 0.44, 65, 62), (23.0, 0.44, 62, 65), (23.5, 0.32, 57, 58),
]

STRONG_STRING_NOTES = [
    (0.0, 3.90, 50, 47), (0.0, 3.90, 53, 45), (0.0, 3.90, 57, 49),
    (4.0, 3.90, 46, 46), (4.0, 3.90, 50, 48), (4.0, 3.90, 53, 45),
    (8.0, 3.90, 45, 47), (8.0, 3.90, 48, 45), (8.0, 3.90, 53, 49),
    (12.0, 3.90, 48, 46), (12.0, 3.90, 52, 48), (12.0, 3.90, 55, 45),
    (16.0, 3.90, 45, 48), (16.0, 3.90, 49, 46), (16.0, 3.90, 52, 50),
    (20.0, 3.80, 50, 50), (20.0, 3.80, 53, 48), (20.0, 3.80, 57, 52),
]

STRONG_BASS_NOTES = [
    (0.0, 1.85, 38, 48), (2.0, 1.75, 45, 43),
    (4.0, 1.85, 34, 47), (6.0, 1.75, 41, 42),
    (8.0, 1.85, 29, 46), (10.0, 1.75, 36, 42),
    (12.0, 1.85, 36, 47), (14.0, 1.75, 43, 42),
    (16.0, 1.85, 33, 48), (18.0, 1.75, 40, 43),
    (20.0, 1.85, 38, 49), (22.0, 1.70, 45, 44),
]


# Weak segment: exposed solo cello over the same fixed harmony.
SOLO_CELLO_NOTES = [
    (0.0, 1.88, 50, 75), (2.0, 0.88, 53, 68), (3.0, 0.88, 57, 77),
    (4.0, 1.88, 58, 80), (6.0, 0.88, 57, 70), (7.0, 0.88, 53, 65),
    (8.0, 1.38, 57, 76), (9.5, 0.38, 60, 69), (10.0, 0.88, 57, 73), (11.0, 0.88, 53, 66),
    (12.0, 1.88, 55, 78), (14.0, 0.88, 52, 67), (15.0, 0.88, 55, 72),
    (16.0, 1.38, 57, 78), (17.5, 0.38, 61, 71), (18.0, 0.88, 64, 82), (19.0, 0.88, 61, 72),
    (20.0, 1.88, 62, 84), (22.0, 0.88, 57, 70), (23.0, 0.78, 50, 64),
]

SOLO_PIANO_NOTES = [
    (0.0, 0.80, 50, 40), (1.0, 0.80, 57, 35), (2.0, 0.80, 53, 38), (3.0, 0.80, 57, 34),
    (4.0, 0.80, 46, 39), (5.0, 0.80, 53, 34), (6.0, 0.80, 50, 37), (7.0, 0.80, 53, 33),
    (8.0, 0.80, 45, 39), (9.0, 0.80, 53, 34), (10.0, 0.80, 48, 37), (11.0, 0.80, 53, 33),
    (12.0, 0.80, 48, 39), (13.0, 0.80, 55, 34), (14.0, 0.80, 52, 37), (15.0, 0.80, 55, 33),
    (16.0, 0.80, 45, 40), (17.0, 0.80, 52, 35), (18.0, 0.80, 49, 38), (19.0, 0.80, 52, 34),
    (20.0, 0.80, 50, 41), (21.0, 0.80, 57, 36), (22.0, 0.80, 53, 39), (23.0, 0.70, 57, 35),
]


def beat_to_tick(beat: float) -> int:
    return round(beat * TICKS_PER_BEAT)


def instrument_track(
    name: str,
    channel: int,
    program: int,
    volume: int,
    pan: int,
    reverb: int,
    notes: list[tuple[float, float, int, int]],
) -> mido.MidiTrack:
    """Build one deterministic MIDI track from the explicit note table."""
    events: list[tuple[int, int, mido.Message | mido.MetaMessage]] = [
        (0, -5, mido.MetaMessage("track_name", name=name, time=0)),
        (0, -4, mido.Message("program_change", channel=channel, program=program, time=0)),
        (0, -3, mido.Message("control_change", channel=channel, control=7, value=volume, time=0)),
        (0, -2, mido.Message("control_change", channel=channel, control=10, value=pan, time=0)),
        (0, -1, mido.Message("control_change", channel=channel, control=91, value=reverb, time=0)),
    ]
    for start, duration, note, velocity in notes:
        events.append(
            (beat_to_tick(start), 1, mido.Message("note_on", channel=channel, note=note, velocity=velocity, time=0))
        )
        events.append(
            (beat_to_tick(start + duration), 0, mido.Message("note_off", channel=channel, note=note, velocity=0, time=0))
        )

    events.sort(key=lambda item: (item[0], item[1]))
    track = mido.MidiTrack()
    previous_tick = 0
    for absolute_tick, _, message in events:
        message.time = absolute_tick - previous_tick
        track.append(message)
        previous_tick = absolute_tick
    track.append(
        mido.MetaMessage(
            "end_of_track",
            time=beat_to_tick(TOTAL_BEATS) - previous_tick,
        )
    )
    return track


def conductor_track(title: str) -> mido.MidiTrack:
    track = mido.MidiTrack()
    track.append(mido.MetaMessage("track_name", name=title, time=0))
    track.append(mido.MetaMessage("time_signature", numerator=4, denominator=4, time=0))
    track.append(mido.MetaMessage("set_tempo", tempo=mido.bpm2tempo(TEMPO_BPM), time=0))
    track.append(mido.MetaMessage("end_of_track", time=beat_to_tick(TOTAL_BEATS)))
    return track


def write_midis() -> tuple[Path, Path]:
    strong_path = ROOT / "strong.mid"
    strong = mido.MidiFile(type=1, ticks_per_beat=TICKS_PER_BEAT)
    strong.tracks.append(conductor_track("Strong segment: piano, strings, acoustic bass"))
    strong.tracks.append(instrument_track("Grand Piano", 0, 0, 103, 60, 34, STRONG_PIANO_NOTES))
    strong.tracks.append(instrument_track("Slow Strings", 1, 49, 89, 72, 44, STRONG_STRING_NOTES))
    strong.tracks.append(instrument_track("Acoustic Bass", 2, 32, 72, 64, 20, STRONG_BASS_NOTES))
    strong.save(strong_path)

    solo_path = ROOT / "solo.mid"
    solo = mido.MidiFile(type=1, ticks_per_beat=TICKS_PER_BEAT)
    solo.tracks.append(conductor_track("Weak segment: exposed solo cello with light piano"))
    solo.tracks.append(instrument_track("Solo Cello", 0, 42, 108, 64, 36, SOLO_CELLO_NOTES))
    solo.tracks.append(instrument_track("Light Grand Piano", 1, 0, 70, 68, 28, SOLO_PIANO_NOTES))
    solo.save(solo_path)
    return strong_path, solo_path


def render_midi(midi_path: Path, wav_path: Path) -> dict[str, float | int | str]:
    synth = Synth(samplerate=SAMPLE_RATE, gain=-10.0)
    sfid = synth.sfload(str(SOUNDFONT), max_voices=512)
    for channel in range(16):
        synth.program_select(channel, sfid, 0, 0, is_drums=False)

    sequencer = Sequencer(synth)
    sequencer.midi_load(str(midi_path))
    frame_count = round(DURATION_SECONDS * SAMPLE_RATE)
    raw = synth.generate(frame_count)

    floating = array.array("f")
    floating.frombytes(raw.tobytes())
    source_peak = max(abs(value) for value in floating)
    if source_peak <= 1e-9:
        raise RuntimeError(f"Synthesized silence for {midi_path.name}")

    target_peak = 10 ** (-1.0 / 20.0)
    gain = target_peak / source_peak
    fade_in_frames = round(0.015 * SAMPLE_RATE)
    fade_out_frames = round(0.100 * SAMPLE_RATE)
    pcm = array.array("h")
    sum_squares = 0.0
    clipped_samples = 0

    for sample_index, source_value in enumerate(floating):
        frame_index = sample_index // CHANNELS
        envelope = 1.0
        if frame_index < fade_in_frames:
            envelope = frame_index / fade_in_frames
        elif frame_index >= frame_count - fade_out_frames:
            envelope = (frame_count - 1 - frame_index) / fade_out_frames
        value = source_value * gain * max(0.0, envelope)
        if value > 1.0 or value < -1.0:
            clipped_samples += 1
        value = min(1.0, max(-1.0, value))
        sum_squares += value * value
        pcm.append(round(value * 32767.0))

    with wave.open(str(wav_path), "wb") as output:
        output.setnchannels(CHANNELS)
        output.setsampwidth(SAMPLE_WIDTH)
        output.setframerate(SAMPLE_RATE)
        output.writeframes(pcm.tobytes())

    rms = math.sqrt(sum_squares / len(floating))
    return {
        "path": str(wav_path),
        "frames": frame_count,
        "duration_seconds": frame_count / SAMPLE_RATE,
        "source_peak": source_peak,
        "normalization_gain": gain,
        "output_peak_dbfs": -1.0,
        "output_rms_dbfs": 20.0 * math.log10(max(rms, 1e-12)),
        "clipped_samples": clipped_samples,
        "sha256": hashlib.sha256(wav_path.read_bytes()).hexdigest(),
    }


def validate_wav(path: Path) -> None:
    with wave.open(str(path), "rb") as source:
        assert source.getnchannels() == CHANNELS
        assert source.getsampwidth() == SAMPLE_WIDTH
        assert source.getframerate() == SAMPLE_RATE
        assert source.getnframes() == round(DURATION_SECONDS * SAMPLE_RATE)


def main() -> None:
    if not SOUNDFONT.is_file():
        raise FileNotFoundError(SOUNDFONT)
    strong_midi, solo_midi = write_midis()
    results = [
        render_midi(strong_midi, ROOT / "strong.wav"),
        render_midi(solo_midi, ROOT / "solo.wav"),
    ]
    validate_wav(ROOT / "strong.wav")
    validate_wav(ROOT / "solo.wav")
    for result in results:
        print(
            f"{result['path']} | {result['duration_seconds']:.3f}s | "
            f"RMS {result['output_rms_dbfs']:.2f} dBFS | "
            f"clips {result['clipped_samples']} | sha256 {result['sha256']}"
        )


if __name__ == "__main__":
    main()
