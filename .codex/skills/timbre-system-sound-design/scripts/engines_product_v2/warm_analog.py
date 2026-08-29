from __future__ import annotations

import math

from engines.common import SAMPLE_RATE, empty_stereo

ENGINE_ID = "warm_analog_product_v2"
GRAPH_ID = "bandlimited_harmonic_pluck__single_filter_settle"
SUPPORTED_EVENTS = ("setting_applied",)


def _voice(phase: float) -> float:
    return (
        math.sin(phase)
        + 0.31 * math.sin(2.0 * phase)
        + 0.12 * math.sin(3.0 * phase)
        + 0.045 * math.sin(4.0 * phase)
    ) / 1.475


def _render_channel(channel: list[float], detune: float, phase_offset: float) -> None:
    start = round(0.040 * SAMPLE_RATE)
    duration = 0.40
    end = min(len(channel), start + round(duration * SAMPLE_RATE))
    lowpass_state = 0.0
    for index in range(start, end):
        age = (index - start) / SAMPLE_RATE
        progress = age / duration
        attack = min(1.0, age / 0.012)
        envelope = math.sin(attack * math.pi / 2.0) ** 2 * math.exp(-5.5 * progress)
        cutoff = 1250.0 - 520.0 * min(1.0, progress * 1.7)
        alpha = 1.0 - math.exp(-math.tau * cutoff / SAMPLE_RATE)
        frequency = 252.0 * (1.0 + detune)
        raw = _voice(math.tau * frequency * age + phase_offset)
        lowpass_state += alpha * (raw - lowpass_state)
        channel[index] += 0.30 * envelope * math.tanh(1.12 * lowpass_state)


def render_setting_applied() -> tuple[list[float], list[float]]:
    """One rounded analogue pulse closes without a sweep or musical phrase."""
    left, right = empty_stereo(0.54)
    _render_channel(left, -0.0010, 0.0)
    _render_channel(right, 0.0010, 0.035)
    return left, right
