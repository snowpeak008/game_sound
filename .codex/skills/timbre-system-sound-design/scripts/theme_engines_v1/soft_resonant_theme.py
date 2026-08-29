from __future__ import annotations

import math

from engines.common import SAMPLE_RATE, add_damped_mode, deterministic_noise, empty_stereo, one_pole_lowpass

ENGINE_ID = "soft_resonant_theme_v1"
GRAPH_ID = "paired_felt_arrival__overlapping_rounded_modal_settle"
SUPPORTED_EVENTS = ("quiet_message_received",)


def _felt_contact(channel: list[float], noise: list[float], start_s: float, amplitude: float) -> None:
    start = round(start_s * SAMPLE_RATE)
    length = round(0.032 * SAMPLE_RATE)
    for offset in range(length):
        progress = offset / max(1, length - 1)
        envelope = math.sin(math.pi * progress) ** 1.9 * math.exp(-1.8 * progress)
        channel[start + offset] += amplitude * envelope * noise[start + offset]


def render_quiet_message_received() -> tuple[list[float], list[float]]:
    """Two low-impact felt arrivals overlap into one rounded settled body."""
    left, right = empty_stereo(0.64)
    noise = one_pole_lowpass(deterministic_noise(len(left), 0xA114), 1320.0)
    _felt_contact(left, noise, 0.045, 0.050)
    _felt_contact(right, noise, 0.047, 0.048)
    _felt_contact(left, noise, 0.165, 0.033)
    _felt_contact(right, noise, 0.167, 0.032)
    for frequency, amplitude, decay in ((438.0, 0.19, 10.8), (706.0, 0.078, 15.8), (1015.0, 0.022, 23.0)):
        add_damped_mode(left, 0.052, frequency * 0.999, amplitude, decay, attack_s=0.010)
        add_damped_mode(right, 0.054, frequency * 1.001, amplitude * 0.98, decay * 1.03, attack_s=0.011)
    for frequency, amplitude, decay in ((412.0, 0.105, 13.0), (665.0, 0.037, 19.0)):
        add_damped_mode(left, 0.171, frequency * 0.999, amplitude, decay, attack_s=0.009)
        add_damped_mode(right, 0.173, frequency * 1.001, amplitude * 0.98, decay * 1.04, attack_s=0.010)
    return left, right
