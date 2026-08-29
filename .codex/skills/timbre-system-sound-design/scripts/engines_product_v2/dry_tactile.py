from __future__ import annotations

import math

from engines.common import SAMPLE_RATE, add_damped_mode, deterministic_noise, empty_stereo, one_pole_lowpass

ENGINE_ID = "dry_tactile_product_v2"
GRAPH_ID = "muted_polymer_contact__single_damped_latch"
SUPPORTED_EVENTS = ("setting_applied",)


def _add_contact(channel: list[float], noise: list[float], start_s: float, amplitude: float) -> None:
    start = round(start_s * SAMPLE_RATE)
    length = round(0.011 * SAMPLE_RATE)
    for offset in range(length):
        envelope = math.exp(-offset / (0.0019 * SAMPLE_RATE))
        channel[start + offset] += amplitude * envelope * noise[start + offset]


def render_setting_applied() -> tuple[list[float], list[float]]:
    """A muted control contact followed by one dry latch settle."""
    left, right = empty_stereo(0.34)
    noise_left = one_pole_lowpass(deterministic_noise(len(left), 0xD47A), 2600.0)
    noise_right = one_pole_lowpass(deterministic_noise(len(right), 0xD47B), 2450.0)
    _add_contact(left, noise_left, 0.034, 0.24)
    _add_contact(right, noise_right, 0.035, 0.23)
    for frequency, amplitude, decay in ((238.0, 0.19, 23.0), (477.0, 0.085, 31.0), (815.0, 0.026, 43.0)):
        add_damped_mode(left, 0.035, frequency * 0.998, amplitude, decay, attack_s=0.0014)
        add_damped_mode(right, 0.036, frequency * 1.002, amplitude * 0.97, decay * 1.05, attack_s=0.0015)
    _add_contact(left, noise_left, 0.118, 0.072)
    _add_contact(right, noise_right, 0.119, 0.070)
    add_damped_mode(left, 0.119, 205.0, 0.052, 34.0, attack_s=0.001)
    add_damped_mode(right, 0.120, 211.0, 0.050, 35.0, attack_s=0.001)
    return left, right
