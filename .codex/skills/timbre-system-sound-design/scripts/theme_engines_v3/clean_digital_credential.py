from __future__ import annotations

import math

from engines.common import SAMPLE_RATE, empty_stereo, raised_attack

ENGINE_ID = "clean_digital_credential_v1"
GRAPH_ID = "phase_marked_credential__stable_authorization_seal"
SUPPORTED_EVENTS = ("credential_verified",)
ARCHITECTURAL_GATES = {
    "credential_mark_count": 1,
    "authorization_seal_count": 1,
    "scan_layer_count": 0,
    "melody_phrase_count": 0,
    "decorative_tail_count": 0,
    "maximum_modulation_index": 0.34,
}


def _fm_action(
    channel: list[float],
    start_s: float,
    duration_s: float,
    carrier_hz: float,
    amplitude: float,
    index: float,
    ratio: float,
    detune: float,
    phase_offset: float,
) -> None:
    start = round(start_s * SAMPLE_RATE)
    end = min(len(channel), start + round(duration_s * SAMPLE_RATE))
    carrier = carrier_hz * (1.0 + detune)
    for sample_index in range(start, end):
        age = (sample_index - start) / SAMPLE_RATE
        progress = age / duration_s
        envelope = raised_attack(age, 0.004) * math.exp(-4.8 * progress)
        mod_index = index * math.exp(-6.2 * progress) + 0.025
        phase = math.tau * carrier * age + phase_offset
        channel[sample_index] += amplitude * envelope * math.sin(
            phase + mod_index * math.sin(math.tau * carrier * ratio * age + 0.13)
        )


def _stable_seal(
    channel: list[float],
    start_s: float,
    duration_s: float,
    carrier_hz: float,
    amplitude: float,
    detune: float,
) -> None:
    start = round(start_s * SAMPLE_RATE)
    end = min(len(channel), start + round(duration_s * SAMPLE_RATE))
    carrier = carrier_hz * (1.0 + detune)
    for sample_index in range(start, end):
        age = (sample_index - start) / SAMPLE_RATE
        progress = age / duration_s
        envelope = raised_attack(age, 0.007) * (1.0 - progress) ** 1.45
        phase = math.tau * carrier * age
        restrained_fm = 0.12 * math.exp(-7.0 * progress) * math.sin(
            math.tau * carrier * 1.337 * age
        )
        body = math.sin(phase + restrained_fm)
        foundation = 0.16 * math.sin(phase * 0.5 + 0.08)
        channel[sample_index] += amplitude * envelope * (body + foundation)


def render_credential_verified() -> tuple[list[float], list[float]]:
    """One precise credential mark is followed by a stable authorization seal."""
    left, right = empty_stereo(0.58)
    _fm_action(left, 0.046, 0.118, 936.0, 0.115, 0.34, 1.271, -0.00035, 0.0)
    _fm_action(right, 0.047, 0.118, 936.0, 0.112, 0.34, 1.271, 0.00035, 0.025)
    _stable_seal(left, 0.188, 0.292, 684.0, 0.205, -0.00032)
    _stable_seal(right, 0.190, 0.292, 684.0, 0.201, 0.00032)
    return left, right
