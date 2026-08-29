"""Render Batch 6 enriched SFZ instrument and layered ensemble demos.

This is a standalone, CPU-only presentation renderer.  It uses only the
existing allowlisted instrument catalog, sfizz_render, NumPy, and
pedalboard.Reverb.  It does not touch the product provider/DTO stack and does
not download samples or impulse responses.
"""

from __future__ import annotations

import argparse
from datetime import datetime, timezone
import hashlib
import json
import math
import os
from pathlib import Path
import re
import struct
import sys
import uuid

import numpy as np
import pedalboard
from pedalboard import Pedalboard, Reverb
from pedalboard.io import AudioFile

from sfizz_render import DEFAULT_CATALOG, DEFAULT_SFIZZ, load_catalog, render


BASE = Path(__file__).resolve().parent
DEFAULT_DEMOS_V2 = BASE / "demos-v2"
DEFAULT_ENSEMBLES = BASE / "ensemble-demos"
V1_DEMOS = BASE / "demos"
PPQ = 480
SAMPLE_RATE = 48_000


REVERB_PRESETS: dict[str, dict[str, float]] = {
    "warm_room": {
        "room_size": 0.48,
        "damping": 0.64,
        "wet_level": 0.22,
        "dry_level": 0.82,
        "width": 1.0,
        "freeze_mode": 0.0,
        "tail_seconds": 2.6,
    },
    "chamber": {
        "room_size": 0.62,
        "damping": 0.58,
        "wet_level": 0.27,
        "dry_level": 0.79,
        "width": 1.0,
        "freeze_mode": 0.0,
        "tail_seconds": 3.2,
    },
    "scoring_stage": {
        "room_size": 0.76,
        "damping": 0.54,
        "wet_level": 0.30,
        "dry_level": 0.76,
        "width": 1.0,
        "freeze_mode": 0.0,
        "tail_seconds": 4.2,
    },
    "large_hall": {
        "room_size": 0.88,
        "damping": 0.50,
        "wet_level": 0.34,
        "dry_level": 0.72,
        "width": 1.0,
        "freeze_mode": 0.0,
        "tail_seconds": 5.2,
    },
    "ethereal_hall": {
        "room_size": 0.92,
        "damping": 0.68,
        "wet_level": 0.38,
        "dry_level": 0.68,
        "width": 1.0,
        "freeze_mode": 0.0,
        "tail_seconds": 6.0,
    },
    "percussion_room": {
        "room_size": 0.42,
        "damping": 0.70,
        "wet_level": 0.18,
        "dry_level": 0.86,
        "width": 0.90,
        "freeze_mode": 0.0,
        "tail_seconds": 2.4,
    },
}


