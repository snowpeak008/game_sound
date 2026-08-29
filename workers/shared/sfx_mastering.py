"""Model-independent, profile-driven safety mastering for Timbre SFX workers.

The module deliberately owns no model loading or prompt logic.  A provider hands it a
48 kHz ``torch.Tensor`` and receives an attenuation-only mastered tensor plus a strict
audit payload.  Profiles are software-owned JSON, so replacing the generation model
does not replace Timbre's delivery policy.
"""

from __future__ import annotations

from dataclasses import dataclass
import hashlib
import json
import math
from pathlib import Path
from typing import Any


PROFILE_REGISTRY_PATH = Path(__file__).with_name("sfx_mastering_profiles.v1.json")
EXPECTED_PROFILE_IDS = (
    "general_transparent",
    "ui_tonal_soft",
    "magic_energy",
    "projectile_whoosh",
    "impact_heavy",
    "material_bright",
    "ambience_natural",
    "foley_natural",
    "low_frequency_cinematic",
)
MAX_SPECTRAL_WINDOWS = 3
SPECTRAL_WINDOW_FRAMES = 131_072


class SfxMasteringError(RuntimeError):
    """Fail-closed error raised when a profile or mastered result is invalid."""

    def __init__(self, code: str, message: str, details: dict[str, Any] | None = None) -> None:
        super().__init__(message)
        self.code = code
        self.details = details or {}


@dataclass(frozen=True)
class MasteringResult:
    waveform: Any
    policy_version: str
    profile_id: str
    profile_fingerprint: str
    raw_metrics: dict[str, float | int]
    final_metrics: dict[str, float | int]
    actions: tuple[dict[str, float | int | str], ...]
    passed: bool
    failure_reasons: tuple[str, ...]


def canonical_json(value: Any) -> bytes:
    """Return the bounded SFX contract form shared with JSON.stringify.

    JSON numbers do not distinguish ``1`` from ``1.0``.  Python's encoder does,
    while the JavaScript and Rust contract readers normalize an exactly integral
    finite value to the integer spelling.  The SFX contracts use bounded ordinary
    decimal numbers, so normalizing integral floats before sorted compact encoding
    closes that cross-runtime identity gap without accepting NaN or infinity.
    """

    def normalize(item: Any) -> Any:
        if isinstance(item, dict):
            return {key: normalize(nested) for key, nested in item.items()}
        if isinstance(item, list):
            return [normalize(nested) for nested in item]
        if isinstance(item, tuple):
            return [normalize(nested) for nested in item]
        if isinstance(item, float):
            if not math.isfinite(item):
                raise SfxMasteringError(
                    "SFX_MASTERING_CANONICAL_JSON_INVALID",
                    "canonical JSON numbers must be finite",
                )
            if item.is_integer():
                return int(item)
        return item

    return json.dumps(
        normalize(value),
        ensure_ascii=False,
        sort_keys=True,
        separators=(",", ":"),
        allow_nan=False,
    ).encode("utf-8")


def sha256_canonical(value: Any) -> str:
    return hashlib.sha256(canonical_json(value)).hexdigest()


def load_profile_registry(path: Path = PROFILE_REGISTRY_PATH) -> dict[str, Any]:
    try:
        registry = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, json.JSONDecodeError) as error:
        raise SfxMasteringError("SFX_MASTERING_PROFILE_INVALID", f"cannot read profile registry: {error}") from error
    validate_profile_registry(registry)
    return registry


def validate_profile_registry(registry: Any) -> None:
    if not isinstance(registry, dict) or set(registry) != {
        "schema_version",
        "policy_version",
        "sample_rate_hz",
        "profiles",
    }:
        raise SfxMasteringError("SFX_MASTERING_PROFILE_INVALID", "profile registry has an invalid root shape")
    if registry["schema_version"] != "1.0.0" or registry["policy_version"] != "timbre-sfx-mastering-v1":
        raise SfxMasteringError("SFX_MASTERING_PROFILE_INVALID", "profile registry version is unsupported")
    if registry["sample_rate_hz"] != 48_000:
        raise SfxMasteringError("SFX_MASTERING_PROFILE_INVALID", "profile registry must target 48 kHz")
    profiles = registry["profiles"]
    if not isinstance(profiles, list) or tuple(item.get("id") for item in profiles if isinstance(item, dict)) != EXPECTED_PROFILE_IDS:
        raise SfxMasteringError("SFX_MASTERING_PROFILE_INVALID", "profile registry must contain the frozen ordered profile set")
    for profile in profiles:
        _validate_profile(profile)


