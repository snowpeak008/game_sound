"""Render the fixed v1 MIDI arrangement through sfizz and real SFZ samples.

This remains a spike: it isolates v1 tracks, adds the documented VPO sustain
keyswitch/overlap performance treatment, invokes sfizz_render, and makes two
fixed stereo mixes. It is not a reusable music engine.
"""

from __future__ import annotations

from array import array
import hashlib
import json
import math
from pathlib import Path
import re
import struct
import subprocess
import wave

import mido


ROOT = Path(__file__).resolve().parent
V1 = ROOT.parent / "instrument-track"
MIDI_DIR = ROOT / "render-midi"
STEM_DIR = ROOT / "stems"
LOG_DIR = ROOT / "logs"
SFIZZ = ROOT / "vendor" / "sfizz-1.2.3-win64" / "bin" / "Release" / "sfizz_render.exe"
VPO = ROOT / "vendor" / "Virtual-Playing-Orchestra3"
VPO_SOLO = VPO / "Strings" / "cello-SOLO-KS-C6.sfz"
VPO_SECTION = VPO / "Strings" / "all-strings-SEC-sustain.sfz"
SALAMANDER = (
    ROOT
    / "vendor"
    / "SalamanderGrandPiano"
    / "Salamander Grand Piano V3 Timbre subset.sfz"
)

SAMPLE_RATE = 48_000
OUTPUT_SECONDS = 20.0
TAIL_TICK = 12_800  # 20 s at 80 BPM and 480 ticks/beat.
KEYSWITCH_NOTE = 84  # C6 when C4=middle C, per VPO documentation.
LEGATO_OVERLAP_TICKS = 32  # 50 ms at 80 BPM.


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def absolute_events(track: mido.MidiTrack) -> list[tuple[int, int, mido.Message]]:
    tick = 0
    events: list[tuple[int, int, mido.Message]] = []
    for order, message in enumerate(track):
        tick += message.time
        if message.type != "end_of_track":
            events.append((tick, order, message.copy(time=0)))
    return events


def track_by_name(midi: mido.MidiFile, name: str) -> mido.MidiTrack:
    return next(track for track in midi.tracks if track.name == name)


def extend_monophonic_note_offs(
    events: list[tuple[int, int, mido.Message]],
) -> tuple[list[tuple[int, int, mido.Message]], int]:
    note_ons = sorted(
        (tick, message.note)
        for tick, _, message in events
        if message.type == "note_on" and message.velocity > 0
    )
    next_onset_by_note_off: dict[tuple[int, int], int] = {}
    active: dict[int, list[int]] = {}
    note_on_index = 0
    for tick, _, message in sorted(events, key=lambda item: (item[0], item[1])):
        is_on = message.type == "note_on" and message.velocity > 0
        is_off = message.type == "note_off" or (
            message.type == "note_on" and message.velocity == 0
        )
        if is_on:
            active.setdefault(message.note, []).append(tick)
            note_on_index += 1
        elif is_off and active.get(message.note):
            start = active[message.note].pop(0)
            later = [onset for onset, _ in note_ons if onset > start]
            if later:
                next_onset_by_note_off[(tick, message.note)] = later[0]

    changed = 0
    adjusted: list[tuple[int, int, mido.Message]] = []
    for tick, order, message in events:
        is_off = message.type == "note_off" or (
            message.type == "note_on" and message.velocity == 0
        )
        next_onset = next_onset_by_note_off.get((tick, getattr(message, "note", -1)))
        if is_off and next_onset is not None:
            desired = next_onset + LEGATO_OVERLAP_TICKS
            if desired > tick:
                tick = desired
                changed += 1
        adjusted.append((tick, order, message))
    return adjusted, changed


def rebuild_track(
    events: list[tuple[int, int, mido.Message]],
    name: str,
    end_tick: int = TAIL_TICK,
    tail_channel: int | None = None,
) -> mido.MidiTrack:
    priorities = {
        "track_name": -100,
        "program_change": -80,
        "control_change": -70,
        "note_off": 10,
        "note_on": 0,
    }
    events = [
        event
        for event in events
        if not (event[2].type == "track_name")
    ]
    events.append((0, -10_000, mido.MetaMessage("track_name", name=name, time=0)))
    if tail_channel is not None:
        # sfizz_render sizes output from the final channel event, not a silent
        # end_of_track delta. Undefined CC119 is a no-op duration sentinel.
        events.append(
            (
                end_tick,
                10_000,
                mido.Message(
                    "control_change", channel=tail_channel, control=119, value=0, time=0
                ),
            )
        )
    events.sort(key=lambda item: (item[0], priorities.get(item[2].type, 0), item[1]))
    track = mido.MidiTrack()
    previous = 0
    for tick, _, message in events:
        track.append(message.copy(time=tick - previous))
        previous = tick
    track.append(mido.MetaMessage("end_of_track", time=max(0, end_tick - previous)))
    return track