# Every pitch stays inside the key range already proven by the v1 render.  The
# chord arrays include octave reinforcement and complete triad/seventh colour;
# they are accompaniment textures, never lead melodies.
SINGLE_SPECS: dict[str, dict[str, object]] = {
    "grand-piano-bed": {
        "kind": "sustain_pulse",
        "tempo_bpm": 80,
        "bars": 8,
        "chords": [
            [48, 55, 60, 64, 71, 74],
            [45, 52, 57, 60, 64, 69],
            [53, 60, 65, 69, 72, 76],
            [47, 55, 59, 62, 67, 74],
        ],
        "velocities": [58, 66, 62, 72, 64, 75, 68, 60],
        "reverb": "chamber",
        "stereo_width": 1.18,
        "decorrelation": 0.08,
        "context": "Warm six-voice piano chord bed with octave support and gentle mid-bar reinforcement.",
        "voicing": "six-note C/Am/F/G family voicings across bass, fifth, seventh/ninth and upper octave",
    },
    "electric-piano-cp80": {
        "kind": "half_note_comp",
        "tempo_bpm": 84,
        "bars": 8,
        "chords": [
            [45, 52, 57, 60, 64, 69],
            [48, 55, 60, 64, 67, 71],
            [50, 57, 62, 65, 69, 74],
            [47, 54, 59, 62, 66, 71],
        ],
        "velocities": [52, 61, 56, 66, 59, 69, 63, 55],
        "reverb": "warm_room",
        "stereo_width": 1.22,
        "decorrelation": 0.10,
        "context": "Full CP80 comping bed with sustained half-note voicings and alternating dynamics.",
        "voicing": "six-note seventh/add-tone voicings with octave roots and separated upper colour",
    },
    "organ-quiet": {
        "kind": "sustain",
        "tempo_bpm": 76,
        "bars": 8,
        "chords": [
            [48, 55, 60, 64, 67, 72],
            [45, 52, 57, 60, 64, 69],
            [50, 57, 62, 65, 69, 74],
            [43, 50, 55, 59, 62, 67],
        ],
        "velocities": [48, 54, 51, 59, 55, 62, 58, 50],
        "reverb": "chamber",
        "stereo_width": 1.16,
        "decorrelation": 0.07,
        "context": "Quiet organ foundation with complete sustained voicings and slow dynamic breathing.",
        "voicing": "six-note two-octave organ bed; roots, fifths and chord colour remain continuously supported",
    },
    "strings-section-sustain": {
        "kind": "sustain",
        "tempo_bpm": 78,
        "bars": 8,
        "chords": [
            [55, 60, 64, 67, 72, 76],
            [57, 60, 64, 69, 72, 76],
            [57, 60, 65, 69, 72, 77],
            [55, 59, 62, 67, 71, 74],
        ],
        "velocities": [50, 57, 54, 64, 58, 69, 62, 53],
        "reverb": "scoring_stage",
        "stereo_width": 1.30,
        "decorrelation": 0.11,
        "context": "Six-voice sustained violin-section pad with long note values and an eight-bar swell arc.",
        "voicing": "section chords distributed across two octaves with no singled-out top-line melody",
    },
    "strings-section-pizzicato": {
        "kind": "quarter_pulse",
        "tempo_bpm": 92,
        "bars": 8,
        "chords": [
            [55, 62, 67, 71, 74],
            [57, 64, 69, 72, 76],
            [58, 65, 70, 74, 77],
            [55, 62, 67, 72, 76],
        ],
        "velocities": [50, 64, 55, 70, 58, 74, 62, 52],
        "reverb": "chamber",
        "stereo_width": 1.28,
        "decorrelation": 0.12,
        "context": "Layered pizzicato chord pulse with strong/weak beat velocity movement and repeated-note variation.",
        "voicing": "five-note section chords; full downbeats and three-note inner pulses alternate",
    },
    "brass-horn-section": {
        "kind": "sustain",
        "tempo_bpm": 80,
        "bars": 8,
        "chords": [
            [43, 50, 55, 59, 62, 67],
            [45, 52, 57, 60, 64, 69],
            [41, 48, 53, 57, 60, 65],
            [43, 50, 55, 59, 62, 67],
        ],
        "velocities": [46, 54, 50, 61, 56, 68, 63, 49],
        "reverb": "scoring_stage",
        "stereo_width": 1.24,
        "decorrelation": 0.09,
        "context": "Low-to-mid horn choir bed with six-note swells intended only for orchestral support.",
        "voicing": "root/fifth/octave horn choir with third and seventh colour in the middle register",
    },
    "woodwind-clarinet-layer": {
        "kind": "sustain",
        "tempo_bpm": 82,
        "bars": 8,
        "chords": [
            [50, 55, 58, 62, 67],
            [52, 57, 60, 64, 69],
            [53, 58, 62, 65, 70],
            [50, 55, 59, 62, 67],
        ],
        "velocities": [44, 51, 48, 57, 53, 62, 58, 47],
        "reverb": "chamber",
        "stereo_width": 1.20,
        "decorrelation": 0.08,
        "context": "Five-voice clarinet harmony layer, voiced as a blended woodwind pad rather than a solo.",
        "voicing": "close-position triad/seventh voicings doubled at the fifth across the section range",
    },
    "timpani-roll-bed": {
        "kind": "timpani_roll",
        "tempo_bpm": 84,
        "bars": 8,
        "pitches": [42, 49, 46, 54],
        "velocities": [44, 51, 48, 58, 54, 66, 61, 72],
        "reverb": "large_hall",
        "stereo_width": 1.18,
        "decorrelation": 0.08,
        "context": "Overlapping low timpani roll bed in fifth/octave groupings with a controlled crescendo arc.",
        "voicing": "paired sampled rolls alternate low support pitches; no isolated cinematic hit is exposed",
    },
    "concert-harp": {
        "kind": "arpeggio_texture",
        "tempo_bpm": 84,
        "bars": 8,
        "chords": [
            [40, 48, 55, 60, 64, 67, 72],
            [45, 52, 57, 60, 64, 69, 76],
            [41, 48, 53, 57, 60, 65, 72],
            [43, 50, 55, 59, 62, 67, 74],
        ],
        "velocities": [46, 56, 50, 61, 53, 65, 58, 48],
        "reverb": "scoring_stage",
        "stereo_width": 1.34,
        "decorrelation": 0.14,
        "context": "Two-octave rolling harp harmony used as a continuous accompaniment texture.",
        "voicing": "seven-note broken chords with alternating direction and recurring bass/fifth anchors",
    },
    "marimba-layer": {
        "kind": "half_note_comp",
        "tempo_bpm": 92,
        "bars": 8,
        "chords": [
            [48, 55, 60, 64, 67],
            [45, 52, 57, 60, 64],
            [53, 60, 65, 69, 72],
            [47, 55, 59, 62, 67],
        ],
        "velocities": [50, 63, 55, 69, 58, 73, 65, 52],
        "reverb": "warm_room",
        "stereo_width": 1.26,
        "decorrelation": 0.12,
        "context": "Five-note marimba harmonic pulse with alternating accents for a mixed rhythmic layer.",
        "voicing": "root/fifth/octave support plus inner chord tones; no lead phrase",
    },
    "glockenspiel-accent": {
        "kind": "accent_chords",
        "tempo_bpm": 80,
        "bars": 8,
        "chords": [
            [72, 79, 84, 88],
            [69, 76, 81, 84],
            [77, 84, 89, 93],
            [71, 79, 83, 86],
        ],
        "velocities": [42, 51, 47, 58, 52, 63, 57, 45],
        "reverb": "scoring_stage",
        "stereo_width": 1.38,
        "decorrelation": 0.14,
        "context": "Sparse four-note glockenspiel chord sparkles marking ensemble transitions, never a melody.",
        "voicing": "high-register root/fifth/octave chord clusters struck only at phrase edges",
    },
    "vibraphone-bed": {
        "kind": "sustain_pulse",
        "tempo_bpm": 76,
        "bars": 8,
        "chords": [
            [53, 60, 65, 69, 72, 77],
            [55, 62, 67, 71, 74, 79],
            [57, 64, 69, 72, 76, 81],
            [53, 60, 65, 69, 74, 77],
        ],
        "velocities": [42, 49, 46, 55, 51, 59, 54, 44],
        "reverb": "ethereal_hall",
        "stereo_width": 1.36,
        "decorrelation": 0.15,
        "context": "Soft-mallet six-note vibraphone pad with long decays and gentle harmonic reinforcement.",
        "voicing": "wide six-note chord bed with fifth and octave support, no exposed top voice",
    },
    "timpani-hit-accent": {
        "kind": "timpani_hits",
        "tempo_bpm": 92,
        "bars": 8,
        "pitches": [42, 49, 46, 54],
        "velocities": [50, 64, 55, 71, 60, 78, 68, 84],
        "reverb": "scoring_stage",
        "stereo_width": 1.16,
        "decorrelation": 0.07,
        "context": "Layered timpani downbeat/fifth pattern with velocity arcs and round-robin retriggers.",
        "voicing": "paired low/fifth support hits and octave reinforcement used as mixed orchestral accents",
    },
    "snare-rhythm-layer": {
        "kind": "snare_pattern",
        "tempo_bpm": 96,
        "bars": 8,
        "pitches": [60],
        "velocities": [42, 58, 48, 66, 52, 72, 60, 78],
        "reverb": "percussion_room",
        "stereo_width": 1.20,
        "decorrelation": 0.09,
        "context": "Backbeat, ghost-note and short transition-roll snare layer with varied velocity/round-robin hits.",
        "voicing": "ensemble rhythm support; repeated center hits are varied in timing density and velocity",
    },
    "cymbal-swell-accent": {
        "kind": "cymbal_swells",
        "tempo_bpm": 88,
        "bars": 8,
        "pitches": [66, 68],
        "velocities": [48, 58, 52, 66, 57, 74, 64, 82],
        "reverb": "large_hall",
        "stereo_width": 1.42,
        "decorrelation": 0.16,
        "context": "Overlapping suspended-cymbal swells and grouped phrase-edge impacts for transition support.",
        "voicing": "layered swell/impact articulations only; no isolated audition-style one-shot",
    },
    "choir-pad": {
        "kind": "sustain",
        "tempo_bpm": 72,
        "bars": 8,
        "chords": [
            [48, 55, 60, 64, 67, 72],
            [45, 52, 57, 60, 64, 69],
            [50, 55, 59, 62, 67, 71],
            [48, 55, 60, 64, 67, 72],
        ],
        "velocities": [40, 47, 44, 53, 49, 58, 54, 43],
        "reverb": "ethereal_hall",
        "stereo_width": 1.40,
        "decorrelation": 0.15,
        "context": "SSO mixed-chorus six-voice background pad; sampled choir remains a non-lyrical bed only.",
        "voicing": "six-note mixed-chorus harmony across two octaves with no lead singer or exposed line",
    },
}


SCENES: dict[str, dict[str, object]] = {
    "warm-layered-underscore": {
        "title": "Warm layered underscore",
        "context": "Warm domestic/story underscore: piano harmony bed, sustained strings and blended clarinet choir.",
        "tempo_bpm": 80,
        "bars": 12,
        "key_center": "C major / A minor",
        "reverb": "scoring_stage",
        "stems": [
            {"instrument_id": "grand-piano-bed", "role": "harmonic bed", "target_rms_dbfs": -23.0, "pan": -0.08, "width": 1.16},
            {"instrument_id": "strings-section-sustain", "role": "warm sustained body", "target_rms_dbfs": -25.0, "pan": 0.10, "width": 1.34},
            {"instrument_id": "woodwind-clarinet-layer", "role": "soft upper-mid glue", "target_rms_dbfs": -29.0, "pan": 0.24, "width": 1.18},
        ],
        "mix_note": "Piano leads harmonic readability, strings supply sustained mass, clarinet stays 4-6 dB behind as colour.",
    },
    "epic-orchestral-build": {
        "title": "Epic orchestral build",
        "context": "Three-stage battle build with continuous string bed, rhythmic pizzicato, horn choir, timpani roll/hits and cymbal lift.",
        "tempo_bpm": 96,
        "bars": 12,
        "key_center": "D minor",
        "reverb": "large_hall",
        "stems": [
            {"instrument_id": "strings-section-sustain", "role": "continuous harmonic pressure", "target_rms_dbfs": -25.0, "pan": -0.14, "width": 1.36},
            {"instrument_id": "strings-section-pizzicato", "role": "rhythmic motion", "target_rms_dbfs": -30.0, "pan": 0.20, "width": 1.28},
            {"instrument_id": "brass-horn-section", "role": "mid/late-stage weight", "target_rms_dbfs": -25.5, "pan": 0.08, "width": 1.22},
            {"instrument_id": "timpani-roll-bed", "role": "low build and transition roll", "target_rms_dbfs": -26.0, "pan": 0.0, "width": 1.12},
            {"instrument_id": "timpani-hit-accent", "role": "downbeat reinforcement", "target_rms_dbfs": -28.0, "pan": -0.05, "width": 1.10},
            {"instrument_id": "cymbal-swell-accent", "role": "phrase lift and climax edge", "target_rms_dbfs": -32.0, "pan": 0.14, "width": 1.42},
        ],
        "mix_note": "Low percussion stays centered, string families split gently, horns stay near center, cymbal energy is wide and restrained.",
    },
    "atmospheric-shimmer-bed": {
        "title": "Atmospheric shimmer bed",
        "context": "Slow exploration ambience using a string pad, rolling harp, soft vibraphone harmony and sparse glock chord sparkles.",
        "tempo_bpm": 68,
        "bars": 12,
        "key_center": "D modal / suspended",
        "reverb": "ethereal_hall",
        "stems": [
            {"instrument_id": "strings-section-sustain", "role": "continuous quiet pad", "target_rms_dbfs": -30.0, "pan": -0.18, "width": 1.40},
            {"instrument_id": "concert-harp", "role": "flowing harmonic texture", "target_rms_dbfs": -27.0, "pan": 0.24, "width": 1.32},
            {"instrument_id": "vibraphone-bed", "role": "soft glassy body", "target_rms_dbfs": -29.0, "pan": 0.10, "width": 1.38},
            {"instrument_id": "glockenspiel-accent", "role": "sparse phrase-edge sparkle", "target_rms_dbfs": -35.0, "pan": 0.36, "width": 1.46},
        ],
        "mix_note": "The pad never drops out; harp carries motion while mallets remain quiet, wide and non-soloistic.",
    },
}


