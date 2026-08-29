#!/usr/bin/env python3
"""Analyze the two authoritative Rust Batch 22 14x16 matrix renders."""

from __future__ import annotations

import argparse
import hashlib
import json
import math
from pathlib import Path
import wave
from typing import Any

import numpy as np


ROOT = Path(__file__).resolve().parents[2]
DEFAULT_A = ROOT / "outputs/sfx-batch22/system-interaction-v2-matrix-run-a"
DEFAULT_B = ROOT / "outputs/sfx-batch22/system-interaction-v2-matrix-run-b"
DEFAULT_REPORT = ROOT / "outputs/sfx-batch22/system-interaction-v2-automatic-analysis.json"
EVENT_REGISTRY = ROOT / "schemas/sfx/qualification/system-interaction-event-registry.v2.json"
STYLE_REGISTRY = ROOT / "schemas/sfx/qualification/system-interaction-style-runtime.v2.json"
SPECIAL_ALIAS_STYLES = {"retro_pixel--balanced", "arcade_punch--balanced", "cyber_glitch--balanced"}
KEY_PAIRS = (
    ("hover", "select"),
    ("toggle_on", "toggle_off"),
    ("panel_open", "panel_close"),
    ("progress_tick", "confirm"),
    ("delete_commit", "denied"),
    ("achievement", "notification"),
)


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def canonical_bytes(value: Any) -> bytes:
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")


