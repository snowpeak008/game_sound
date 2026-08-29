"""Render SSO Mixed Chorus group beds and create dry/wet A/B demos.

The dry stems are rendered through the existing instrument-render wrapper.
Reverb follows the Batch 5 fallback order: pedalboard first, then a
deterministic NumPy synthetic-hall convolution. No external IR is used.
"""

from __future__ import annotations

import argparse
from datetime import datetime, timezone
import hashlib
import importlib.metadata
import json
import math
import os
from pathlib import Path
import struct
import sys
import uuid
import wave

import numpy as np


REPO_ROOT = Path(__file__).resolve().parents[2]
INSTRUMENT_RENDER_ROOT = REPO_ROOT / "workers" / "instrument-render"
sys.path.insert(0, str(INSTRUMENT_RENDER_ROOT))

from sfizz_render import DEFAULT_CATALOG, DEFAULT_SFIZZ, load_catalog, render  # noqa: E402


PPQ = 480
SAMPLE_RATE = 48_000
OUTPUT_ROOT = Path(__file__).resolve().parent
GENERATED_ROOT = OUTPUT_ROOT / "generated"
MIDI_ROOT = OUTPUT_ROOT / "midi"
INSTRUMENT_ID = "choir-pad"


SEGMENTS: tuple[dict[str, object], ...] = (
    {
        "id": "01-sustained-harmony-pad",
        "name_zh": "持续和声 pad",
        "bpm": 72,
        "context": "静态叙事、场景转换或管弦配乐下方的长音元音群奏铺底。",
        "harmonic_plan": "C major -> A minor -> D minor -> G major；每个和声持续八拍。",
        "builder": "sustained_pad",
        "reverb": {
            "room_size": 0.88,
            "damping": 0.62,
            "wet_level": 0.34,
            "dry_level": 1.0,
            "width": 0.95,
            "freeze_mode": 0.0,
            "tail_seconds": 4.0,
            "common_window_rms_delta_db": 0.0,
        },
    },
    {
        "id": "02-slow-harmony-swell",
        "name_zh": "缓进和声",
        "bpm": 68,
        "context": "段落式渐入、情绪抬升或过场呼应中的渐强混声合唱铺底。",
        "harmonic_plan": "D minor -> B-flat major -> C major -> A minor；CC1 分段渐强。",
        "builder": "slow_swell",
        "reverb": {
            "room_size": 0.92,
            "damping": 0.56,
            "wet_level": 0.39,
            "dry_level": 1.0,
            "width": 1.0,
            "freeze_mode": 0.0,
            "tail_seconds": 4.5,
            "common_window_rms_delta_db": 0.0,
        },
    },
    {
        "id": "03-wide-cadence-bed",
        "name_zh": "宽音域终止式铺底",
        "bpm": 76,
        "context": "电影化合奏段落中的宽音域混声层；低声部先入、女声层稍后叠入，始终为群奏。",
        "harmonic_plan": "G minor -> E-flat major -> B-flat major -> F major -> G minor；同一 SSO patch 分层进入。",
        "builder": "wide_cadence",
        "reverb": {
            "room_size": 0.84,
            "damping": 0.66,
            "wet_level": 0.31,
            "dry_level": 1.0,
            "width": 0.92,
            "freeze_mode": 0.0,
            "tail_seconds": 3.8,
            "common_window_rms_delta_db": 0.0,
        },
    },
)


def _vlq(value: int) -> bytes:
    if value < 0:
        raise ValueError("MIDI delta cannot be negative")
    encoded = [value & 0x7F]
    value >>= 7
    while value:
        encoded.append(0x80 | (value & 0x7F))
        value >>= 7
    return bytes(reversed(encoded))


def _tick(beats: float) -> int:
    return round(beats * PPQ)


def _note(
    events: list[tuple[int, int, bytes]],
    start_beats: float,
    duration_beats: float,
    pitch: int,
    velocity: int,
) -> None:
    start = _tick(start_beats)
    end = _tick(start_beats + duration_beats)
    events.append((start, 2, bytes((0x90, pitch, velocity))))
    events.append((end, 1, bytes((0x80, pitch, 0))))