def _vlq(value: int) -> bytes:
    if value < 0:
        raise ValueError("MIDI delta cannot be negative")
    encoded = [value & 0x7F]
    value >>= 7
    while value:
        encoded.append(0x80 | (value & 0x7F))
        value >>= 7
    return bytes(reversed(encoded))


def _note(
    events: list[tuple[int, int, bytes]],
    start: int,
    duration: int,
    pitch: int,
    velocity: int,
    channel: int = 0,
) -> None:
    pitch = max(0, min(127, int(pitch)))
    velocity = max(1, min(127, int(velocity)))
    duration = max(1, int(duration))
    events.append((int(start), 1, bytes((0x90 | channel, pitch, velocity))))
    events.append((int(start) + duration, 0, bytes((0x80 | channel, pitch, 0))))


def _add_chord(
    events: list[tuple[int, int, bytes]],
    start: int,
    duration: int,
    chord: list[int],
    velocity: int,
    *,
    spread_ticks: int = 0,
) -> None:
    offsets = (-4, -2, 0, 1, 2, 3, 4, 5)
    for index, pitch in enumerate(chord):
        _note(
            events,
            start + index * spread_ticks,
            max(1, duration - index * spread_ticks),
            pitch,
            velocity + offsets[index % len(offsets)],
        )


def _event_stats(events: list[tuple[int, int, bytes]]) -> dict[str, object]:
    note_events = [
        (tick, order, payload)
        for tick, order, payload in events
        if payload[0] & 0xF0 in {0x80, 0x90}
    ]
    velocities = [payload[2] for _, _, payload in note_events if payload[0] & 0xF0 == 0x90 and payload[2] > 0]
    active = 0
    maximum = 0
    for _, _, payload in sorted(note_events, key=lambda item: (item[0], item[1])):
        if payload[0] & 0xF0 == 0x90 and payload[2] > 0:
            active += 1
            maximum = max(maximum, active)
        else:
            active = max(0, active - 1)
    return {
        "note_on_count": len(velocities),
        "velocity_range": [min(velocities), max(velocities)] if velocities else None,
        "max_simultaneous_notes": maximum,
    }


def _write_midi(
    path: Path,
    name: str,
    tempo_bpm: int,
    events: list[tuple[int, int, bytes]],
    end_tick: int,
) -> dict[str, object]:
    track = bytearray()
    encoded_name = name.encode("ascii", errors="replace")
    track.extend(_vlq(0) + b"\xff\x03" + _vlq(len(encoded_name)) + encoded_name)
    tempo = round(60_000_000 / tempo_bpm)
    track.extend(_vlq(0) + b"\xff\x51\x03" + tempo.to_bytes(3, "big"))
    track.extend(_vlq(0) + b"\xff\x58\x04\x04\x02\x18\x08")
    previous_tick = 0
    for tick, order, payload in sorted(events, key=lambda item: (item[0], item[1])):
        track.extend(_vlq(tick - previous_tick) + payload)
        previous_tick = tick
    track.extend(_vlq(max(0, end_tick - previous_tick)) + b"\xff\x2f\x00")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(
        b"MThd"
        + struct.pack(">IHHH", 6, 0, 1, PPQ)
        + b"MTrk"
        + struct.pack(">I", len(track))
        + track
    )
    return _event_stats(events)


def _read_vlq(data: bytes, position: int) -> tuple[int, int]:
    value = 0
    while True:
        if position >= len(data):
            raise ValueError("truncated MIDI variable-length quantity")
        current = data[position]
        position += 1
        value = (value << 7) | (current & 0x7F)
        if current & 0x80 == 0:
            return value, position


def _read_midi_stats(path: Path) -> dict[str, object]:
    """Read the small v1 reference MIDI files without adding a MIDI dependency."""

    data = path.read_bytes()
    if len(data) < 14 or data[:4] != b"MThd":
        raise ValueError(f"invalid MIDI header: {path}")
    header_length = struct.unpack(">I", data[4:8])[0]
    if header_length < 6 or 8 + header_length > len(data):
        raise ValueError(f"invalid MIDI header length: {path}")
    track_count = struct.unpack(">H", data[10:12])[0]
    position = 8 + header_length
    note_events: list[tuple[int, int, bytes]] = []
    maximum_tick = 0
    for _ in range(track_count):
        if position + 8 > len(data) or data[position : position + 4] != b"MTrk":
            raise ValueError(f"missing MIDI track chunk: {path}")
        track_length = struct.unpack(">I", data[position + 4 : position + 8])[0]
        position += 8
        track_end = position + track_length
        if track_end > len(data):
            raise ValueError(f"truncated MIDI track: {path}")
        tick = 0
        running_status: int | None = None
        while position < track_end:
            delta, position = _read_vlq(data, position)
            tick += delta
            maximum_tick = max(maximum_tick, tick)
            if position >= track_end:
                raise ValueError(f"truncated MIDI event: {path}")
            status = data[position]
            if status & 0x80:
                position += 1
                if status < 0xF0:
                    running_status = status
            elif running_status is not None:
                status = running_status
            else:
                raise ValueError(f"MIDI running status without prior status: {path}")
            if status == 0xFF:
                if position >= track_end:
                    raise ValueError(f"truncated MIDI meta event: {path}")
                position += 1  # meta type
                length, position = _read_vlq(data, position)
                position += length
            elif status in {0xF0, 0xF7}:
                length, position = _read_vlq(data, position)
                position += length
            else:
                kind = status & 0xF0
                length = 1 if kind in {0xC0, 0xD0} else 2
                if position + length > track_end:
                    raise ValueError(f"truncated MIDI channel event: {path}")
                payload = bytes((status,)) + data[position : position + length]
                position += length
                if kind in {0x80, 0x90}:
                    order = 0 if kind == 0x80 or payload[2] == 0 else 1
                    note_events.append((tick, order, payload))
        position = track_end
    return {**_event_stats(note_events), "end_tick": maximum_tick}


