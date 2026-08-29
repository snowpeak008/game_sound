from __future__ import annotations

import math

from engines.common import SAMPLE_RATE, add_damped_mode, deterministic_noise, empty_stereo, one_pole_lowpass

ENGINE_ID = "dry_tactile_theme_v1"
GRAPH_ID = "muted_mass_contact__single_polymer_latch_commit"
SUPPORTED_EVENTS = ("item_docked",)


def _contact(channel: list[float], noise: list[float], start_s: float, amplitude: float, decay_ms: float) -> None:
    start = round(start_s * SAMPLE_RATE)
    length = round(0.014 * SAMPLE_RATE)
    for offset in range(length):
        envelope = math.exp(-offset / max(1.0, decay_ms / 1000.0 * SAMPLE_RATE))
        channel[start + offset] += amplitude * envelope * noise[start + offset]


def render_item_docked() -> tuple[list[float], list[float]]:
    """One muted mass contact is secured by a smaller polymer latch."""
    left, right = empty_stereo(0.46)
    noise_left = one_pole_lowpass(deterministic_noise(len(left), 0xD0C1), 1850.0)
    noise_right = one_pole_lowpass(deterministic_noise(len(right), 0xD0C2), 1780.0)
    _contact(left, noise_left, 0.047, 0.23, 2.4)
    _contact(right, noise_right, 0.049, 0.22, 2.5)
    for frequency, amplitude, decay in ((172.0, 0.20, 28.0), (327.0, 0.085, 34.0), (612.0, 0.025, 48.0)):
        add_damped_mode(left, 0.048, frequency * 0.997, amplitude, decay, attack_s=0.0012)
        add_damped_mode(right, 0.050, frequency * 1.003, amplitude * 0.96, decay * 1.04, attack_s=0.0013)
    _contact(left, noise_left, 0.178, 0.125, 1.45)
    _contact(right, noise_right, 0.180, 0.12, 1.5)
    add_damped_mode(left, 0.179, 244.0, 0.067, 42.0, attack_s=0.0009)
    add_damped_mode(right, 0.181, 251.0, 0.064, 44.0, attack_s=0.0009)
    return left, right