def isolated_midi(
    source_path: Path,
    track_names: list[str],
    output_path: Path,
    *,
    add_sustain_keyswitch: bool = False,
    overlap_legato: bool = False,
) -> dict[str, object]:
    source = mido.MidiFile(source_path)
    output = mido.MidiFile(type=1, ticks_per_beat=source.ticks_per_beat)
    conductor_events = absolute_events(source.tracks[0])
    output.tracks.append(rebuild_track(conductor_events, source.tracks[0].name))
    overlap_count = 0
    source_note_ons: list[tuple[int, int, int, int]] = []
    output_note_ons: list[tuple[int, int, int, int]] = []

    for track_name in track_names:
        track = track_by_name(source, track_name)
        events = absolute_events(track)
        for tick, _, message in events:
            if message.type == "note_on" and message.velocity > 0:
                source_note_ons.append((tick, message.channel, message.note, message.velocity))
        if overlap_legato:
            events, changed = extend_monophonic_note_offs(events)
            overlap_count += changed
        if add_sustain_keyswitch:
            channel = next(
                message.channel
                for _, _, message in events
                if hasattr(message, "channel")
            )
            events.extend(
                [
                    (0, -1_000, mido.Message("note_on", channel=channel, note=KEYSWITCH_NOTE, velocity=100, time=0)),
                    (24, -999, mido.Message("note_off", channel=channel, note=KEYSWITCH_NOTE, velocity=0, time=0)),
                ]
            )
        tail_channel = next(
            message.channel for _, _, message in events if hasattr(message, "channel")
        )
        rebuilt = rebuild_track(
            events, f"{track_name} - v2 render", tail_channel=tail_channel
        )
        output.tracks.append(rebuilt)
        tick = 0
        for message in rebuilt:
            tick += message.time
            if (
                message.type == "note_on"
                and message.velocity > 0
                and message.note != KEYSWITCH_NOTE
            ):
                output_note_ons.append((tick, message.channel, message.note, message.velocity))

    if source_note_ons != output_note_ons:
        raise RuntimeError(f"Musical note-on events changed for {output_path.name}")
    output.save(output_path)
    return {
        "path": str(output_path),
        "sha256": sha256(output_path),
        "source": str(source_path),
        "source_sha256": sha256(source_path),
        "track_names": track_names,
        "note_on_count": len(source_note_ons),
        "note_on_events_identical": True,
        "keyswitch_note": KEYSWITCH_NOTE if add_sustain_keyswitch else None,
        "overlap_ticks": LEGATO_OVERLAP_TICKS if overlap_legato else 0,
        "overlap_note_off_count": overlap_count,
    }


def render_stem(name: str, midi_path: Path, sfz_path: Path) -> dict[str, object]:
    wav_path = STEM_DIR / f"{name}.wav"
    command = [
        str(SFIZZ),
        "--sfz",
        str(sfz_path),
        "--midi",
        str(midi_path),
        "--wav",
        str(wav_path),
        "--samplerate",
        str(SAMPLE_RATE),
        "--quality",
        "8",
        "--polyphony",
        "256",
        "--use-eot",
        "--verbose",
    ]
    process = subprocess.run(command, text=True, capture_output=True, timeout=180)
    log_path = LOG_DIR / f"{name}.log"
    log_path.write_text(
        "COMMAND\n" + subprocess.list2cmdline(command) + "\n\nSTDOUT\n"
        + process.stdout + "\nSTDERR\n" + process.stderr,
        encoding="utf-8",
    )
    if process.returncode:
        raise RuntimeError(f"sfizz_render failed for {name}; see {log_path}")
    if not wav_path.is_file() or wav_path.stat().st_size <= 44:
        raise RuntimeError(f"sfizz_render did not create audio for {name}")
    return {
        "name": name,
        "midi": str(midi_path),
        "sfz": str(sfz_path),
        "wav": str(wav_path),
        "wav_bytes": wav_path.stat().st_size,
        "wav_sha256": sha256(wav_path),
        "log": str(log_path),
        "command": command,
    }