def profile_by_id(profile_id: str, registry: dict[str, Any] | None = None) -> tuple[dict[str, Any], str, str]:
    active_registry = registry or load_profile_registry()
    validate_profile_registry(active_registry)
    for profile in active_registry["profiles"]:
        if profile["id"] == profile_id:
            return profile, active_registry["policy_version"], sha256_canonical(profile)
    raise SfxMasteringError("SFX_MASTERING_PROFILE_UNKNOWN", f"unknown SFX mastering profile: {profile_id}")


def apply_mastering(
    waveform: Any,
    sample_rate: int,
    profile_id: str,
    *,
    torch_module: Any,
    audio_functional: Any,
    registry: dict[str, Any] | None = None,
) -> MasteringResult:
    profile, policy_version, fingerprint = profile_by_id(profile_id, registry)
    value = _validate_waveform(waveform, sample_rate, torch_module).to(dtype=torch_module.float32).clone()
    raw_metrics = measure_waveform(value, sample_rate, profile, torch_module=torch_module)
    actions: list[dict[str, float | int | str]] = []

    value = value - value.mean(dim=-1, keepdim=True)
    value = audio_functional.highpass_biquad(
        value,
        sample_rate,
        cutoff_freq=float(profile["base_highpass_hz"]),
        Q=0.707,
    )
    actions.append({"type": "dc_remove_and_highpass", "cutoff_hz": float(profile["base_highpass_hz"])})

    thresholds = profile["thresholds"]
    adaptive = profile["adaptive"]
    for cutoff_hz in adaptive["highpass_steps_hz"]:
        metrics = measure_waveform(value, sample_rate, profile, torch_module=torch_module)
        if float(metrics["sub_bass_ratio"]) <= float(thresholds["control_sub_bass_ratio"]):
            break
        value = audio_functional.highpass_biquad(value, sample_rate, cutoff_freq=float(cutoff_hz), Q=0.707)
        actions.append({"type": "adaptive_sub_bass_control", "cutoff_hz": float(cutoff_hz)})

    for _ in range(int(adaptive["max_resonance_cuts"])):
        metrics = measure_waveform(value, sample_rate, profile, torch_module=torch_module)
        ratio = float(metrics["harsh_band_ratio"])
        control = float(thresholds["control_harsh_ratio"])
        if ratio <= control:
            break
        center = float(metrics["harsh_center_hz"])
        proposed_gain = -max(abs(float(adaptive["resonance_gain_db_max"])), (ratio - control) * 20.0)
        gain_db = max(float(adaptive["resonance_gain_db_min"]), min(float(adaptive["resonance_gain_db_max"]), proposed_gain))
        window_hz = float(profile["analysis_bands"]["harsh_window_hz"])
        proposed_q = center / max(window_hz, 1.0)
        q = max(float(adaptive["resonance_q_min"]), min(float(adaptive["resonance_q_max"]), proposed_q))
        value = audio_functional.equalizer_biquad(value, sample_rate, center_freq=center, gain=gain_db, Q=q)
        actions.append({"type": "adaptive_resonance_cut", "center_hz": center, "gain_db": gain_db, "q": q})

    for _ in range(int(adaptive["max_presence_cuts"])):
        metrics = measure_waveform(value, sample_rate, profile, torch_module=torch_module)
        if float(metrics["presence_ratio"]) <= float(thresholds["control_presence_ratio"]):
            break
        value = audio_functional.equalizer_biquad(
            value,
            sample_rate,
            center_freq=float(adaptive["presence_center_hz"]),
            gain=float(adaptive["presence_gain_db"]),
            Q=float(adaptive["presence_q"]),
        )
        actions.append(
            {
                "type": "adaptive_presence_cut",
                "center_hz": float(adaptive["presence_center_hz"]),
                "gain_db": float(adaptive["presence_gain_db"]),
                "q": float(adaptive["presence_q"]),
            }
        )

    value = audio_functional.lowpass_biquad(
        value,
        sample_rate,
        cutoff_freq=float(profile["lowpass_hz"]),
        Q=0.707,
    )
    actions.append({"type": "lowpass", "cutoff_hz": float(profile["lowpass_hz"])})
    value, fade_action = _apply_cosine_fades(value, sample_rate, profile, torch_module)
    actions.append(fade_action)

    peak = float(value.abs().max().item())
    target_linear = 10.0 ** (float(profile["target_peak_dbfs"]) / 20.0)
    if peak > target_linear:
        linear_gain = target_linear / peak
        value = value * linear_gain
        actions.append(
            {
                "type": "attenuation_only_peak_cap",
                "target_dbfs": float(profile["target_peak_dbfs"]),
                "linear_gain": linear_gain,
            }
        )

    if not bool(torch_module.isfinite(value).all()):
        raise SfxMasteringError("SFX_MASTERING_OUTPUT_INVALID", "mastered waveform contains NaN or infinity")
    final_metrics = measure_waveform(value, sample_rate, profile, torch_module=torch_module)
    failures = tuple(evaluate_metrics(final_metrics, profile))
    return MasteringResult(
        waveform=value,
        policy_version=policy_version,
        profile_id=profile_id,
        profile_fingerprint=fingerprint,
        raw_metrics=raw_metrics,
        final_metrics=final_metrics,
        actions=tuple(_round_action(action) for action in actions),
        passed=not failures,
        failure_reasons=failures,
    )


