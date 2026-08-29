"""Shared JSON job and JSON-lines event helpers for Timbre engine workers."""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import re
import sys
from typing import Any, NoReturn, TextIO
import wave


SCHEMA_VERSION = "1.0.0"
MAX_JOB_BYTES = 1024 * 1024
_JOB_ID = re.compile(r"^[A-Za-z0-9._-]{1,128}$")
_EVENT_STREAM: TextIO = sys.stdout


class WorkerInputError(ValueError):
    """A deterministic request validation failure."""

    def __init__(self, code: str, message: str) -> None:
        super().__init__(message)
        self.code = code
        self.message = message


def configure_stdio() -> None:
    for stream in (sys.stdout, sys.stderr):
        reconfigure = getattr(stream, "reconfigure", None)
        if reconfigure is not None:
            reconfigure(encoding="utf-8", errors="replace")


def configure_offline_environment() -> None:
    os.environ.update(
        {
            "HF_HUB_OFFLINE": "1",
            "TRANSFORMERS_OFFLINE": "1",
            "HF_DATASETS_OFFLINE": "1",
            "HF_HUB_DISABLE_TELEMETRY": "1",
            "DO_NOT_TRACK": "1",
            "TOKENIZERS_PARALLELISM": "false",
            "ENABLE_TORCH_COMPILE": "0",
            "PYTORCH_CUDA_ALLOC_CONF": "expandable_segments:True",
        }
    )