def _cc1(events: list[tuple[int, int, bytes]], beats: float, value: int) -> None:
    if not 0 <= value <= 127:
        raise ValueError(f"CC1 value out of range: {value}")
    events.append((_tick(beats), 0, bytes((0xB0, 0x01, value))))


def _sustained_pad_events() -> tuple[list[tuple[int, int, bytes]], int]:
    events: list[tuple[int, int, bytes]] = []
    chords = (
        (48, 55, 64, 67, 72),  # C3 G3 E4 G4 C5
        (45, 52, 60, 69, 72),  # A2 E3 C4 A4 C5
        (50, 57, 65, 69, 74),  # D3 A3 F4 A4 D5
        (43, 50, 59, 67, 71),  # G2 D3 B3 G4 B4
    )
    _cc1(events, 0, 86)
    for index, chord in enumerate(chords):
        start = index * 8
        for pitch in chord:
            _note(events, start, 7.78, pitch, 54)
    return events, _tick(34)


def _slow_swell_events() -> tuple[list[tuple[int, int, bytes]], int]:
    events: list[tuple[int, int, bytes]] = []
    chords = (
        (50, 57, 62, 65, 69),  # D minor
        (46, 53, 62, 70, 74),  # B-flat major
        (48, 55, 64, 67, 72),  # C major
        (45, 52, 60, 69, 76),  # A minor
    )
    for index, chord in enumerate(chords):
        start = index * 8
        for pitch in chord:
            _note(events, start, 7.82, pitch, 48 + index * 2)
    cc_curve = (
        (0, 24), (2, 34), (4, 46), (6, 58),
        (8, 44), (10, 58), (12, 70), (14, 80),
        (16, 60), (18, 74), (20, 86), (22, 96),
        (24, 74), (26, 88), (28, 102), (30, 114), (32, 62),
    )
    for beat, value in cc_curve:
        _cc1(events, beat, value)
    return events, _tick(35)


def _wide_cadence_events() -> tuple[list[tuple[int, int, bytes]], int]:
    events: list[tuple[int, int, bytes]] = []
    sections = (
        (0, 6, (43, 50, 58), (67, 70, 74)),
        (6, 6, (51, 58, 63), (67, 70, 75)),
        (12, 6, (46, 53, 62), (70, 74, 77)),
        (18, 6, (53, 60, 65), (69, 72, 77)),
        (24, 8, (43, 50, 58), (67, 70, 74)),
    )
    _cc1(events, 0, 72)
    _cc1(events, 12, 82)
    _cc1(events, 24, 92)
    for start, duration, low_voices, high_voices in sections:
        for pitch in low_voices:
            _note(events, start, duration - 0.18, pitch, 52)
        for pitch in high_voices:
            _note(events, start + 0.72, duration - 0.92, pitch, 50)
    return events, _tick(35)


EVENT_BUILDERS = {
    "sustained_pad": _sustained_pad_events,
    "slow_swell": _slow_swell_events,
    "wide_cadence": _wide_cadence_events,
}


def write_midi(path: Path, segment: dict[str, object]) -> None:
    builder = EVENT_BUILDERS[str(segment["builder"])]
    events, end_tick = builder()
    bpm = int(segment["bpm"])
    tempo_us_per_quarter = round(60_000_000 / bpm)
    track = bytearray()
    name = f"Timbre SSO group bed: {segment['id']}".encode("ascii")
    track.extend(_vlq(0) + b"\xff\x03" + _vlq(len(name)) + name)
    track.extend(
        _vlq(0)
        + b"\xff\x51\x03"
        + tempo_us_per_quarter.to_bytes(3, "big")
    )
    track.extend(_vlq(0) + b"\xff\x58\x04\x04\x02\x18\x08")
    previous_tick = 0
    for tick, order, payload in sorted(events, key=lambda item: (item[0], item[1])):
        track.extend(_vlq(tick - previous_tick) + payload)
        previous_tick = tick
    track.extend(_vlq(end_tick - previous_tick) + b"\xff\x2f\x00")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(
        b"MThd"
        + struct.pack(">IHHH", 6, 0, 1, PPQ)
        + b"MTrk"
        + struct.pack(">I", len(track))
        + track
    )


