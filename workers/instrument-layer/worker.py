"""Deterministic offline SFZ support-layer worker for Timbre.

The worker accepts only a small style preset plus musical grid parameters.  It
never accepts instrument IDs, SFZ paths, executable paths, or command text from
the caller.  Every internally selected instrument must pass both the existing
sfizz catalog validation and the license-inventory cross-check before rendering.
"""

from __future__ import annotations

import argparse
import contextlib
import csv
import hashlib
import json
import math
import os
from pathlib import Path
import re
import struct
import subprocess
import sys
import tempfile
import time
import traceback
from typing import Any, Iterator
import uuid


WORKERS_ROOT = Path(__file__).resolve().parents[1]
INSTRUMENT_RENDER_ROOT = WORKERS_ROOT / "instrument-render"
sys.path.insert(0, str(WORKERS_ROOT / "shared"))
sys.path.insert(0, str(INSTRUMENT_RENDER_ROOT))

from engine_protocol import (  # noqa: E402
    WorkerInputError,
    configure_offline_environment,
    configure_stdio,
    emit_error,
    emit_progress,
    emit_result,
    emit_started,
    expect_object,
    inspect_pcm24_wav,
    load_job,
    require_int,
    require_number,
    require_string,
    sha256_file,
    validate_job_envelope,
)
from sfizz_render import (  # noqa: E402
    DEFAULT_CATALOG,
    DEFAULT_SFIZZ,
    RenderConfigurationError,
    load_catalog,
    render as render_sfizz,
)


ENGINE = "instrument_layer"
SAMPLE_RATE = 48_000
PPQ = 480
BAR_TICKS = 4 * PPQ
RUNTIME_REVISION = "instrument-layer-worker-0.1.0"
MODEL_REVISION = "sfizz-catalog-instrument-layer-v2"
PRODUCT_RESULT_FIELDS = frozenset(
    {
        "engine",
        "output_path",
        "sample_rate_hz",
        "channels",
        "sample_width_bits",
        "frames",
        "bytes",
        "sha256",
        "elapsed_seconds",
        "initialize_seconds",
        "generation_seconds",
        "gpu_peak_allocated_bytes",
        "gpu_peak_reserved_bytes",
        "gpu_name",
        "runtime_revision",
        "model_revision",
    }
)
DEFAULT_LICENSE_INVENTORY = INSTRUMENT_RENDER_ROOT / "license-inventory.csv"
LICENSE_COLUMNS = ("instrument_family", "library_name", "license", "source")
UNKNOWN_LICENSE_VALUES = {
    "unknown",
    "unapproved",
    "pending",
    "none",
    "n/a",
    "na",
    "tbd",
}


REVERB_PRESETS: dict[str, dict[str, float]] = {
    "scoring_stage": {
        "room_size": 0.76,
        "damping": 0.54,
        "wet_level": 0.30,
        "dry_level": 0.76,
        "width": 1.0,
        "freeze_mode": 0.0,
        "tail_seconds": 4.2,
    },
    "large_hall": {
        "room_size": 0.88,
        "damping": 0.50,
        "wet_level": 0.34,
        "dry_level": 0.72,
        "width": 1.0,
        "freeze_mode": 0.0,
        "tail_seconds": 5.2,
    },
    "ethereal_hall": {
        "room_size": 0.92,
        "damping": 0.68,
        "wet_level": 0.38,
        "dry_level": 0.68,
        "width": 1.0,
        "freeze_mode": 0.0,
        "tail_seconds": 6.0,
    },
}


PRESETS: dict[str, dict[str, Any]] = {
    "warm-underscore": {
        "source_tonic_midi": 60,
        "source_mode": "major",
        "reverb": "scoring_stage",
        "stems": (
            {
                "instrument_id": "grand-piano-bed",
                "role": "harmonic bed",
                "target_rms_dbfs": -23.0,
                "pan": -0.08,
                "width": 1.16,
            },
            {
                "instrument_id": "strings-section-sustain",
                "role": "warm sustained body",
                "target_rms_dbfs": -25.0,
                "pan": 0.10,
                "width": 1.34,
            },
            {
                "instrument_id": "woodwind-clarinet-layer",
                "role": "soft upper-mid glue",
                "target_rms_dbfs": -29.0,
                "pan": 0.24,
                "width": 1.18,
            },
        ),
    },
    "epic-orchestral": {
        "source_tonic_midi": 62,
        "source_mode": "minor",
        "reverb": "large_hall",
        "stems": (
            {
                "instrument_id": "strings-section-sustain",
                "role": "continuous harmonic pressure",
                "target_rms_dbfs": -25.0,
                "pan": -0.14,
                "width": 1.36,
            },
            {
                "instrument_id": "strings-section-pizzicato",
                "role": "rhythmic motion",
                "target_rms_dbfs": -30.0,
                "pan": 0.20,
                "width": 1.28,
            },
            {
                "instrument_id": "brass-horn-section",
                "role": "supporting orchestral weight",
                "target_rms_dbfs": -25.5,
                "pan": 0.08,
                "width": 1.22,
            },
            {
                "instrument_id": "timpani-roll-bed",
                "role": "low build and transition roll",
                "target_rms_dbfs": -26.0,
                "pan": 0.0,
                "width": 1.12,
            },
            {
                "instrument_id": "timpani-hit-accent",
                "role": "downbeat reinforcement",
                "target_rms_dbfs": -28.0,
                "pan": -0.05,
                "width": 1.10,
            },
            {
                "instrument_id": "cymbal-swell-accent",
                "role": "phrase lift and section edge",
                "target_rms_dbfs": -32.0,
                "pan": 0.14,
                "width": 1.42,
            },
        ),
    },
    "atmospheric-shimmer": {
        "source_tonic_midi": 62,
        "source_mode": "minor",
        "reverb": "ethereal_hall",
        "stems": (
            {
                "instrument_id": "strings-section-sustain",
                "role": "continuous quiet pad",
                "target_rms_dbfs": -30.0,
                "pan": -0.18,
                "width": 1.40,
            },
            {
                "instrument_id": "concert-harp",
                "role": "flowing harmonic texture",
                "target_rms_dbfs": -27.0,
                "pan": 0.24,
                "width": 1.32,
            },
            {
                "instrument_id": "vibraphone-bed",
                "role": "soft glassy body",
                "target_rms_dbfs": -29.0,
                "pan": 0.10,
                "width": 1.38,
            },
            {
                "instrument_id": "glockenspiel-accent",
                "role": "sparse phrase-edge sparkle",
                "target_rms_dbfs": -35.0,
                "pan": 0.36,
                "width": 1.46,
            },
        ),
    },
    "organic-rhythm": {
        "source_tonic_midi": 60,
        "source_mode": "major",
        "reverb": "scoring_stage",
        "stems": (
            {
                "instrument_id": "electric-piano-cp80",
                "role": "warm harmonic comping bed",
                "target_rms_dbfs": -25.5,
                "pan": -0.12,
                "width": 1.24,
            },
            {
                "instrument_id": "marimba-layer",
                "role": "pitched rhythmic support",
                "target_rms_dbfs": -29.5,
                "pan": 0.20,
                "width": 1.26,
            },
            {
                "instrument_id": "snare-rhythm-layer",
                "role": "backbeat and transition support",
                "target_rms_dbfs": -32.0,
                "pan": 0.04,
                "width": 1.20,
            },
        ),
    },
    "sacred-choral": {
        "source_tonic_midi": 60,
        "source_mode": "major",
        "reverb": "ethereal_hall",
        "stems": (
            {
                "instrument_id": "organ-quiet",
                "role": "quiet sustained foundation",
                "target_rms_dbfs": -29.0,
                "pan": -0.08,
                "width": 1.18,
            },
            {
                "instrument_id": "choir-pad",
                "role": "non-lyrical sampled mixed-chorus bed",
                "target_rms_dbfs": -28.0,
                "pan": 0.10,
                "width": 1.40,
            },
            {
                "instrument_id": "strings-section-sustain",
                "role": "restrained ensemble body",
                "target_rms_dbfs": -32.0,
                "pan": 0.18,
                "width": 1.34,
            },
        ),
    },
}


