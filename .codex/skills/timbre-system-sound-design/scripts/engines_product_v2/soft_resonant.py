from __future__ import annotations

import math

from engines.common import SAMPLE_RATE, add_damped_mode, deterministic_noise, empty_stereo, one_pole_lowpass

ENGINE_ID = "soft_resonant_product_v2"
GRAPH_ID = "single_felt_contact__rounded_modal_settle"
SUPPORTED_EVENTS = ("setting_applied",)


def render_setting_applied() -> tuple[list[float], list[float]]:
    """One soft contact settles into a short, rounded resonance."""
    left, right = empty_stereo(0.50)
    noise = one_pole_lowpass(deterministic_noise(len(left), 0x50F7), 1450.0)
    start = round(0.034 * SAMPLE_RATE)
    length = round(0.026 * SAMPLE_RATE)
    for offset in range(length):
        age = offset / SAMPLE_RATE
        envelope = math.sin(math.pi * offset / max(1, length - 1)) ** 1.7 * math.exp(-22.0 * age)
        left[start + offset] += 0.075 * envelope * noise[start + offset]
        right[start + offset] += 0.072 * envelope * noise[start + offset]
    for frequency, amplitude, decay in ((392.0, 0.25, 11.0), (623.0, 0.11, 15.0), (875.0, 0.038, 21.0)):
        add_damped_mode(left, 0.041, frequency * 0.999, amplitude, decay, attack_s=0.007)
        add_damped_mode(right, 0.043, frequency * 1.001, amplitude * 0.98, decay * 1.03, attack_s=0.008)
    return left, right
