"""Render one mapped SFZ instrument from MIDI to a validated stem WAV.

This wrapper is intentionally product-adjacent but not wired into Tauri. It
uses argv-only subprocess execution, a catalog-owned SFZ path, staging output,
basic RIFF/WAVE validation, and atomic promotion. It never downloads content.
"""

from __future__ import annotations

import argparse
import csv
import json
import os
from pathlib import Path
import subprocess
import sys
import uuid


ROOT = Path(__file__).resolve().parents[2]
DEFAULT_CATALOG = Path(__file__).with_name("instrument-map.csv")
DEFAULT_SFIZZ = (
    ROOT
    / "spike"
    / "instrument-track-v2"
    / "vendor"
    / "sfizz-1.2.3-win64"
    / "bin"
    / "Release"
    / "sfizz_render.exe"
)
CATALOG_COLUMNS = (
    "instrument_id",
    "instrument_family",
    "library_name",
    "sfz_path",
    "intended_role",
)
ALLOWED_ROLES = {"group", "bed", "layer", "mixed_accent"}


class RenderConfigurationError(ValueError):
    """Raised when the local catalog or render request is invalid."""


def load_catalog(catalog_path: Path) -> dict[str, dict[str, str]]:
    """Load and validate the instrument-to-SFZ mapping table."""

    catalog_path = catalog_path.resolve(strict=True)
    with catalog_path.open("r", encoding="utf-8-sig", newline="") as handle:
        reader = csv.DictReader(handle)
        if tuple(reader.fieldnames or ()) != CATALOG_COLUMNS:
            raise RenderConfigurationError(
                "instrument catalog header must be exactly: "
                + ",".join(CATALOG_COLUMNS)
            )
        mappings: dict[str, dict[str, str]] = {}
        for line_number, row in enumerate(reader, start=2):
            normalized = {key: (row.get(key) or "").strip() for key in CATALOG_COLUMNS}
            if not any(normalized.values()):
                continue
            if not all(normalized.values()):
                raise RenderConfigurationError(
                    f"instrument catalog line {line_number} contains empty columns"
                )
            instrument_id = normalized["instrument_id"]
            if instrument_id in mappings:
                raise RenderConfigurationError(
                    f"duplicate instrument_id in catalog: {instrument_id}"
                )
            if normalized["intended_role"] not in ALLOWED_ROLES:
                raise RenderConfigurationError(
                    f"instrument {instrument_id} has forbidden role "
                    f"{normalized['intended_role']!r}; allowed roles are "
                    + ", ".join(sorted(ALLOWED_ROLES))
                )
            sfz_path = Path(normalized["sfz_path"])
            if not sfz_path.is_absolute():
                sfz_path = catalog_path.parent / sfz_path
            normalized["sfz_path"] = str(sfz_path.resolve())
            mappings[instrument_id] = normalized
    return mappings


def build_render_command(
    sfizz_executable: Path,
    sfz_path: Path,
    midi_path: Path,
    staging_wav_path: Path,
) -> list[str]:
    """Build the verified sfizz_render argv used by the earlier spike."""

    return [
        str(sfizz_executable),
        "--sfz",
        str(sfz_path),
        "--midi",
        str(midi_path),
        "--wav",
        str(staging_wav_path),
        "--samplerate",
        "48000",
        "--quality",
        "8",
        "--polyphony",
        "256",
        "--use-eot",
        "--verbose",
    ]


def validate_wave(path: Path) -> None:
    """Reject missing, header-only, or malformed RIFF/WAVE output."""

    if not path.is_file() or path.stat().st_size <= 44:
        raise RuntimeError("sfizz_render did not create a non-empty WAV")
    header = path.read_bytes()[:12]
    if len(header) != 12 or header[:4] not in {b"RIFF", b"RF64"} or header[8:] != b"WAVE":
        raise RuntimeError("sfizz_render output is not a RIFF/RF64 WAVE file")