WARM_PIANO = (
    (48, 55, 60, 64, 71, 74),
    (45, 52, 57, 60, 64, 69),
    (53, 60, 65, 69, 72, 76),
    (47, 55, 59, 62, 67, 74),
)
WARM_STRINGS = (
    (55, 60, 64, 67, 72, 76),
    (57, 60, 64, 69, 72, 76),
    (57, 60, 65, 69, 72, 77),
    (55, 59, 62, 67, 71, 74),
)
WARM_CLARINET = (
    (52, 55, 60, 64, 67),
    (52, 57, 60, 64, 69),
    (53, 57, 60, 65, 69),
    (50, 55, 59, 62, 67),
)
EPIC_STRINGS = (
    (57, 62, 65, 69, 74, 77),
    (58, 62, 65, 70, 74, 77),
    (57, 60, 65, 69, 72, 77),
    (55, 60, 64, 67, 72, 76),
)
EPIC_BRASS = (
    (38, 45, 50, 53, 57, 62),
    (34, 41, 46, 50, 53, 58),
    (41, 48, 53, 57, 60, 65),
    (36, 43, 48, 52, 55, 60),
)
ATM_HARP = (
    (38, 45, 50, 53, 57, 62, 69),
    (41, 48, 53, 57, 60, 65, 72),
    (43, 50, 55, 59, 62, 67, 74),
    (36, 43, 48, 52, 55, 60, 67),
)
ATM_VIBE = (
    (57, 62, 65, 69, 74, 77),
    (53, 60, 65, 69, 72, 77),
    (55, 62, 67, 71, 74, 79),
    (55, 60, 64, 67, 72, 76),
)
ORGANIC_ELECTRIC_PIANO = (
    (45, 52, 57, 60, 64, 69),
    (48, 55, 60, 64, 67, 71),
    (50, 57, 62, 65, 69, 74),
    (47, 54, 59, 62, 66, 71),
)
ORGANIC_MARIMBA = (
    (48, 55, 60, 64, 67),
    (45, 52, 57, 60, 64),
    (53, 60, 65, 69, 72),
    (47, 55, 59, 62, 67),
)
SACRED_ORGAN = (
    (48, 55, 60, 64, 67, 72),
    (45, 52, 57, 60, 64, 69),
    (50, 57, 62, 65, 69, 74),
    (43, 50, 55, 59, 62, 67),
)
SACRED_CHOIR = (
    (48, 55, 60, 64, 67, 72),
    (45, 52, 57, 60, 64, 69),
    (50, 55, 59, 62, 67, 71),
    (48, 55, 60, 64, 67, 72),
)


_KEY_PATTERN = re.compile(r"^([A-Ga-g])([#b♯♭]?)\s+(major|minor)$", re.IGNORECASE)
_NATURAL_PITCH_CLASSES = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}
_SCALE_INTERVALS = {
    "major": (0, 2, 4, 5, 7, 9, 11),
    "minor": (0, 2, 3, 5, 7, 8, 10),
}


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Run one offline Timbre instrument-layer job")
    parser.add_argument("--job", required=True, help="UTF-8 JSON job path, or - for stdin")
    return parser.parse_args()


def validate_job(
    job: dict[str, Any],
) -> tuple[str, Path, dict[str, Any], dict[str, Any], dict[str, dict[str, str]], dict[str, dict[str, str]]]:
    job_id, output_path = validate_job_envelope(job, ENGINE)
    runtime_value = expect_object(
        job["runtime"],
        "runtime",
        required=set(),
        optional={"underlay_wav_path", "layer_gain_db"},
    )
    parameters = expect_object(
        job["parameters"],
        "parameters",
        required={"style_preset", "key", "bpm", "duration_seconds", "structure", "seed"},
    )

    style_preset = require_string(
        parameters["style_preset"], "parameters.style_preset", maximum=64
    )
    if style_preset not in PRESETS:
        raise WorkerInputError(
            "INSTRUMENT_PRESET_UNSUPPORTED",
            "parameters.style_preset must be one of: " + ", ".join(sorted(PRESETS)),
        )
    key = _parse_key(require_string(parameters["key"], "parameters.key", maximum=40))
    bpm = require_int(parameters["bpm"], "parameters.bpm", 30, 300)
    duration_seconds = require_number(
        parameters["duration_seconds"], "parameters.duration_seconds", 1.0, 600.0
    )
    structure_text = require_string(parameters["structure"], "parameters.structure", maximum=2)
    if re.fullmatch(r"[1-9][0-9]?", structure_text) is None:
        raise WorkerInputError("JOB_INVALID", "parameters.structure must be a string in 1..99")
    structure = int(structure_text)
    seed = require_int(parameters["seed"], "parameters.seed", 1, 2**63 - 1)

    runtime = _validate_runtime(runtime_value)
    catalog, licenses = _load_authorized_catalog(style_preset)
    normalized_parameters = {
        "style_preset": style_preset,
        "key": key["label"],
        "key_tonic_pc": key["tonic_pc"],
        "key_mode": key["mode"],
        "bpm": bpm,
        "duration_seconds": duration_seconds,
        "structure": structure,
        "structure_text": structure_text,
        "seed": seed,
    }
    return job_id, output_path, runtime, normalized_parameters, catalog, licenses


def _validate_runtime(runtime: dict[str, Any]) -> dict[str, Any]:
    if "underlay_wav_path" not in runtime:
        if runtime:
            raise WorkerInputError(
                "JOB_INVALID",
                "runtime must be empty unless runtime.underlay_wav_path is present",
            )
        return {}
    if "layer_gain_db" not in runtime:
        raise WorkerInputError(
            "JOB_INVALID",
            "runtime is missing fields: layer_gain_db",
        )

    underlay_value = require_string(
        runtime["underlay_wav_path"],
        "runtime.underlay_wav_path",
        maximum=32_767,
    )
    underlay_path = Path(underlay_value)
    if not underlay_path.is_absolute():
        raise WorkerInputError(
            "UNDERLAY_WAV_INVALID",
            "runtime.underlay_wav_path must be absolute",
        )
    if underlay_path.suffix.lower() != ".wav":
        raise WorkerInputError(
            "UNDERLAY_WAV_INVALID",
            "runtime.underlay_wav_path must end in .wav",
        )
    try:
        resolved_underlay = underlay_path.resolve(strict=True)
    except (OSError, RuntimeError) as error:
        raise WorkerInputError(
            "UNDERLAY_WAV_INVALID",
            f"runtime.underlay_wav_path does not exist: {underlay_path}",
        ) from error
    if not resolved_underlay.is_file():
        raise WorkerInputError(
            "UNDERLAY_WAV_INVALID",
            f"runtime.underlay_wav_path is not a file: {resolved_underlay}",
        )
    try:
        with resolved_underlay.open("rb") as handle:
            handle.read(1)
        underlay_wav = inspect_pcm24_wav(resolved_underlay)
    except Exception as error:  # noqa: BLE001 - convert untrusted WAV failures at the input boundary
        raise WorkerInputError(
            "UNDERLAY_WAV_INVALID",
            f"runtime.underlay_wav_path must be readable 48 kHz stereo PCM24 WAV: {error}",
        ) from error

    layer_gain_db = require_number(
        runtime["layer_gain_db"],
        "runtime.layer_gain_db",
        -24.0,
        0.0,
    )
    return {
        "underlay_wav_path": resolved_underlay,
        "underlay_wav": underlay_wav,
        "layer_gain_db": layer_gain_db,
    }