def read_wav_float(path: Path) -> tuple[int, int, array]:
    raw = path.read_bytes()
    if raw[:4] != b"RIFF" or raw[8:12] != b"WAVE":
        raise RuntimeError(f"Not a RIFF/WAVE file: {path}")
    cursor = 12
    fmt = None
    payload = None
    while cursor + 8 <= len(raw):
        chunk_id = raw[cursor : cursor + 4]
        length = struct.unpack_from("<I", raw, cursor + 4)[0]
        chunk = raw[cursor + 8 : cursor + 8 + length]
        if chunk_id == b"fmt ":
            fmt = chunk
        elif chunk_id == b"data":
            payload = chunk
        cursor += 8 + length + (length & 1)
    if fmt is None or payload is None:
        raise RuntimeError(f"Missing fmt/data chunk: {path}")
    format_tag, channels, sample_rate, _, _, bits = struct.unpack_from("<HHIIHH", fmt)
    if format_tag == 0xFFFE and len(fmt) >= 40:
        format_tag = struct.unpack_from("<H", fmt, 24)[0]
    values = array("f")
    if format_tag == 3 and bits == 32:
        values.frombytes(payload)
    elif format_tag == 1 and bits == 16:
        integers = array("h")
        integers.frombytes(payload)
        values.extend(value / 32768.0 for value in integers)
    elif format_tag == 1 and bits == 24:
        for index in range(0, len(payload), 3):
            value = int.from_bytes(payload[index : index + 3], "little", signed=False)
            if value & 0x800000:
                value -= 1 << 24
            values.append(value / 8_388_608.0)
    elif format_tag == 1 and bits == 32:
        integers = array("i")
        integers.frombytes(payload)
        values.extend(value / 2_147_483_648.0 for value in integers)
    else:
        raise RuntimeError(f"Unsupported WAV format tag={format_tag} bits={bits}: {path}")
    return sample_rate, channels, values


def room_value(data: array, frame: int, channel: int) -> float:
    value = data[frame * 2 + channel]
    taps = ((2064, 0.11), (3408, 0.075), (5520, 0.045))
    for delay, gain in taps:
        source_frame = frame - delay - (channel * 173)
        if source_frame >= 0:
            value += data[source_frame * 2 + (1 - channel)] * gain
    return value


def mix_output(
    output_path: Path,
    piano_path: Path,
    strings_path: Path,
    *,
    piano_gain: float,
    strings_gain: float,
) -> dict[str, object]:
    piano_rate, piano_channels, piano = read_wav_float(piano_path)
    strings_rate, strings_channels, strings = read_wav_float(strings_path)
    if (piano_rate, strings_rate) != (SAMPLE_RATE, SAMPLE_RATE):
        raise RuntimeError("Unexpected stem sample rate")
    if (piano_channels, strings_channels) != (2, 2):
        raise RuntimeError("Expected stereo stems")
    frame_count = round(OUTPUT_SECONDS * SAMPLE_RATE)
    needed_samples = frame_count * 2
    if len(piano) < needed_samples or len(strings) < needed_samples:
        raise RuntimeError("Stem shorter than the fixed 20 second output")

    mixed = array("f", [0.0]) * needed_samples
    source_peak = 0.0
    for frame in range(frame_count):
        for channel in (0, 1):
            index = frame * 2 + channel
            value = (
                piano[index] * piano_gain
                + room_value(strings, frame, channel) * strings_gain
            )
            mixed[index] = value
            source_peak = max(source_peak, abs(value))
    if source_peak < 1e-9:
        raise RuntimeError("Synthesized silence")

    target_peak = 10 ** (-1.0 / 20.0)
    normalization = target_peak / source_peak
    fade_in = round(0.015 * SAMPLE_RATE)
    fade_out = round(0.100 * SAMPLE_RATE)
    pcm = bytearray()
    sum_squares = 0.0
    clipped = 0
    output_peak = 0.0
    for index, source_value in enumerate(mixed):
        frame = index // 2
        envelope = 1.0
        if frame < fade_in:
            envelope = frame / fade_in
        elif frame >= frame_count - fade_out:
            envelope = (frame_count - 1 - frame) / fade_out
        value = source_value * normalization * max(0.0, envelope)
        if abs(value) > 1.0:
            clipped += 1
        value = min(1.0, max(-1.0, value))
        output_peak = max(output_peak, abs(value))
        sum_squares += value * value
        integer = round(value * 8_388_607.0)
        if integer < 0:
            integer += 1 << 24
        pcm.extend((integer & 0xFF, (integer >> 8) & 0xFF, (integer >> 16) & 0xFF))

    with wave.open(str(output_path), "wb") as output:
        output.setnchannels(2)
        output.setsampwidth(3)
        output.setframerate(SAMPLE_RATE)
        output.writeframes(pcm)
    rms = math.sqrt(sum_squares / needed_samples)
    return {
        "path": str(output_path),
        "bytes": output_path.stat().st_size,
        "sha256": sha256(output_path),
        "sample_rate": SAMPLE_RATE,
        "channels": 2,
        "bits_per_sample": 24,
        "frames": frame_count,
        "duration_seconds": OUTPUT_SECONDS,
        "source_peak": source_peak,
        "normalization_gain": normalization,
        "peak_dbfs": 20.0 * math.log10(max(output_peak, 1e-12)),
        "rms_dbfs": 20.0 * math.log10(max(rms, 1e-12)),
        "clipped_samples": clipped,
        "piano_gain": piano_gain,
        "strings_gain": strings_gain,
    }


