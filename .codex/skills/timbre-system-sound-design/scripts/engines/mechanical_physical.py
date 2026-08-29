from __future__ import annotations

import math

from .common import SAMPLE_RATE, add_damped_mode, deterministic_noise, empty_stereo, one_pole_lowpass

ENGINE_ID = "mechanical_physical_v1"
GRAPH_ID = "stick_slip_rail__connector_contact__damped_latch_chassis"


def render_device_added() -> tuple[list[float], list[float]]:
    """A connector slides into a guide, makes contact, then a latch settles."""
    left, right = empty_stereo(0.96)
    count = len(left)
    noise_left = one_pole_lowpass(deterministic_noise(count, 0x51A7E), 2100.0)
    noise_right = one_pole_lowpass(deterministic_noise(count, 0x91C43), 2250.0)
    slide_start = round(0.07 * SAMPLE_RATE)
    slide_end = round(0.305 * SAMPLE_RATE)
    for index in range(slide_start, slide_end):
        age = (index - slide_start) / SAMPLE_RATE
        progress = age / 0.235
        window = math.sin(math.pi * progress) ** 1.4
        stick_slip = 0.28 + 0.72 * max(0.0, math.sin(math.tau * (34.0 + 18.0 * progress) * age)) ** 5
        left[index] += 0.17 * window * stick_slip * noise_left[index]
        right[index] += 0.16 * window * stick_slip * noise_right[index]

    contact = round(0.318 * SAMPLE_RATE)
    for offset in range(round(0.008 * SAMPLE_RATE)):
        envelope = math.exp(-offset / (0.0015 * SAMPLE_RATE))
        impulse = (1.0 if offset == 0 else noise_left[contact + offset]) * envelope
        left[contact + offset] += 0.19 * impulse
        right[contact + offset] += 0.18 * impulse

    for frequency, amplitude, decay in ((430.0, 0.25, 10.5), (915.0, 0.16, 16.0), (1710.0, 0.075, 24.0)):
        add_damped_mode(left, 0.319, frequency * 0.997, amplitude, decay, attack_s=0.0015)
        add_damped_mode(right, 0.321, frequency * 1.003, amplitude, decay, attack_s=0.0015)
    add_damped_mode(left, 0.445, 268.0, 0.10, 11.5, attack_s=0.003)
    add_damped_mode(right, 0.447, 276.0, 0.097, 12.0, attack_s=0.003)
    return left, right
