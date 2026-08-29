from __future__ import annotations

import math

from .common import SAMPLE_RATE, empty_stereo

ENGINE_ID = "warm_subtractive_v1"
GRAPH_ID = "bandlimited_harmonic_voice__dynamic_svf_proxy__soft_saturation"


def _harmonic_voice(phase: float, brightness: float) -> float:
    total = 0.0
    norm = 0.0
    for harmonic in range(1, 13):
        amplitude = math.exp(-harmonic / max(1.2, brightness)) / harmonic
        total += amplitude * math.sin(phase * harmonic)
        norm += amplitude
    return total / max(norm, 1e-9)


def render_device_added() -> tuple[list[float], list[float]]:
    """One warm handshake opens harmonically, then settles without a beep sequence."""
    left, right = empty_stereo(1.12)
    state_left = 0.0
    state_right = 0.0
    start = round(0.055 * SAMPLE_RATE)
    end = round(0.91 * SAMPLE_RATE)
    for index in range(start, end):
        age = (index - start) / SAMPLE_RATE
        progress = age / 0.855
        if progress < 0.24:
            envelope = math.sin(progress / 0.24 * math.pi / 2.0) ** 2
        else:
            envelope = math.exp(-3.5 * (progress - 0.24))
        aperture = math.sin(math.pi * min(1.0, progress / 0.58)) ** 2
        cutoff = 520.0 + 1450.0 * aperture
        alpha = 1.0 - math.exp(-math.tau * cutoff / SAMPLE_RATE)
        base_hz = 196.0 * (1.0 + 0.035 * math.sin(math.pi * progress))
        phase_left = math.tau * base_hz * age
        phase_right = math.tau * base_hz * 1.0035 * age + 0.05
        raw_left = 0.76 * _harmonic_voice(phase_left, 5.0) + 0.24 * math.sin(phase_left * 1.5)
        raw_right = 0.76 * _harmonic_voice(phase_right, 5.2) + 0.24 * math.sin(phase_right * 1.5)
        state_left += alpha * (raw_left - state_left)
        state_right += alpha * (raw_right - state_right)
        warmth = 0.34 * envelope
        left[index] += warmth * math.tanh(1.35 * state_left)
        right[index] += warmth * math.tanh(1.35 * state_right)
    return left, right