def _single_events(spec: dict[str, object]) -> tuple[list[tuple[int, int, bytes]], int]:
    events: list[tuple[int, int, bytes]] = []
    kind = str(spec["kind"])
    bars = int(spec["bars"])
    velocities = list(spec["velocities"])
    chords = spec.get("chords")
    pitches = spec.get("pitches")

    if kind in {"sustain", "sustain_pulse", "half_note_comp", "quarter_pulse", "arpeggio_texture", "accent_chords"}:
        assert isinstance(chords, list)
    if kind in {"timpani_roll", "timpani_hits", "snare_pattern", "cymbal_swells"}:
        assert isinstance(pitches, list)

    for bar in range(bars):
        start = bar * 4 * PPQ
        velocity = int(velocities[bar % len(velocities)])
        if kind == "sustain":
            chord = list(chords[bar % len(chords)])
            _add_chord(events, start, 4 * PPQ - 48, chord, velocity, spread_ticks=3)
        elif kind == "sustain_pulse":
            chord = list(chords[bar % len(chords)])
            _add_chord(events, start, 4 * PPQ - 54, chord, velocity, spread_ticks=3)
            support = [chord[0], chord[1], chord[-2]]
            _add_chord(events, start + 2 * PPQ, int(1.75 * PPQ), support, velocity - 8)
        elif kind == "half_note_comp":
            chord = list(chords[bar % len(chords)])
            _add_chord(events, start, int(1.88 * PPQ), chord, velocity, spread_ticks=2)
            _add_chord(events, start + 2 * PPQ, int(1.82 * PPQ), chord, velocity - 6, spread_ticks=2)
        elif kind == "quarter_pulse":
            chord = list(chords[bar % len(chords)])
            for beat in range(4):
                pulse = chord if beat in {0, 2} else [chord[1], chord[2], chord[-1]]
                accent = velocity + (7 if beat == 0 else 2 if beat == 2 else -7)
                _add_chord(events, start + beat * PPQ, int(0.72 * PPQ), pulse, accent)
        elif kind == "arpeggio_texture":
            chord = list(chords[bar % len(chords)])
            order = chord if bar % 2 == 0 else list(reversed(chord))
            for step in range(8):
                pitch = order[step % len(order)]
                _note(events, start + step * PPQ // 2, int(0.72 * PPQ), pitch, velocity + (4 if step in {0, 4} else -4))
            _note(events, start, int(1.8 * PPQ), chord[0], velocity - 3)
            _note(events, start + 2 * PPQ, int(1.8 * PPQ), chord[1], velocity - 6)
        elif kind == "accent_chords":
            if bar in {1, 3, 5, 7}:
                chord = list(chords[(bar // 2) % len(chords)])
                _add_chord(events, start + 2 * PPQ, int(1.35 * PPQ), chord, velocity, spread_ticks=4)
                _add_chord(events, start + 3 * PPQ, int(0.65 * PPQ), chord[1:], velocity - 9)
        elif kind == "timpani_roll":
            low = int(pitches[(bar // 2) % len(pitches)])
            fifth = int(pitches[((bar // 2) + 1) % len(pitches)])
            _note(events, start, 4 * PPQ - 40, low, velocity)
            if bar % 2 == 1:
                _note(events, start + PPQ // 3, 3 * PPQ, fifth, velocity - 8)
        elif kind == "timpani_hits":
            low = int(pitches[bar % len(pitches)])
            fifth = int(pitches[(bar + 1) % len(pitches)])
            _note(events, start, int(0.92 * PPQ), low, velocity)
            _note(events, start + PPQ // 12, int(0.82 * PPQ), fifth, velocity - 11)
            _note(events, start + 2 * PPQ, int(0.78 * PPQ), fifth, velocity - 9)
            if bar in {3, 7}:
                _note(events, start + 3 * PPQ, int(0.72 * PPQ), low, velocity + 5)
        elif kind == "snare_pattern":
            pitch = int(pitches[0])
            _note(events, start + PPQ, PPQ // 5, pitch, velocity)
            _note(events, start + PPQ + PPQ // 18, PPQ // 6, pitch, velocity - 12)
            _note(events, start + 3 * PPQ, PPQ // 5, pitch, velocity + 7)
            _note(events, start + 3 * PPQ + PPQ // 18, PPQ // 6, pitch, velocity - 7)
            _note(events, start + int(2.5 * PPQ), PPQ // 6, pitch, velocity - 15)
            if bar in {3, 7}:
                for step in range(4):
                    _note(events, start + 3 * PPQ + step * PPQ // 4, PPQ // 8, pitch, velocity - 8 + step * 5)
        elif kind == "cymbal_swells":
            swell, hit = (int(value) for value in pitches)
            if bar in {0, 3, 6}:
                _note(events, start, 4 * PPQ - 30, swell, velocity)
            if bar in {3, 7}:
                _note(events, start + 3 * PPQ, int(0.9 * PPQ), hit, velocity + 8)
        else:
            raise ValueError(f"unsupported enriched kind: {kind}")

    return events, bars * 4 * PPQ + 2 * PPQ


def _read_audio(path: Path) -> np.ndarray:
    with AudioFile(str(path)) as handle:
        if int(handle.samplerate) != SAMPLE_RATE:
            raise RuntimeError(f"unexpected sample rate for {path}: {handle.samplerate}")
        audio = handle.read(handle.frames).astype(np.float32, copy=False)
    if audio.ndim == 1:
        audio = audio[np.newaxis, :]
    if audio.shape[0] == 1:
        audio = np.repeat(audio, 2, axis=0)
    if audio.shape[0] != 2:
        raise RuntimeError(f"expected mono/stereo WAV, got {audio.shape[0]} channels: {path}")
    return audio


def _write_audio(path: Path, audio: np.ndarray) -> None:
    if audio.shape[0] != 2 or audio.shape[1] < 1:
        raise ValueError("output audio must be a non-empty stereo array")
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_name(f".{path.stem}.{uuid.uuid4().hex}.partial.wav")
    try:
        with AudioFile(
            str(temporary),
            "w",
            samplerate=SAMPLE_RATE,
            num_channels=2,
            bit_depth=24,
        ) as handle:
            handle.write(np.clip(audio, -1.0, 1.0).astype(np.float32, copy=False))
        os.replace(temporary, path)
    finally:
        if temporary.exists():
            temporary.unlink()


def _db(value: float) -> float:
    return 20.0 * math.log10(max(value, 1.0e-12))


def _gain(audio: np.ndarray, gain_db: float) -> np.ndarray:
    return audio * np.float32(10.0 ** (gain_db / 20.0))


def _stereoize(
    audio: np.ndarray,
    *,
    width: float,
    decorrelation: float,
    delay_ms: float = 11.0,
    maximum_side_to_mid: float = 0.70,
) -> tuple[np.ndarray, dict[str, object]]:
    mid = (audio[0] + audio[1]) * np.float32(0.5)
    side = (audio[0] - audio[1]) * np.float32(0.5)
    mid_rms = float(np.sqrt(np.mean(mid.astype(np.float64) ** 2) + 1.0e-20))
    side_rms = float(np.sqrt(np.mean(side.astype(np.float64) ** 2) + 1.0e-20))
    existing_ratio = side_rms / max(mid_rms, 1.0e-12)
    derived_used = existing_ratio < 0.08 and decorrelation > 0.0
    if derived_used:
        delay = max(1, round(SAMPLE_RATE * delay_ms / 1000.0))
        derived = np.zeros_like(mid)
        derived[delay:] = mid[:-delay] - mid[delay:]
        derived_rms = float(np.sqrt(np.mean(derived.astype(np.float64) ** 2) + 1.0e-20))
        desired_rms = mid_rms * decorrelation
        if derived_rms > 1.0e-10:
            side = side + derived * np.float32(desired_rms / derived_rms)
    pre_width_side_rms = float(np.sqrt(np.mean(side.astype(np.float64) ** 2) + 1.0e-20))
    pre_width_ratio = pre_width_side_rms / max(mid_rms, 1.0e-12)
    effective_width = width
    if pre_width_ratio * effective_width > maximum_side_to_mid:
        effective_width = maximum_side_to_mid / max(pre_width_ratio, 1.0e-12)
    side = side * np.float32(effective_width)
    output = np.stack((mid + side, mid - side)).astype(np.float32, copy=False)
    return output, {
        "method": "mid_side_width_with_conditional_short_delay_decorrelation",
        "requested_width_multiplier": width,
        "effective_width_multiplier": round(effective_width, 6),
        "maximum_side_to_mid_db": round(_db(maximum_side_to_mid), 3),
        "decorrelation_target_side_to_mid": decorrelation,
        "decorrelation_delay_ms": delay_ms,
        "derived_side_used": derived_used,
        "input_side_to_mid_db": round(_db(existing_ratio), 3),
        "mono_sum_preserved": True,
    }


def _pan(audio: np.ndarray, pan: float) -> np.ndarray:
    pan = max(-1.0, min(1.0, pan))
    angle = (pan + 1.0) * math.pi / 4.0
    left = math.cos(angle) * math.sqrt(2.0)
    right = math.sin(angle) * math.sqrt(2.0)
    output = audio.copy()
    output[0] *= np.float32(left)
    output[1] *= np.float32(right)
    return output


def _peak_guard(audio: np.ndarray, target_peak_dbfs: float) -> tuple[np.ndarray, float]:
    peak = float(np.max(np.abs(audio)))
    target = 10.0 ** (target_peak_dbfs / 20.0)
    if peak <= 1.0e-12 or peak <= target:
        return audio, 0.0
    gain_db = _db(target / peak)
    return _gain(audio, gain_db), gain_db


def _normalize_peak(audio: np.ndarray, target_peak_dbfs: float) -> tuple[np.ndarray, float]:
    peak = float(np.max(np.abs(audio)))
    if peak <= 1.0e-12:
        raise RuntimeError("cannot normalize silent audio")
    target = 10.0 ** (target_peak_dbfs / 20.0)
    gain_db = _db(target / peak)
    return _gain(audio, gain_db), gain_db


def _normalize_rms(audio: np.ndarray, target_rms_dbfs: float) -> tuple[np.ndarray, float]:
    rms = float(np.sqrt(np.mean(audio.astype(np.float64) ** 2) + 1.0e-20))
    if rms <= 1.0e-10:
        raise RuntimeError("cannot RMS-normalize silent stem")
    gain_db = target_rms_dbfs - _db(rms)
    return _gain(audio, gain_db), gain_db


def _pad(audio: np.ndarray, frames: int) -> np.ndarray:
    if audio.shape[1] >= frames:
        return audio[:, :frames]
    return np.pad(audio, ((0, 0), (0, frames - audio.shape[1])))


def _limit_side(audio: np.ndarray, maximum_side_to_mid: float) -> tuple[np.ndarray, dict[str, object]]:
    mid = (audio[0] + audio[1]) * np.float32(0.5)
    side = (audio[0] - audio[1]) * np.float32(0.5)
    mid_rms = float(np.sqrt(np.mean(mid.astype(np.float64) ** 2) + 1.0e-20))
    side_rms = float(np.sqrt(np.mean(side.astype(np.float64) ** 2) + 1.0e-20))
    ratio = side_rms / max(mid_rms, 1.0e-12)
    applied = ratio > maximum_side_to_mid
    side_gain = maximum_side_to_mid / ratio if applied else 1.0
    side *= np.float32(side_gain)
    return np.stack((mid + side, mid - side)).astype(np.float32, copy=False), {
        "maximum_side_to_mid_db": round(_db(maximum_side_to_mid), 3),
        "input_side_to_mid_db": round(_db(ratio), 3),
        "side_gain_db": round(_db(side_gain), 3),
        "limit_applied": applied,
        "mono_sum_preserved": True,
    }


def _apply_reverb(audio: np.ndarray, preset_name: str) -> tuple[np.ndarray, dict[str, object]]:
    preset = dict(REVERB_PRESETS[preset_name])
    tail_seconds = float(preset.pop("tail_seconds"))
    padded = np.pad(audio, ((0, 0), (0, round(tail_seconds * SAMPLE_RATE))))
    board = Pedalboard([Reverb(**preset)])
    wet = board(padded, SAMPLE_RATE, reset=True).astype(np.float32, copy=False)
    wet, side_limit = _limit_side(wet, 0.82)
    wet, peak_gain_db = _peak_guard(wet, -1.5)
    return wet, {
        "processor": "pedalboard.Reverb",
        "pedalboard_version": pedalboard.__version__,
        "algorithm": "FreeVerb-style algorithmic stereo reverb",
        "external_ir": None,
        "preset": preset_name,
        "parameters": preset,
        "tail_seconds": tail_seconds,
        "post_reverb_side_limit": side_limit,
        "post_reverb_peak_guard_db": round(peak_gain_db, 3),
    }


def _audio_metrics(audio: np.ndarray) -> dict[str, object]:
    peak = float(np.max(np.abs(audio)))
    rms = float(np.sqrt(np.mean(audio.astype(np.float64) ** 2) + 1.0e-20))
    mid = (audio[0] + audio[1]) * 0.5
    side = (audio[0] - audio[1]) * 0.5
    mid_rms = float(np.sqrt(np.mean(mid.astype(np.float64) ** 2) + 1.0e-20))
    side_rms = float(np.sqrt(np.mean(side.astype(np.float64) ** 2) + 1.0e-20))
    left = audio[0].astype(np.float64)
    right = audio[1].astype(np.float64)
    denominator = float(np.sqrt(np.sum(left * left) * np.sum(right * right)))
    correlation = float(np.sum(left * right) / denominator) if denominator > 1.0e-20 else 1.0
    block = 2048
    mono = (np.abs(audio[0]) + np.abs(audio[1])) * 0.5
    usable = mono[: (mono.size // block) * block]
    if usable.size:
        block_rms = np.sqrt(np.mean(usable.reshape(-1, block).astype(np.float64) ** 2, axis=1))
        threshold = max(peak * 0.01, 10.0 ** (-60.0 / 20.0))
        active_ratio = float(np.mean(block_rms >= threshold))
    else:
        active_ratio = 0.0
    return {
        "duration_seconds": round(audio.shape[1] / SAMPLE_RATE, 3),
        "peak_dbfs": round(_db(peak), 3),
        "rms_dbfs": round(_db(rms), 3),
        "peak_normalized_rms_dbfs": round(_db(rms / max(peak, 1.0e-12)), 3),
        "crest_db": round(_db(peak / max(rms, 1.0e-12)), 3),
        "side_to_mid_db": round(_db(side_rms / max(mid_rms, 1.0e-12)), 3),
        "stereo_correlation": round(correlation, 5),
        "active_block_ratio": round(active_ratio, 5),
    }


def _file_record(path: Path) -> dict[str, object]:
    data = path.read_bytes()
    return {
        "path": path.relative_to(BASE).as_posix(),
        "bytes": len(data),
        "sha256": hashlib.sha256(data).hexdigest(),
    }


def _write_manifest(path: Path, payload: dict[str, object]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_name(f".{path.name}.partial")
    temporary.write_text(json.dumps(payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    os.replace(temporary, path)


def _sfz_capabilities(sfz_path: Path) -> dict[str, object]:
    text = sfz_path.read_text(encoding="utf-8", errors="ignore")
    counts = {
        opcode: len(re.findall(r"(?<!\w)" + re.escape(opcode) + r"\s*=", text, re.IGNORECASE))
        for opcode in ("lovel", "hivel", "seq_length", "seq_position", "lorand", "hirand")
    }
    return {
        "velocity_layer_opcodes_detected": counts["lovel"] + counts["hivel"],
        "round_robin_sequence_opcodes_detected": counts["seq_length"] + counts["seq_position"],
        "random_layer_opcodes_detected": counts["lorand"] + counts["hirand"],
        "varying_velocity_midi_used": True,
        "repeated_note_triggering_used": True,
        "activation_note": "Velocity and repeated note-ons are authored in MIDI; actual layer selection remains governed by the mapped SFZ patch.",
    }


def _comparison(
    v1_audio: dict[str, object] | None,
    v1_midi: dict[str, object] | None,
    v2_midi: dict[str, object],
    dry: dict[str, object],
    wet: dict[str, object],
) -> dict[str, object]:
    if v1_audio is None or v1_midi is None:
        return {"v1_available": False}
    note_delta = int(v2_midi["note_on_count"]) - int(v1_midi["note_on_count"])
    polyphony_delta = int(v2_midi["max_simultaneous_notes"]) - int(v1_midi["max_simultaneous_notes"])
    return {
        "v1_available": True,
        "arrangement": {
            "v1": v1_midi,
            "v2": v2_midi,
            "note_on_count_delta": note_delta,
            "max_simultaneous_notes_delta": polyphony_delta,
            "density_increased": note_delta > 0 and polyphony_delta >= 0,
        },
        "audio_proxies": {
            "dry_peak_normalized_rms_delta_db": round(float(dry["peak_normalized_rms_dbfs"]) - float(v1_audio["peak_normalized_rms_dbfs"]), 3),
            "wet_peak_normalized_rms_delta_db": round(float(wet["peak_normalized_rms_dbfs"]) - float(v1_audio["peak_normalized_rms_dbfs"]), 3),
            "dry_side_to_mid_delta_db": round(float(dry["side_to_mid_db"]) - float(v1_audio["side_to_mid_db"]), 3),
            "wet_side_to_mid_delta_db": round(float(wet["side_to_mid_db"]) - float(v1_audio["side_to_mid_db"]), 3),
        },
        "interpretation": "Arrangement thickness is assessed from MIDI note count/polyphony. Audio RMS deltas are secondary because v2 uses longer notes and an explicit reverb-tail window; side/mid deltas describe stereo presentation only.",
    }


def render_singles(
    catalog: dict[str, dict[str, str]],
    catalog_path: Path,
    sfizz_path: Path,
    output_dir: Path,
    force: bool,
) -> dict[str, object]:
    missing = sorted(set(catalog) - set(SINGLE_SPECS))
    stale = sorted(set(SINGLE_SPECS) - set(catalog))
    if missing or stale:
        raise RuntimeError(f"single spec/catalog mismatch; missing={missing}, stale={stale}")
    midi_dir = output_dir / "midi"
    dry_dir = output_dir / "dry"
    wet_dir = output_dir / "wet"
    entries: list[dict[str, object]] = []
    failures: list[dict[str, str]] = []

    for instrument_id, mapping in catalog.items():
        spec = SINGLE_SPECS[instrument_id]
        midi_path = midi_dir / f"{instrument_id}.mid"
        dry_path = dry_dir / f"{instrument_id}.wav"
        wet_path = wet_dir / f"{instrument_id}.wav"
        try:
            events, end_tick = _single_events(spec)
            arrangement_stats = _write_midi(
                midi_path,
                f"Timbre Batch6 enriched bed {instrument_id}",
                int(spec["tempo_bpm"]),
                events,
                end_tick,
            )
            result = render(
                instrument_id=instrument_id,
                midi_path=midi_path,
                output_path=dry_path,
                catalog_path=catalog_path,
                sfizz_executable=sfizz_path,
                timeout_seconds=180,
                force=force,
                dry_run=False,
            )
            raw = _read_audio(dry_path)
            dry, stereo_record = _stereoize(
                raw,
                width=float(spec["stereo_width"]),
                decorrelation=float(spec["decorrelation"]),
            )
            dry, dry_gain_db = _normalize_peak(dry, -3.0)
            wet, reverb_record = _apply_reverb(dry, str(spec["reverb"]))
            dry_for_write = _pad(dry, wet.shape[1])
            _write_audio(dry_path, dry_for_write)
            _write_audio(wet_path, wet)
            dry_metrics = _audio_metrics(dry_for_write)
            wet_metrics = _audio_metrics(wet)
            v1_path = V1_DEMOS / f"{instrument_id}.wav"
            v1_midi_path = V1_DEMOS / "midi" / f"{instrument_id}.mid"
            v1_metrics = _audio_metrics(_read_audio(v1_path)) if v1_path.is_file() else None
            v1_midi_stats = _read_midi_stats(v1_midi_path) if v1_midi_path.is_file() else None
            sfz_path = Path(mapping["sfz_path"])
            entries.append(
                {
                    "instrument_id": instrument_id,
                    "instrument_family": mapping["instrument_family"],
                    "library_name": mapping["library_name"],
                    "intended_role": mapping["intended_role"],
                    "context": spec["context"],
                    "exposed_solo": False,
                    "arrangement": {
                        "tempo_bpm": spec["tempo_bpm"],
                        "meter": "4/4",
                        "bars": spec["bars"],
                        "kind": spec["kind"],
                        "voicing": spec["voicing"],
                        **arrangement_stats,
                    },
                    "sfz_expression": _sfz_capabilities(sfz_path),
                    "stereo": {**stereo_record, "post_stereo_peak_normalization_db": round(dry_gain_db, 3)},
                    "reverb": reverb_record,
                    "files": {
                        "midi": _file_record(midi_path),
                        "dry": _file_record(dry_path),
                        "wet": _file_record(wet_path),
                        "sfizz_log": _file_record(Path(str(result["log"]))),
                        "v1_reference": _file_record(v1_path) if v1_path.is_file() else None,
                        "v1_midi_reference": _file_record(v1_midi_path) if v1_midi_path.is_file() else None,
                    },
                    "audio_contract": {"sample_rate_hz": SAMPLE_RATE, "channels": 2, "encoding": "PCM signed 24-bit little-endian"},
                    "metrics": {"v1": v1_metrics, "dry": dry_metrics, "wet": wet_metrics},
                    "v1_comparison": _comparison(v1_metrics, v1_midi_stats, arrangement_stats, dry_metrics, wet_metrics),
                }
            )
            print(f"single complete: {instrument_id}")
        except Exception as error:  # continue with the remaining approved mappings
            failures.append({"instrument_id": instrument_id, "error": f"{type(error).__name__}: {error}"})
            print(f"single failed: {instrument_id}: {error}", file=sys.stderr)

    manifest: dict[str, object] = {
        "schema_version": 1,
        "batch": "BATCH6-instrument-enrich",
        "status": "complete" if len(entries) == len(catalog) else "partial",
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "renderer": "workers/instrument-render/render_enriched_demos.py",
        "source_policy": {
            "catalog_only": True,
            "new_sample_downloads": False,
            "ace_step_or_gpu_used": False,
            "vocal_pipeline_touched": False,
            "allowed_contexts": ["group", "bed", "layer", "mixed_accent"],
            "exposed_solo_forbidden": True,
        },
        "postprocess": {
            "sample_rate_hz": SAMPLE_RATE,
            "output_encoding": "stereo PCM24 WAV",
            "reverb": "pedalboard.Reverb 0.9.24; algorithmic FreeVerb-style; no external IR",
            "dry_definition": "enriched sfizz arrangement plus deterministic stereo treatment, no reverb",
            "wet_definition": "the aligned dry version through the recorded pedalboard.Reverb preset",
        },
        "mapped_instrument_count": len(catalog),
        "rendered_instrument_count": len(entries),
        "dry_count": sum(1 for entry in entries if entry["files"]["dry"]),
        "wet_count": sum(1 for entry in entries if entry["files"]["wet"]),
        "thickness_summary": {
            "arrangement_density_increased_count": sum(
                1 for entry in entries if entry["v1_comparison"].get("arrangement", {}).get("density_increased")
            ),
            "stereo_output_count": len(entries),
            "wider_than_v1_count": sum(
                1
                for entry in entries
                if entry["v1_comparison"].get("audio_proxies", {}).get("wet_side_to_mid_delta_db", -999.0) > 0.0
            ),
            "width_control_note": "All outputs are stereo. Sources already wider than the side/mid safety cap are controlled rather than widened further.",
            "subjective_quality_gate": "requires user listening",
        },
        "failures": failures,
        "entries": entries,
    }
    _write_manifest(output_dir / "manifest.json", manifest)
    return manifest


WARM_PIANO = [
    [48, 55, 60, 64, 71, 74],
    [45, 52, 57, 60, 64, 69],
    [53, 60, 65, 69, 72, 76],
    [47, 55, 59, 62, 67, 74],
]
WARM_STRINGS = [
    [55, 60, 64, 67, 72, 76],
    [57, 60, 64, 69, 72, 76],
    [57, 60, 65, 69, 72, 77],
    [55, 59, 62, 67, 71, 74],
]
WARM_CLARINET = [
    [52, 55, 60, 64, 67],
    [52, 57, 60, 64, 69],
    [53, 57, 60, 65, 69],
    [50, 55, 59, 62, 67],
]
EPIC_STRINGS = [
    [57, 62, 65, 69, 74, 77],
    [58, 62, 65, 70, 74, 77],
    [57, 60, 65, 69, 72, 77],
    [55, 60, 64, 67, 72, 76],
]
EPIC_BRASS = [
    [38, 45, 50, 53, 57, 62],
    [34, 41, 46, 50, 53, 58],
    [41, 48, 53, 57, 60, 65],
    [36, 43, 48, 52, 55, 60],
]
ATM_HARP = [
    [38, 45, 50, 53, 57, 62, 69],
    [41, 48, 53, 57, 60, 65, 72],
    [43, 50, 55, 59, 62, 67, 74],
    [36, 43, 48, 52, 55, 60, 67],
]
ATM_VIBE = [
    [57, 62, 65, 69, 74, 77],
    [53, 60, 65, 69, 72, 77],
    [55, 62, 67, 71, 74, 79],
    [55, 60, 64, 67, 72, 76],
]


def _scene_events(scene_id: str, instrument_id: str, bars: int) -> tuple[list[tuple[int, int, bytes]], int, str]:
    events: list[tuple[int, int, bytes]] = []
    if scene_id == "warm-layered-underscore":
        if instrument_id == "grand-piano-bed":
            for bar in range(bars):
                chord = WARM_PIANO[bar % 4]
                velocity = [50, 54, 58, 62, 57, 65, 61, 68, 63, 70, 66, 55][bar]
                _add_chord(events, bar * 4 * PPQ, 4 * PPQ - 52, chord, velocity, spread_ticks=3)
                _add_chord(events, bar * 4 * PPQ + 2 * PPQ, int(1.65 * PPQ), [chord[0], chord[2], chord[-2]], velocity - 10)
            note = "Six-voice sustained piano harmony plus quiet mid-bar support; no lead line."
        elif instrument_id == "strings-section-sustain":
            for bar in range(bars):
                velocity = 42 + min(bar, 7) * 3 - max(0, bar - 9) * 6
                _add_chord(events, bar * 4 * PPQ, 4 * PPQ - 32, WARM_STRINGS[bar % 4], velocity, spread_ticks=4)
            note = "Continuous six-voice string body with a long crescendo then release."
        elif instrument_id == "woodwind-clarinet-layer":
            for bar in range(2, 11):
                if bar % 2 == 0:
                    velocity = 40 + (bar - 2) * 2
                    _add_chord(events, bar * 4 * PPQ, 8 * PPQ - 48, WARM_CLARINET[(bar // 2) % 4], velocity, spread_ticks=5)
            note = "Five-voice clarinet choir enters after the bed and remains below it."
        else:
            raise ValueError(f"unsupported warm scene stem: {instrument_id}")
    elif scene_id == "epic-orchestral-build":
        if instrument_id == "strings-section-sustain":
            for bar in range(bars):
                velocity = 44 + bar * 3
                _add_chord(events, bar * 4 * PPQ, 4 * PPQ - 36, EPIC_STRINGS[bar % 4], velocity, spread_ticks=3)
            note = "Continuous six-voice string pressure, growing every bar without a silent release."
        elif instrument_id == "strings-section-pizzicato":
            for bar in range(bars):
                chord = EPIC_STRINGS[bar % 4][:5]
                base = 43 + bar * 3
                density = 2 if bar < 4 else 4
                for beat in range(density):
                    tick = bar * 4 * PPQ + beat * (4 * PPQ // density)
                    pulse = chord if beat % 2 == 0 else [chord[1], chord[3], chord[4]]
                    _add_chord(events, tick, int(0.55 * PPQ), pulse, base + (7 if beat == 0 else -3))
            note = "Pizzicato harmony doubles from half-note to quarter-note motion through the build."
        elif instrument_id == "brass-horn-section":
            for bar in range(2, bars):
                if bar < 6 and bar % 2:
                    continue
                velocity = 44 + (bar - 2) * 4
                duration = 8 * PPQ - 44 if bar < 6 else 4 * PPQ - 44
                _add_chord(events, bar * 4 * PPQ, duration, EPIC_BRASS[bar % 4], velocity, spread_ticks=4)
            note = "Six-voice horn choir enters after setup and thickens toward the climax."
        elif instrument_id == "timpani-roll-bed":
            for section, bar in enumerate((1, 4, 7, 9, 11)):
                pitch = [42, 46, 49, 46, 54][section]
                velocity = [44, 52, 61, 69, 78][section]
                _note(events, bar * 4 * PPQ, (8 if bar < 9 else 4) * PPQ - 30, pitch, velocity)
            note = "Sampled timpani rolls mark each build stage with increasing velocity."
        elif instrument_id == "timpani-hit-accent":
            for bar in range(bars):
                if bar < 3 and bar % 2:
                    continue
                velocity = 48 + bar * 3
                low = [42, 49, 46, 54][bar % 4]
                fifth = [49, 54, 42, 46][bar % 4]
                _note(events, bar * 4 * PPQ, int(0.82 * PPQ), low, velocity)
                _note(events, bar * 4 * PPQ + PPQ // 12, int(0.72 * PPQ), fifth, velocity - 10)
                if bar >= 8:
                    _note(events, bar * 4 * PPQ + 2 * PPQ, int(0.62 * PPQ), fifth, velocity - 7)
            note = "Downbeat/fifth impacts reinforce the roll bed, with denser late-stage support."
        elif instrument_id == "cymbal-swell-accent":
            for bar, velocity in ((3, 54), (7, 66), (10, 76)):
                _note(events, bar * 4 * PPQ, 4 * PPQ - 24, 66, velocity)
            for bar, velocity in ((7, 70), (11, 84)):
                _note(events, bar * 4 * PPQ + 3 * PPQ, int(0.9 * PPQ), 68, velocity)
            note = "Wide suspended-cymbal swells lift the second and final build stages."
        else:
            raise ValueError(f"unsupported epic scene stem: {instrument_id}")
    elif scene_id == "atmospheric-shimmer-bed":
        if instrument_id == "strings-section-sustain":
            for section, bar in enumerate(range(0, bars, 2)):
                velocity = [38, 42, 46, 50, 47, 40][section]
                _add_chord(events, bar * 4 * PPQ, 8 * PPQ - 38, EPIC_STRINGS[section % 4], velocity, spread_ticks=6)
            note = "Two-bar six-voice string chords form an uninterrupted modal air bed."
        elif instrument_id == "concert-harp":
            for bar in range(bars):
                chord = ATM_HARP[bar % 4]
                order = chord if bar % 2 == 0 else list(reversed(chord))
                velocity = 42 + (bar % 4) * 3
                for step in range(8):
                    _note(events, bar * 4 * PPQ + step * PPQ // 2, int(0.78 * PPQ), order[step % len(order)], velocity + (4 if step in {0, 4} else -4))
            note = "Alternating two-octave harp rolls provide non-melodic harmonic movement."
        elif instrument_id == "vibraphone-bed":
            for section, bar in enumerate(range(0, bars, 2)):
                _add_chord(events, bar * 4 * PPQ, 8 * PPQ - 42, ATM_VIBE[section % 4], 38 + section * 3, spread_ticks=5)
            note = "Soft-mallet six-voice chords overlap the string bed as glassy body."
        elif instrument_id == "glockenspiel-accent":
            sparkles = [
                (2, [74, 81, 86, 89], 42),
                (5, [72, 79, 84, 88], 48),
                (8, [77, 84, 89, 93], 52),
                (11, [71, 79, 83, 86], 46),
            ]
            for bar, chord, velocity in sparkles:
                _add_chord(events, bar * 4 * PPQ + 2 * PPQ, int(1.2 * PPQ), chord, velocity, spread_ticks=6)
            note = "Four sparse high chord sparkles mark phrase edges without forming a solo melody."
        else:
            raise ValueError(f"unsupported atmospheric scene stem: {instrument_id}")
    else:
        raise ValueError(f"unknown scene: {scene_id}")
    return events, bars * 4 * PPQ + 2 * PPQ, note


def render_ensembles(
    catalog: dict[str, dict[str, str]],
    catalog_path: Path,
    sfizz_path: Path,
    output_dir: Path,
    force: bool,
) -> dict[str, object]:
    scene_entries: list[dict[str, object]] = []
    failures: list[dict[str, str]] = []
    for scene_id, scene in SCENES.items():
        scene_dir = output_dir / scene_id
        midi_dir = scene_dir / "midi"
        stem_dir = scene_dir / "stems"
        stem_audio: dict[str, np.ndarray] = {}
        stem_records: list[dict[str, object]] = []
        scene_failed = False
        try:
            for stem in scene["stems"]:
                instrument_id = str(stem["instrument_id"])
                if instrument_id not in catalog:
                    raise RuntimeError(f"scene references unmapped instrument: {instrument_id}")
                midi_path = midi_dir / f"{instrument_id}.mid"
                stem_path = stem_dir / f"{instrument_id}.wav"
                events, end_tick, arrangement_note = _scene_events(scene_id, instrument_id, int(scene["bars"]))
                event_stats = _write_midi(
                    midi_path,
                    f"Timbre Batch6 {scene_id} {instrument_id}",
                    int(scene["tempo_bpm"]),
                    events,
                    end_tick,
                )
                result = render(
                    instrument_id=instrument_id,
                    midi_path=midi_path,
                    output_path=stem_path,
                    catalog_path=catalog_path,
                    sfizz_executable=sfizz_path,
                    timeout_seconds=180,
                    force=force,
                    dry_run=False,
                )
                audio = _read_audio(stem_path)
                audio, stereo_record = _stereoize(
                    audio,
                    width=float(stem["width"]),
                    decorrelation=0.10,
                )
                audio, trim_db = _normalize_rms(audio, float(stem["target_rms_dbfs"]))
                audio = _pan(audio, float(stem["pan"]))
                audio, guard_db = _peak_guard(audio, -3.0)
                stem_audio[instrument_id] = audio
                stem_records.append(
                    {
                        "instrument_id": instrument_id,
                        "instrument_family": catalog[instrument_id]["instrument_family"],
                        "role": stem["role"],
                        "arrangement_note": arrangement_note,
                        "exposed_solo": False,
                        "arrangement": event_stats,
                        "mix": {
                            "target_rms_dbfs": stem["target_rms_dbfs"],
                            "rms_trim_db": round(trim_db, 3),
                            "pan": stem["pan"],
                            "stereo_width": stem["width"],
                            "peak_guard_db": round(guard_db, 3),
                            "stereo_process": stereo_record,
                        },
                        "files_pending_alignment": {
                            "midi": midi_path,
                            "stem": stem_path,
                            "sfizz_log": Path(str(result["log"])),
                        },
                    }
                )
            max_frames = max(audio.shape[1] for audio in stem_audio.values())
            mix = np.zeros((2, max_frames), dtype=np.float32)
            for record in stem_records:
                instrument_id = str(record["instrument_id"])
                aligned = _pad(stem_audio[instrument_id], max_frames)
                stem_audio[instrument_id] = aligned
                stem_path = record["files_pending_alignment"]["stem"]
                _write_audio(stem_path, aligned)
                record["files"] = {
                    "midi": _file_record(record["files_pending_alignment"]["midi"]),
                    "stem": _file_record(stem_path),
                    "sfizz_log": _file_record(record["files_pending_alignment"]["sfizz_log"]),
                }
                del record["files_pending_alignment"]
                record["metrics"] = _audio_metrics(aligned)
                mix += aligned
            mix, mix_guard_db = _peak_guard(mix, -4.0)
            wet_mix, reverb_record = _apply_reverb(mix, str(scene["reverb"]))
            dry_mix = _pad(mix, wet_mix.shape[1])
            dry_path = scene_dir / "mix-dry.wav"
            wet_path = scene_dir / "mix-wet.wav"
            if (dry_path.exists() or wet_path.exists()) and not force:
                raise FileExistsError(f"scene mix already exists; pass --force: {scene_dir}")
            _write_audio(dry_path, dry_mix)
            _write_audio(wet_path, wet_mix)
            scene_entries.append(
                {
                    "scene_id": scene_id,
                    "title": scene["title"],
                    "context": scene["context"],
                    "tempo_bpm": scene["tempo_bpm"],
                    "meter": "4/4",
                    "bars": scene["bars"],
                    "key_center": scene["key_center"],
                    "instrument_ids": [record["instrument_id"] for record in stem_records],
                    "arrangement_policy": {
                        "ensemble_only": True,
                        "continuous_bed": True,
                        "no_exposed_solo": True,
                        "mix_note": scene["mix_note"],
                    },
                    "stems": stem_records,
                    "mix": {
                        "method": "float32 linear stem sum after per-stem RMS trim, modest equal-power pan and deterministic stereo width",
                        "pre_reverb_peak_target_dbfs": -4.0,
                        "pre_reverb_peak_guard_db": round(mix_guard_db, 3),
                        "overall_reverb": reverb_record,
                        "dry": {"file": _file_record(dry_path), "metrics": _audio_metrics(dry_mix)},
                        "wet": {"file": _file_record(wet_path), "metrics": _audio_metrics(wet_mix)},
                    },
                }
            )
            print(f"ensemble complete: {scene_id}")
        except Exception as error:  # preserve completed scenes/stems and continue
            scene_failed = True
            failures.append({"scene_id": scene_id, "error": f"{type(error).__name__}: {error}"})
            print(f"ensemble failed: {scene_id}: {error}", file=sys.stderr)
        if scene_failed:
            continue

    manifest: dict[str, object] = {
        "schema_version": 1,
        "batch": "BATCH6-instrument-enrich",
        "status": "complete" if len(scene_entries) == len(SCENES) else "partial",
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "renderer": "workers/instrument-render/render_enriched_demos.py",
        "policy": {
            "catalog_only": True,
            "new_sample_downloads": False,
            "ace_step_or_gpu_used": False,
            "vocal_pipeline_touched": False,
            "ensemble_or_layer_context_only": True,
            "external_ir": None,
        },
        "mix_order": [
            "render each dedicated MIDI stem through sfizz",
            "apply stem RMS trim, modest pan, and stereo width",
            "align stems and sum with headroom",
            "retain dry mix",
            "apply one shared pedalboard.Reverb acoustic space and retain wet mix",
        ],
        "requested_scene_count": len(SCENES),
        "rendered_scene_count": len(scene_entries),
        "failures": failures,
        "scenes": scene_entries,
    }
    _write_manifest(output_dir / "manifest.json", manifest)
    return manifest


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--catalog", type=Path, default=DEFAULT_CATALOG)
    parser.add_argument("--sfizz", type=Path, default=DEFAULT_SFIZZ)
    parser.add_argument("--demos-v2-dir", type=Path, default=DEFAULT_DEMOS_V2)
    parser.add_argument("--ensemble-dir", type=Path, default=DEFAULT_ENSEMBLES)
    parser.add_argument("--only", choices=("all", "singles", "ensembles"), default="all")
    parser.add_argument("--force", action="store_true")
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(sys.argv[1:] if argv is None else argv)
    catalog_path = args.catalog.resolve(strict=True)
    sfizz_path = args.sfizz.resolve(strict=True)
    catalog = load_catalog(catalog_path)
    summary: dict[str, object] = {
        "status": "complete",
        "pedalboard_version": pedalboard.__version__,
        "sfizz": str(sfizz_path),
    }
    if args.only in {"all", "singles"}:
        singles = render_singles(catalog, catalog_path, sfizz_path, args.demos_v2_dir.resolve(), args.force)
        summary["singles"] = {
            "status": singles["status"],
            "rendered": singles["rendered_instrument_count"],
            "dry": singles["dry_count"],
            "wet": singles["wet_count"],
        }
        if singles["status"] != "complete":
            summary["status"] = "partial"
    if args.only in {"all", "ensembles"}:
        ensembles = render_ensembles(catalog, catalog_path, sfizz_path, args.ensemble_dir.resolve(), args.force)
        summary["ensembles"] = {
            "status": ensembles["status"],
            "rendered": ensembles["rendered_scene_count"],
        }
        if ensembles["status"] != "complete":
            summary["status"] = "partial"
    print(json.dumps(summary, ensure_ascii=False, indent=2))
    return 0 if summary["status"] == "complete" else 2


if __name__ == "__main__":
    raise SystemExit(main())