def write_json_atomic(path: Path, value: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(path.suffix + ".tmp")
    temporary.write_bytes(json.dumps(value, ensure_ascii=False, indent=2).encode("utf-8") + b"\n")
    temporary.replace(path)


def read_pcm24_stereo(path: Path) -> np.ndarray:
    with wave.open(str(path), "rb") as reader:
        require(reader.getnchannels() == 2, "WAV channels drift")
        require(reader.getsampwidth() == 3, "WAV sample width drift")
        require(reader.getframerate() == 48_000, "WAV sample rate drift")
        frames = reader.getnframes()
        raw = reader.readframes(frames)
    values = np.frombuffer(raw, dtype=np.uint8).reshape(-1, 3)
    integers = (
        values[:, 0].astype(np.int32)
        | (values[:, 1].astype(np.int32) << 8)
        | (values[:, 2].astype(np.int32) << 16)
    )
    integers = np.where(integers & 0x800000, integers - 0x1000000, integers)
    return integers.reshape(-1, 2).astype(np.float64) / 8_388_608.0


def spectral_centroid(values: np.ndarray, sample_rate: int = 48_000) -> float:
    if len(values) < 64:
        return 0.0
    windowed = values * np.hanning(len(values))
    spectrum = np.abs(np.fft.rfft(windowed))
    total = float(np.sum(spectrum))
    if total <= 1e-12:
        return 0.0
    frequencies = np.fft.rfftfreq(len(values), 1.0 / sample_rate)
    return float(np.sum(spectrum * frequencies) / total)


def dominant_frequency(values: np.ndarray, sample_rate: int = 48_000) -> float:
    if len(values) < 64:
        return 0.0
    spectrum = np.abs(np.fft.rfft(values * np.hanning(len(values))))
    frequencies = np.fft.rfftfreq(len(values), 1.0 / sample_rate)
    allowed = (frequencies >= 120.0) & (frequencies <= 2_000.0)
    if not np.any(allowed):
        return 0.0
    indices = np.flatnonzero(allowed)
    return float(frequencies[indices[int(np.argmax(spectrum[allowed]))]])


def alias_ratio(values: np.ndarray, sample_rate: int = 48_000) -> float:
    mono = np.mean(values, axis=1)
    spectrum = np.abs(np.fft.rfft(mono * np.hanning(len(mono)))) ** 2
    frequencies = np.fft.rfftfreq(len(mono), 1.0 / sample_rate)
    total = float(np.sum(spectrum[frequencies >= 80.0]))
    high = float(np.sum(spectrum[frequencies >= 18_000.0]))
    return high / max(total, 1e-20)


def onset_pass(values: np.ndarray, event: dict[str, Any]) -> bool:
    mono = np.mean(values, axis=1)
    for pulse in event["pulses"]:
        start = round(pulse["start_ms"] * 48)
        end = min(len(mono), start + round(0.040 * 48_000))
        rms = math.sqrt(float(np.mean(mono[start:end] ** 2)))
        if rms < 0.003:
            return False
    return True


def direction_pass(values: np.ndarray, event: dict[str, Any]) -> tuple[bool, float, float]:
    mono = np.mean(values, axis=1)
    pulses = event["pulses"]
    windows = []
    for pulse in pulses:
        start = round((pulse["start_ms"] + min(24, pulse["duration_ms"] // 5)) * 48)
        end = min(len(mono), start + round(min(70, pulse["duration_ms"] // 2) * 48))
        windows.append(dominant_frequency(mono[start:end]))
    if len(windows) == 1 and event["direction"] != "steady":
        pulse = pulses[0]
        early_start = round((pulse["start_ms"] + 20) * 48)
        early_end = early_start + round(45 * 48)
        late_start = round((pulse["start_ms"] + max(25, pulse["duration_ms"] - 70)) * 48)
        late_end = min(len(mono), late_start + round(45 * 48))
        first = dominant_frequency(mono[early_start:early_end])
        last = dominant_frequency(mono[late_start:late_end])
    else:
        first, last = windows[0], windows[-1]
    if event["direction"] == "rising":
        passed = last >= first * 0.97
    elif event["direction"] == "falling":
        passed = last <= first * 1.03
    else:
        passed = 0.65 <= last / max(first, 1e-9) <= 1.55
    return passed, first, last


def normalized_correlation(left: np.ndarray, right: np.ndarray) -> float:
    left = np.mean(left, axis=1)[::16]
    right = np.mean(right, axis=1)[::16]
    length = max(len(left), len(right))
    left = np.pad(left, (0, length - len(left)))
    right = np.pad(right, (0, length - len(right)))
    denominator = math.sqrt(float(np.dot(left, left) * np.dot(right, right)))
    return float(np.dot(left, right) / max(denominator, 1e-20))


def analyze(run_a: Path, run_b: Path) -> dict[str, Any]:
    index_a_path = run_a / "rust-index.json"
    index_b_path = run_b / "rust-index.json"
    index_a = json.loads(index_a_path.read_text(encoding="utf-8"))
    index_b = json.loads(index_b_path.read_text(encoding="utf-8"))
    events = json.loads(EVENT_REGISTRY.read_text(encoding="utf-8"))
    styles = json.loads(STYLE_REGISTRY.read_text(encoding="utf-8"))
    require(index_a["expected_item_count"] == index_b["expected_item_count"] == 224, "matrix denominator drift")
    require(len(index_a["items"]) == len(index_b["items"]) == 224, "matrix item denominator drift")
    require(events["event_count"] == 14 and styles["profile_count"] == 16, "registry denominator drift")
    event_by_id = {event["event_id"]: event for event in events["events"]}
    second_by_identity = {(item["event_id"], item["style_id"]): item for item in index_b["items"]}
    items = []
    audio: dict[tuple[str, str], np.ndarray] = {}
    hashes = set()
    byte_stable_count = 0
    technical_pass_count = 0
    direction_pass_count = 0
    onset_pass_count = 0
    alias_pass_count = 0
    for item in index_a["items"]:
        identity = (item["event_id"], item["style_id"])
        other = second_by_identity[identity]
        path_a = run_a / item["relative_path"]
        path_b = run_b / other["relative_path"]
        hash_a = sha256_file(path_a)
        hash_b = sha256_file(path_b)
        byte_stable = hash_a == hash_b
        byte_stable_count += byte_stable
        hashes.add(hash_a)
        values = read_pcm24_stereo(path_a)
        audio[identity] = values
        peak = float(np.max(np.abs(values)))
        peak_dbfs = 20.0 * math.log10(max(peak, 1e-12))
        rms = math.sqrt(float(np.mean(values**2)))
        rms_dbfs = 20.0 * math.log10(max(rms, 1e-12))
        crest_db = peak_dbfs - rms_dbfs
        dc = float(np.max(np.abs(np.mean(values, axis=0))))
        clip_count = int(np.count_nonzero(np.abs(values) >= 0.999999))
        event = event_by_id[item["event_id"]]
        onsets_ok = onset_pass(values, event)
        onset_pass_count += onsets_ok
        direction_ok, first_centroid, last_centroid = direction_pass(values, event)
        direction_pass_count += direction_ok
        alias = alias_ratio(values)
        alias_budget = 0.20 if item["style_id"] in SPECIAL_ALIAS_STYLES else 0.08
        alias_ok = alias <= alias_budget
        alias_pass_count += alias_ok
        technical = (
            abs(peak_dbfs - item["target_peak_dbfs"]) <= 0.02
            and -45.0 <= rms_dbfs <= -12.0
            and 2.0 <= crest_db <= 32.0
            and dc <= 0.00001
            and clip_count == 0
            and onsets_ok
            and direction_ok
            and alias_ok
            and len(values) == item["frames"]
        )
        technical_pass_count += technical
        items.append({
            "event_id": item["event_id"],
            "style_id": item["style_id"],
            "relative_path": item["relative_path"],
            "sha256": hash_a,
            "byte_stable": byte_stable,
            "peak_dbfs": round(peak_dbfs, 6),
            "rms_dbfs": round(rms_dbfs, 6),
            "crest_db": round(crest_db, 6),
            "dc_offset_max": dc,
            "clip_sample_count": clip_count,
            "onset_passed": onsets_ok,
            "direction_passed": direction_ok,
            "first_centroid_hz": round(first_centroid, 3),
            "last_centroid_hz": round(last_centroid, 3),
            "alias_ratio_above_18khz": alias,
            "alias_budget": alias_budget,
            "alias_passed": alias_ok,
            "technical_passed": technical,
        })
    cross_style = []
    maximum_cross_style_identity = None
    style_ids = [profile["style_id"] for profile in styles["profiles"]]
    for event_id in event_by_id:
        for left_index, left_style in enumerate(style_ids):
            for right_style in style_ids[left_index + 1 :]:
                value = normalized_correlation(audio[(event_id, left_style)], audio[(event_id, right_style)])
                cross_style.append(value)
                if maximum_cross_style_identity is None or abs(value) > abs(maximum_cross_style_identity["correlation"]):
                    maximum_cross_style_identity = {
                        "event_id": event_id,
                        "left_style_id": left_style,
                        "right_style_id": right_style,
                        "correlation": value,
                    }
    key_event = []
    maximum_key_event_identity = None
    for style_id in style_ids:
        for left_event, right_event in KEY_PAIRS:
            value = normalized_correlation(audio[(left_event, style_id)], audio[(right_event, style_id)])
            key_event.append(value)
            if maximum_key_event_identity is None or abs(value) > abs(maximum_key_event_identity["correlation"]):
                maximum_key_event_identity = {
                    "style_id": style_id,
                    "left_event_id": left_event,
                    "right_event_id": right_event,
                    "correlation": value,
                }
    maximum_cross_style = max(abs(value) for value in cross_style)
    maximum_key_event = max(abs(value) for value in key_event)
    automatic_passed = (
        technical_pass_count == 224
        and byte_stable_count == 224
        and len(hashes) == 224
        and onset_pass_count == 224
        and direction_pass_count == 224
        and alias_pass_count == 224
        and maximum_cross_style < 0.97
        and maximum_key_event < 0.97
    )
    report = {
        "schema_version": "1.0.0",
        "report_id": "sfx-system-interaction-v2-automatic-analysis-v1",
        "renderer_version": index_a["renderer_version"],
        "run_a_index_sha256": sha256_file(index_a_path),
        "run_b_index_sha256": sha256_file(index_b_path),
        "event_registry_sha256": sha256_file(EVENT_REGISTRY),
        "style_registry_sha256": sha256_file(STYLE_REGISTRY),
        "expected_item_count": 224,
        "items": items,
        "summary": {
            "technical_pass_count": technical_pass_count,
            "byte_stable_count": byte_stable_count,
            "unique_audio_count": len(hashes),
            "onset_pass_count": onset_pass_count,
            "direction_pass_count": direction_pass_count,
            "alias_pass_count": alias_pass_count,
            "maximum_absolute_cross_style_correlation": maximum_cross_style,
            "maximum_cross_style_identity": maximum_cross_style_identity,
            "maximum_absolute_key_event_correlation": maximum_key_event,
            "maximum_key_event_identity": maximum_key_event_identity,
            "automatic_gate_passed": automatic_passed,
        },
        "human_review_complete": False,
        "qualification_granted": False,
    }
    report["report_payload_sha256"] = hashlib.sha256(canonical_bytes(report)).hexdigest()
    return report


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run-a", type=Path, default=DEFAULT_A)
    parser.add_argument("--run-b", type=Path, default=DEFAULT_B)
    parser.add_argument("--report", type=Path, default=DEFAULT_REPORT)
    args = parser.parse_args()
    report = analyze(args.run_a.resolve(), args.run_b.resolve())
    write_json_atomic(args.report.resolve(), report)
    print(json.dumps(report["summary"], ensure_ascii=False))
    return 0 if report["summary"]["automatic_gate_passed"] else 2


if __name__ == "__main__":
    raise SystemExit(main())