def _read_audio(path: Path) -> tuple[np.ndarray, int, str]:
    try:
        from pedalboard.io import AudioFile

        with AudioFile(str(path)) as source:
            frames = int(source.frames)
            audio = source.read(frames)
            return audio.astype(np.float32, copy=False), int(source.samplerate), str(source.file_dtype)
    except (ImportError, ModuleNotFoundError):
        with wave.open(str(path), "rb") as source:
            if source.getsampwidth() != 2:
                raise RuntimeError("NumPy fallback only supports sfizz PCM16 input")
            channels = source.getnchannels()
            sample_rate = source.getframerate()
            raw = source.readframes(source.getnframes())
        samples = np.frombuffer(raw, dtype="<i2").reshape(-1, channels).T
        return (samples.astype(np.float32) / 32768.0), sample_rate, "int16"


def _audio_metrics(path: Path) -> dict[str, object]:
    audio, sample_rate, file_dtype = _read_audio(path)
    if audio.ndim != 2 or audio.shape[1] == 0:
        raise RuntimeError(f"invalid empty audio matrix: {path}")
    peak = float(np.max(np.abs(audio)))
    rms = float(np.sqrt(np.mean(np.square(audio, dtype=np.float64))))
    return {
        "bytes": path.stat().st_size,
        "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
        "sample_rate_hz": sample_rate,
        "channels": int(audio.shape[0]),
        "frames": int(audio.shape[1]),
        "duration_seconds": round(audio.shape[1] / sample_rate, 6),
        "file_dtype": file_dtype,
        "peak_dbfs": round(20 * math.log10(max(peak, 1e-12)), 3),
        "rms_dbfs": round(20 * math.log10(max(rms, 1e-12)), 3),
    }


def _safe_peak(audio: np.ndarray, target_dbfs: float = -1.0) -> tuple[np.ndarray, float]:
    if not np.isfinite(audio).all():
        raise RuntimeError("reverb output contains NaN or infinity")
    peak = float(np.max(np.abs(audio)))
    target = 10 ** (target_dbfs / 20)
    if peak <= target or peak == 0:
        return audio, 0.0
    gain = target / peak
    return audio * gain, 20 * math.log10(gain)


def _match_common_window_rms(
    dry: np.ndarray,
    wet: np.ndarray,
    target_delta_db: float,
) -> tuple[np.ndarray, float]:
    common_frames = min(dry.shape[1], wet.shape[1])
    dry_rms = float(np.sqrt(np.mean(np.square(dry[:, :common_frames], dtype=np.float64))))
    wet_rms = float(np.sqrt(np.mean(np.square(wet[:, :common_frames], dtype=np.float64))))
    if dry_rms == 0 or wet_rms == 0:
        return wet, 0.0
    gain = (dry_rms * (10 ** (target_delta_db / 20))) / wet_rms
    return wet * gain, 20 * math.log10(gain)


def _apply_tail_fade(audio: np.ndarray, sample_rate: int, seconds: float = 0.5) -> None:
    fade_frames = min(audio.shape[1], max(1, round(sample_rate * seconds)))
    audio[:, -fade_frames:] *= np.linspace(1.0, 0.0, fade_frames, dtype=np.float32)


