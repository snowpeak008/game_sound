#!/usr/bin/env python3
"""Measure structural properties of external product-sound references.

The references remain outside the repository.  This script writes measurements only;
it never copies, transforms, or exports source audio.
"""
from __future__ import annotations

import argparse
import json
import math
from pathlib import Path

import numpy as np
import soundfile as sf


FRAME_MS = 20
HOP_MS = 5


def _db(value: float) -> float:
    return 20.0 * math.log10(max(value, 1e-12))


def _frames(samples: np.ndarray, frame_length: int, hop_length: int) -> np.ndarray:
    if samples.size < frame_length:
        samples = np.pad(samples, (0, frame_length - samples.size))
    count = 1 + (samples.size - frame_length) // hop_length
    return np.lib.stride_tricks.sliding_window_view(samples, frame_length)[::hop_length][:count]


def analyze(path: Path) -> dict[str, object]:
    source_path = path
    # Git symlinks are checked out as tiny text files on some Windows setups.
    if path.stat().st_size < 256:
        target = path.read_text(encoding="utf-8").strip()
        candidate = path.parent / target
        if candidate.is_file():
            source_path = candidate
    audio, sample_rate = sf.read(source_path, dtype="float64", always_2d=True)
    mono = np.mean(audio, axis=1)
    frame_length = max(32, round(sample_rate * FRAME_MS / 1000))
    hop_length = max(16, round(sample_rate * HOP_MS / 1000))
    frames = _frames(mono, frame_length, hop_length)
    rms = np.sqrt(np.mean(frames * frames, axis=1) + 1e-20)
    rms_db = 20.0 * np.log10(np.maximum(rms, 1e-12))
    active_threshold = max(-52.0, float(np.max(rms_db) - 34.0))
    active_indices = np.flatnonzero(rms_db >= active_threshold)
    if active_indices.size:
        active_start = int(active_indices[0] * hop_length)
        active_end = min(mono.size, int(active_indices[-1] * hop_length + frame_length))
    else:
        active_start, active_end = 0, mono.size

    # Count pronounced energy attacks, keeping at most one onset in each 70 ms window.
    smooth = np.convolve(rms_db, np.ones(3) / 3.0, mode="same")
    novelty = np.maximum(0.0, np.diff(smooth, prepend=smooth[0]))
    novelty_floor = max(1.8, float(np.percentile(novelty, 88)))
    onset_frames: list[int] = []
    minimum_gap = max(1, round(70.0 / HOP_MS))
    for index in range(1, len(novelty) - 1):
        if rms_db[index] < active_threshold:
            continue
        if novelty[index] >= novelty_floor and novelty[index] >= novelty[index - 1] and novelty[index] > novelty[index + 1]:
            if not onset_frames or index - onset_frames[-1] >= minimum_gap:
                onset_frames.append(index)
            elif novelty[index] > novelty[onset_frames[-1]]:
                onset_frames[-1] = index

    window = np.hanning(frame_length)
    spectrum = np.abs(np.fft.rfft(frames * window, axis=1))
    frequencies = np.fft.rfftfreq(frame_length, d=1.0 / sample_rate)
    weights = spectrum.sum(axis=1)
    centroid = np.sum(spectrum * frequencies, axis=1) / np.maximum(weights, 1e-12)
    cumulative = np.cumsum(spectrum, axis=1)
    rolloff_index = np.argmax(cumulative >= cumulative[:, -1:] * 0.85, axis=1)
    rolloff = frequencies[rolloff_index]
    high_ratio = spectrum[:, frequencies >= 4000.0].sum(axis=1) / np.maximum(weights, 1e-12)
    spectral_mask = rms_db >= active_threshold

    return {
        "file": path.name,
        "sample_rate_hz": int(sample_rate),
        "channels": int(audio.shape[1]),
        "duration_ms": round(mono.size / sample_rate * 1000.0, 1),
        "active_start_ms": round(active_start / sample_rate * 1000.0, 1),
        "active_duration_ms": round((active_end - active_start) / sample_rate * 1000.0, 1),
        "onset_count": len(onset_frames),
        "onset_times_ms": [round(index * HOP_MS, 1) for index in onset_frames],
        "sample_peak_dbfs": round(_db(float(np.max(np.abs(audio)))), 2),
        "rms_dbfs": round(_db(float(np.sqrt(np.mean(audio * audio) + 1e-20))), 2),
        "spectral_centroid_hz_median": round(float(np.median(centroid[spectral_mask])), 1),
        "spectral_rolloff85_hz_median": round(float(np.median(rolloff[spectral_mask])), 1),
        "high_band_ratio_median": round(float(np.median(high_ratio[spectral_mask])), 4),
    }


def aggregate(items: list[dict[str, object]]) -> dict[str, object]:
    fields = (
        "duration_ms",
        "active_duration_ms",
        "onset_count",
        "spectral_centroid_hz_median",
        "spectral_rolloff85_hz_median",
        "high_band_ratio_median",
    )
    result: dict[str, object] = {"reference_count": len(items)}
    for field in fields:
        values = np.asarray([float(item[field]) for item in items])
        result[field] = {
            "min": round(float(np.min(values)), 3),
            "median": round(float(np.median(values)), 3),
            "max": round(float(np.max(values)), 3),
        }
    return result


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--reference-root", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    root = args.reference_root.resolve()
    selections = {
        "kde_ocean": (
            root / "ocean" / "ocean" / "stereo",
            ("button-pressed.oga", "device-added.oga", "outcome-success.oga", "power-plug.oga"),
        ),
        "ubuntu_yaru": (
            root / "yaru" / "sounds" / "src" / "stereo",
            ("audio-volume-change.oga", "complete.oga", "device-added.oga", "power-plug.oga"),
        ),
        "materia": (
            root / "materia" / "material_product_sounds",
            (
                "navigation_forward-selection-minimal.ogg",
                "state-change_confirm-up.ogg",
                "ui_tap-variant-01.ogg",
                "ui_unlock.ogg",
            ),
        ),
    }
    themes: dict[str, object] = {}
    all_items: list[dict[str, object]] = []
    for theme, (directory, names) in selections.items():
        items = [analyze(directory / name) for name in names]
        themes[theme] = {"items": items, "aggregate": aggregate(items)}
        all_items.extend(items)
    payload = {
        "contract": "timbre_product_sound_reference_measurements_v1",
        "reference_audio_copied": False,
        "measurement_purpose": "structural calibration only; not similarity or qualification",
        "themes": themes,
        "overall": aggregate(all_items),
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"output": str(args.output.resolve()), "reference_count": len(all_items)}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
