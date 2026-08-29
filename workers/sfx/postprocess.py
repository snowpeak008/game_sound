"""Offline, model-independent SFX mastering entry for existing managed PCM24 WAV files."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
SHARED = ROOT / "workers" / "shared"
if str(SHARED) not in sys.path:
    sys.path.insert(0, str(SHARED))

from sfx_mastering import SfxMasteringError, apply_mastering, canonical_json  # noqa: E402


SCHEMA_VERSION = "1.0.0"
RUNTIME_REVISION = "timbre-sfx-offline-postprocess-v1"
EXPECTED_KEYS = {"schema_version", "operation_id", "source_path", "output_path", "profile"}


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Apply one explicit Timbre SFX mastering profile")
    parser.add_argument("--job", required=True, help="UTF-8 JSON job path, or - for stdin")
    return parser.parse_args()


def load_job(path: str) -> dict[str, Any]:
    raw = sys.stdin.buffer.read() if path == "-" else Path(path).read_bytes()
    if len(raw) == 0 or len(raw) > 64 * 1024:
        raise ValueError("job payload must contain 1..65536 bytes")
    value = json.loads(raw.decode("utf-8"))
    if not isinstance(value, dict) or set(value) != EXPECTED_KEYS:
        raise ValueError("job must be a strict object with the exact v1 key set")
    if value["schema_version"] != SCHEMA_VERSION:
        raise ValueError("unsupported postprocess schema version")
    operation_id = value["operation_id"]
    if not isinstance(operation_id, str) or not operation_id or len(operation_id) > 128:
        raise ValueError("operation_id is invalid")
    for path_key in ("source_path", "output_path"):
        path_value = value[path_key]
        if not isinstance(path_value, str) or not Path(path_value).is_absolute():
            raise ValueError(f"{path_key} must be absolute")
    if not isinstance(value["profile"], str) or not value["profile"]:
        raise ValueError("profile is invalid")
    return value


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def inspect_pcm24(path: Path) -> dict[str, int | str]:
    import soundfile as sf

    info = sf.info(path)
    if info.format != "WAV" or info.subtype != "PCM_24" or info.samplerate != 48_000 or info.channels not in (1, 2) or info.frames <= 0:
        raise ValueError("audio must be non-empty PCM24/48 kHz mono or stereo WAV")
    return {
        "sample_rate_hz": int(info.samplerate),
        "channels": int(info.channels),
        "sample_width_bits": 24,
        "frames": int(info.frames),
        "bytes": path.stat().st_size,
        "sha256": sha256_file(path),
    }


def fixed_metrics(metrics: dict[str, float | int]) -> dict[str, int]:
    def rounded(name: str, scale: int) -> int:
        value = float(metrics[name])
        if not (float("-inf") < value < float("inf")):
            raise ValueError(f"metric {name} is non-finite")
        return int(round(value * scale))

    return {
        "peakDbfsMilli": rounded("peak_dbfs", 1_000),
        "rmsDbfsMilli": rounded("rms_dbfs", 1_000),
        "subBassRatioPpm": rounded("sub_bass_ratio", 1_000_000),
        "bodyRatioPpm": rounded("body_ratio", 1_000_000),
        "presenceRatioPpm": rounded("presence_ratio", 1_000_000),
        "harshBandRatioPpm": rounded("harsh_band_ratio", 1_000_000),
        "harshCenterHzMilli": rounded("harsh_center_hz", 1_000),
        "dominantFrequencyHzMilli": rounded("dominant_frequency_hz", 1_000),
    }


def run(job: dict[str, Any]) -> dict[str, Any]:
    import numpy as np
    import soundfile as sf
    import torch
    import torchaudio.functional as audio_functional

    source = Path(job["source_path"]).resolve(strict=True)
    output = Path(job["output_path"]).resolve(strict=False)
    if not source.is_file() or source == output:
        raise ValueError("source must be an existing file distinct from output")
    source_info = inspect_pcm24(source)
    waveform, sample_rate = sf.read(source, dtype="float32", always_2d=True)
    if sample_rate != 48_000 or waveform.shape[1] not in (1, 2) or not bool(np.isfinite(waveform).all()):
        raise ValueError("decoded source waveform is invalid")
    tensor = torch.from_numpy(waveform.T.copy())
    with torch.inference_mode():
        mastered = apply_mastering(
            tensor,
            48_000,
            job["profile"],
            torch_module=torch,
            audio_functional=audio_functional,
        )
    if not mastered.passed:
        raise SfxMasteringError(
            "SFX_MASTERING_REJECTED",
            ", ".join(mastered.failure_reasons),
            {"failure_reasons": list(mastered.failure_reasons)},
        )
    mastered_waveform = mastered.waveform.T.cpu().numpy()
    if not bool(np.isfinite(mastered_waveform).all()):
        raise ValueError("mastered waveform is non-finite")

    output.parent.mkdir(parents=True, exist_ok=True)
    raw_output = output.with_name(f"{output.stem}.raw.wav")
    audit_output = output.with_name(f"{output.stem}.mastering.json")
    for target in (raw_output, audit_output, output):
        if target.exists():
            raise FileExistsError(f"immutable output already exists: {target.name}")
    stage = Path(tempfile.mkdtemp(prefix=f".{output.stem}.stage-", dir=output.parent))
    published: list[Path] = []
    try:
        staged_raw = stage / raw_output.name
        staged_mastered = stage / output.name
        staged_audit = stage / audit_output.name
        shutil.copyfile(source, staged_raw)
        sf.write(staged_mastered, mastered_waveform, 48_000, format="WAV", subtype="PCM_24")
        raw_info = inspect_pcm24(staged_raw)
        mastered_info = inspect_pcm24(staged_mastered)
        if raw_info["sha256"] != source_info["sha256"]:
            raise ValueError("raw sidecar bytes differ from the immutable source")
        request_fingerprint = hashlib.sha256(canonical_json({
            "operation_id": job["operation_id"],
            "source_sha256": source_info["sha256"],
            "profile": job["profile"],
        })).hexdigest()
        audit = {
            "schema_version": SCHEMA_VERSION,
            "policy_version": mastered.policy_version,
            "profile": mastered.profile_id,
            "profile_fingerprint": mastered.profile_fingerprint,
            "engine": "timbre_offline_postprocess",
            "runtime_revision": RUNTIME_REVISION,
            "model_revision": "not_applicable",
            "request_fingerprint": request_fingerprint,
            "raw_file_name": raw_output.name,
            "raw_sha256": raw_info["sha256"],
            "raw_audio": raw_info,
            "mastered_file_name": output.name,
            "mastered_sha256": mastered_info["sha256"],
            "mastered_audio": mastered_info,
            "raw_metrics": mastered.raw_metrics,
            "final_metrics": mastered.final_metrics,
            "actions": list(mastered.actions),
            "passed": True,
            "failure_reasons": [],
        }
        staged_audit.write_bytes(json.dumps(audit, ensure_ascii=False, indent=2, sort_keys=True).encode("utf-8") + b"\n")
        audit_sha256 = sha256_file(staged_audit)
        os.replace(staged_raw, raw_output)
        published.append(raw_output)
        os.replace(staged_audit, audit_output)
        published.append(audit_output)
        os.replace(staged_mastered, output)
        published.append(output)
    except Exception:
        for target in reversed(published):
            target.unlink(missing_ok=True)
        raise
    finally:
        shutil.rmtree(stage, ignore_errors=True)

    return {
        "schemaVersion": SCHEMA_VERSION,
        "rawPath": str(raw_output.resolve()),
        "rawSha256": raw_info["sha256"],
        "masteredPath": str(output.resolve()),
        "masteredSha256": mastered_info["sha256"],
        "masteredBytes": mastered_info["bytes"],
        "masteredFrames": mastered_info["frames"],
        "sampleRateHz": mastered_info["sample_rate_hz"],
        "channels": mastered_info["channels"],
        "sampleWidthBits": mastered_info["sample_width_bits"],
        "auditPath": str(audit_output.resolve()),
        "auditSha256": audit_sha256,
        "policyVersion": mastered.policy_version,
        "profile": mastered.profile_id,
        "profileFingerprintSha256": mastered.profile_fingerprint,
        "rawMetrics": fixed_metrics(mastered.raw_metrics),
        "finalMetrics": fixed_metrics(mastered.final_metrics),
        "actionCount": len(mastered.actions),
        "passed": True,
    }


def main() -> int:
    try:
        result = run(load_job(parse_args().job))
        sys.stdout.write(json.dumps(result, ensure_ascii=False, sort_keys=True, separators=(",", ":")) + "\n")
        return 0
    except Exception as error:  # noqa: BLE001 - strict process boundary
        code = getattr(error, "code", "SFX_POSTPROCESS_ERROR")
        sys.stderr.write(json.dumps({"code": code, "message": str(error)}, ensure_ascii=False) + "\n")
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