def _pedalboard_reverb(
    dry_path: Path,
    wet_path: Path,
    parameters: dict[str, float],
) -> dict[str, object]:
    import pedalboard
    from pedalboard import Pedalboard, Reverb
    from pedalboard.io import AudioFile

    audio, sample_rate, _ = _read_audio(dry_path)
    if sample_rate != SAMPLE_RATE:
        raise RuntimeError(f"expected 48 kHz dry input, got {sample_rate}")
    tail_frames = round(sample_rate * parameters["tail_seconds"])
    padded = np.concatenate(
        (audio, np.zeros((audio.shape[0], tail_frames), dtype=np.float32)), axis=1
    )
    effect_parameters = {
        key: parameters[key]
        for key in (
            "room_size",
            "damping",
            "wet_level",
            "dry_level",
            "width",
            "freeze_mode",
        )
    }
    board = Pedalboard([Reverb(**effect_parameters)])
    processed = board(padded, sample_rate, reset=True).astype(np.float32, copy=False)
    processed, loudness_match_gain_db = _match_common_window_rms(
        audio, processed, parameters["common_window_rms_delta_db"]
    )
    _apply_tail_fade(processed, sample_rate)
    processed, gain_db = _safe_peak(processed)
    staging = wet_path.with_name(f".{wet_path.stem}.{uuid.uuid4().hex}.partial.wav")
    try:
        with AudioFile(
            str(staging),
            "w",
            samplerate=sample_rate,
            num_channels=processed.shape[0],
            bit_depth=24,
        ) as destination:
            destination.write(processed)
        os.replace(staging, wet_path)
    finally:
        if staging.exists():
            staging.unlink()
    return {
        "method": "pedalboard.Reverb",
        "implementation": "FreeVerb-style algorithmic stereo reverb",
        "package_version": pedalboard.__version__,
        "external_ir_used": False,
        "ab_loudness_match": "common dry-duration RMS",
        "ab_loudness_match_gain_db": round(loudness_match_gain_db, 6),
        "post_reverb_peak_gain_db": round(gain_db, 6),
    }


def _synthetic_hall_ir(sample_rate: int, seconds: float = 3.6) -> np.ndarray:
    frames = round(sample_rate * seconds)
    time = np.arange(frames, dtype=np.float64) / sample_rate
    channels: list[np.ndarray] = []
    for channel, seed in enumerate((5201, 5202)):
        rng = np.random.default_rng(seed)
        noise = rng.standard_normal(frames)
        smoothed = np.convolve(noise, np.ones(12) / 12, mode="same")
        ir = smoothed * np.exp(-6.91 * time / 3.15) * 0.025
        for delay_ms, gain in ((31 + channel * 3, 0.26), (67, 0.19), (113 + channel * 5, 0.13), (181, 0.09)):
            index = round(sample_rate * delay_ms / 1000)
            if index < frames:
                ir[index] += gain
        peak = float(np.max(np.abs(ir)))
        channels.append((ir / max(peak, 1e-12)).astype(np.float32))
    return np.stack(channels)


def _fft_convolve(signal: np.ndarray, impulse: np.ndarray) -> np.ndarray:
    output_frames = signal.size + impulse.size - 1
    fft_frames = 1 << (output_frames - 1).bit_length()
    spectrum = np.fft.rfft(signal, fft_frames) * np.fft.rfft(impulse, fft_frames)
    return np.fft.irfft(spectrum, fft_frames)[:output_frames].astype(np.float32)


def _numpy_hall_reverb(
    dry_path: Path,
    wet_path: Path,
    parameters: dict[str, float],
) -> dict[str, object]:
    audio, sample_rate, _ = _read_audio(dry_path)
    if sample_rate != SAMPLE_RATE:
        raise RuntimeError(f"expected 48 kHz dry input, got {sample_rate}")
    impulse = _synthetic_hall_ir(sample_rate)
    convolved = np.stack(
        [_fft_convolve(audio[channel], impulse[channel % 2]) for channel in range(audio.shape[0])]
    )
    dry_padded = np.zeros_like(convolved)
    dry_padded[:, : audio.shape[1]] = audio
    processed = (
        float(parameters["dry_level"]) * dry_padded
        + float(parameters["wet_level"]) * convolved
    )
    processed, loudness_match_gain_db = _match_common_window_rms(
        audio, processed, parameters["common_window_rms_delta_db"]
    )
    _apply_tail_fade(processed, sample_rate)
    processed, gain_db = _safe_peak(processed)
    integer = np.clip(np.rint(processed * 32767.0), -32768, 32767).astype("<i2")
    staging = wet_path.with_name(f".{wet_path.stem}.{uuid.uuid4().hex}.partial.wav")
    try:
        with wave.open(str(staging), "wb") as destination:
            destination.setnchannels(processed.shape[0])
            destination.setsampwidth(2)
            destination.setframerate(sample_rate)
            destination.writeframes(integer.T.tobytes())
        os.replace(staging, wet_path)
    finally:
        if staging.exists():
            staging.unlink()
    return {
        "method": "numpy.fft synthetic hall convolution",
        "implementation": "deterministic synthesized stereo hall IR",
        "numpy_version": np.__version__,
        "external_ir_used": False,
        "synthetic_ir_license": "not applicable; generated by this script",
        "synthetic_ir_seconds": 3.6,
        "ab_loudness_match": "common dry-duration RMS",
        "ab_loudness_match_gain_db": round(loudness_match_gain_db, 6),
        "post_reverb_peak_gain_db": round(gain_db, 6),
    }


