"""Build deterministic group-context MIDI clips and render the SFZ demo catalog."""

from __future__ import annotations

import argparse
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import struct
import sys

from sfizz_render import DEFAULT_CATALOG, DEFAULT_SFIZZ, load_catalog, render


PPQ = 480
TEMPO_US_PER_QUARTER = 750_000  # 80 BPM
DEMO_ROOT = Path(__file__).with_name("demos")


DEMO_SPECS: dict[str, dict[str, object]] = {
    "grand-piano-bed": {
        "kind": "ostinato",
        "notes": [[48, 55], [52, 57], [45, 52], [47, 55]],
        "context": "Low-register dyad ostinato intended to sit under a larger arrangement.",
    },
    "electric-piano-cp80": {
        "kind": "ostinato",
        "notes": [[48, 55], [52, 59], [45, 52], [47, 55]],
        "context": "Soft electric-piano comping layer with repeated dyads, not a lead line.",
    },
    "organ-quiet": {
        "kind": "pad",
        "notes": [[48, 55, 60, 64], [45, 52, 57, 60], [41, 48, 53, 57], [43, 50, 55, 59]],
        "context": "Sustained organ chord bed for ensemble support.",
    },
    "strings-section-sustain": {
        "kind": "pad",
        "notes": [[55, 59, 62, 67], [57, 60, 64, 69], [59, 62, 66, 71], [55, 60, 64, 67]],
        "context": "Four-chord violin-section swell bed with no exposed melodic voice.",
    },
    "strings-section-pizzicato": {
        "kind": "ostinato",
        "notes": [[55, 62], [57, 64], [59, 66], [55, 64]],
        "context": "Repeated pizzicato dyads used as a rhythmic orchestral layer.",
    },
    "brass-horn-section": {
        "kind": "pad",
        "notes": [[43, 50, 55, 59], [45, 52, 57, 60], [41, 48, 53, 57], [43, 50, 55, 59]],
        "context": "Low horn chord swells intended for a brass-section support layer.",
    },
    "woodwind-clarinet-layer": {
        "kind": "pad",
        "notes": [[50, 55, 58, 62], [52, 57, 60, 64], [53, 58, 62, 65], [50, 55, 59, 62]],
        "context": "Close-position woodwind chord pad for blended ensemble use.",
    },
    "timpani-roll-bed": {
        "kind": "roll_bed",
        "notes": [42, 46, 49, 46],
        "context": "Alternating low timpani rolls used as an under-bed build texture.",
    },
    "concert-harp": {
        "kind": "ostinato",
        "notes": [[48, 55], [52, 59], [45, 52], [47, 55]],
        "context": "Regular harp dyads forming a harmonic texture under a mix.",
    },
    "marimba-layer": {
        "kind": "ostinato",
        "notes": [[48, 55], [52, 59], [45, 52], [47, 55]],
        "context": "Mid-low marimba pulse designed as a repeating texture layer.",
    },
    "glockenspiel-accent": {
        "kind": "accent_dyads",
        "notes": [[72, 79], [76, 83], [69, 76], [71, 79]],
        "context": "Sparse glockenspiel dyads marking section edges in a larger mix.",
    },
    "vibraphone-bed": {
        "kind": "pad",
        "notes": [[53, 57, 60, 64], [55, 59, 62, 67], [57, 60, 64, 69], [53, 57, 62, 65]],
        "context": "Soft-mallet vibraphone chord bed with sustained ensemble voicings.",
    },
    "timpani-hit-accent": {
        "kind": "timpani_hits",
        "notes": [42, 46, 49, 54],
        "context": "Low timpani downbeats and transition hits for mixed orchestral accents.",
    },
    "snare-rhythm-layer": {
        "kind": "snare_layer",
        "notes": [60],
        "context": "Even backbeat/snare pulse intended to reinforce a larger percussion bed.",
    },
    "cymbal-swell-accent": {
        "kind": "cymbal_swell",
        "notes": [66, 68],
        "context": "Suspended-cymbal swells and a section-end hit for transition support.",
    },
    "choir-pad": {
        "kind": "pad",
        "notes": [[48, 55, 60, 64], [45, 52, 57, 60], [50, 55, 59, 62], [48, 55, 60, 64]],
        "context": "Mixed-chorus ah/ooh-style harmonic pad, strictly used as a background bed.",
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


def _note(events: list[tuple[int, int, bytes]], start: int, duration: int, note: int, velocity: int) -> None:
    events.append((start, 1, bytes((0x90, note, velocity))))
    events.append((start + duration, 0, bytes((0x80, note, 0))))


def _build_events(kind: str, notes: object) -> tuple[list[tuple[int, int, bytes]], int]:
    events: list[tuple[int, int, bytes]] = []
    total = 32 * PPQ
    if kind == "pad":
        for index, chord in enumerate(notes):
            start = index * 8 * PPQ
            for pitch in chord:
                _note(events, start, 8 * PPQ - 120, pitch, 58)
    elif kind == "ostinato":
        chord_list = notes
        for beat in range(32):
            chord = chord_list[(beat // 8) % len(chord_list)]
            for pitch in chord:
                _note(events, beat * PPQ, 360, pitch, 54 if beat % 4 else 64)
    elif kind == "accent_dyads":
        chord_list = notes
        for index, chord in enumerate(chord_list):
            start = index * 8 * PPQ + 6 * PPQ
            for pitch in chord:
                _note(events, start, PPQ, pitch, 52 + index * 4)
    elif kind == "roll_bed":
        for index, pitch in enumerate(notes):
            _note(events, index * 8 * PPQ, 8 * PPQ - 120, pitch, 46 + index * 4)
    elif kind == "timpani_hits":
        pitches = notes
        for bar in range(8):
            pitch = pitches[(bar // 2) % len(pitches)]
            _note(events, bar * 4 * PPQ, PPQ, pitch, 58 if bar % 2 else 70)
    elif kind == "snare_layer":
        pitch = notes[0]
        for bar in range(8):
            for beat in (1, 3):
                _note(events, (bar * 4 + beat) * PPQ, 120, pitch, 58 if beat == 1 else 68)
    elif kind == "cymbal_swell":
        swell, hit = notes
        _note(events, 0, 4 * PPQ, swell, 64)
        _note(events, 16 * PPQ, 4 * PPQ, swell, 76)
        _note(events, 31 * PPQ, PPQ, hit, 84)
    else:
        raise ValueError(f"unsupported demo kind: {kind}")
    return events, total + PPQ


def write_midi(path: Path, instrument_id: str, spec: dict[str, object]) -> None:
    events, end_tick = _build_events(str(spec["kind"]), spec["notes"])
    track = bytearray()
    name = f"Timbre group context: {instrument_id}".encode("ascii")
    track.extend(_vlq(0) + b"\xff\x03" + _vlq(len(name)) + name)
    track.extend(_vlq(0) + b"\xff\x51\x03" + TEMPO_US_PER_QUARTER.to_bytes(3, "big"))
    track.extend(_vlq(0) + b"\xff\x58\x04\x04\x02\x18\x08")
    previous_tick = 0
    for tick, order, payload in sorted(events, key=lambda item: (item[0], item[1])):
        track.extend(_vlq(tick - previous_tick) + payload)
        previous_tick = tick
    track.extend(_vlq(end_tick - previous_tick) + b"\xff\x2f\x00")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(
        b"MThd"
        + struct.pack(">IHHH", 6, 0, 1, PPQ)
        + b"MTrk"
        + struct.pack(">I", len(track))
        + track
    )


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--catalog", type=Path, default=DEFAULT_CATALOG)
    parser.add_argument("--sfizz", type=Path, default=DEFAULT_SFIZZ)
    parser.add_argument("--output-dir", type=Path, default=DEMO_ROOT)
    parser.add_argument("--force", action="store_true")
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(sys.argv[1:] if argv is None else argv)
    catalog = load_catalog(args.catalog)
    missing_specs = sorted(set(catalog) - set(DEMO_SPECS))
    stale_specs = sorted(set(DEMO_SPECS) - set(catalog))
    if missing_specs or stale_specs:
        raise RuntimeError(
            f"demo/catalog mismatch; missing specs={missing_specs}, stale specs={stale_specs}"
        )

    output_dir = args.output_dir.resolve()
    midi_dir = output_dir / "midi"
    entries: list[dict[str, object]] = []
    for instrument_id, mapping in catalog.items():
        spec = DEMO_SPECS[instrument_id]
        midi_path = midi_dir / f"{instrument_id}.mid"
        wav_path = output_dir / f"{instrument_id}.wav"
        write_midi(midi_path, instrument_id, spec)
        result = render(
            instrument_id=instrument_id,
            midi_path=midi_path,
            output_path=wav_path,
            catalog_path=args.catalog,
            sfizz_executable=args.sfizz,
            timeout_seconds=180,
            force=args.force,
            dry_run=False,
        )
        wav_bytes = wav_path.read_bytes()
        entries.append(
            {
                "instrument_id": instrument_id,
                "instrument_family": mapping["instrument_family"],
                "library_name": mapping["library_name"],
                "intended_role": mapping["intended_role"],
                "midi": midi_path.relative_to(output_dir.parent).as_posix(),
                "demo": wav_path.relative_to(output_dir.parent).as_posix(),
                "sfizz_log": Path(str(result["log"])).relative_to(output_dir.parent).as_posix(),
                "context": spec["context"],
                "exposed_solo": False,
                "sample_rate_hz": result["sample_rate_hz"],
                "wav_bytes": len(wav_bytes),
                "sha256": hashlib.sha256(wav_bytes).hexdigest(),
            }
        )

    manifest = {
        "schema_version": 1,
        "status": "complete",
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "renderer": "workers/instrument-render/sfizz_render.py",
        "policy": {
            "allowed_contexts": ["group", "bed", "layer", "mixed_accent"],
            "exposed_solo_forbidden": True,
            "sample_rate_hz": 48_000,
        },
        "mapped_instrument_count": len(entries),
        "entries": entries,
        "pending": [
            {
                "instrument_family": "guitar",
                "reason": "Official VCSL SFZ branch contains no guitar patch; no unapproved substitute was downloaded.",
            }
        ],
    }
    output_dir.mkdir(parents=True, exist_ok=True)
    temporary = output_dir / ".manifest.partial.json"
    temporary.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    temporary.replace(output_dir / "manifest.json")
    print(json.dumps({"status": "complete", "demo_count": len(entries)}, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
