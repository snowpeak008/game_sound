from __future__ import annotations

import math

from engines.common import SAMPLE_RATE, empty_stereo, raised_attack

ENGINE_ID = "clean_digital_product_v2"
GRAPH_ID = "two_operator_low_index_fm__single_acknowledgement"
SUPPORTED_EVENTS = ("setting_applied",)


def _render_channel(channel: list[float], detune: float, phase_offset: float) -> None:
    start = round(0.038 * SAMPLE_RATE)
    duration = 0.285
    end = min(len(channel), start + round(duration * SAMPLE_RATE))
    carrier_hz = 684.0 * (1.0 + detune)
    modulator_hz = carrier_hz * 1.503
    for index in range(start, end):
        age = (index - start) / SAMPLE_RATE
        progress = age / duration
        amplitude = raised_attack(age, 0.004) * math.exp(-6.8 * progress)
        modulation_index = 0.72 * math.exp(-8.5 * progress) + 0.08
        carrier_phase = math.tau * carrier_hz * age + phase_offset
        modulator = math.sin(math.tau * modulator_hz * age + 0.23)
        channel[index] += 0.255 * amplitude * math.sin(carrier_phase + modulation_index * modulator)


def render_setting_applied() -> tuple[list[float], list[float]]:
    """A single clean digital acknowledgement with no scan or melody."""
    left, right = empty_stereo(0.40)
    _render_channel(left, -0.00045, 0.0)
    _render_channel(right, 0.00045, 0.02)
    return left, right