def apply_reverb(
    dry_path: Path,
    wet_path: Path,
    parameters: dict[str, float],
) -> tuple[dict[str, object] | None, list[dict[str, object]]]:
    attempts: list[dict[str, object]] = []
    try:
        details = _pedalboard_reverb(dry_path, wet_path, parameters)
        attempts.append({"order": 1, "method": "pedalboard.Reverb", "status": "used"})
        attempts.extend(
            (
                {"order": 2, "method": "NumPy/SciPy hall IR convolution", "status": "not_needed"},
                {"order": 3, "method": "sfizz reverb opcode", "status": "not_needed"},
                {"order": 4, "method": "dry-only output", "status": "not_needed"},
            )
        )
        return details, attempts
    except (ImportError, ModuleNotFoundError, OSError, RuntimeError, ValueError) as error:
        attempts.append(
            {"order": 1, "method": "pedalboard.Reverb", "status": "failed", "error": str(error)}
        )
    try:
        details = _numpy_hall_reverb(dry_path, wet_path, parameters)
        attempts.append(
            {"order": 2, "method": "NumPy synthetic hall IR convolution", "status": "used"}
        )
        attempts.extend(
            (
                {"order": 3, "method": "sfizz reverb opcode", "status": "not_needed"},
                {"order": 4, "method": "dry-only output", "status": "not_needed"},
            )
        )
        return details, attempts
    except (ImportError, ModuleNotFoundError, OSError, RuntimeError, ValueError) as error:
        attempts.append(
            {
                "order": 2,
                "method": "NumPy synthetic hall IR convolution",
                "status": "failed",
                "error": str(error),
            }
        )
    attempts.extend(
        (
            {
                "order": 3,
                "method": "sfizz reverb opcode",
                "status": "unavailable_without_modifying_the_authorized_vendor_patch",
            },
            {"order": 4, "method": "dry-only output", "status": "used"},
        )
    )
    return None, attempts