def _parse_key(value: str) -> dict[str, Any]:
    match = _KEY_PATTERN.fullmatch(value.strip())
    if match is None:
        raise WorkerInputError(
            "JOB_INVALID",
            'parameters.key must use a musical key such as "D minor" or "F# major"',
        )
    letter = match.group(1).upper()
    accidental = match.group(2).replace("♯", "#").replace("♭", "b")
    mode = match.group(3).lower()
    offset = 1 if accidental == "#" else -1 if accidental == "b" else 0
    tonic_pc = (_NATURAL_PITCH_CLASSES[letter] + offset) % 12
    return {"label": f"{letter}{accidental} {mode}", "tonic_pc": tonic_pc, "mode": mode}


def _load_authorized_catalog(
    style_preset: str,
    *,
    catalog_path: Path = DEFAULT_CATALOG,
    inventory_path: Path = DEFAULT_LICENSE_INVENTORY,
    sfizz_executable: Path = DEFAULT_SFIZZ,
) -> tuple[dict[str, dict[str, str]], dict[str, dict[str, str]]]:
    catalog = load_catalog(catalog_path)
    inventory = _load_license_inventory(inventory_path)
    required_ids = tuple(stem["instrument_id"] for stem in PRESETS[style_preset]["stems"])
    licenses: dict[str, dict[str, str]] = {}
    for instrument_id in required_ids:
        mapping = catalog.get(instrument_id)
        if mapping is None:
            raise RenderConfigurationError(
                f"preset {style_preset!r} references unmapped instrument {instrument_id!r}"
            )
        family = mapping["instrument_family"]
        library = mapping["library_name"]
        matches = [
            row
            for row in inventory
            if family in row["families"] and library == row["library_name"]
        ]
        if len(matches) != 1:
            raise RenderConfigurationError(
                f"instrument {instrument_id!r} requires exactly one license row for "
                f"family={family!r}, library={library!r}; found {len(matches)}"
            )
        match = matches[0]
        license_value = match["license"].strip()
        if not license_value or license_value.casefold() in UNKNOWN_LICENSE_VALUES:
            raise RenderConfigurationError(
                f"instrument {instrument_id!r} has empty or unknown license data"
            )
        sfz_path = Path(mapping["sfz_path"])
        if not sfz_path.is_file() or sfz_path.suffix.lower() != ".sfz":
            raise RenderConfigurationError(
                f"mapped SFZ file is missing or invalid for {instrument_id!r}: {sfz_path}"
            )
        licenses[instrument_id] = {
            "instrument_family": family,
            "library_name": library,
            "license": license_value,
            "source": match["source"],
        }
    resolved_sfizz = sfizz_executable.resolve(strict=True)
    if not resolved_sfizz.is_file():
        raise RenderConfigurationError(f"sfizz_render executable is missing: {resolved_sfizz}")
    return catalog, licenses


def _load_license_inventory(path: Path) -> list[dict[str, Any]]:
    try:
        resolved = path.resolve(strict=True)
    except OSError as error:
        raise RenderConfigurationError(f"license inventory is missing: {path}") from error
    with resolved.open("r", encoding="utf-8-sig", newline="") as handle:
        reader = csv.DictReader(handle)
        if tuple(reader.fieldnames or ()) != LICENSE_COLUMNS:
            raise RenderConfigurationError(
                "license inventory header must be exactly: " + ",".join(LICENSE_COLUMNS)
            )
        rows: list[dict[str, Any]] = []
        for line_number, row in enumerate(reader, start=2):
            normalized = {key: (row.get(key) or "").strip() for key in LICENSE_COLUMNS}
            if not any(normalized.values()):
                continue
            families = tuple(
                family.strip()
                for family in normalized["instrument_family"].split(";")
                if family.strip()
            )
            if not families or not normalized["library_name"] or not normalized["source"]:
                raise RenderConfigurationError(
                    f"license inventory line {line_number} has incomplete identity/source data"
                )
            rows.append({**normalized, "families": families, "line_number": line_number})
    if not rows:
        raise RenderConfigurationError("license inventory contains no active rows")
    return rows