def measure_waveform(
    waveform: Any,
    sample_rate: int,
    profile: dict[str, Any],
    *,
    torch_module: Any,
) -> dict[str, float | int]:
    value = _validate_waveform(waveform, sample_rate, torch_module).to(dtype=torch_module.float32)
    mono = value.mean(dim=0)
    mono = mono - mono.mean()
    frames = int(mono.numel())
    starts = _spectral_window_starts(frames)
    aggregate_power = None
    frequency = None
    for start in starts:
        section = mono[start : min(frames, start + SPECTRAL_WINDOW_FRAMES)]
        window = torch_module.hann_window(section.numel(), device=section.device, dtype=section.dtype)
        power = torch_module.fft.rfft(section * window).abs().square()
        section_frequency = torch_module.fft.rfftfreq(section.numel(), 1 / sample_rate).to(power.device)
        if aggregate_power is None:
            aggregate_power = power
            frequency = section_frequency
        elif power.numel() == aggregate_power.numel():
            aggregate_power = aggregate_power + power
        else:
            # This occurs only for a short final section; interpolate deterministically onto
            # the first window's frequency grid instead of allocating an unbounded full FFT.
            aggregate_power = aggregate_power + _interpolate_power(power, aggregate_power.numel(), torch_module)
    assert aggregate_power is not None and frequency is not None
    total = aggregate_power.sum().clamp_min(1e-20)

    def ratio(bounds: list[float]) -> float:
        low, high = (float(bounds[0]), float(bounds[1]))
        mask = (frequency >= low) & (frequency < high)
        return float((aggregate_power[mask].sum() / total).item())

    bands = profile["analysis_bands"]
    harsh_low, harsh_high = (int(bands["harsh_scan_hz"][0]), int(bands["harsh_scan_hz"][1]))
    harsh_window = int(bands["harsh_window_hz"])
    harsh_step = max(1, int(bands["harsh_step_hz"]))
    strongest_ratio = 0.0
    strongest_center = float(harsh_low + harsh_window / 2)
    for low in range(harsh_low, max(harsh_low + 1, harsh_high - harsh_window + 1), harsh_step):
        candidate = ratio([low, low + harsh_window])
        if candidate > strongest_ratio:
            strongest_ratio = candidate
            strongest_center = float(low + harsh_window / 2)

    dominant_low, dominant_high = bands["dominant_hz"]
    audible = (frequency >= float(dominant_low)) & (frequency <= float(dominant_high))
    if bool(audible.any()) and float(aggregate_power[audible].sum().item()) > 0:
        dominant_frequency = float(frequency[audible][aggregate_power[audible].argmax()].item())
    else:
        dominant_frequency = 0.0
    peak = float(value.abs().max().item())
    rms = float(value.square().mean().sqrt().item())
    return {
        "peak_dbfs": _linear_to_dbfs(peak),
        "rms_dbfs": _linear_to_dbfs(rms),
        "clip_sample_count": int((value.abs() >= 1.0).sum().item()),
        "sub_bass_ratio": _round_ratio(ratio(bands["sub_bass_hz"])),
        "body_ratio": _round_ratio(ratio(bands["body_hz"])),
        "presence_ratio": _round_ratio(ratio(bands["presence_hz"])),
        "harsh_band_ratio": _round_ratio(strongest_ratio),
        "harsh_center_hz": round(strongest_center, 3),
        "dominant_frequency_hz": round(dominant_frequency, 3),
    }


