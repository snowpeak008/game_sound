from __future__ import annotations

import math

from engines.common import SAMPLE_RATE, empty_stereo, raised_attack

ENGINE_ID = "clean_digital_theme_v1"
GRAPH_ID = "precise_fm_register__low_index_checksum_settle"
SUPPORTED_EVENTS = ("data_sync_completed",)


def _fm_action(channel: list[float], start_s: float, duration_s: float, carrier_hz: float, amplitude: float, index: float, detune: float) -> None:
    start = round(start_s * SAMPLE_RATE)
    end = min(len(channel), start + round(duration_s * SAMPLE_RATE))
    carrier = carrier_hz * (1.0 + detune)
    modulator = carrier * 1.503
    for sample_index in range(start, end):
        age = (sample_index - start) / SAMPLE_RATE
        progress = age / duration_s
        envelope = raised_attack(age, 0.0045) * math.exp(-5.3 * progress)
        mod_index = index * math.exp(-7.5 * progress) + 0.04
        phase = math.tau * carrier * age
        channel[sample_index] += amplitude * envelope * math.sin(phase + mod_index * math.sin(math.tau * modulator * age + 0.19))


def render_data_sync_completed() -> tuple[list[float], list[float]]:
    """A precise data register is followed by a calmer checksum settle."""
    left, right = empty_stereo(0.70)
    _fm_action(left, 0.048, 0.155, 812.0, 0.105, 0.42, -0.0004)
    _fm_action(right, 0.049, 0.155, 812.0, 0.103, 0.42, 0.0004)
    _fm_action(left, 0.205, 0.385, 608.0, 0.235, 0.30, -0.0004)
    _fm_action(right, 0.207, 0.385, 608.0, 0.231, 0.30, 0.0004)
    return left, right