def run_job(
    job_id: str,
    output_path: Path,
    runtime: dict[str, Any],
    parameters: dict[str, Any],
    catalog: dict[str, dict[str, str]],
    licenses: dict[str, dict[str, str]],
) -> dict[str, Any]:
    started_at = time.perf_counter()
    configure_offline_environment()
    emit_progress(job_id, 0.05, "verify_authorized_instruments")
    with contextlib.redirect_stdout(sys.stderr):
        import numpy as np
        import pedalboard
        from pedalboard import Pedalboard, Reverb
        from pedalboard.io import AudioFile
    initialized_at = time.perf_counter()

    preset_id = parameters["style_preset"]
    preset = PRESETS[preset_id]
    product_mode = "underlay_wav_path" in runtime
    target_frames = max(1, round(parameters["duration_seconds"] * SAMPLE_RATE))
    target_ticks = max(1, round(parameters["duration_seconds"] * parameters["bpm"] * PPQ / 60.0))
    output_path.parent.mkdir(parents=True, exist_ok=True)
    staged_output = output_path.with_name(
        f".{output_path.stem}.{uuid.uuid4().hex}.partial.wav"
    )
    manifest_path = output_path.with_suffix(".instrument-layer.json")
    stem_records: list[dict[str, Any]] = []
    try:
        with tempfile.TemporaryDirectory(
            prefix=f".timbre-instrument-layer-{job_id}-", dir=output_path.parent
        ) as temporary_directory:
            work_dir = Path(temporary_directory)
            mixed = np.zeros((2, target_frames), dtype=np.float32)
            stem_count = len(preset["stems"])
            for index, stem in enumerate(preset["stems"]):
                instrument_id = stem["instrument_id"]
                emit_progress(
                    job_id,
                    0.10 + 0.52 * index / stem_count,
                    f"render_stem_{index + 1}_of_{stem_count}",
                )
                events, arrangement_note = _build_stem_events(
                    preset_id=preset_id,
                    instrument_id=instrument_id,
                    target_ticks=target_ticks,
                    structure=parameters["structure"],
                    seed=parameters["seed"],
                    target_tonic_pc=parameters["key_tonic_pc"],
                    target_mode=parameters["key_mode"],
                )
                midi_path = work_dir / f"{index:02d}-{instrument_id}.mid"
                arrangement = _write_midi(
                    midi_path,
                    f"Timbre instrument layer {preset_id} {instrument_id}",
                    parameters["bpm"],
                    events,
                    target_ticks,
                )
                stem_path = work_dir / f"{index:02d}-{instrument_id}.wav"
                sfizz_result = render_sfizz(
                    instrument_id=instrument_id,
                    midi_path=midi_path,
                    output_path=stem_path,
                    catalog_path=DEFAULT_CATALOG,
                    sfizz_executable=DEFAULT_SFIZZ,
                    timeout_seconds=300,
                    force=False,
                    dry_run=False,
                )
                audio = _read_audio(AudioFile, stem_path)
                audio = _fit_frames(np, audio, target_frames)
                audio, stereo_record = _stereoize(
                    np,
                    audio,
                    width=float(stem["width"]),
                    decorrelation=0.10,
                )
                audio, rms_trim_db = _normalize_rms(
                    np, audio, float(stem["target_rms_dbfs"])
                )
                audio = _pan(np, audio, float(stem["pan"]))
                audio, stem_guard_db = _peak_guard(np, audio, -3.0)
                mixed += audio
                log_path = Path(str(sfizz_result["log"]))
                stem_records.append(
                    {
                        "instrument_id": instrument_id,
                        "instrument_family": catalog[instrument_id]["instrument_family"],
                        "role": stem["role"],
                        "exposed_solo": False,
                        "arrangement_note": arrangement_note,
                        "arrangement": arrangement,
                        "license_gate": licenses[instrument_id],
                        "mix": {
                            "target_rms_dbfs": stem["target_rms_dbfs"],
                            "rms_trim_db": round(rms_trim_db, 6),
                            "pan": stem["pan"],
                            "stereo_width": stem["width"],
                            "peak_guard_db": round(stem_guard_db, 6),
                            "stereo_process": stereo_record,
                        },
                        "metrics": _audio_metrics(np, audio),
                        "render_evidence": {
                            "midi_sha256": sha256_file(midi_path),
                            "sfizz_wav_bytes": sfizz_result["wav_bytes"],
                            "sfizz_log_sha256": sha256_file(log_path),
                        },
                    }
                )

            emit_progress(job_id, 0.68, "mix_stems")
            mixed, mix_guard_db = _peak_guard(np, mixed, -4.0)
            emit_progress(job_id, 0.78, "apply_shared_reverb")
            wet, reverb_record = _apply_reverb(
                np,
                Pedalboard,
                Reverb,
                mixed,
                str(preset["reverb"]),
                pedalboard.__version__,
            )
            wet = _fit_frames(np, wet, target_frames)
            wet, final_guard_db = _peak_guard(np, wet, -4.0)

            output_audio = wet
            output_frames = target_frames
            product_mix_record: dict[str, Any] | None = None
            if product_mode:
                emit_progress(job_id, 0.86, "mix_with_underlay")
                underlay_audio, underlay_wav = _load_validated_underlay(
                    AudioFile,
                    runtime,
                )
                output_frames = int(underlay_wav["frames"])
                aligned_layer = _fit_frames(np, wet, output_frames)
                gained_layer = _gain(np, aligned_layer, float(runtime["layer_gain_db"]))
                output_audio, product_guard_db = _peak_guard(
                    np,
                    underlay_audio + gained_layer,
                    -4.0,
                )
                if target_frames < output_frames:
                    alignment_action = "pad_silence"
                elif target_frames > output_frames:
                    alignment_action = "truncate"
                else:
                    alignment_action = "exact"
                product_mix_record = {
                    "method": "underlay + (10 ** (layer_gain_db / 20)) * frame_aligned_layer",
                    "underlay": {
                        "path": str(runtime["underlay_wav_path"]),
                        **underlay_wav,
                        "metrics": _audio_metrics(np, underlay_audio),
                    },
                    "layer_gain_db": runtime["layer_gain_db"],
                    "layer_gain_linear": round(
                        10.0 ** (float(runtime["layer_gain_db"]) / 20.0),
                        12,
                    ),
                    "alignment": {
                        "unit": "integer_sample_frames",
                        "sample_rate_hz": SAMPLE_RATE,
                        "source_layer_frames": target_frames,
                        "target_underlay_frames": output_frames,
                        "action": alignment_action,
                        "resampled": False,
                    },
                    "underlay_processed_before_sum": False,
                    "layer_metrics_before_gain": _audio_metrics(np, aligned_layer),
                    "layer_metrics_after_gain": _audio_metrics(np, gained_layer),
                    "sum_peak_guard_target_dbfs": -4.0,
                    "sum_peak_guard_db": round(product_guard_db, 6),
                    "final_metrics": _audio_metrics(np, output_audio),
                }

            emit_progress(job_id, 0.90, "write_pcm24")
            _write_audio(np, AudioFile, staged_output, output_audio)
            wav = inspect_pcm24_wav(staged_output)
            if wav["frames"] != output_frames:
                raise RuntimeError(
                    f"instrument layer duration mismatch: expected {output_frames} frames, "
                    f"got {wav['frames']}"
                )
            mix_manifest = {
                "method": "per-stem RMS trim, equal-power pan, mono-safe mid-side width, linear sum, shared algorithmic reverb",
                "pre_reverb_peak_guard_db": round(mix_guard_db, 6),
                "reverb": reverb_record,
                "final_peak_guard_db": round(final_guard_db, 6),
                "metrics": _audio_metrics(np, wet),
            }
            if product_mix_record is not None:
                mix_manifest["product_mix"] = product_mix_record
            runtime_policy = {
                "network_access": False,
                "gpu_access": False,
                "ace_step_access": False,
                "caller_supplied_instrument_or_path": False,
            }
            if product_mode:
                runtime_policy["trusted_infra_underlay_path"] = True
            manifest = {
                "schema_version": 1,
                "engine": ENGINE,
                "style_preset": preset_id,
                "key": parameters["key"],
                "bpm": parameters["bpm"],
                "duration_seconds": parameters["duration_seconds"],
                "structure": parameters["structure_text"],
                "seed": parameters["seed"],
                "arrangement_policy": {
                    "deterministic_template": True,
                    "ensemble_or_bed_only": True,
                    "no_exposed_solo": True,
                    "all_stems_exposed_solo": False,
                },
                "runtime_policy": runtime_policy,
                "license_gate": {
                    "catalog": "workers/instrument-render/instrument-map.csv",
                    "inventory": "workers/instrument-render/license-inventory.csv",
                    "all_selected_instruments_authorized": True,
                },
                "stems": stem_records,
                "mix": mix_manifest,
                "output": {
                    "path": str(output_path.resolve()),
                    **wav,
                },
            }
            if product_mode:
                manifest["mode"] = "product_mix"
            os.replace(staged_output, output_path)
            _write_json_atomic(manifest_path, manifest)

        completed_wav = inspect_pcm24_wav(output_path)
        if product_mode:
            elapsed_seconds = max(0.0, time.perf_counter() - started_at)
            initialize_seconds = max(0.0, initialized_at - started_at)
            generation_seconds = max(0.0, elapsed_seconds - initialize_seconds)
            result = {
                "engine": ENGINE,
                "output_path": str(output_path.resolve()),
                **completed_wav,
                "elapsed_seconds": elapsed_seconds,
                "initialize_seconds": initialize_seconds,
                "generation_seconds": generation_seconds,
                "gpu_peak_allocated_bytes": 0,
                "gpu_peak_reserved_bytes": 0,
                "gpu_name": "cpu",
                "runtime_revision": RUNTIME_REVISION,
                "model_revision": MODEL_REVISION,
            }
            if set(result) != PRODUCT_RESULT_FIELDS:
                raise RuntimeError("product result fields do not match EngineWorkerResult")
        else:
            result = {
                "engine": ENGINE,
                "output_path": str(output_path.resolve()),
                **completed_wav,
                "duration_seconds": completed_wav["frames"] / SAMPLE_RATE,
                "style_preset": preset_id,
                "key": parameters["key"],
                "bpm": parameters["bpm"],
                "structure": parameters["structure_text"],
                "seed": parameters["seed"],
                "stem_count": len(stem_records),
                "all_stems_exposed_solo": False,
                "manifest_path": str(manifest_path.resolve()),
            }
        emit_progress(job_id, 1.0, "complete")
        return result
    finally:
        staged_output.unlink(missing_ok=True)