def evaluate_metrics(metrics: dict[str, float | int], profile: dict[str, Any]) -> list[str]:
    thresholds = profile["thresholds"]
    failures: list[str] = []
    if int(metrics["clip_sample_count"]) != 0:
        failures.append("clip_samples")
    if float(metrics["peak_dbfs"]) > float(profile["target_peak_dbfs"]) + 0.01:
        failures.append("peak_ceiling")
    if float(metrics["rms_dbfs"]) < float(thresholds["minimum_rms_dbfs"]):
        failures.append("minimum_rms")
    if float(metrics["sub_bass_ratio"]) > float(thresholds["max_sub_bass_ratio"]):
        failures.append("sub_bass_ratio")
    if float(metrics["body_ratio"]) < float(thresholds["min_body_ratio"]):
        failures.append("body_ratio")
    if float(metrics["presence_ratio"]) > float(thresholds["max_presence_ratio"]):
        failures.append("presence_ratio")
    if float(metrics["harsh_band_ratio"]) > float(thresholds["max_harsh_ratio"]):
        failures.append("harsh_band_ratio")
    dominant_low, dominant_high = profile["analysis_bands"]["dominant_hz"]
    if not float(dominant_low) <= float(metrics["dominant_frequency_hz"]) <= float(dominant_high):
        failures.append("dominant_frequency")
    return failures


def _validate_profile(profile: Any) -> None:
    if not isinstance(profile, dict):
        raise SfxMasteringError("SFX_MASTERING_PROFILE_INVALID", "profile must be an object")
    required = {
        "id",
        "display_name",
        "description",
        "target_peak_dbfs",
        "base_highpass_hz",
        "lowpass_hz",
        "fade_in_ms",
        "fade_out_ms",
        "analysis_bands",
        "thresholds",
        "adaptive",
    }
    if set(profile) != required or profile.get("id") not in EXPECTED_PROFILE_IDS:
        raise SfxMasteringError("SFX_MASTERING_PROFILE_INVALID", "profile shape or id is invalid")
    for label, bounds in profile["analysis_bands"].items():
        if label in {"harsh_window_hz", "harsh_step_hz"}:
            if not _finite_number(bounds) or float(bounds) <= 0:
                raise SfxMasteringError("SFX_MASTERING_PROFILE_INVALID", f"{profile['id']} {label} must be positive")
        elif not isinstance(bounds, list) or len(bounds) != 2 or not all(_finite_number(value) for value in bounds) or not 0 <= float(bounds[0]) < float(bounds[1]) <= 24_000:
            raise SfxMasteringError("SFX_MASTERING_PROFILE_INVALID", f"{profile['id']} {label} range is invalid")
    if not 0 < float(profile["base_highpass_hz"]) < float(profile["lowpass_hz"]) < 24_000:
        raise SfxMasteringError("SFX_MASTERING_PROFILE_INVALID", f"{profile['id']} filter bounds are invalid")
    steps = profile["adaptive"]["highpass_steps_hz"]
    if steps != sorted(set(steps)) or any(not float(profile["base_highpass_hz"]) < float(value) < float(profile["lowpass_hz"]) for value in steps):
        raise SfxMasteringError("SFX_MASTERING_PROFILE_INVALID", f"{profile['id']} highpass steps are invalid")
    thresholds = profile["thresholds"]
    for control, maximum in (
        ("control_sub_bass_ratio", "max_sub_bass_ratio"),
        ("control_presence_ratio", "max_presence_ratio"),
        ("control_harsh_ratio", "max_harsh_ratio"),
    ):
        if not 0 <= float(thresholds[control]) <= float(thresholds[maximum]) <= 1:
            raise SfxMasteringError("SFX_MASTERING_PROFILE_INVALID", f"{profile['id']} {control}/{maximum} are invalid")
    if not 0 <= float(thresholds["min_body_ratio"]) <= 1:
        raise SfxMasteringError("SFX_MASTERING_PROFILE_INVALID", f"{profile['id']} body threshold is invalid")
    adaptive = profile["adaptive"]
    if not -12 <= float(adaptive["resonance_gain_db_min"]) <= float(adaptive["resonance_gain_db_max"]) <= 0:
        raise SfxMasteringError("SFX_MASTERING_PROFILE_INVALID", f"{profile['id']} resonance gains must be attenuation-only")
    if not float(adaptive["presence_gain_db"]) <= 0:
        raise SfxMasteringError("SFX_MASTERING_PROFILE_INVALID", f"{profile['id']} presence gain must be attenuation-only")
    if not 0 < float(adaptive["resonance_q_min"]) <= float(adaptive["resonance_q_max"]):
        raise SfxMasteringError("SFX_MASTERING_PROFILE_INVALID", f"{profile['id']} resonance Q range is invalid")


