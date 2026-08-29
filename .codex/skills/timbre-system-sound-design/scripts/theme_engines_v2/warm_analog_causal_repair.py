from __future__ import annotations

import math

from engines.common import SAMPLE_RATE, empty_stereo, raised_attack

ENGINE_ID = "warm_analog_theme_v2_causal_repair"
GRAPH_ID = "slow_harmonic_wake__same_material_ready_closure"
SUPPORTED_EVENTS = ("session_ready",)
PRESERVED_GRAPH_ID = "slow_harmonic_wake__stable_saturated_ready_rest"
REPAIR_SCOPE = "add_explicit_same_material_completion_boundary"


def _source(phase: float, drift: float) -> float:
    return (
        math.sin(phase)
        + 0.27 * math.sin(2.0 * phase + 0.08 * drift)
        + 0.095 * math.sin(3.0 * phase - 0.05 * drift)
        + 0.028 * math.sin(5.0 * phase)
    ) / 1.393


def _render_channel(channel: list[float], detune: float, phase_offset: float) -> None:
    start = round(0.050 * SAMPLE_RATE)
    wake_duration = 0.60
    wake_end = min(len(channel), start + round(wake_duration * SAMPLE_RATE))
    lowpass_state = 0.0
    for index in range(start, wake_end):
        age = (index - start) / SAMPLE_RATE
        progress = age / wake_duration
        if progress < 0.18:
            envelope = math.sin(progress / 0.18 * math.pi / 2.0) ** 2
        else:
            envelope = math.exp(-4.1 * (progress - 0.18))
        aperture = math.sin(math.pi * min(1.0, progress / 0.58)) ** 2
        cutoff = 620.0 + 590.0 * aperture
        alpha = 1.0 - math.exp(-math.tau * cutoff / SAMPLE_RATE)
        frequency = 178.0 * (1.0 + detune)
        raw = _source(math.tau * frequency * age + phase_offset, progress)
        lowpass_state += alpha * (raw - lowpass_state)
        channel[index] += 0.265 * envelope * math.tanh(1.08 * lowpass_state)

    closure_start_s = 0.565
    closure_duration = 0.24
    closure_start = round(closure_start_s * SAMPLE_RATE)
    closure_end = min(len(channel), closure_start + round(closure_duration * SAMPLE_RATE))
    for index in range(closure_start, closure_end):
        age = (index - closure_start) / SAMPLE_RATE
        envelope = raised_attack(age, 0.009) * math.exp(-14.5 * age)
        frequency = 178.0 * (1.0 + detune)
        phase = math.tau * frequency * age + phase_offset
        channel[index] += 0.125 * envelope * math.tanh(1.05 * _source(phase, 1.0))


def render_session_ready() -> tuple[list[float], list[float]]:
    """The accepted warm wake gains one restrained same-material ready closure."""
    left, right = empty_stereo(0.88)
    _render_channel(left, -0.0012, 0.0)
    _render_channel(right, 0.0012, 0.045)
    return left, right