def analyze_legato_patch() -> dict[str, object]:
    text = VPO_SOLO.read_text(encoding="utf-8")
    lower = text.lower()
    return {
        "patch": str(VPO_SOLO),
        "keyswitch_documented": "key switch c6  = sustain" in lower,
        "sw_default_c6": bool(re.search(r"(?im)^sw_default=c6\s*$", text)),
        "sw_last_c6": bool(re.search(r"(?im)^sw_last=c6\s*$", text)),
        "release_legato_effect_comment": "slower release for slower notes = legato effect" in lower,
        "trigger_legato_opcode_present": bool(re.search(r"(?im)^\s*trigger\s*=\s*legato", text)),
        "sampled_transition_regions_detected": bool(
            re.search(r"(?im)sample=.*(legato|transition|interval)", text)
        ),
        "classification": "simulated_sustain_overlap_not_true_sampled_legato",
    }


def main() -> None:
    for directory in (MIDI_DIR, STEM_DIR, LOG_DIR):
        directory.mkdir(parents=True, exist_ok=True)
    for required in (SFIZZ, VPO_SOLO, VPO_SECTION, SALAMANDER):
        if not required.is_file():
            raise FileNotFoundError(required)

    source_hashes_before = {
        name: sha256(V1 / name) for name in ("solo.mid", "strong.mid", "solo.wav", "strong.wav")
    }
    midi_reports = {
        "solo_cello": isolated_midi(
            V1 / "solo.mid",
            ["Solo Cello"],
            MIDI_DIR / "solo-cello-v2.mid",
            add_sustain_keyswitch=True,
            overlap_legato=True,
        ),
        "solo_piano": isolated_midi(
            V1 / "solo.mid", ["Light Grand Piano"], MIDI_DIR / "solo-piano-v2.mid"
        ),
        "strong_strings": isolated_midi(
            V1 / "strong.mid",
            ["Slow Strings", "Acoustic Bass"],
            MIDI_DIR / "strong-strings-v2.mid",
        ),
        "strong_piano": isolated_midi(
            V1 / "strong.mid", ["Grand Piano"], MIDI_DIR / "strong-piano-v2.mid"
        ),
    }

    stems = [
        render_stem("solo-cello-v2", MIDI_DIR / "solo-cello-v2.mid", VPO_SOLO),
        render_stem("solo-piano-v2", MIDI_DIR / "solo-piano-v2.mid", SALAMANDER),
        render_stem("strong-strings-v2", MIDI_DIR / "strong-strings-v2.mid", VPO_SECTION),
        render_stem("strong-piano-v2", MIDI_DIR / "strong-piano-v2.mid", SALAMANDER),
    ]
    outputs = {
        "solo_v2": mix_output(
            ROOT / "solo_v2.wav",
            STEM_DIR / "solo-piano-v2.wav",
            STEM_DIR / "solo-cello-v2.wav",
            piano_gain=0.34,
            strings_gain=1.0,
        ),
        "strong_v2": mix_output(
            ROOT / "strong_v2.wav",
            STEM_DIR / "strong-piano-v2.wav",
            STEM_DIR / "strong-strings-v2.wav",
            piano_gain=0.82,
            strings_gain=0.62,
        ),
    }
    source_hashes_after = {
        name: sha256(V1 / name) for name in ("solo.mid", "strong.mid", "solo.wav", "strong.wav")
    }
    if source_hashes_before != source_hashes_after:
        raise RuntimeError("A v1 source artifact changed during the v2 render")

    report = {
        "sfizz_release": "1.2.3",
        "sfizz_executable": str(SFIZZ),
        "sfizz_executable_sha256": sha256(SFIZZ),
        "source_hashes_before": source_hashes_before,
        "source_hashes_after": source_hashes_after,
        "v1_untouched": True,
        "midi_reports": midi_reports,
        "legato_evidence": analyze_legato_patch(),
        "stems": stems,
        "outputs": outputs,
    }
    (ROOT / "render-report.json").write_text(
        json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    for output in outputs.values():
        print(
            f"{output['path']} | {output['duration_seconds']:.3f}s | "
            f"RMS {output['rms_dbfs']:.2f} dBFS | clips {output['clipped_samples']} | "
            f"sha256 {output['sha256']}"
        )


if __name__ == "__main__":
    main()