def load_job(job_argument: str) -> dict[str, Any]:
    if job_argument == "-":
        raw = sys.stdin.buffer.read(MAX_JOB_BYTES + 1)
    else:
        job_path = Path(job_argument)
        try:
            size = job_path.stat().st_size
        except OSError as error:
            raise WorkerInputError("JOB_IO", f"cannot inspect job file: {error}") from error
        if size > MAX_JOB_BYTES:
            raise WorkerInputError("JOB_TOO_LARGE", "job JSON exceeds 1 MiB")
        try:
            raw = job_path.read_bytes()
        except OSError as error:
            raise WorkerInputError("JOB_IO", f"cannot read job file: {error}") from error
    if len(raw) > MAX_JOB_BYTES:
        raise WorkerInputError("JOB_TOO_LARGE", "job JSON exceeds 1 MiB")
    try:
        value = json.loads(raw.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as error:
        raise WorkerInputError("JOB_INVALID_JSON", f"invalid UTF-8 JSON: {error}") from error
    if not isinstance(value, dict):
        raise WorkerInputError("JOB_INVALID", "job JSON must be an object")
    return value


def expect_object(
    value: Any,
    label: str,
    *,
    required: set[str],
    optional: set[str] | None = None,
) -> dict[str, Any]:
    if not isinstance(value, dict):
        raise WorkerInputError("JOB_INVALID", f"{label} must be an object")
    optional = optional or set()
    keys = set(value)
    missing = sorted(required - keys)
    unknown = sorted(keys - required - optional)
    if missing:
        raise WorkerInputError("JOB_INVALID", f"{label} is missing fields: {', '.join(missing)}")
    if unknown:
        raise WorkerInputError("JOB_INVALID", f"{label} has unknown fields: {', '.join(unknown)}")
    return value


def validate_job_envelope(
    job: dict[str, Any], engine: str, *, optional_fields: set[str] | None = None
) -> tuple[str, Path]:
    expect_object(
        job,
        "job",
        required={"schema_version", "job_id", "engine", "output_path", "runtime", "parameters"},
        optional=optional_fields,
    )
    if job["schema_version"] != SCHEMA_VERSION:
        raise WorkerInputError("JOB_VERSION_UNSUPPORTED", "schema_version must be 1.0.0")
    if job["engine"] != engine:
        raise WorkerInputError("JOB_ENGINE_MISMATCH", f"engine must be {engine}")
    job_id = job["job_id"]
    if not isinstance(job_id, str) or _JOB_ID.fullmatch(job_id) is None:
        raise WorkerInputError("JOB_INVALID", "job_id contains unsupported characters")
    output_path = Path(job["output_path"])
    if not output_path.is_absolute():
        raise WorkerInputError("JOB_INVALID", "output_path must be absolute")
    if output_path.suffix.lower() != ".wav":
        raise WorkerInputError("JOB_INVALID", "output_path must end in .wav")
    return job_id, output_path


def require_string(value: Any, label: str, minimum: int = 1, maximum: int = 4096) -> str:
    if not isinstance(value, str) or not (minimum <= len(value) <= maximum):
        raise WorkerInputError("JOB_INVALID", f"{label} must contain {minimum}..{maximum} characters")
    return value


def require_bool(value: Any, label: str) -> bool:
    if not isinstance(value, bool):
        raise WorkerInputError("JOB_INVALID", f"{label} must be a boolean")
    return value


def require_int(value: Any, label: str, minimum: int, maximum: int) -> int:
    if isinstance(value, bool) or not isinstance(value, int) or not (minimum <= value <= maximum):
        raise WorkerInputError("JOB_INVALID", f"{label} must be an integer in {minimum}..{maximum}")
    return value


def require_number(value: Any, label: str, minimum: float, maximum: float) -> float:
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        raise WorkerInputError("JOB_INVALID", f"{label} must be a number")
    result = float(value)
    if not (minimum <= result <= maximum):
        raise WorkerInputError("JOB_INVALID", f"{label} must be in {minimum}..{maximum}")
    return result


def require_existing_directory(value: Any, label: str) -> Path:
    path = Path(require_string(value, label, maximum=32_767)).resolve()
    if not path.is_dir():
        raise WorkerInputError("ASSET_MISSING", f"{label} directory does not exist: {path}")
    return path


def emit_started(job_id: str) -> None:
    _emit({"type": "started", "job_id": job_id})


def emit_progress(job_id: str, progress: float, stage: str) -> None:
    _emit({"type": "progress", "job_id": job_id, "progress": progress, "stage": stage})


def emit_result(job_id: str, payload: dict[str, Any]) -> None:
    _emit(
        {
            "type": "result",
            "job_id": job_id,
            "payload": json.dumps(payload, ensure_ascii=False, separators=(",", ":")),
        }
    )


def emit_error(code: str, message: str) -> None:
    _emit({"type": "error", "code": code[:128], "message": message[:1024]})


def fail(code: str, message: str, exit_code: int) -> NoReturn:
    emit_error(code, message)
    raise SystemExit(exit_code)


def _emit(message: dict[str, Any]) -> None:
    print(json.dumps(message, ensure_ascii=False, separators=(",", ":")), file=_EVENT_STREAM, flush=True)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def cast_floating_module_preserving_complex(module: Any, dtype: Any) -> Any:
    """Cast floating module state without destroying complex RoPE buffers."""

    apply = getattr(module, "_apply", None)
    if not callable(apply):
        raise TypeError("module must provide torch-compatible _apply traversal")

    def convert(tensor: Any) -> Any:
        is_floating_point = getattr(tensor, "is_floating_point", None)
        if not callable(is_floating_point):
            raise TypeError("module state must provide is_floating_point")
        return tensor.to(dtype=dtype) if is_floating_point() else tensor

    return apply(convert)


def inspect_pcm24_wav(path: Path) -> dict[str, Any]:
    with wave.open(str(path), "rb") as handle:
        channels = handle.getnchannels()
        sample_width_bits = handle.getsampwidth() * 8
        sample_rate_hz = handle.getframerate()
        frames = handle.getnframes()
        compression = handle.getcomptype()
    if compression != "NONE":
        raise RuntimeError(f"unexpected WAV compression: {compression}")
    if sample_rate_hz != 48_000 or channels != 2 or sample_width_bits != 24 or frames <= 0:
        raise RuntimeError(
            "WAV contract mismatch: expected non-empty 48 kHz stereo PCM24, "
            f"got {sample_rate_hz} Hz/{channels} channels/{sample_width_bits} bits/{frames} frames"
        )
    return {
        "sample_rate_hz": sample_rate_hz,
        "channels": channels,
        "sample_width_bits": sample_width_bits,
        "frames": frames,
        "bytes": path.stat().st_size,
        "sha256": sha256_file(path),
    }
