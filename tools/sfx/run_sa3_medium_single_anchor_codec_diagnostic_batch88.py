"""Run one deterministic SA3 Medium autoencoder round-trip on a reviewed UI anchor.

This is a technical diagnostic, not the eight-pair codec gate defined by Batch82.
It never authorizes training, qualification, or production.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import shutil
import struct
import sys
import time
from typing import Any
import wave


ROOT = Path(__file__).resolve().parents[2]
DEFAULT_SOURCE = Path(
    r"D:\WorkWork\Assist\music_and_sound\outputs\sfx-batch52"
    r"\theme-vocabulary-representative-v1\03-dry_tactile-item_docked.wav"
)
SOURCE_MANIFEST = ROOT / "outputs/sfx-batch52/theme-vocabulary-representative-v1/manifest.json"
SOURCE_RESPONSE = ROOT / "outputs/sfx-batch52/theme-vocabulary-representative-v1/human-response.json"
DEFAULT_MODEL_ROOT = Path(
    r"D:\WorkWork\Assist\music_and_sound\offline-cache\staging\stable-audio-3-medium"
)
DEFAULT_SOURCE_ROOT = Path(
    r"D:\WorkWork\Assist\music_and_sound\offline-cache\staging\stable-audio-3-official-source"
)
DEFAULT_OUTPUT = ROOT / "outputs/sfx-batch88/sa3-medium-single-anchor-codec-diagnostic-v1"

EXPECTED_MODEL_REVISION = "27b5a21b791b1b033d193a9e1e3ce78493f102f9"
EXPECTED_MODEL_SHA256 = "48d9c65e290e7bcd5194e0633bfc2424a59ee9683f5c2d58762d997b7d8ce0b5"
EXPECTED_MODEL_BYTES = 9_222_116_660
EXPECTED_SOURCE_SHA256 = "cf780365b3b37917165556fb9eb75367b261a0202fcf609de053e3917cada44b"
EXPECTED_SOURCE_MANIFEST_SHA256 = "405384d9b68c9e69b26844c57eaf216ede72ac93c97ee2f012b7c23deb46527a"
EXPECTED_SOURCE_RESPONSE_SHA256 = "0d25aec7b8044530631f0d4e9f88cf29dd4a1181de71eacf4a687a0ee111fd96"
EXPECTED_RUNTIME_COMMIT = "9ae61a0ae72fb22c80caf00378c61882fff25921"
AUTHORITY = {
    "codecGateAuthorized": False,
    "baseCheckpointDownloadAuthorized": False,
    "trainingAuthorized": False,
    "qualificationGranted": False,
    "productionReachable": False,
    "productionReady": False,
}


class DiagnosticError(RuntimeError):
    pass


def sha256_bytes(payload: bytes) -> str:
    return hashlib.sha256(payload).hexdigest()


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(8 * 1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def strict_json(path: Path) -> Any:
    def reject_constant(value: str) -> None:
        raise ValueError(f"non-finite JSON constant: {value}")

    def pairs(values: list[tuple[str, Any]]) -> dict[str, Any]:
        result: dict[str, Any] = {}
        for key, value in values:
            if key in result:
                raise ValueError(f"duplicate JSON key: {key}")
            result[key] = value
        return result

    raw = path.read_bytes()
    text = raw.decode("utf-8", errors="strict")
    return json.loads(text, object_pairs_hook=pairs, parse_constant=reject_constant)


def canonical_bytes(value: Any) -> bytes:
    return json.dumps(
        value, ensure_ascii=False, sort_keys=True, separators=(",", ":"), allow_nan=False
    ).encode("utf-8")


def pretty_bytes(value: Any) -> bytes:
    return (json.dumps(value, ensure_ascii=False, indent=2, allow_nan=False) + "\n").encode(
        "utf-8"
    )


def write_bytes_once(path: Path, payload: bytes) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    if path.exists():
        raise DiagnosticError(f"refusing to overwrite {path}")
    temporary = path.with_name(f".{path.name}.{os.getpid()}.tmp")
    with temporary.open("xb") as handle:
        handle.write(payload)
        handle.flush()
        os.fsync(handle.fileno())
    os.replace(temporary, path)


def write_json_once(path: Path, value: Any) -> None:
    write_bytes_once(path, pretty_bytes(value))


def pcm24_info(path: Path) -> dict[str, Any]:
    with wave.open(str(path), "rb") as handle:
        channels = handle.getnchannels()
        sample_width = handle.getsampwidth()
        sample_rate = handle.getframerate()
        frames = handle.getnframes()
        compression = handle.getcomptype()
        payload = handle.readframes(frames)
    expected = frames * channels * sample_width
    if len(payload) != expected:
        raise DiagnosticError(f"truncated WAV payload: {path}")
    if compression != "NONE" or sample_width != 3 or channels != 2:
        raise DiagnosticError(f"expected stereo PCM24 WAV: {path}")
    return {
        "sha256": sha256_file(path),
        "bytes": path.stat().st_size,
        "sampleRateHz": sample_rate,
        "channels": channels,
        "bitsPerSample": sample_width * 8,
        "frameCount": frames,
        "durationMs": frames * 1000 / sample_rate,
    }


def verify_reviewed_anchor(source: Path) -> dict[str, Any]:
    if sha256_file(SOURCE_MANIFEST) != EXPECTED_SOURCE_MANIFEST_SHA256:
        raise DiagnosticError("Batch52 source manifest hash drift")
    if sha256_file(SOURCE_RESPONSE) != EXPECTED_SOURCE_RESPONSE_SHA256:
        raise DiagnosticError("Batch52 human response hash drift")
    manifest = strict_json(SOURCE_MANIFEST)
    response = strict_json(SOURCE_RESPONSE)
    manifest_item = next(
        (item for item in manifest["items"] if item["item_id"] == "dry_tactile--item_docked"),
        None,
    )
    response_item = next(
        (item for item in response["responses"] if item["item_id"] == "dry_tactile--item_docked"),
        None,
    )
    if manifest_item is None or response_item is None:
        raise DiagnosticError("reviewed anchor item missing")
    if manifest_item["wav_sha256"] != EXPECTED_SOURCE_SHA256:
        raise DiagnosticError("reviewed anchor manifest WAV rebound")
    if sha256_file(source) != EXPECTED_SOURCE_SHA256:
        raise DiagnosticError("reviewed anchor source WAV rebound")
    expected_human = {
        "event_clarity": "clear",
        "causal_coherence": "coherent",
        "comfort": "comfortable",
        "repetition": "suitable",
        "production_usability": "usable",
        "theme_cohesion": "cohesive",
        "quality_tier": "solid",
        "decision_confidence": "high",
    }
    for key, expected in expected_human.items():
        if response_item.get(key) != expected:
            raise DiagnosticError(f"reviewed anchor human evidence rebound: {key}")
    source_info = pcm24_info(source)
    if source_info["sampleRateHz"] != 48_000 or source_info["frameCount"] != 22_080:
        raise DiagnosticError("reviewed anchor PCM contract rebound")
    return {
        "itemId": "dry_tactile--item_docked",
        "themeId": "dry_tactile",
        "eventId": "item_docked",
        "sourceManifestRawSha256": EXPECTED_SOURCE_MANIFEST_SHA256,
        "humanResponseRawSha256": EXPECTED_SOURCE_RESPONSE_SHA256,
        "humanReview": expected_human,
        "sourceWav": source_info,
    }


def float32_tensor_sha(tensor: Any) -> str:
    array = tensor.detach().cpu().float().contiguous().numpy().astype("<f4", copy=False)
    return sha256_bytes(array.tobytes(order="C"))


def signal_metrics(array: Any, sample_rate: int) -> dict[str, Any]:
    import numpy as np

    values = np.asarray(array, dtype=np.float64)
    mono = values.mean(axis=0)
    peak = float(np.max(np.abs(values))) if values.size else 0.0
    rms = float(np.sqrt(np.mean(values * values))) if values.size else 0.0
    energy = mono * mono
    total = float(energy.sum())
    if total > 0:
        cumulative = np.cumsum(energy) / total
        p05 = int(np.searchsorted(cumulative, 0.05))
        p50 = int(np.searchsorted(cumulative, 0.50))
        p95 = int(np.searchsorted(cumulative, 0.95))
    else:
        p05 = p50 = p95 = 0
    spectrum = np.fft.rfft(mono)
    power = np.abs(spectrum) ** 2
    frequencies = np.fft.rfftfreq(mono.size, 1 / sample_rate)
    spectral_total = float(power.sum())
    high = float(power[frequencies >= 6_000].sum() / spectral_total) if spectral_total else 0.0
    return {
        "samplePeakDbfs": 20 * math.log10(max(peak, 1e-12)),
        "rmsDbfs": 20 * math.log10(max(rms, 1e-12)),
        "energyP05Ms": p05 * 1000 / sample_rate,
        "energyP50Ms": p50 * 1000 / sample_rate,
        "energyP95Ms": p95 * 1000 / sample_rate,
        "energyP05ToP95Ms": (p95 - p05) * 1000 / sample_rate,
        "highBand6kRatio": high,
        "clipSampleCount": int(np.count_nonzero(np.abs(values) >= 1.0)),
    }


def comparison_metrics(reference: Any, candidate: Any, sample_rate: int) -> dict[str, Any]:
    import numpy as np

    left = np.asarray(reference, dtype=np.float64)
    right = np.asarray(candidate, dtype=np.float64)
    frames = min(left.shape[-1], right.shape[-1])
    left = left[..., :frames]
    right = right[..., :frames]
    flat_left = left.reshape(-1)
    flat_right = right.reshape(-1)
    denominator = float(np.linalg.norm(flat_left) * np.linalg.norm(flat_right))
    cosine = float(np.dot(flat_left, flat_right) / denominator) if denominator else 0.0
    error = right - left
    error_rms = float(np.sqrt(np.mean(error * error)))
    reference_rms = float(np.sqrt(np.mean(left * left)))
    mono_left = left.mean(axis=0)
    mono_right = right.mean(axis=0)
    max_lag = round(sample_rate * 0.02)
    correlation = np.correlate(mono_right, mono_left, mode="full")
    center = mono_left.size - 1
    bounded = correlation[center - max_lag : center + max_lag + 1]
    best_offset = int(np.argmax(bounded)) - max_lag
    return {
        "directCosineSimilarity": cosine,
        "normalizedErrorRms": error_rms / max(reference_rms, 1e-12),
        "bestCorrelationLagSamplesWithin20ms": best_offset,
        "bestCorrelationLagMsWithin20ms": best_offset * 1000 / sample_rate,
    }


def copy_source_once(source: Path, destination: Path) -> None:
    if destination.exists():
        raise DiagnosticError(f"refusing to overwrite {destination}")
    destination.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(source, destination)
    if sha256_file(destination) != EXPECTED_SOURCE_SHA256:
        raise DiagnosticError("copied source WAV hash drift")


def build_package_content(manifest: dict[str, Any]) -> dict[str, Any]:
    return {
        "contract": manifest["contract"],
        "diagnosticId": manifest["diagnosticId"],
        "status": manifest["status"],
        "reviewedAnchor": manifest["reviewedAnchor"],
        "modelIdentity": manifest["modelIdentity"],
        "codecExecution": manifest["codecExecution"],
        "artifacts": manifest["artifacts"],
        "machineObservations": manifest["machineObservations"],
        "magicScopeDisposition": manifest["magicScopeDisposition"],
        "limitations": manifest["limitations"],
        "authority": manifest["authority"],
    }


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, default=DEFAULT_SOURCE)
    parser.add_argument("--model-root", type=Path, default=DEFAULT_MODEL_ROOT)
    parser.add_argument("--source-root", type=Path, default=DEFAULT_SOURCE_ROOT)
    parser.add_argument("--output-root", type=Path, default=DEFAULT_OUTPUT)
    parser.add_argument("--device", default="cuda")
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    output = args.output_root.resolve()
    if output.exists():
        raise DiagnosticError(f"output root already exists: {output}")
    output.mkdir(parents=True)
    anchor = verify_reviewed_anchor(args.source)
    model_path = args.model_root / "model.safetensors"
    config_path = args.model_root / "model_config.json"
    if model_path.stat().st_size != EXPECTED_MODEL_BYTES:
        raise DiagnosticError("SA3 Medium model byte size drift")
    observed_model_sha = sha256_file(model_path)
    if observed_model_sha != EXPECTED_MODEL_SHA256:
        raise DiagnosticError("SA3 Medium model hash drift")
    config_sha = sha256_file(config_path)
    loading_source = args.source_root / "stable_audio_3/loading_utils.py"
    model_source = args.source_root / "stable_audio_3/model.py"
    prepared = {
        "contract": "timbre_sa3_single_anchor_codec_attempt_prepared_v1",
        "diagnosticId": "sa3_medium_dry_tactile_item_docked_codec_batch88_v1",
        "attemptOrdinal": 1,
        "retryAllowed": False,
        "stochasticGeneration": False,
        "sourceWavSha256": EXPECTED_SOURCE_SHA256,
        "modelSha256": observed_model_sha,
        "authority": AUTHORITY,
    }
    write_json_once(output / "attempt.prepared.json", prepared)
    started = {
        "contract": "timbre_sa3_single_anchor_codec_attempt_inference_started_v1",
        "diagnosticId": prepared["diagnosticId"],
        "attemptOrdinal": 1,
        "retryAllowed": False,
        "writeAheadDurableBeforeCodecInvocation": True,
    }
    write_json_once(output / "attempt.inference-started.json", started)

    os.environ["HF_HUB_OFFLINE"] = "1"
    os.environ["TRANSFORMERS_OFFLINE"] = "1"
    os.environ["HF_DATASETS_OFFLINE"] = "1"
    sys.path.insert(0, str(args.source_root))
    import numpy as np
    import soundfile as sf
    import torch
    import torchaudio.functional as audio_functional
    from stable_audio_3.loading_utils import load_autoencoder

    if args.device == "cuda" and not torch.cuda.is_available():
        raise DiagnosticError("CUDA requested but unavailable")
    source_audio, source_rate = sf.read(
        args.source, dtype="float32", always_2d=True
    )
    source_tensor = torch.from_numpy(source_audio.T.copy())
    if source_rate != 48_000 or source_tensor.shape != (2, 22_080):
        raise DiagnosticError("decoded source WAV contract rebound")

    load_started = time.perf_counter()
    autoencoder = load_autoencoder(str(config_path), str(model_path), device=args.device)
    autoencoder.eval().requires_grad_(False)
    load_seconds = time.perf_counter() - load_started
    preprocessed = autoencoder.preprocess_audio_for_encoder(source_tensor, in_sr=source_rate)
    expected_native_frames = round(source_tensor.shape[-1] * 44_100 / source_rate)
    if preprocessed.shape[0] != 1 or preprocessed.shape[1] != 2:
        raise DiagnosticError("SA3 preprocessed tensor shape rebound")
    if preprocessed.shape[-1] % autoencoder.downsampling_ratio != 0:
        raise DiagnosticError("SA3 preprocessed tensor is not codec aligned")

    codec_started = time.perf_counter()
    with torch.inference_mode():
        latents = autoencoder.encode_audio(preprocessed.to(args.device), chunked=False)
        reconstructed = autoencoder.decode_audio(latents, chunked=False)
    if args.device == "cuda":
        torch.cuda.synchronize()
    codec_seconds = time.perf_counter() - codec_started
    reconstructed = reconstructed.detach().cpu().float()
    if reconstructed.ndim != 3 or reconstructed.shape[:2] != (1, 2):
        raise DiagnosticError("SA3 reconstruction tensor shape rebound")
    reconstructed_cropped = reconstructed[..., :expected_native_frames]
    resample_control_native = preprocessed[..., :expected_native_frames].cpu().float()
    reconstructed_delivery = audio_functional.resample(
        reconstructed_cropped, 44_100, 48_000
    )[..., : source_tensor.shape[-1]]
    resample_control_delivery = audio_functional.resample(
        resample_control_native, 44_100, 48_000
    )[..., : source_tensor.shape[-1]]
    if reconstructed_delivery.shape[-1] != source_tensor.shape[-1]:
        raise DiagnosticError("delivery reconstruction frame count rebound")

    source_copy = output / "source-original-48000.wav"
    input_path = output / "model-input-padded-44100.wav"
    reconstruction_native_path = output / "reconstruction-native-cropped-44100.wav"
    resample_control_path = output / "resample-control-48000.wav"
    reconstruction_path = output / "codec-reconstruction-48000.wav"
    copy_source_once(args.source, source_copy)
    sf.write(input_path, preprocessed[0].cpu().numpy().T, 44_100, format="WAV", subtype="PCM_24")
    sf.write(
        reconstruction_native_path,
        reconstructed_cropped[0].numpy().T,
        44_100,
        format="WAV",
        subtype="PCM_24",
    )
    sf.write(
        resample_control_path,
        resample_control_delivery[0].numpy().T,
        48_000,
        format="WAV",
        subtype="PCM_24",
    )
    sf.write(
        reconstruction_path,
        reconstructed_delivery[0].numpy().T,
        48_000,
        format="WAV",
        subtype="PCM_24",
    )
    artifacts = {
        "sourceOriginal": {"path": source_copy.name, **pcm24_info(source_copy)},
        "modelInputPadded": {"path": input_path.name, **pcm24_info(input_path)},
        "resampleOnlyControl": {"path": resample_control_path.name, **pcm24_info(resample_control_path)},
        "reconstructionNativeCropped": {
            "path": reconstruction_native_path.name,
            **pcm24_info(reconstruction_native_path),
        },
        "codecReconstruction": {"path": reconstruction_path.name, **pcm24_info(reconstruction_path)},
    }
    source_np = source_tensor.numpy()
    resample_np = resample_control_delivery[0].numpy()
    reconstruction_np = reconstructed_delivery[0].numpy()
    machine = {
        "source": signal_metrics(source_np, 48_000),
        "resampleOnlyControl": signal_metrics(resample_np, 48_000),
        "codecReconstruction": signal_metrics(reconstruction_np, 48_000),
        "sourceVsResampleOnly": comparison_metrics(source_np, resample_np, 48_000),
        "sourceVsCodecReconstruction": comparison_metrics(source_np, reconstruction_np, 48_000),
        "machinePassNotDefined": True,
        "semanticAndQualityNotMachineProven": True,
    }
    manifest: dict[str, Any] = {
        "contract": "timbre_sa3_single_anchor_codec_diagnostic_v1",
        "diagnosticId": prepared["diagnosticId"],
        "status": "technically_complete_pending_bounded_human_review",
        "reviewedAnchor": anchor,
        "modelIdentity": {
            "providerId": "sa3_medium_post_trained",
            "repository": "stabilityai/stable-audio-3-medium",
            "revision": EXPECTED_MODEL_REVISION,
            "modelSha256": observed_model_sha,
            "modelBytes": EXPECTED_MODEL_BYTES,
            "modelConfigSha256": config_sha,
            "runtimeCommit": EXPECTED_RUNTIME_COMMIT,
            "runtimeModelSourceSha256": sha256_file(model_source),
            "runtimeLoadingSourceSha256": sha256_file(loading_source),
            "offlineInference": True,
        },
        "codecExecution": {
            "api": "load_autoencoder_then_preprocess_encode_audio_decode_audio_v1",
            "device": args.device,
            "stochasticGeneration": False,
            "chunkedEncode": False,
            "chunkedDecode": False,
            "modelSampleRateHz": 44_100,
            "sourceSampleRateHz": 48_000,
            "deliverySampleRateHz": 48_000,
            "downsamplingRatio": int(autoencoder.downsampling_ratio),
            "sourceFrameCount": int(source_tensor.shape[-1]),
            "nativeUnpaddedFrameCount": expected_native_frames,
            "nativePaddedFrameCount": int(preprocessed.shape[-1]),
            "nativePaddingFrameCount": int(preprocessed.shape[-1] - expected_native_frames),
            "latentShape": list(latents.shape),
            "modelInputFloat32TensorSha256": float32_tensor_sha(preprocessed),
            "latentFloat32TensorSha256": float32_tensor_sha(latents),
            "reconstructionFloat32TensorSha256": float32_tensor_sha(reconstructed_cropped),
            "resampler": {
                "implementation": "torchaudio.functional.resample_default_v2.7.1",
                "sourceToModel": "official_preprocess_audio_for_encoder",
                "modelToDelivery": "torchaudio.functional.resample",
            },
            "loadSeconds": load_seconds,
            "codecSeconds": codec_seconds,
        },
        "artifacts": artifacts,
        "machineObservations": machine,
        "magicScopeDisposition": {
            "status": "blocked_missing_human_positive_magic_reference",
            "audioGenerated": False,
            "forbiddenInference": "the_ui_anchor_round_trip_cannot_establish_magic_phase_preservation",
        },
        "limitations": [
            "single_reviewed_anchor_only_not_the_batch82_eight_pair_codec_gate",
            "anchor_scope_is_dry_tactile_item_docked_not_ui_core4_or_select",
            "resampling_and_codec_effects_are_separated_by_a_resample_only_control",
            "human_listening_is_required_for_identity_envelope_material_artifact_and_comfort",
            "no_magic_positive_reference_was_available",
        ],
        "authority": AUTHORITY,
    }
    content_sha = sha256_bytes(canonical_bytes(build_package_content(manifest)))
    manifest["packageId"] = f"sa3_codec_diagnostic_{content_sha[:16]}"
    manifest["packageSha256"] = content_sha
    manifest_path = output / "diagnostic-manifest.json"
    write_json_once(manifest_path, manifest)
    succeeded = {
        "contract": "timbre_sa3_single_anchor_codec_attempt_succeeded_v1",
        "diagnosticId": manifest["diagnosticId"],
        "attemptOrdinal": 1,
        "diagnosticManifestRawSha256": sha256_file(manifest_path),
        "packageId": manifest["packageId"],
        "packageSha256": manifest["packageSha256"],
        "authority": AUTHORITY,
    }
    write_json_once(output / "attempt.succeeded.json", succeeded)
    print(json.dumps(succeeded, ensure_ascii=False), flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
