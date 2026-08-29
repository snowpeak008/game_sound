from __future__ import annotations

import math

from engines.common import (
    SAMPLE_RATE,
    add_damped_mode,
    deterministic_noise,
    empty_stereo,
    one_pole_lowpass,
    raised_attack,
)

ENGINE_ID = "dry_tactile_toggle_v1"
GRAPH_ID = "damped_polymer_flex__single_over_center_detent"
SUPPORTED_EVENTS = ("toggle_engaged",)
ARCHITECTURAL_GATES = {
    "continuous_press_body_count": 1,
    "over_center_detent_count": 1,
    "loose_debris_layer_count": 0,
    "ringing_metal_mode_count": 0,
    "electronic_oscillator_count": 0,
    "maximum_resonant_mode_hz": 780,
}


def _polymer_flex(
    channel: list[float],
    noise: list[float],
    start_s: float,
    duration_s: float,
    amplitude: float,
    body_hz: float,
) -> None:
    start = round(start_s * SAMPLE_RATE)
    end = min(len(channel), start + round(duration_s * SAMPLE_RATE))
    for sample_index in range(start, end):
        age = (sample_index - start) / SAMPLE_RATE
        progress = age / duration_s
        compression = raised_attack(age, 0.030) * math.sin(math.pi * progress) ** 0.72
        material = 0.70 * noise[sample_index] + 0.30 * math.sin(math.tau * body_hz * age)
        channel[sample_index] += amplitude * compression * material


def _detent(
    channel: list[float],
    noise: list[float],
    start_s: float,
    amplitude: float,
) -> None:
    start = round(start_s * SAMPLE_RATE)
    length = round(0.009 * SAMPLE_RATE)
    for offset in range(length):
        envelope = math.exp(-offset / (0.0018 * SAMPLE_RATE))
        channel[start + offset] += amplitude * envelope * noise[start + offset]


def render_toggle_engaged() -> tuple[list[float], list[float]]:
    """A damped polymer control compresses, then crosses one holding detent."""
    left, right = empty_stereo(0.50)
    flex_left = one_pole_lowpass(deterministic_noise(len(left), 0x70A11), 720.0)
    flex_right = one_pole_lowpass(deterministic_noise(len(right), 0x70A12), 690.0)
    latch_left = one_pole_lowpass(deterministic_noise(len(left), 0x70B11), 1120.0)
    latch_right = one_pole_lowpass(deterministic_noise(len(right), 0x70B12), 1080.0)
    _polymer_flex(left, flex_left, 0.045, 0.158, 0.18, 164.0)
    _polymer_flex(right, flex_right, 0.047, 0.158, 0.175, 169.0)
    add_damped_mode(left, 0.054, 214.0, 0.082, 32.0, attack_s=0.010)
    add_damped_mode(right, 0.056, 220.0, 0.079, 33.0, attack_s=0.010)
    _detent(left, latch_left, 0.238, 0.19)
    _detent(right, latch_right, 0.240, 0.184)
    for frequency, amplitude, decay in ((292.0, 0.105, 58.0), (486.0, 0.050, 72.0), (780.0, 0.014, 96.0)):
        add_damped_mode(left, 0.239, frequency * 0.998, amplitude, decay, attack_s=0.0008)
        add_damped_mode(right, 0.241, frequency * 1.002, amplitude * 0.96, decay * 1.03, attack_s=0.0008)
    return left, right
