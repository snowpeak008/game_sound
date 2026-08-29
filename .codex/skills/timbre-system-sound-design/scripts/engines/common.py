from __future__ import annotations

import hashlib
import math
import struct
import wave
from pathlib import Path

SAMPLE_RATE = 48_000


def empty_stereo(duration_s: float) -> tuple[list[float], list[float]]:
    count = round(duration_s * SAMPLE_RATE)
    return [0.0] * count, [0.0] * count


def raised_attack(age: float, attack_s: float) -> float:
    if age <= 0.0:
        return 0.0
    if age >= attack_s:
        return 1.0
    return 0.5 - 0.5 * math.cos(math.pi * age / attack_s)


def add_damped_mode(
    channel: list[float],
    start_s: float,
    frequency_hz: float,
    amplitude: float,
    decay_per_s: float,
    attack_s: float = 0.004,
    phase: float = 0.0,
) -> None:
    start = round(start_s * SAMPLE_RATE)
    for index in range(start, len(channel)):
        age = (index - start) / SAMPLE_RATE
        envelope = raised_attack(age, attack_s) * math.exp(-decay_per_s * age)
        channel[index] += amplitude * envelope * math.sin(math.tau * frequency_hz * age + phase)


def deterministic_noise(count: int, seed: int) -> list[float]:
    state = seed & 0xFFFFFFFF
    values: list[float] = []
    for _ in range(count):
        state = (1664525 * state + 1013904223) & 0xFFFFFFFF
        values.append((state / 0xFFFFFFFF) * 2.0 - 1.0)
    return values


def one_pole_lowpass(samples: list[float], cutoff_hz: float) -> list[float]:
    alpha = 1.0 - math.exp(-math.tau * cutoff_hz / SAMPLE_RATE)
    state = 0.0
    result: list[float] = []
    for sample in samples:
        state += alpha * (sample - state)
        result.append(state)
    return result


def master_stereo(left: list[float], right: list[float]) -> tuple[list[float], list[float], dict[str, float]]:
    if len(left) != len(right) or not left:
        raise ValueError("stereo channels must be non-empty and equal length")
    mean = sum(left + right) / (len(left) + len(right))
    left = [sample - mean for sample in left]
    right = [sample - mean for sample in right]

    fade_in = round(0.006 * SAMPLE_RATE)
    fade_out = round(0.045 * SAMPLE_RATE)
    for index in range(fade_in):
        gain = math.sin((index + 1) / fade_in * math.pi / 2.0) ** 2
        left[index] *= gain
        right[index] *= gain
    for offset in range(fade_out):
        index = len(left) - 1 - offset
        gain = math.sin(offset / fade_out * math.pi / 2.0) ** 2
        left[index] *= gain
        right[index] *= gain

    all_samples = left + right
    peak = max(abs(sample) for sample in all_samples)
    rms = math.sqrt(sum(sample * sample for sample in all_samples) / len(all_samples))
    target_rms = 10.0 ** (-21.0 / 20.0)
    peak_ceiling = 10.0 ** (-5.0 / 20.0)
    gain = min(target_rms / max(rms, 1e-12), peak_ceiling / max(peak, 1e-12))
    left = [math.tanh(sample * gain * 1.025) / 1.025 for sample in left]
    right = [math.tanh(sample * gain * 1.025) / 1.025 for sample in right]
    peak = max(abs(sample) for sample in left + right)
    if peak > peak_ceiling:
        safety_gain = peak_ceiling / peak
        left = [sample * safety_gain for sample in left]
        right = [sample * safety_gain for sample in right]
        peak = peak_ceiling
    rms = math.sqrt(sum(sample * sample for sample in left + right) / (len(left) + len(right)))
    return left, right, {
        "sample_peak_dbfs": 20.0 * math.log10(max(peak, 1e-12)),
        "rms_dbfs": 20.0 * math.log10(max(rms, 1e-12)),
        "dc_offset": (sum(left) + sum(right)) / (len(left) + len(right)),
    }


def _pcm24(sample: float) -> bytes:
    value = max(-1.0, min(1.0, sample))
    integer = round(value * 8_388_607)
    if integer < 0:
        integer += 1 << 24
    return struct.pack("<I", integer)[:3]


def write_pcm24(path: Path, left: list[float], right: list[float]) -> str:
    path.parent.mkdir(parents=True, exist_ok=True)
    with wave.open(str(path), "wb") as wav:
        wav.setnchannels(2)
        wav.setsampwidth(3)
        wav.setframerate(SAMPLE_RATE)
        frames = bytearray()
        for left_sample, right_sample in zip(left, right, strict=True):
            frames.extend(_pcm24(left_sample))
            frames.extend(_pcm24(right_sample))
        wav.writeframes(frames)
    return hashlib.sha256(path.read_bytes()).hexdigest()


def implementation_sha(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()
