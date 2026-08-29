#!/usr/bin/env python3
"""Verify and canonicalize the frozen Batch 24 CC0 source candidates."""

from __future__ import annotations

import argparse
import hashlib
import json
import math
from pathlib import Path
import subprocess
from typing import Any
import wave

import numpy as np


ROOT = Path(__file__).resolve().parents[2]
REGISTRY = ROOT / "schemas/sfx/qualification/system-interaction-hybrid-source-registry.v1.json"
SOURCE = ROOT / "outputs/sfx-batch24/source/kenney-interface-sounds-v1"
OUTPUT = ROOT / "outputs/sfx-batch24/canonical-sources-v1"
FFMPEG = ROOT / ".toolchain/ffmpeg-n8.1.2-22-g94138f6973-win64-lgpl-shared-8.1/ffmpeg-n8.1.2-22-g94138f6973-win64-lgpl-shared-8.1/bin/ffmpeg.exe"


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def write_json_atomic(path: Path, value: Any) -> None:
    temporary = path.with_suffix(path.suffix + ".tmp")
    temporary.write_bytes(json.dumps(value, ensure_ascii=False, indent=2).encode("utf-8") + b"\n")
    temporary.replace(path)


def decode_pcm24(path: Path) -> tuple[wave._wave_params, np.ndarray]:
    with wave.open(str(path), "rb") as stream:
        params = stream.getparams()
        raw = stream.readframes(params.nframes)
    require(params.nchannels == 2 and params.sampwidth == 3 and params.framerate == 48_000, "canonical WAV contract drift")
    require(params.comptype == "NONE", "canonical WAV must be PCM")
    octets = np.frombuffer(raw, dtype=np.uint8).reshape(-1, 3)
    values = octets[:, 0].astype(np.int32) | (octets[:, 1].astype(np.int32) << 8) | (octets[:, 2].astype(np.int32) << 16)
    values = np.where(values & 0x800000, values - 0x1000000, values).astype(np.int32)
    return params, values.reshape(-1, 2).astype(np.float64) / 8_388_608.0


def characterize(path: Path) -> dict[str, Any]:
    params, samples = decode_pcm24(path)
    mono = samples.mean(axis=1)
    peak = float(np.max(np.abs(samples)))
    rms = float(np.sqrt(np.mean(samples * samples)))
    window = np.hanning(len(mono)) if len(mono) > 1 else np.ones(1)
    spectrum = np.abs(np.fft.rfft(mono * window)) ** 2
    frequencies = np.fft.rfftfreq(len(mono), 1 / 48_000)
    total = float(spectrum.sum())
    centroid = float((frequencies * spectrum).sum() / total) if total > 0 else 0.0
    high_ratio = float(spectrum[frequencies >= 8_000].sum() / total) if total > 0 else 0.0
    return {
        "frames": params.nframes,
        "duration_ms": round(params.nframes * 1000 / params.framerate, 6),
        "peak_dbfs": round(20 * math.log10(max(peak, 1e-12)), 6),
        "rms_dbfs": round(20 * math.log10(max(rms, 1e-12)), 6),
        "dc_offset_max": float(np.max(np.abs(samples.mean(axis=0)))),
        "clip_sample_count": int(np.count_nonzero(np.abs(samples) >= 0.9999999)),
        "spectral_centroid_hz": round(centroid, 6),
        "energy_ratio_above_8khz": high_ratio,
    }


def prepare(output: Path = OUTPUT) -> dict[str, Any]:
    require(not output.exists(), "canonical source output already exists")
    registry = json.loads(REGISTRY.read_text(encoding="utf-8"))
    package = registry["package"]
    require(registry["registry_version"] == "system-interaction-hybrid-source-registry-v1", "registry identity drift")
    require(registry["qualification_granted"] is False, "source registry pre-grants qualification")
    require(len(registry["selected_source_candidates"]) == 12, "source denominator drift")
    require(sha256_file(SOURCE / "kenney_interface-sounds.zip") == package["archive_sha256"], "archive hash drift")
    require(sha256_file(SOURCE / "expanded/License.txt") == package["license_file_sha256"], "license hash drift")
    require(FFMPEG.is_file(), "pinned FFmpeg is missing")
    output.mkdir(parents=True)
    items = []
    for candidate in registry["selected_source_candidates"]:
        relative = candidate["relative_path"]
        source = SOURCE / "expanded" / relative
        require(source.is_file(), "selected source missing")
        require(sha256_file(source) == candidate["sha256"], "selected source hash drift")
        destination = output / (Path(relative).stem + ".wav")
        subprocess.run(
            [
                str(FFMPEG), "-nostdin", "-hide_banner", "-loglevel", "error", "-i", str(source),
                "-map_metadata", "-1", "-vn", "-ac", "2", "-ar", "48000", "-c:a", "pcm_s24le", str(destination),
            ],
            check=True,
        )
        item_metrics = characterize(destination)
        require(item_metrics["duration_ms"] <= 1_100, "source exceeds one-shot duration budget")
        require(item_metrics["clip_sample_count"] == 0, "source clips")
        require(item_metrics["dc_offset_max"] <= 0.01, "source DC exceeds characterization budget")
        items.append(
            {
                "source_relative_path": relative,
                "source_sha256": candidate["sha256"],
                "canonical_relative_path": destination.name,
                "canonical_sha256": sha256_file(destination),
                "metrics": item_metrics,
            }
        )
    require(len({item["canonical_sha256"] for item in items}) == 12, "canonical source duplicate")
    index = {
        "schema_version":"1.0.0",
        "registry_sha256":sha256_file(REGISTRY),
        "package_id":package["package_id"],
        "license_id":package["license_id"],
        "archive_sha256":package["archive_sha256"],
        "canonicalizer":"pinned-ffmpeg-pcm-s24le-48khz-stereo-v1",
        "item_count":12,
        "items":items,
        "qualification_granted":False,
    }
    write_json_atomic(output / "canonical-source-index.json", index)
    return index


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=OUTPUT)
    args = parser.parse_args()
    report = prepare(args.output.resolve())
    print(json.dumps({"status":"canonical_sources_ready","itemCount":report["item_count"],"output":str(args.output.resolve()),"qualificationGranted":False},ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
