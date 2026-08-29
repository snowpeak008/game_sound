from __future__ import annotations

from .common import add_damped_mode, empty_stereo

ENGINE_ID = "soft_modal_v1"
GRAPH_ID = "soft_impulse__three_modal_banks__asymmetric_air_decay"


def render_device_added() -> tuple[list[float], list[float]]:
    """Soft arrival followed by an opening, settled modal response."""
    left, right = empty_stereo(1.08)
    banks = (
        (0.055, (286.0, 451.0, 683.0), (0.32, 0.20, 0.08), (7.5, 9.2, 12.5)),
        (0.245, (342.0, 539.0, 814.0), (0.26, 0.16, 0.065), (5.4, 7.2, 10.0)),
        (0.405, (382.0, 603.0, 907.0), (0.18, 0.11, 0.045), (4.5, 6.4, 9.0)),
    )
    for start, frequencies, amplitudes, decays in banks:
        for frequency, amplitude, decay in zip(frequencies, amplitudes, decays, strict=True):
            add_damped_mode(left, start, frequency * 0.998, amplitude, decay, attack_s=0.018)
            add_damped_mode(right, start + 0.002, frequency * 1.002, amplitude, decay, attack_s=0.021, phase=0.035)
    return left, right
