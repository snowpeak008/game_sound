from __future__ import annotations

import math

from .common import SAMPLE_RATE, empty_stereo, raised_attack

ENGINE_ID = "crystal_fm_v1"
GRAPH_ID = "three_operator_fm__inharmonic_scan__resolved_crystal"


def _add_fm_gesture(
    channel: list[float], start_s: float, duration_s: float, carrier_hz: float,
    amplitude: float, ratio_a: float, ratio_b: float, index_a: float, index_b: float,
    pan_detune: float,
) -> None:
    start = round(start_s * SAMPLE_RATE)
    end = min(len(channel), start + round(duration_s * SAMPLE_RATE))
    for index in range(start, end):
        age = (index - start) / SAMPLE_RATE
        progress = age / duration_s
        attack = raised_attack(age, 0.0035)
        carrier_env = attack * math.exp(-4.4 * progress)
        mod_a = index_a * math.exp(-7.5 * progress)
        mod_b = index_b * math.exp(-13.0 * progress)
        phase = math.tau * carrier_hz * (1.0 + pan_detune) * age
        angle = phase + mod_a * math.sin(phase * ratio_a) + mod_b * math.sin(phase * ratio_b + 0.7)
        channel[index] += amplitude * carrier_env * math.sin(angle)


def render_device_added() -> tuple[list[float], list[float]]:
    """Two precise acquisition flashes resolve into a stable digital crystal."""
    left, right = empty_stereo(0.92)
    gestures = (
        (0.045, 0.105, 1210.0, 0.16, 1.414, 2.731, 2.8, 1.1),
        (0.178, 0.125, 1540.0, 0.14, 1.618, 3.141, 2.4, 0.9),
        (0.335, 0.46, 790.0, 0.26, 1.397, 2.618, 3.2, 1.35),
    )
    for values in gestures:
        _add_fm_gesture(left, *values, pan_detune=-0.0007)
        _add_fm_gesture(right, *values, pan_detune=0.0007)
    return left, right