def _segment_bounds(target_ticks: int, structure: int) -> list[tuple[int, int, int]]:
    return [
        (section, section * target_ticks // structure, (section + 1) * target_ticks // structure)
        for section in range(structure)
        if (section + 1) * target_ticks // structure > section * target_ticks // structure
    ]


def _cells(target_ticks: int, structure: int) -> Iterator[tuple[int, int, int, int, int, int]]:
    for section, section_start, section_end in _segment_bounds(target_ticks, structure):
        local_cell = 0
        cursor = section_start
        while cursor < section_end:
            cell_end = min(cursor + BAR_TICKS, section_end)
            yield section, local_cell, cursor, cell_end, section_start, section_end
            cursor = cell_end
            local_cell += 1


def _build_stem_events(
    *,
    preset_id: str,
    instrument_id: str,
    target_ticks: int,
    structure: int,
    seed: int,
    target_tonic_pc: int,
    target_mode: str,
) -> tuple[list[tuple[int, int, bytes]], str]:
    preset = PRESETS[preset_id]
    source_tonic_midi = int(preset["source_tonic_midi"])
    source_mode = str(preset["source_mode"])

    def voiced(chord: tuple[int, ...]) -> list[int]:
        return [
            _transpose_note(
                note,
                source_tonic_midi=source_tonic_midi,
                source_mode=source_mode,
                target_tonic_pc=target_tonic_pc,
                target_mode=target_mode,
            )
            for note in chord
        ]

    events: list[tuple[int, int, bytes]] = []
    cells = list(_cells(target_ticks, structure))
    if not cells:
        raise RuntimeError("arrangement grid contains no playable cells")

    if preset_id == "warm-underscore":
        if instrument_id == "grand-piano-bed":
            velocities = (50, 54, 58, 62, 57, 65, 61, 68, 63, 70, 66, 55)
            for section, local, start, end, _, _ in cells:
                chord = voiced(WARM_PIANO[local % 4])
                velocity = velocities[(section + local) % len(velocities)]
                velocity += _stable_jitter(seed, preset_id, instrument_id, section, local)
                _add_chord(events, start, end - start, chord, velocity, target_ticks, spread_ticks=3)
                midpoint = start + (end - start) // 2
                _add_chord(
                    events,
                    midpoint,
                    end - midpoint,
                    [chord[0], chord[2], chord[-2]],
                    velocity - 10,
                    target_ticks,
                )
            note = "Six-voice transposed chord bed with quiet inner support; no lead line."
        elif instrument_id == "strings-section-sustain":
            for section, local, start, end, _, _ in cells:
                progress = start / max(1, target_ticks)
                velocity = 42 + round(22 * math.sin(math.pi * progress))
                velocity += _stable_jitter(seed, preset_id, instrument_id, section, local)
                _add_chord(
                    events,
                    start,
                    end - start,
                    voiced(WARM_STRINGS[local % 4]),
                    velocity,
                    target_ticks,
                    spread_ticks=4,
                )
            note = "Continuous six-voice transposed string body with a restrained swell arc."
        elif instrument_id == "woodwind-clarinet-layer":
            for section, local, start, _, _, section_end in cells:
                if local % 2 != 0:
                    continue
                duration = min(2 * BAR_TICKS, section_end - start)
                velocity = 40 + min(16, section + local * 2)
                velocity += _stable_jitter(seed, preset_id, instrument_id, section, local)
                _add_chord(
                    events,
                    start,
                    duration,
                    voiced(WARM_CLARINET[local % 4]),
                    velocity,
                    target_ticks,
                    spread_ticks=5,
                )
            note = "Five-voice transposed clarinet choir remains behind the harmonic bed."
        else:
            raise RenderConfigurationError(f"unsupported warm preset stem: {instrument_id}")
    elif preset_id == "epic-orchestral":
        if instrument_id == "strings-section-sustain":
            for section, local, start, end, _, _ in cells:
                progress = start / max(1, target_ticks)
                velocity = 44 + round(30 * progress)
                velocity += _stable_jitter(seed, preset_id, instrument_id, section, local)
                _add_chord(
                    events,
                    start,
                    end - start,
                    voiced(EPIC_STRINGS[local % 4]),
                    velocity,
                    target_ticks,
                    spread_ticks=3,
                )
            note = "Continuous six-voice transposed string pressure grows across the requested grid."
        elif instrument_id == "strings-section-pizzicato":
            for section, local, start, end, _, _ in cells:
                chord = voiced(EPIC_STRINGS[local % 4])[:5]
                progress = start / max(1, target_ticks)
                pulses = 2 if progress < 0.34 else 4
                pulse_step = max(1, (end - start) // pulses)
                base = 43 + round(28 * progress)
                base += _stable_jitter(seed, preset_id, instrument_id, section, local)
                for pulse_index in range(pulses):
                    tick = start + pulse_index * pulse_step
                    pulse = chord if pulse_index % 2 == 0 else [chord[1], chord[3], chord[4]]
                    _add_chord(
                        events,
                        tick,
                        min(round(0.55 * PPQ), end - tick),
                        pulse,
                        base + (7 if pulse_index == 0 else -3),
                        target_ticks,
                    )
            note = "Transposed pizzicato chord pulses add ensemble motion without a top-line melody."
        elif instrument_id == "brass-horn-section":
            for section, local, start, end, _, section_end in cells:
                progress = start / max(1, target_ticks)
                if progress < 0.20 and local % 2 == 1:
                    continue
                velocity = 42 + round(30 * progress)
                velocity += _stable_jitter(seed, preset_id, instrument_id, section, local)
                duration = min(2 * BAR_TICKS if progress < 0.5 else BAR_TICKS, section_end - start)
                _add_chord(
                    events,
                    start,
                    min(duration, end - start if end == section_end else duration),
                    voiced(EPIC_BRASS[local % 4]),
                    velocity,
                    target_ticks,
                    spread_ticks=4,
                )
            note = "Transposed six-voice horn choir supplies centered support, never an exposed solo."
        elif instrument_id == "timpani-roll-bed":
            roll_pitches = (42, 46, 49, 46, 54)
            for section, section_start, section_end in _segment_bounds(target_ticks, structure):
                velocity = 44 + round(30 * section / max(1, structure - 1))
                velocity += _stable_jitter(seed, preset_id, instrument_id, section)
                _note(
                    events,
                    section_start,
                    min(2 * BAR_TICKS, section_end - section_start),
                    roll_pitches[section % len(roll_pitches)],
                    velocity,
                    target_ticks,
                )
            note = "Mapped sampled timpani rolls mark internal section boundaries as low support."
        elif instrument_id == "timpani-hit-accent":
            lows = (42, 49, 46, 54)
            fifths = (49, 54, 42, 46)
            for section, local, start, end, _, _ in cells:
                progress = start / max(1, target_ticks)
                velocity = 48 + round(28 * progress)
                velocity += _stable_jitter(seed, preset_id, instrument_id, section, local)
                _note(events, start, min(round(0.82 * PPQ), end - start), lows[local % 4], velocity, target_ticks)
                _note(
                    events,
                    start + PPQ // 12,
                    min(round(0.72 * PPQ), end - start),
                    fifths[local % 4],
                    velocity - 10,
                    target_ticks,
                )
                if progress >= 0.66:
                    _note(
                        events,
                        start + min(2 * PPQ, max(0, (end - start) // 2)),
                        round(0.62 * PPQ),
                        fifths[local % 4],
                        velocity - 7,
                        target_ticks,
                    )
            note = "Paired mapped timpani accents reinforce downbeats beneath the ensemble."
        elif instrument_id == "cymbal-swell-accent":
            for section, section_start, section_end in _segment_bounds(target_ticks, structure):
                velocity = 50 + round(26 * section / max(1, structure - 1))
                velocity += _stable_jitter(seed, preset_id, instrument_id, section)
                _note(
                    events,
                    section_start,
                    min(BAR_TICKS, section_end - section_start),
                    66,
                    velocity,
                    target_ticks,
                )
                impact_start = max(section_start, section_end - PPQ)
                _note(events, impact_start, section_end - impact_start, 68, velocity + 6, target_ticks)
            note = "Mapped cymbal swells and grouped section-edge impacts remain restrained accents."
        else:
            raise RenderConfigurationError(f"unsupported epic preset stem: {instrument_id}")
    elif preset_id == "atmospheric-shimmer":
        if instrument_id == "strings-section-sustain":
            for section, local, start, _, _, section_end in cells:
                if local % 2 != 0:
                    continue
                velocity = 38 + min(12, section + local * 2)
                velocity += _stable_jitter(seed, preset_id, instrument_id, section, local)
                _add_chord(
                    events,
                    start,
                    min(2 * BAR_TICKS, section_end - start),
                    voiced(EPIC_STRINGS[local % 4]),
                    velocity,
                    target_ticks,
                    spread_ticks=6,
                )
            note = "Long transposed six-voice string chords form a continuous quiet pad."
        elif instrument_id == "concert-harp":
            for section, local, start, end, _, _ in cells:
                chord = voiced(ATM_HARP[local % 4])
                order = chord if (section + local) % 2 == 0 else list(reversed(chord))
                velocity = 42 + (local % 4) * 3
                velocity += _stable_jitter(seed, preset_id, instrument_id, section, local)
                step_ticks = max(1, (end - start) // 8)
                for step in range(8):
                    tick = start + step * step_ticks
                    _note(
                        events,
                        tick,
                        min(round(0.78 * PPQ), end - tick),
                        order[step % len(order)],
                        velocity + (4 if step in {0, 4} else -4),
                        target_ticks,
                    )
            note = "Alternating transposed harp rolls provide non-melodic harmonic movement."
        elif instrument_id == "vibraphone-bed":
            for section, local, start, _, _, section_end in cells:
                if local % 2 != 0:
                    continue
                velocity = 38 + min(12, section + local * 2)
                velocity += _stable_jitter(seed, preset_id, instrument_id, section, local)
                _add_chord(
                    events,
                    start,
                    min(2 * BAR_TICKS, section_end - start),
                    voiced(ATM_VIBE[local % 4]),
                    velocity,
                    target_ticks,
                    spread_ticks=5,
                )
            note = "Soft-mallet transposed chord clusters overlap the pad as glassy body."
        elif instrument_id == "glockenspiel-accent":
            sparkle_chords = (
                (74, 81, 86, 89),
                (72, 79, 84, 88),
                (77, 84, 89, 93),
                (71, 79, 83, 86),
            )
            for section, section_start, section_end in _segment_bounds(target_ticks, structure):
                start = section_start + round((section_end - section_start) * 0.60)
                velocity = 42 + (section % 4) * 3
                velocity += _stable_jitter(seed, preset_id, instrument_id, section)
                _add_chord(
                    events,
                    start,
                    section_end - start,
                    voiced(sparkle_chords[section % 4]),
                    velocity,
                    target_ticks,
                    spread_ticks=6,
                )
            note = "Sparse transposed high chord sparkles mark sections without forming a melody."
        else:
            raise RenderConfigurationError(f"unsupported atmospheric preset stem: {instrument_id}")
    elif preset_id == "organic-rhythm":
        if instrument_id == "electric-piano-cp80":
            for section, local, start, end, _, _ in cells:
                chord = voiced(ORGANIC_ELECTRIC_PIANO[local % 4])
                velocity = 48 + ((section + local) % 4) * 4
                velocity += _stable_jitter(seed, preset_id, instrument_id, section, local)
                midpoint = start + (end - start) // 2
                _add_chord(
                    events,
                    start,
                    midpoint - start,
                    chord,
                    velocity,
                    target_ticks,
                    spread_ticks=2,
                )
                _add_chord(
                    events,
                    midpoint,
                    end - midpoint,
                    chord,
                    velocity + (5 if local % 2 else -3),
                    target_ticks,
                    spread_ticks=2,
                )
            note = "Six-voice transposed CP80 half-note comping forms a warm bed without a lead line."
        elif instrument_id == "marimba-layer":
            for section, local, start, end, _, _ in cells:
                chord = voiced(ORGANIC_MARIMBA[local % 4])
                step_ticks = max(1, (end - start) // 4)
                velocity = 43 + ((section + local) % 4) * 4
                velocity += _stable_jitter(seed, preset_id, instrument_id, section, local)
                for pulse_index in range(4):
                    tick = start + pulse_index * step_ticks
                    pulse = chord if pulse_index in {0, 2} else [chord[0], chord[2], chord[4]]
                    _add_chord(
                        events,
                        tick,
                        min(round(0.58 * PPQ), end - tick),
                        pulse,
                        velocity + (7 if pulse_index in {0, 2} else -5),
                        target_ticks,
                        spread_ticks=1,
                    )
            note = "Transposed marimba chord pulses add pitched ensemble rhythm; no note is exposed as a solo."
        elif instrument_id == "snare-rhythm-layer":
            for section, local, start, end, _, section_end in cells:
                velocity = 48 + ((section + local) % 4) * 4
                velocity += _stable_jitter(seed, preset_id, instrument_id, section, local)
                for beat in (1, 3):
                    hit = start + beat * PPQ
                    if hit < end:
                        ghost = max(start, hit - PPQ // 4)
                        _note(events, ghost, PPQ // 8, 60, velocity - 18, target_ticks)
                        _note(events, hit, PPQ // 5, 60, velocity + 8, target_ticks)
                if end == section_end and end - start >= PPQ:
                    for roll_index in range(3):
                        roll_tick = end - PPQ // 2 + roll_index * PPQ // 6
                        _note(
                            events,
                            roll_tick,
                            PPQ // 10,
                            60,
                            velocity - 7 + roll_index * 5,
                            target_ticks,
                        )
            note = "Varied backbeats, ghost notes, and short section rolls remain a grouped snare support layer."
        else:
            raise RenderConfigurationError(f"unsupported organic preset stem: {instrument_id}")
    elif preset_id == "sacred-choral":
        if instrument_id == "organ-quiet":
            for section, local, start, end, _, _ in cells:
                progress = start / max(1, target_ticks)
                velocity = 44 + round(12 * math.sin(math.pi * progress))
                velocity += _stable_jitter(seed, preset_id, instrument_id, section, local)
                _add_chord(
                    events,
                    start,
                    end - start,
                    voiced(SACRED_ORGAN[local % 4]),
                    velocity,
                    target_ticks,
                    spread_ticks=5,
                )
            note = "Quiet transposed six-voice organ chords sustain a two-octave foundation."
        elif instrument_id == "choir-pad":
            for section, local, start, _, _, section_end in cells:
                if local % 2 != 0:
                    continue
                progress = start / max(1, target_ticks)
                velocity = 38 + round(13 * math.sin(math.pi * progress))
                velocity += _stable_jitter(seed, preset_id, instrument_id, section, local)
                _add_chord(
                    events,
                    start,
                    min(2 * BAR_TICKS, section_end - start),
                    voiced(SACRED_CHOIR[local % 4]),
                    velocity,
                    target_ticks,
                    spread_ticks=7,
                )
            note = "Authorized SSO mixed chorus stays a non-lyrical six-voice background bed with no exposed singer."
        elif instrument_id == "strings-section-sustain":
            for section, local, start, _, _, section_end in cells:
                if local % 2 != 0:
                    continue
                progress = start / max(1, target_ticks)
                velocity = 36 + round(12 * math.sin(math.pi * progress))
                velocity += _stable_jitter(seed, preset_id, instrument_id, section, local)
                _add_chord(
                    events,
                    start,
                    min(2 * BAR_TICKS, section_end - start),
                    voiced(WARM_STRINGS[local % 4]),
                    velocity,
                    target_ticks,
                    spread_ticks=6,
                )
            note = "Restrained transposed string ensemble sustains beneath the organ and sampled choir."
        else:
            raise RenderConfigurationError(f"unsupported sacred preset stem: {instrument_id}")
    else:
        raise RenderConfigurationError(f"unknown internal preset: {preset_id}")

    if not events:
        raise RuntimeError(f"arrangement produced no events for {instrument_id}")
    return events, note


def _transpose_note(
    note: int,
    *,
    source_tonic_midi: int,
    source_mode: str,
    target_tonic_pc: int,
    target_mode: str,
) -> int:
    source_scale = _SCALE_INTERVALS[source_mode]
    target_scale = _SCALE_INTERVALS[target_mode]
    source_tonic_pc = source_tonic_midi % 12
    tonic_shift = (target_tonic_pc - source_tonic_pc) % 12
    if tonic_shift > 6:
        tonic_shift -= 12
    target_tonic_midi = source_tonic_midi + tonic_shift
    relative_note = note - source_tonic_midi
    octave, pitch_delta = divmod(relative_note, 12)
    if pitch_delta in source_scale:
        degree = source_scale.index(pitch_delta)
    else:
        # A few source voicings use modal colour outside their scene's base
        # scale. Quantize those notes to the nearest source scale degree before
        # mapping so every requested major/minor key remains internally valid.
        # Prefer the lower degree for an exact tie to avoid exposing a raised
        # upper voice.
        _, _, source_value, degree = min(
            (
                abs(candidate - relative_note),
                candidate > relative_note,
                candidate,
                candidate_degree,
            )
            for candidate_octave in range(octave - 1, octave + 2)
            for candidate_degree, interval in enumerate(source_scale)
            for candidate in (candidate_octave * 12 + interval,)
        )
        octave = (source_value - source_scale[degree]) // 12
    return max(0, min(127, target_tonic_midi + octave * 12 + target_scale[degree]))


def _stable_jitter(seed: int, *parts: object, span: int = 2) -> int:
    payload = "\x1f".join((str(seed), *(str(part) for part in parts))).encode("utf-8")
    value = int.from_bytes(hashlib.sha256(payload).digest()[:2], "big")
    return value % (span * 2 + 1) - span


def _vlq(value: int) -> bytes:
    if value < 0:
        raise ValueError("MIDI delta cannot be negative")
    encoded = [value & 0x7F]
    value >>= 7
    while value:
        encoded.append(0x80 | (value & 0x7F))
        value >>= 7
    return bytes(reversed(encoded))


def _note(
    events: list[tuple[int, int, bytes]],
    start: int,
    duration: int,
    pitch: int,
    velocity: int,
    end_tick: int,
) -> None:
    start = max(0, int(start))
    if start >= end_tick:
        return
    stop = min(end_tick, start + max(1, int(duration)))
    if stop <= start:
        return
    pitch = max(0, min(127, int(pitch)))
    velocity = max(1, min(127, int(velocity)))
    events.append((start, 1, bytes((0x90, pitch, velocity))))
    events.append((stop, 0, bytes((0x80, pitch, 0))))


def _add_chord(
    events: list[tuple[int, int, bytes]],
    start: int,
    duration: int,
    chord: list[int],
    velocity: int,
    end_tick: int,
    *,
    spread_ticks: int = 0,
) -> None:
    offsets = (-4, -2, 0, 1, 2, 3, 4, 5)
    for index, pitch in enumerate(chord):
        note_start = start + index * spread_ticks
        _note(
            events,
            note_start,
            max(1, duration - index * spread_ticks),
            pitch,
            velocity + offsets[index % len(offsets)],
            end_tick,
        )


def _write_midi(
    path: Path,
    name: str,
    tempo_bpm: int,
    events: list[tuple[int, int, bytes]],
    end_tick: int,
) -> dict[str, Any]:
    track = bytearray()
    encoded_name = name.encode("ascii", errors="replace")
    track.extend(_vlq(0) + b"\xff\x03" + _vlq(len(encoded_name)) + encoded_name)
    tempo = round(60_000_000 / tempo_bpm)
    track.extend(_vlq(0) + b"\xff\x51\x03" + tempo.to_bytes(3, "big"))
    track.extend(_vlq(0) + b"\xff\x58\x04\x04\x02\x18\x08")
    previous_tick = 0
    for tick, order, payload in sorted(events, key=lambda item: (item[0], item[1], item[2])):
        track.extend(_vlq(tick - previous_tick) + payload)
        previous_tick = tick
    track.extend(_vlq(max(0, end_tick - previous_tick)) + b"\xff\x2f\x00")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(
        b"MThd"
        + struct.pack(">IHHH", 6, 0, 1, PPQ)
        + b"MTrk"
        + struct.pack(">I", len(track))
        + track
    )
    velocities = [
        payload[2]
        for _, _, payload in events
        if payload[0] & 0xF0 == 0x90 and payload[2] > 0
    ]
    active = 0
    maximum = 0
    for _, _, payload in sorted(events, key=lambda item: (item[0], item[1], item[2])):
        if payload[0] & 0xF0 == 0x90 and payload[2] > 0:
            active += 1
            maximum = max(maximum, active)
        else:
            active = max(0, active - 1)
    return {
        "tempo_bpm": tempo_bpm,
        "meter": "4/4",
        "end_tick": end_tick,
        "note_on_count": len(velocities),
        "velocity_range": [min(velocities), max(velocities)],
        "max_simultaneous_notes": maximum,
    }


def _read_audio(audio_file_type: Any, path: Path) -> Any:
    with audio_file_type(str(path)) as handle:
        if int(handle.samplerate) != SAMPLE_RATE:
            raise RuntimeError(f"unexpected sample rate for {path}: {handle.samplerate}")
        audio = handle.read(handle.frames).astype("float32", copy=False)
    if audio.ndim == 1:
        audio = audio[None, :]
    if audio.shape[0] == 1:
        audio = audio.repeat(2, axis=0)
    if audio.shape[0] != 2 or audio.shape[1] < 1:
        raise RuntimeError(f"expected non-empty mono/stereo WAV, got shape {audio.shape}: {path}")
    return audio


def _load_validated_underlay(
    audio_file_type: Any,
    runtime: dict[str, Any],
) -> tuple[Any, dict[str, Any]]:
    path = runtime["underlay_wav_path"]
    expected_wav = runtime["underlay_wav"]
    try:
        current_wav = inspect_pcm24_wav(path)
        if current_wav != expected_wav:
            raise WorkerInputError(
                "UNDERLAY_WAV_CHANGED",
                "runtime.underlay_wav_path changed after job validation",
            )
        audio = _read_audio(audio_file_type, path)
    except WorkerInputError:
        raise
    except Exception as error:  # noqa: BLE001 - convert WAV failures at the input boundary
        raise WorkerInputError(
            "UNDERLAY_WAV_INVALID",
            f"cannot read runtime.underlay_wav_path: {error}",
        ) from error
    if audio.shape[1] != current_wav["frames"]:
        raise WorkerInputError(
            "UNDERLAY_WAV_CHANGED",
            "runtime.underlay_wav_path frame count changed while reading",
        )
    return audio, current_wav


def _write_audio(np: Any, audio_file_type: Any, path: Path, audio: Any) -> None:
    if audio.shape[0] != 2 or audio.shape[1] < 1:
        raise ValueError("output audio must be a non-empty stereo array")
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_name(f".{path.stem}.{uuid.uuid4().hex}.write.wav")
    try:
        with audio_file_type(
            str(temporary),
            "w",
            samplerate=SAMPLE_RATE,
            num_channels=2,
            bit_depth=24,
        ) as handle:
            handle.write(np.clip(audio, -1.0, 1.0).astype(np.float32, copy=False))
        os.replace(temporary, path)
    finally:
        temporary.unlink(missing_ok=True)


def _fit_frames(np: Any, audio: Any, frames: int) -> Any:
    if audio.shape[1] >= frames:
        return audio[:, :frames]
    return np.pad(audio, ((0, 0), (0, frames - audio.shape[1])))


def _db(value: float) -> float:
    return 20.0 * math.log10(max(value, 1.0e-12))


def _gain(np: Any, audio: Any, gain_db: float) -> Any:
    return audio * np.float32(10.0 ** (gain_db / 20.0))


def _normalize_rms(np: Any, audio: Any, target_rms_dbfs: float) -> tuple[Any, float]:
    rms = float(np.sqrt(np.mean(audio.astype(np.float64) ** 2) + 1.0e-20))
    if rms <= 1.0e-10:
        raise RuntimeError("cannot RMS-normalize a silent stem")
    gain_db = target_rms_dbfs - _db(rms)
    return _gain(np, audio, gain_db), gain_db


def _peak_guard(np: Any, audio: Any, target_peak_dbfs: float) -> tuple[Any, float]:
    peak = float(np.max(np.abs(audio)))
    target = 10.0 ** (target_peak_dbfs / 20.0)
    if peak <= 1.0e-12 or peak <= target:
        return audio, 0.0
    gain_db = _db(target / peak)
    return _gain(np, audio, gain_db), gain_db


def _stereoize(
    np: Any,
    audio: Any,
    *,
    width: float,
    decorrelation: float,
    delay_ms: float = 11.0,
    maximum_side_to_mid: float = 0.70,
) -> tuple[Any, dict[str, Any]]:
    mid = (audio[0] + audio[1]) * np.float32(0.5)
    side = (audio[0] - audio[1]) * np.float32(0.5)
    mid_rms = float(np.sqrt(np.mean(mid.astype(np.float64) ** 2) + 1.0e-20))
    side_rms = float(np.sqrt(np.mean(side.astype(np.float64) ** 2) + 1.0e-20))
    existing_ratio = side_rms / max(mid_rms, 1.0e-12)
    derived_used = existing_ratio < 0.08 and decorrelation > 0.0
    if derived_used:
        delay = max(1, round(SAMPLE_RATE * delay_ms / 1000.0))
        derived = np.zeros_like(mid)
        if delay < mid.shape[0]:
            derived[delay:] = mid[:-delay] - mid[delay:]
        derived_rms = float(np.sqrt(np.mean(derived.astype(np.float64) ** 2) + 1.0e-20))
        desired_rms = mid_rms * decorrelation
        if derived_rms > 1.0e-10:
            side = side + derived * np.float32(desired_rms / derived_rms)
    pre_width_side_rms = float(np.sqrt(np.mean(side.astype(np.float64) ** 2) + 1.0e-20))
    pre_width_ratio = pre_width_side_rms / max(mid_rms, 1.0e-12)
    effective_width = width
    if pre_width_ratio * effective_width > maximum_side_to_mid:
        effective_width = maximum_side_to_mid / max(pre_width_ratio, 1.0e-12)
    side = side * np.float32(effective_width)
    output = np.stack((mid + side, mid - side)).astype(np.float32, copy=False)
    return output, {
        "method": "mid_side_width_with_conditional_short_delay_decorrelation",
        "requested_width_multiplier": width,
        "effective_width_multiplier": round(effective_width, 6),
        "decorrelation_target_side_to_mid": decorrelation,
        "decorrelation_delay_ms": delay_ms,
        "derived_side_used": derived_used,
        "mono_sum_preserved": True,
    }


def _pan(np: Any, audio: Any, pan: float) -> Any:
    pan = max(-1.0, min(1.0, pan))
    angle = (pan + 1.0) * math.pi / 4.0
    output = audio.copy()
    output[0] *= np.float32(math.cos(angle) * math.sqrt(2.0))
    output[1] *= np.float32(math.sin(angle) * math.sqrt(2.0))
    return output


def _limit_side(np: Any, audio: Any, maximum_side_to_mid: float) -> tuple[Any, dict[str, Any]]:
    mid = (audio[0] + audio[1]) * np.float32(0.5)
    side = (audio[0] - audio[1]) * np.float32(0.5)
    mid_rms = float(np.sqrt(np.mean(mid.astype(np.float64) ** 2) + 1.0e-20))
    side_rms = float(np.sqrt(np.mean(side.astype(np.float64) ** 2) + 1.0e-20))
    ratio = side_rms / max(mid_rms, 1.0e-12)
    applied = ratio > maximum_side_to_mid
    side_gain = maximum_side_to_mid / ratio if applied else 1.0
    side *= np.float32(side_gain)
    return np.stack((mid + side, mid - side)).astype(np.float32, copy=False), {
        "maximum_side_to_mid_db": round(_db(maximum_side_to_mid), 6),
        "input_side_to_mid_db": round(_db(ratio), 6),
        "side_gain_db": round(_db(side_gain), 6),
        "limit_applied": applied,
        "mono_sum_preserved": True,
    }


def _apply_reverb(
    np: Any,
    pedalboard_type: Any,
    reverb_type: Any,
    audio: Any,
    preset_name: str,
    pedalboard_version: str,
) -> tuple[Any, dict[str, Any]]:
    preset = dict(REVERB_PRESETS[preset_name])
    tail_seconds = float(preset.pop("tail_seconds"))
    board = pedalboard_type([reverb_type(**preset)])
    wet = board(audio, SAMPLE_RATE, reset=True).astype(np.float32, copy=False)
    wet, side_limit = _limit_side(np, wet, 0.82)
    wet, peak_gain_db = _peak_guard(np, wet, -1.5)
    return wet, {
        "processor": "pedalboard.Reverb",
        "pedalboard_version": pedalboard_version,
        "algorithm": "FreeVerb-style algorithmic stereo reverb",
        "external_ir": None,
        "preset": preset_name,
        "parameters": preset,
        "nominal_tail_seconds": tail_seconds,
        "tail_policy": "rendered inside requested duration; final output is frame-exact",
        "post_reverb_side_limit": side_limit,
        "post_reverb_peak_guard_db": round(peak_gain_db, 6),
    }


def _audio_metrics(np: Any, audio: Any) -> dict[str, Any]:
    peak = float(np.max(np.abs(audio)))
    rms = float(np.sqrt(np.mean(audio.astype(np.float64) ** 2) + 1.0e-20))
    mid = (audio[0] + audio[1]) * 0.5
    side = (audio[0] - audio[1]) * 0.5
    mid_rms = float(np.sqrt(np.mean(mid.astype(np.float64) ** 2) + 1.0e-20))
    side_rms = float(np.sqrt(np.mean(side.astype(np.float64) ** 2) + 1.0e-20))
    return {
        "duration_seconds": audio.shape[1] / SAMPLE_RATE,
        "peak_dbfs": round(_db(peak), 6),
        "rms_dbfs": round(_db(rms), 6),
        "crest_db": round(_db(peak / max(rms, 1.0e-12)), 6),
        "side_to_mid_db": round(_db(side_rms / max(mid_rms, 1.0e-12)), 6),
    }


def _write_json_atomic(path: Path, payload: dict[str, Any]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_name(f".{path.name}.{uuid.uuid4().hex}.partial")
    try:
        temporary.write_text(
            json.dumps(payload, ensure_ascii=False, indent=2, sort_keys=True) + "\n",
            encoding="utf-8",
        )
        os.replace(temporary, path)
    finally:
        temporary.unlink(missing_ok=True)


def main() -> int:
    configure_stdio()
    args = parse_args()
    job_id = "unknown"
    try:
        job = load_job(args.job)
        job_id, output_path, runtime, parameters, catalog, licenses = validate_job(job)
        emit_started(job_id)
        result = run_job(job_id, output_path, runtime, parameters, catalog, licenses)
        emit_result(job_id, result)
        return 0
    except WorkerInputError as error:
        emit_error(error.code, error.message)
        return 2
    except RenderConfigurationError as error:
        emit_error("INSTRUMENT_CONFIGURATION_ERROR", str(error))
        return 3
    except subprocess.TimeoutExpired as error:
        emit_error("INSTRUMENT_RENDER_TIMEOUT", str(error))
        return 4
    except KeyboardInterrupt:
        emit_error("CANCELLED", f"job {job_id} was cancelled")
        return 130
    except Exception as error:  # noqa: BLE001 - worker boundary converts every failure
        traceback.print_exc(file=sys.stderr)
        emit_error("INSTRUMENT_LAYER_RUNTIME_ERROR", str(error))
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