def _validate_waveform(waveform: Any, sample_rate: int, torch_module: Any) -> Any:
    if sample_rate != 48_000:
        raise SfxMasteringError("SFX_MASTERING_AUDIO_INVALID", "SFX mastering requires 48 kHz audio")
    if not hasattr(waveform, "ndim") or waveform.ndim != 2 or waveform.shape[0] not in (1, 2) or waveform.shape[1] < 2:
        raise SfxMasteringError("SFX_MASTERING_AUDIO_INVALID", "waveform must be non-empty mono or stereo channels-first audio")
    if not bool(torch_module.isfinite(waveform).all()):
        raise SfxMasteringError("SFX_MASTERING_AUDIO_INVALID", "waveform contains NaN or infinity")
    return waveform


def _spectral_window_starts(frame_count: int) -> tuple[int, ...]:
    if frame_count <= SPECTRAL_WINDOW_FRAMES:
        return (0,)
    final_start = frame_count - SPECTRAL_WINDOW_FRAMES
    if MAX_SPECTRAL_WINDOWS == 1:
        return (final_start // 2,)
    return tuple(round(final_start * index / (MAX_SPECTRAL_WINDOWS - 1)) for index in range(MAX_SPECTRAL_WINDOWS))


def _interpolate_power(power: Any, target_length: int, torch_module: Any) -> Any:
    # ``torch.nn.functional.interpolate`` is used only on bounded spectra.
    source = power.reshape(1, 1, -1)
    return torch_module.nn.functional.interpolate(source, size=target_length, mode="linear", align_corners=True).reshape(-1)


def _apply_cosine_fades(value: Any, sample_rate: int, profile: dict[str, Any], torch_module: Any) -> tuple[Any, dict[str, float | int | str]]:
    frames = int(value.shape[-1])
    requested_in = round(sample_rate * float(profile["fade_in_ms"]) / 1000.0)
    requested_out = round(sample_rate * float(profile["fade_out_ms"]) / 1000.0)
    fade_in_frames = min(requested_in, frames // 2)
    fade_out_frames = min(requested_out, frames - fade_in_frames)
    if fade_in_frames > 0:
        phase = torch_module.linspace(0, math.pi / 2, fade_in_frames, device=value.device, dtype=value.dtype)
        value[..., :fade_in_frames] *= torch_module.sin(phase).square()
    if fade_out_frames > 0:
        phase = torch_module.linspace(math.pi / 2, 0, fade_out_frames, device=value.device, dtype=value.dtype)
        value[..., -fade_out_frames:] *= torch_module.sin(phase).square()
    return value, {
        "type": "cosine_squared_fade",
        "fade_in_frames": fade_in_frames,
        "fade_out_frames": fade_out_frames,
        "fade_in_ms": round(fade_in_frames * 1000.0 / sample_rate, 3),
        "fade_out_ms": round(fade_out_frames * 1000.0 / sample_rate, 3),
    }


def _round_action(action: dict[str, float | int | str]) -> dict[str, float | int | str]:
    return {key: round(value, 6) if isinstance(value, float) else value for key, value in action.items()}


def _linear_to_dbfs(value: float) -> float:
    if not math.isfinite(value) or value <= 0:
        return -120.0
    return round(max(-120.0, min(12.0, 20.0 * math.log10(value))), 3)


def _round_ratio(value: float) -> float:
    return round(max(0.0, min(1.0, value)), 9)


def _finite_number(value: Any) -> bool:
    return isinstance(value, (int, float)) and not isinstance(value, bool) and math.isfinite(float(value))
