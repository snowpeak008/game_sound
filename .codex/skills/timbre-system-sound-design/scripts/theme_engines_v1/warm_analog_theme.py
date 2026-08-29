from __future__ import annotations

import math

from engines.common import SAMPLE_RATE, empty_stereo

ENGINE_ID = "warm_analog_theme_v1"
GRAPH_ID = "slow_harmonic_wake__stable_saturated_ready_rest"
SUPPORTED_EVENTS = ("session_ready",)


def _source(phase: float, drift: float) -> float:
    return (
        math.sin(phase)
        + 0.27 * math.sin(2.0 * phase + 0.08 * drift)
        + 0.095 * math.sin(3.0 * phase - 0.05 * drift)
        + 0.028 * math.sin(5.0 * phase)
    ) / 1.393


def _render_channel(channel: list[float], detune: float, phase_offset: float) -> None:
    start = round(0.050 * SAMPLE_RATE)
    duration = 0.72
    end = min(len(channel), start + round(duration * SAMPLE_RATE))
    lowpass_state = 0.0
    for index in range(start, end):
        age = (index - start) / SAMPLE_RATE
        progress = age / duration
        if progress < 0.16:
            envelope = math.sin(progress / 0.16 * math.pi / 2.0) ** 2
        else:
            envelope = math.exp(-3.7 * (progress - 0.16))
        aperture = math.sin(math.pi * min(1.0, progress / 0.56)) ** 2
        cutoff = 620.0 + 590.0 * aperture
        alpha = 1.0 - math.exp(-math.tau * cutoff / SAMPLE_RATE)
        frequency = 178.0 * (1.0 + detune)
        phase = math.tau * frequency * age + phase_offset
        raw = _source(phase, progress)
        lowpass_state += alpha * (raw - lowpass_state)
        channel[index] += 0.30 * envelope * math.tanh(1.08 * lowpass_state)


def render_session_ready() -> tuple[list[float], list[float]]:
    """A non-plucked harmonic body wakes gradually and rests without a melody."""
    left, right = empty_stereo(0.90)
    _render_channel(left, -0.0012, 0.0)
    _render_channel(right, 0.0012, 0.045)
    return left, right
