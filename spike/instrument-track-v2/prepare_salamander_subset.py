"""Prepare the exact Salamander Grand Piano subset used by the v2 spike."""

from __future__ import annotations

import concurrent.futures
import hashlib
import json
import os
from pathlib import Path
import urllib.parse
import urllib.request

import mido


ROOT = Path(__file__).resolve().parent
V1 = ROOT.parent / "instrument-track"
VENDOR = ROOT / "vendor" / "SalamanderGrandPiano"
SAMPLES = VENDOR / "Samples"
COMMIT = "3382bf9496bba2486f5ab0de55a264d1dfc38404"
REPOSITORY = "https://github.com/sfzinstruments/SalamanderGrandPiano"
USER_AGENT = "Timbre-instrument-track-spike/2"


# (region number, low key, high key, pitch center, sample note name)
NOTE_REGIONS = [
    (1, 21, 22, 21, "A0"), (2, 23, 25, 24, "C1"),
    (3, 26, 28, 27, "D#1"), (4, 29, 31, 30, "F#1"),
    (5, 32, 34, 33, "A1"), (6, 35, 37, 36, "C2"),
    (7, 38, 40, 39, "D#2"), (8, 41, 43, 42, "F#2"),
    (9, 44, 46, 45, "A2"), (10, 47, 49, 48, "C3"),
    (11, 50, 52, 51, "D#3"), (12, 53, 55, 54, "F#3"),
    (13, 56, 58, 57, "A3"), (14, 59, 61, 60, "C4"),
    (15, 62, 64, 63, "D#4"), (16, 65, 67, 66, "F#4"),
    (17, 68, 70, 69, "A4"), (18, 71, 73, 72, "C5"),
    (19, 74, 76, 75, "D#5"), (20, 77, 79, 78, "F#5"),
    (21, 80, 82, 81, "A5"), (22, 83, 85, 84, "C6"),
    (23, 86, 88, 87, "D#6"), (24, 89, 91, 90, "F#6"),
    (25, 92, 94, 93, "A6"), (26, 95, 97, 96, "C7"),
    (27, 98, 100, 99, "D#7"), (28, 101, 103, 102, "F#7"),
    (29, 104, 106, 105, "A7"), (30, 107, 108, 108, "C8"),
]

# (layer, low velocity, high velocity)
VELOCITY_LAYERS = [
    (1, 1, 26), (2, 27, 34), (3, 35, 36), (4, 37, 43),
    (5, 44, 46), (6, 47, 50), (7, 51, 56), (8, 57, 64),
    (9, 65, 72), (10, 73, 80), (11, 81, 88), (12, 89, 96),
    (13, 97, 104), (14, 105, 112), (15, 113, 120), (16, 121, 127),
]


def note_region(note: int) -> tuple[int, int, int, int, str]:
    return next(region for region in NOTE_REGIONS if region[1] <= note <= region[2])


def velocity_layer(velocity: int) -> tuple[int, int, int]:
    return next(layer for layer in VELOCITY_LAYERS if layer[1] <= velocity <= layer[2])


def piano_events() -> list[dict[str, int | str]]:
    sources = [
        (V1 / "solo.mid", "Light Grand Piano"),
        (V1 / "strong.mid", "Grand Piano"),
    ]
    events: list[dict[str, int | str]] = []
    for midi_path, track_name in sources:
        midi = mido.MidiFile(midi_path)
        track = next(track for track in midi.tracks if track.name == track_name)
        for message in track:
            if message.type == "note_on" and message.velocity > 0:
                events.append(
                    {
                        "midi": midi_path.name,
                        "track": track_name,
                        "note": message.note,
                        "velocity": message.velocity,
                    }
                )
    return events


def selected_sample_names(events: list[dict[str, int | str]]) -> set[str]:
    names: set[str] = set()
    for event in events:
        note = int(event["note"])
        velocity = int(event["velocity"])
        _, _, _, _, base = note_region(note)
        layer, _, _ = velocity_layer(velocity)
        names.add(f"{base}v{layer}.flac")
        names.add(f"rel{note - 20}.flac")
        names.add(f"harmV3{base}.flac")
        names.add(f"harm{'S' if velocity <= 44 else 'L'}{base}.flac")
    return names


def load_tree() -> dict[str, int]:
    url = f"https://api.github.com/repos/sfzinstruments/SalamanderGrandPiano/git/trees/{COMMIT}?recursive=1"
    request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(request, timeout=120) as response:
        payload = json.load(response)
    return {
        item["path"]: int(item["size"])
        for item in payload["tree"]
        if item.get("type") == "blob" and "size" in item
    }


def download_sample(name: str, expected_size: int) -> dict[str, int | str | bool]:
    path = SAMPLES / name
    relative = f"Samples/{name}"
    encoded = urllib.parse.quote(relative, safe="/")
    url = (
        "https://raw.githubusercontent.com/"
        f"sfzinstruments/SalamanderGrandPiano/{COMMIT}/{encoded}"
    )
    downloaded = False
    if not path.is_file() or path.stat().st_size != expected_size:
        request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
        try:
            with urllib.request.urlopen(request, timeout=180) as response:
                data = response.read()
        except Exception as error:
            raise RuntimeError(f"Download failed for {name} from {url}: {error}") from error
        if len(data) != expected_size:
            raise RuntimeError(
                f"Size mismatch for {name}: expected {expected_size}, got {len(data)}"
            )
        temporary = path.with_suffix(path.suffix + ".part")
        temporary.write_bytes(data)
        os.replace(temporary, path)
        downloaded = True
    data = path.read_bytes()
    return {
        "path": relative,
        "bytes": len(data),
        "sha256": hashlib.sha256(data).hexdigest(),
        "source_url": url,
        "downloaded_now": downloaded,
    }