def render(
    *,
    instrument_id: str,
    midi_path: Path,
    output_path: Path,
    catalog_path: Path,
    sfizz_executable: Path,
    timeout_seconds: int,
    force: bool,
    dry_run: bool,
) -> dict[str, object]:
    """Resolve one catalog entry and optionally execute a render."""

    mappings = load_catalog(catalog_path)
    mapping = mappings.get(instrument_id)
    if mapping is None:
        available = ", ".join(sorted(mappings)) or "<none; populate instrument-map.csv>"
        raise RenderConfigurationError(
            f"unknown instrument_id {instrument_id!r}; available: {available}"
        )

    midi_path = midi_path.resolve(strict=True)
    if not midi_path.is_file() or midi_path.suffix.lower() not in {".mid", ".midi"}:
        raise RenderConfigurationError(f"MIDI input must be a .mid/.midi file: {midi_path}")

    sfz_path = Path(mapping["sfz_path"])
    if not sfz_path.is_file() or sfz_path.suffix.lower() != ".sfz":
        raise RenderConfigurationError(f"mapped SFZ file is missing or invalid: {sfz_path}")

    sfizz_executable = sfizz_executable.resolve(strict=True)
    if not sfizz_executable.is_file():
        raise RenderConfigurationError(f"sfizz_render executable is missing: {sfizz_executable}")

    output_path = output_path.resolve()
    if output_path.suffix.lower() != ".wav":
        raise RenderConfigurationError("output path must end in .wav")
    if output_path.exists() and not force:
        raise FileExistsError(f"output already exists; pass --force to replace: {output_path}")
    output_path.parent.mkdir(parents=True, exist_ok=True)
    staging_path = output_path.with_name(
        f".{output_path.stem}.{uuid.uuid4().hex}.partial.wav"
    )
    command = build_render_command(sfizz_executable, sfz_path, midi_path, staging_path)
    result: dict[str, object] = {
        "instrument_id": instrument_id,
        "instrument_family": mapping["instrument_family"],
        "library_name": mapping["library_name"],
        "intended_role": mapping["intended_role"],
        "midi": str(midi_path),
        "sfz": str(sfz_path),
        "output": str(output_path),
        "sample_rate_hz": 48_000,
        "command": command,
        "dry_run": dry_run,
    }
    if dry_run:
        return result

    process: subprocess.CompletedProcess[str] | None = None
    try:
        process = subprocess.run(
            command,
            check=False,
            capture_output=True,
            text=True,
            timeout=timeout_seconds,
            shell=False,
        )
        log_path = output_path.with_suffix(".sfizz.log")
        log_path.write_text(
            "COMMAND\n"
            + subprocess.list2cmdline(command)
            + "\n\nSTDOUT\n"
            + process.stdout
            + "\nSTDERR\n"
            + process.stderr,
            encoding="utf-8",
        )
        if process.returncode != 0:
            raise RuntimeError(
                f"sfizz_render exited with {process.returncode}; see {log_path}"
            )
        validate_wave(staging_path)
        os.replace(staging_path, output_path)
        result.update(
            {
                "dry_run": False,
                "wav_bytes": output_path.stat().st_size,
                "log": str(log_path),
            }
        )
        return result
    finally:
        if staging_path.exists():
            staging_path.unlink()


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Render mapped group/bed SFZ instrumentation to a stem WAV."
    )
    parser.add_argument("--instrument-id", help="ID from instrument-map.csv")
    parser.add_argument("--midi", type=Path, help="source .mid/.midi file")
    parser.add_argument("--output", type=Path, help="destination stem .wav")
    parser.add_argument("--catalog", type=Path, default=DEFAULT_CATALOG)
    parser.add_argument("--sfizz", type=Path, default=DEFAULT_SFIZZ)
    parser.add_argument("--timeout-seconds", type=int, default=180)
    parser.add_argument("--force", action="store_true")
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--list-instruments", action="store_true")
    args = parser.parse_args(argv)
    if args.timeout_seconds < 1 or args.timeout_seconds > 3600:
        parser.error("--timeout-seconds must be between 1 and 3600")
    if args.list_instruments:
        return args
    missing = [
        flag
        for flag, value in (
            ("--instrument-id", args.instrument_id),
            ("--midi", args.midi),
            ("--output", args.output),
        )
        if value is None
    ]
    if missing:
        parser.error("required unless --list-instruments: " + ", ".join(missing))
    return args


def main(argv: list[str] | None = None) -> int:
    args = parse_args(sys.argv[1:] if argv is None else argv)
    try:
        if args.list_instruments:
            mappings = load_catalog(args.catalog)
            print(json.dumps(list(mappings.values()), ensure_ascii=False, indent=2))
            return 0
        report = render(
            instrument_id=args.instrument_id,
            midi_path=args.midi,
            output_path=args.output,
            catalog_path=args.catalog,
            sfizz_executable=args.sfizz,
            timeout_seconds=args.timeout_seconds,
            force=args.force,
            dry_run=args.dry_run,
        )
        print(json.dumps(report, ensure_ascii=False, indent=2))
        return 0
    except (OSError, RenderConfigurationError, RuntimeError, subprocess.TimeoutExpired) as error:
        print(f"sfizz_render wrapper error: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())

