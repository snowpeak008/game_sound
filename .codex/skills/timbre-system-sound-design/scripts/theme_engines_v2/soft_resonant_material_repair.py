from __future__ import annotations

import math

from engines.common import SAMPLE_RATE, add_damped_mode, deterministic_noise, empty_stereo, one_pole_lowpass

ENGINE_ID = "soft_resonant_theme_v2_material_repair"
GRAPH_ID = "single_felt_arrival__single_widely_spaced_short_modal_settle"
SUPPORTED_EVENTS = ("quiet_message_received",)
RETIRED_GRAPH_ID = "paired_felt_arrival__overlapping_rounded_modal_settle"
REPAIR_SCOPE = "remove_overlapping_low_mid_modal_density"


def _felt_arrival(channel: list[float], noise: list[float], start_s: float, amplitude: float) -> None:
    start = round(start_s * SAMPLE_RATE)
    length = round(0.038 * SAMPLE_RATE)
    for offset in range(length):
        progress = offset / max(1, length - 1)
        envelope = math.sin(math.pi * progress) ** 1.8 * math.exp(-2.2 * progress)
        channel[start + offset] += amplitude * envelope * noise[start + offset]


def render_quiet_message_received() -> tuple[list[float], list[float]]:
    """One felt arrival settles through one sparse, rapidly damped modal set."""
    left, right = empty_stereo(0.56)
    raw_noise = deterministic_noise(len(left), 0xA215)
    softened_noise = one_pole_lowpass(raw_noise, 1850.0)
    low_mid_buildup = one_pole_lowpass(raw_noise, 260.0)
    noise = [soft - low for soft, low in zip(softened_noise, low_mid_buildup, strict=True)]
    _felt_arrival(left, noise, 0.047, 0.065)
    _felt_arrival(right, noise, 0.049, 0.062)
    for frequency, amplitude, decay in ((612.0, 0.18, 17.0), (1040.0, 0.055, 27.0), (1675.0, 0.013, 40.0)):
        add_damped_mode(left, 0.058, frequency * 0.999, amplitude, decay, attack_s=0.009)
        add_damped_mode(right, 0.060, frequency * 1.001, amplitude * 0.98, decay * 1.04, attack_s=0.010)
    return left, right