def write_subset_sfz(events: list[dict[str, int | str]]) -> Path:
    combinations = sorted(
        {
            (note_region(int(event["note"]))[0], velocity_layer(int(event["velocity"]))[0])
            for event in events
        }
    )
    hammer_notes = sorted({int(event["note"]) for event in events})
    harmony = sorted(
        {
            ("S" if int(event["velocity"]) <= 44 else "L", note_region(int(event["note"]))[0])
            for event in events
        }
    )
    v3_regions = sorted({note_region(int(event["note"]))[0] for event in events})
    by_region = {region[0]: region for region in NOTE_REGIONS}
    by_layer = {layer[0]: layer for layer in VELOCITY_LAYERS}

    lines = [
        "// Salamander Grand Piano V3 - Timbre instrument-track v2 subset",
        "// Derived from the pinned upstream revision below; CC BY 3.0.",
        f"// {REPOSITORY}/tree/{COMMIT}",
        "// Contains only v1 MIDI note/velocity regions and release samples.",
        "",
        "<control>",
        "default_path=Samples/",
        "set_cc7=100",
        "set_hdcc10=0.5",
        "",
        "<global>",
        "amplitude_oncc7=100",
        "pan_oncc10=100",
        "amp_veltrack=73",
        "ampeg_release=1.0",
        "note_polyphony=1",
        "off_time=0.5",
    ]
    for region_number, layer_number in combinations:
        _, low_key, high_key, center, base = by_region[region_number]
        _, low_velocity, high_velocity = by_layer[layer_number]
        lines.extend(
            [
                "",
                f"<region> lokey={low_key} hikey={high_key} pitch_keycenter={center} "
                f"lovel={low_velocity} hivel={high_velocity} sample={base}v{layer_number}.flac",
            ]
        )

    lines.extend(
        [
            "",
            "<global>",
            "trigger=release",
            "amplitude_oncc7=100",
            "pan_oncc10=100",
            "note_polyphony=1",
            "off_time=0.5",
            "",
            "<group> group=3 amp_veltrack=82 volume=-37 rt_decay=2",
        ]
    )
    for note in hammer_notes:
        lines.append(f"<region> key={note} sample=rel{note - 20}.flac")

    for kind in ("S", "L"):
        lines.extend(
            [
                "",
                f"<group> group=4 amp_veltrack=92 volume={'-8' if kind == 'S' else '-12'} "
                f"rt_decay=8 {'hivel=44' if kind == 'S' else 'lovel=45'}",
            ]
        )
        for selected_kind, region_number in harmony:
            if selected_kind != kind:
                continue
            _, low_key, high_key, center, base = by_region[region_number]
            lines.append(
                f"<region> lokey={low_key} hikey={high_key} pitch_keycenter={center} "
                f"sample=harm{kind}{base}.flac"
            )

    lines.extend(["", "<group> group=5 amp_veltrack=96 volume=-15 rt_decay=2"])
    for region_number in v3_regions:
        _, low_key, high_key, center, base = by_region[region_number]
        lines.append(
            f"<region> lokey={low_key} hikey={high_key} pitch_keycenter={center} "
            f"sample=harmV3{base}.flac"
        )

    output = VENDOR / "Salamander Grand Piano V3 Timbre subset.sfz"
    output.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return output


def main() -> None:
    SAMPLES.mkdir(parents=True, exist_ok=True)
    events = piano_events()
    sample_names = sorted(selected_sample_names(events))
    tree = load_tree()
    missing = [name for name in sample_names if f"Samples/{name}" not in tree]
    if missing:
        raise RuntimeError(f"Samples absent from pinned tree: {missing}")
    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as executor:
        futures = {
            executor.submit(download_sample, name, tree[f"Samples/{name}"]): name
            for name in sample_names
        }
        files = []
        for future in concurrent.futures.as_completed(futures):
            result = future.result()
            files.append(result)
            print(f"READY\t{result['bytes']}\t{result['path']}", flush=True)
    files.sort(key=lambda item: str(item["path"]))
    sfz_path = write_subset_sfz(events)
    manifest = {
        "library": "Salamander Grand Piano v3",
        "license": "CC BY 3.0 Unported",
        "repository": REPOSITORY,
        "commit": COMMIT,
        "source_sfz": f"{REPOSITORY}/blob/{COMMIT}/Salamander%20Grand%20Piano%20V3.sfz",
        "midi_events": events,
        "upstream_velocity_layer_count": 16,
        "selected_velocity_layers": sorted(
            {velocity_layer(int(event["velocity"]))[0] for event in events}
        ),
        "sample_file_count": len(files),
        "sample_bytes": sum(int(item["bytes"]) for item in files),
        "downloaded_now_bytes": sum(
            int(item["bytes"]) for item in files if item["downloaded_now"]
        ),
        "derived_sfz": str(sfz_path),
        "files": files,
    }
    manifest_path = VENDOR / "subset-manifest.json"
    manifest_path.write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(
        f"SUMMARY\tfiles={manifest['sample_file_count']}\t"
        f"bytes={manifest['sample_bytes']}\tlayers={manifest['selected_velocity_layers']}\t"
        f"sfz={sfz_path}"
    )


if __name__ == "__main__":
    main()
