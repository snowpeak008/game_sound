"""Analyze generated BGM candidates with pinned FFmpeg tools."""

from __future__ import annotations

import argparse
import json
import math
import os
import subprocess
from array import array
from pathlib import Path
from typing import Any


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--ffprobe", type=Path, required=True)
    parser.add_argument("--ffmpeg", type=Path, required=True)
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--loop", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--seam-window-frames", type=int, default=2048)
    parser.add_argument("--loop-repeat-count", type=int, default=10)
    return parser.parse_args()


def run_capture(command: list[str]) -> subprocess.CompletedProcess[str]:
    return subprocess.run(command, capture_output=True, check=False, text=True)


def ffprobe_json(ffprobe: Path, audio: Path) -> dict[str, Any]:
    result = run_capture(
        [
            str(ffprobe),
            "-v",
            "error",
            "-show_streams",
            "-show_format",
            "-of",
            "json",
            str(audio),
        ]
    )
    if result.returncode != 0:
        raise RuntimeError(f"ffprobe failed for {audio}: {result.stderr.strip()}")
    return json.loads(result.stdout)


def decode_f32le(ffprobe: Path, ffmpeg: Path, audio: Path) -> tuple[array, int]:
    probe = ffprobe_json(ffprobe, audio)
    stream = next(stream for stream in probe["streams"] if stream["codec_type"] == "audio")
    channels = int(stream["channels"])
    command = [
        str(ffmpeg),
        "-v",
        "error",
        "-i",
        str(audio),
        "-f",
        "f32le",
        "-acodec",
        "pcm_f32le",
        "-",
    ]
    result = subprocess.run(command, capture_output=True, check=False)
    if result.returncode != 0:
        raise RuntimeError(f"ffmpeg decode failed for {audio}: {result.stderr.decode(errors='replace').strip()}")
    samples = array("f")
    samples.frombytes(result.stdout)
    return samples, channels


def dbfs(value: float) -> float | None:
    if value <= 0:
        return None
    return 20.0 * math.log10(value)


def summarize_audio(ffprobe: Path, ffmpeg: Path, audio: Path) -> dict[str, Any]:
    probe = ffprobe_json(ffprobe, audio)
    stream = next(stream for stream in probe["streams"] if stream["codec_type"] == "audio")
    samples, channels = decode_f32le(ffprobe, ffmpeg, audio)
    frame_count = len(samples) // channels
    peak = max((abs(sample) for sample in samples), default=0.0)
    rms = math.sqrt(sum(sample * sample for sample in samples) / len(samples)) if samples else 0.0
    sample_rate = int(stream["sample_rate"])
    return {
        "path": str(audio.resolve()),
        "codec_name": stream.get("codec_name"),
        "sample_fmt": stream.get("sample_fmt"),
        "sample_rate_hz": sample_rate,
        "channels": channels,
        "duration_seconds": float(stream.get("duration") or probe["format"].get("duration") or 0.0),
        "frame_count": frame_count,
        "peak": peak,
        "peak_dbfs": dbfs(peak),
        "rms": rms,
        "rms_dbfs": dbfs(rms),
        "bytes": audio.stat().st_size,
    }


def seam_metrics(ffprobe: Path, ffmpeg: Path, audio: Path, seam_window_frames: int) -> dict[str, Any]:
    samples, channels = decode_f32le(ffprobe, ffmpeg, audio)
    frame_count = len(samples) // channels
    window = min(seam_window_frames, frame_count)
    if window <= 0:
        return {"available": False, "reason": "empty audio"}

    first = samples[: window * channels]
    last = samples[(frame_count - window) * channels :]
    diffs = [last[index] - first[index] for index in range(window * channels)]
    seam_rms = math.sqrt(sum(value * value for value in diffs) / len(diffs))

    boundary_diffs = [
        samples[(frame_count - 1) * channels + channel] - samples[channel]
        for channel in range(channels)
    ]
    boundary_abs = max(abs(value) for value in boundary_diffs)
    return {
        "available": True,
        "window_frames": window,
        "rms_delta": seam_rms,
        "rms_delta_dbfs": dbfs(seam_rms),
        "boundary_max_abs_delta": boundary_abs,
        "boundary_max_abs_delta_dbfs": dbfs(boundary_abs),
    }


def verify_loop_repeats(ffmpeg: Path, audio: Path, repeat_count: int) -> dict[str, Any]:
    if repeat_count <= 1:
        return {"requested": repeat_count, "skipped": True}
    result = subprocess.run(
        [
            str(ffmpeg),
            "-v",
            "error",
            "-stream_loop",
            str(repeat_count - 1),
            "-i",
            str(audio),
            "-f",
            "null",
            os.devnull,
        ],
        capture_output=True,
        check=False,
        text=True,
    )
    return {
        "requested": repeat_count,
        "ok": result.returncode == 0,
        "returncode": result.returncode,
        "stderr": result.stderr.strip(),
    }


def main() -> int:
    args = parse_args()
    report: dict[str, Any] = {
        "schema_version": 1,
        "source": summarize_audio(args.ffprobe, args.ffmpeg, args.source),
    }
    if args.loop:
        report["loop"] = summarize_audio(args.ffprobe, args.ffmpeg, args.loop)
        report["loop"]["seam"] = seam_metrics(args.ffprobe, args.ffmpeg, args.loop, args.seam_window_frames)
        report["loop"]["repeat_decode"] = verify_loop_repeats(args.ffmpeg, args.loop, args.loop_repeat_count)
    report["assertions"] = {
        "source_is_48khz": report["source"]["sample_rate_hz"] == 48000,
        "source_duration_at_least_60s": report["source"]["duration_seconds"] >= 60.0,
        "source_peak_below_full_scale": report["source"]["peak"] < 1.0,
        "loop_repeat_decode_ok": report.get("loop", {}).get("repeat_decode", {}).get("ok"),
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
