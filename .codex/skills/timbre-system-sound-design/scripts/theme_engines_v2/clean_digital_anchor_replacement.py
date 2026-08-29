from __future__ import annotations

import math

from engines.common import SAMPLE_RATE, empty_stereo, raised_attack

ENGINE_ID = "clean_digital_theme_v2_anchor_replacement"
GRAPH_ID = "configuration_register__low_index_stable_acknowledgement"
SUPPORTED_EVENTS = ("setting_applied",)
SOURCE_EVIDENCE_EVENT = "data_sync_completed"
SOURCE_EVIDENCE_QUALITY = "exceptional_high_confidence"
REPAIR_SCOPE = "replace_marginal_anchor_from_accepted_theme_vocabulary"


def _fm_action(channel: list[float], start_s: float, duration_s: float, carrier_hz: float, amplitude: float, index: float, detune: float) -> None:
    start = round(start_s * SAMPLE_RATE)
    end = min(len(channel), start + round(duration_s * SAMPLE_RATE))
    carrier = carrier_hz * (1.0 + detune)
    modulator = carrier * 1.503
    for sample_index in range(start, end):
        age = (sample_index - start) / SAMPLE_RATE
        progress = age / duration_s
        envelope = raised_attack(age, 0.005) * math.exp(-5.0 * progress)
        mod_index = index * math.exp(-7.2 * progress) + 0.04
        phase = math.tau * carrier * age
        channel[sample_index] += amplitude * envelope * math.sin(phase + mod_index * math.sin(math.tau * modulator * age + 0.19))


def render_setting_applied() -> tuple[list[float], list[float]]:
    """A concise configuration register resolves into a stable digital acknowledgement."""
    left, right = empty_stereo(0.62)
    _fm_action(left, 0.047, 0.115, 768.0, 0.090, 0.38, -0.0004)
    _fm_action(right, 0.048, 0.115, 768.0, 0.088, 0.38, 0.0004)
    _fm_action(left, 0.142, 0.375, 632.0, 0.235, 0.28, -0.0004)
    _fm_action(right, 0.144, 0.375, 632.0, 0.231, 0.28, 0.0004)
    return left, right