def _relative(path: Path) -> str:
    return path.resolve().relative_to(OUTPUT_ROOT).as_posix()


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--catalog", type=Path, default=DEFAULT_CATALOG)
    parser.add_argument("--sfizz", type=Path, default=DEFAULT_SFIZZ)
    parser.add_argument("--force", action="store_true")
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(sys.argv[1:] if argv is None else argv)
    catalog = load_catalog(args.catalog)
    mapping = catalog.get(INSTRUMENT_ID)
    if mapping is None:
        raise RuntimeError(f"required SSO mapping is absent: {INSTRUMENT_ID}")
    if mapping["library_name"] != "Sonatina Symphonic Orchestra":
        raise RuntimeError("choir-pad mapping no longer points to the authorized SSO library")

    GENERATED_ROOT.mkdir(parents=True, exist_ok=True)
    MIDI_ROOT.mkdir(parents=True, exist_ok=True)
    entries: list[dict[str, object]] = []
    overall_status = "complete"
    for segment in SEGMENTS:
        segment_id = str(segment["id"])
        midi_path = MIDI_ROOT / f"{segment_id}.mid"
        dry_path = GENERATED_ROOT / f"{segment_id}-dry.wav"
        wet_path = GENERATED_ROOT / f"{segment_id}-wet.wav"
        if wet_path.exists() and not args.force:
            raise FileExistsError(f"wet output already exists; pass --force to replace: {wet_path}")
        write_midi(midi_path, segment)
        render_result = render(
            instrument_id=INSTRUMENT_ID,
            midi_path=midi_path,
            output_path=dry_path,
            catalog_path=args.catalog,
            sfizz_executable=args.sfizz,
            timeout_seconds=240,
            force=args.force,
            dry_run=False,
        )
        reverb_parameters = dict(segment["reverb"])
        reverb_details, fallback_attempts = apply_reverb(
            dry_path, wet_path, reverb_parameters
        )
        wet_record: dict[str, object] | None = None
        if reverb_details is not None:
            wet_record = {"path": _relative(wet_path), **_audio_metrics(wet_path)}
        else:
            overall_status = "partial_dry_only"
        entries.append(
            {
                "segment_id": segment_id,
                "name_zh": segment["name_zh"],
                "context": segment["context"],
                "harmonic_plan": segment["harmonic_plan"],
                "bpm": segment["bpm"],
                "group_ensemble_only": True,
                "exposed_solo": False,
                "midi": _relative(midi_path),
                "dry": {"path": _relative(dry_path), **_audio_metrics(dry_path)},
                "wet": wet_record,
                "sfizz_log": _relative(Path(str(render_result["log"]))),
                "reverb_parameters": reverb_parameters,
                "reverb_result": reverb_details,
                "fallback_chain": fallback_attempts,
            }
        )

    sfizz_path = args.sfizz.resolve(strict=True)
    sfz_path = Path(mapping["sfz_path"]).resolve(strict=True)
    manifest = {
        "schema_version": 1,
        "status": overall_status,
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "summary": {
            "segment_count": len(entries),
            "dry_file_count": len(entries),
            "wet_file_count": sum(entry["wet"] is not None for entry in entries),
        },
        "policy": {
            "cpu_only": True,
            "gpu_used": False,
            "acestep_used": False,
            "only_sso_mixed_chorus_samples": True,
            "group_ensemble_only": True,
            "exposed_solo_forbidden": True,
            "sample_rate_hz": SAMPLE_RATE,
        },
        "source": {
            "instrument_id": INSTRUMENT_ID,
            "library_name": mapping["library_name"],
            "library_revision": "b5b5542364c6cb5a23a9e6d0a79deb7c46404ee4",
            "sfz": sfz_path.relative_to(REPO_ROOT).as_posix(),
            "license": "CC Sampling Plus 1.0; choir-only use explicitly authorized",
            "license_inventory": "workers/instrument-render/license-inventory.csv",
            "new_sample_library_introduced": False,
        },
        "renderer": {
            "wrapper": "workers/instrument-render/sfizz_render.py",
            "executable": sfizz_path.relative_to(REPO_ROOT).as_posix(),
            "executable_bytes": sfizz_path.stat().st_size,
            "executable_sha256": hashlib.sha256(sfizz_path.read_bytes()).hexdigest(),
        },
        "reverb": {
            "selected_fallback": entries[0]["reverb_result"]["method"]
            if entries[0]["reverb_result"] is not None
            else "dry-only",
            "pedalboard_version": importlib.metadata.version("pedalboard")
            if entries[0]["reverb_result"]
            and entries[0]["reverb_result"]["method"] == "pedalboard.Reverb"
            else None,
            "external_ir_used": False,
            "ir_source": None,
            "ir_license": None,
        },
        "segments": entries,
        "assessment_boundary": (
            "The SSO source is a real sampled mixed chorus and should remove the synthesized "
            "vocal character of the prior electronic route. Final realism and mix fitness remain "
            "a human A/B listening decision; the single wordless looped patch can still reveal repetition."
        ),
    }
    temporary = OUTPUT_ROOT / ".manifest.partial.json"
    temporary.write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    temporary.replace(OUTPUT_ROOT / "manifest.json")
    print(json.dumps(manifest["summary"], ensure_ascii=False, indent=2))
    return 0 if overall_status == "complete" else 3


if __name__ == "__main__":
    raise SystemExit(main())
