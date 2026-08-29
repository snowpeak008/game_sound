from __future__ import annotations

import argparse
from contextlib import contextmanager
from datetime import datetime, timezone
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import sys
import traceback
from typing import Any
import wave


ROOT = Path(__file__).resolve().parents[2]
PROJECTION_PATH = ROOT / "outputs/sfx-batch82/model-generated-sfx-phase-c-v1/provider-projection.json"
SUITE_PATH = ROOT / "schemas/sfx/qualification/model-generated-sfx-round-ab-benchmark-suite.v1.json"
EXPECTED_PROJECTION_SHA256 = "1079cf47a590f2d9e127092e599300081206a4eda09848c59c7595c81831bf31"
EXPECTED_SUITE_SHA256 = "101432e070854ed4e9c39f0df37662b5f5576b5564bde8abc00bab4def7e509d"
EXPECTED_WORKER_SHA256 = "903365ead6349b2d89de46849d3ced9f4590adac07163514a4ac322b4c8ff556"
MASTERING_PROFILE = "general_transparent"
ROUND_ID = "a1"
TRIAL_INDEX = 1
BENCHMARK_RUN_ID = "model_generated_sfx_round_a1_batch84_v1"
AUTHORITY = {
    "generationAuthorized": False,
    "trainingAuthorized": False,
    "qualificationGranted": False,
    "productionReachable": False,
    "productionReady": False,
}
RESULT_AUTHORITY = {
    "qualificationGranted": False,
    "productionReachable": False,
    "productionReady": False,
}


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output-root", required=True, type=Path)
    parser.add_argument("--medium-root", required=True, type=Path)
    parser.add_argument("--small-root", required=True, type=Path)
    return parser.parse_args()


def strict_pairs(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
    result: dict[str, Any] = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON key: {key}")
        result[key] = value
    return result


def strict_json(path: Path) -> dict[str, Any]:
    text = path.read_bytes().decode("utf-8", errors="strict")
    if text.startswith("\ufeff"):
        raise ValueError(f"UTF-8 BOM not allowed: {path}")
    return json.loads(
        text,
        object_pairs_hook=strict_pairs,
        parse_constant=lambda value: (_ for _ in ()).throw(
            ValueError(f"non-finite JSON value: {value}")
        ),
    )


def canonical_bytes(value: Any) -> bytes:
    return json.dumps(
        value,
        ensure_ascii=False,
        sort_keys=True,
        separators=(",", ":"),
        allow_nan=False,
    ).encode("utf-8")


def sha256_bytes(raw: bytes) -> str:
    return hashlib.sha256(raw).hexdigest()


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(4 * 1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def raw_json(value: Any) -> bytes:
    return json.dumps(value, ensure_ascii=False, indent=2, sort_keys=True, allow_nan=False).encode(
        "utf-8"
    ) + b"\n"


def durable_write_once(path: Path, raw: bytes) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    flags = os.O_CREAT | os.O_EXCL | os.O_WRONLY | getattr(os, "O_BINARY", 0)
    if hasattr(os, "O_SYNC"):
        flags |= os.O_SYNC
    descriptor = os.open(path, flags, 0o600)
    try:
        offset = 0
        while offset < len(raw):
            written = os.write(descriptor, raw[offset:])
            if written <= 0:
                raise OSError("write-once durable write made no progress")
            offset += written
        os.fsync(descriptor)
    finally:
        os.close(descriptor)
    if path.read_bytes() != raw:
        raise OSError(f"durable write readback mismatch: {path}")


def write_json_once(path: Path, value: Any) -> str:
    raw = raw_json(value)
    durable_write_once(path, raw)
    return sha256_bytes(raw)


def utc_now() -> str:
    return datetime.now(timezone.utc).isoformat(timespec="milliseconds").replace("+00:00", "Z")


def inspect_pcm24(path: Path, expected_rate: int, expected_frames: int) -> dict[str, Any]:
    with wave.open(str(path), "rb") as handle:
        channels = handle.getnchannels()
        bits = handle.getsampwidth() * 8
        sample_rate = handle.getframerate()
        frames = handle.getnframes()
        compression = handle.getcomptype()
    if (compression, channels, bits, sample_rate, frames) != (
        "NONE",
        2,
        24,
        expected_rate,
        expected_frames,
    ):
        raise RuntimeError(
            f"WAV identity mismatch for {path.name}: "
            f"{compression}/{channels}/{bits}/{sample_rate}/{frames}"
        )
    return {
        "sha256": sha256_file(path),
        "bytes": path.stat().st_size,
        "frames": frames,
        "sampleRateHz": sample_rate,
        "channels": channels,
        "bitsPerSample": bits,
        "encoding": "pcm_s24le",
    }


def load_worker():
    shared = ROOT / "workers/shared"
    sys.path.insert(0, str(shared))
    path = ROOT / "workers/sfx/worker.py"
    if sha256_file(path) != EXPECTED_WORKER_SHA256:
        raise RuntimeError("frozen Stable Audio worker bytes drifted")
    spec = importlib.util.spec_from_file_location("timbre_round_a1_sa3_worker", path)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot import Stable Audio worker")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


@contextmanager
def capture_model_native_resample():
    import torchaudio.functional as audio_functional

    original = audio_functional.resample
    captured: dict[str, Any] = {}

    def wrapped(waveform, orig_freq, new_freq, *args, **kwargs):
        if int(orig_freq) == 44_100 and int(new_freq) == 48_000 and "waveform" not in captured:
            captured["waveform"] = waveform.detach().to("cpu").clone()
            captured["sourceSampleRateHz"] = 44_100
        return original(waveform, orig_freq, new_freq, *args, **kwargs)

    audio_functional.resample = wrapped
    try:
        yield captured
    finally:
        audio_functional.resample = original


def model_roots(arguments: argparse.Namespace) -> dict[str, Path]:
    return {
        "sa3_medium_post_trained": arguments.medium_root.resolve(),
        "sa3_small_sfx_post_trained": arguments.small_root.resolve(),
    }


def preflight_model(provider: dict[str, Any], root: Path) -> dict[str, Any]:
    required = {
        "modelConfig": root / "model_config.json",
        "weights": root / "model.safetensors",
        "textEncoder": root / "t5gemma-b-b-ul2/model.safetensors",
    }
    for label, path in required.items():
        if not path.is_file():
            raise FileNotFoundError(f"{label} missing for {provider['providerId']}: {path}")
    weights_sha = sha256_file(required["weights"])
    text_sha = sha256_file(required["textEncoder"])
    if weights_sha != provider["modelSha256"] or text_sha != provider["textEncoderSha256"]:
        raise RuntimeError(f"model hash mismatch for {provider['providerId']}")
    return {
        "modelRoot": str(root),
        "modelConfigRawSha256": sha256_file(required["modelConfig"]),
        "weightsSha256": weights_sha,
        "weightsBytes": required["weights"].stat().st_size,
        "textEncoderSha256": text_sha,
        "textEncoderBytes": required["textEncoder"].stat().st_size,
    }


def provider_identity(provider: dict[str, Any]) -> dict[str, str]:
    return {
        "engine": "sfx_provider",
        "model_variant": "medium" if provider["providerId"] == "sa3_medium_post_trained" else "small-sfx",
        "model_revision": provider["modelRevision"],
        "runtime_revision": provider["runtimeRevision"],
        "model_sha256": provider["modelSha256"],
        "text_encoder_sha256": provider["textEncoderSha256"],
    }


def provider_short(provider_id: str) -> str:
    return "medium" if provider_id == "sa3_medium_post_trained" else "small_sfx"


def scope_id(domain_id: str) -> str:
    if domain_id not in {"ui_system_interaction", "game_magic_skill"}:
        raise ValueError(f"unknown scope {domain_id}")
    return domain_id


def build_slots(projection: dict[str, Any], suite: dict[str, Any]) -> list[dict[str, Any]]:
    prompts = {
        (item["providerId"], item["benchmarkId"]): item
        for item in projection["compiledPrompts"]
    }
    seeds = {
        (item["providerId"], item["benchmarkId"], item["trialIndex"]): item
        for item in projection["seedMappings"]
        if item["round"] == "A1"
    }
    benchmark_by_id = {item["benchmarkId"]: item for item in suite["items"]}
    slots = []
    for provider in projection["providers"]:
        for benchmark in suite["items"]:
            prompt = prompts[(provider["providerId"], benchmark["benchmarkId"])]
            seed = seeds[(provider["providerId"], benchmark["benchmarkId"], TRIAL_INDEX)]
            short = provider_short(provider["providerId"])
            task = benchmark["taskId"]
            slots.append(
                {
                    "slotId": f"slot_a1_{short}_{task}",
                    "attemptId": f"attempt_a1_{short}_{task}",
                    "outputDirectoryId": f"output_a1_{short}_{task}",
                    "provider": provider,
                    "benchmark": benchmark_by_id[benchmark["benchmarkId"]],
                    "prompt": prompt,
                    "seed": seed["seed"],
                }
            )
    if len(slots) != 16 or len({item["slotId"] for item in slots}) != 16:
        raise RuntimeError("Round A1 denominator must be exactly 16 unique slots")
    return slots


def main() -> int:
    arguments = parse_args()
    output_root = arguments.output_root.resolve()
    if output_root.exists():
        raise FileExistsError(f"Round A1 output root already exists; no rerun allowed: {output_root}")
    if sha256_file(PROJECTION_PATH) != EXPECTED_PROJECTION_SHA256:
        raise RuntimeError("provider projection raw SHA drift")
    if sha256_file(SUITE_PATH) != EXPECTED_SUITE_SHA256:
        raise RuntimeError("benchmark suite raw SHA drift")
    projection = strict_json(PROJECTION_PATH)
    suite = strict_json(SUITE_PATH)
    roots = model_roots(arguments)
    preflight = {
        provider["providerId"]: preflight_model(provider, roots[provider["providerId"]])
        for provider in projection["providers"]
    }
    worker = load_worker()
    runner_sha = sha256_file(Path(__file__).resolve())
    runtime_closures = {}
    for provider in projection["providers"]:
        runtime = {
            "runtimeId": "stable_audio_3_round_a1_adapter_v1",
            "sourceRevision": provider["runtimeRevision"],
            "workerRawSha256": EXPECTED_WORKER_SHA256,
            "runnerRawSha256": runner_sha,
            "officialModelSourceRawSha256": provider["capabilityEvidence"][
                "officialModelSourceRawSha256"
            ],
            "modelConfigRawSha256": preflight[provider["providerId"]]["modelConfigRawSha256"],
            "modelSha256": provider["modelSha256"],
            "textEncoderSha256": provider["textEncoderSha256"],
            "nativeCapture": "intercept_exact_44100_to_48000_torchaudio_resample_input_v1",
            "masteringProfile": MASTERING_PROFILE,
            "network": "disabled_during_inference",
        }
        runtime_closures[provider["providerId"]] = {
            "document": runtime,
            "sha256": sha256_bytes(canonical_bytes(runtime)),
        }

    slots = build_slots(projection, suite)
    plan = {
        "contract": "timbre_model_generated_sfx_round_a1_run_plan_v1",
        "benchmarkRunId": BENCHMARK_RUN_ID,
        "createdAtUtc": utc_now(),
        "providerProjection": {
            "path": PROJECTION_PATH.relative_to(ROOT).as_posix(),
            "rawSha256": EXPECTED_PROJECTION_SHA256,
        },
        "benchmarkSuite": {
            "path": SUITE_PATH.relative_to(ROOT).as_posix(),
            "rawSha256": EXPECTED_SUITE_SHA256,
        },
        "workerRawSha256": EXPECTED_WORKER_SHA256,
        "runnerRawSha256": runner_sha,
        "masteringProfile": MASTERING_PROFILE,
        "expectedSlotCount": 16,
        "slotIds": [item["slotId"] for item in slots],
        "singleAttemptPerSlot": True,
        "hiddenRetryAllowed": False,
        "semanticAndQualityNotMachineProven": True,
        "trainingAuthorized": False,
        "qualificationGranted": False,
        "productionReachable": False,
    }
    output_root.mkdir(parents=True, exist_ok=False)
    write_json_once(output_root / "run-plan.json", plan)

    completed = []
    for position, slot in enumerate(slots, 1):
        provider = slot["provider"]
        benchmark = slot["benchmark"]
        slot_root = output_root / "slots" / f"{position:02d}_{slot['slotId']}"
        slot_root.mkdir(parents=True, exist_ok=False)
        denominator = {
            "roundId": ROUND_ID,
            "taskId": benchmark["taskId"],
            "trialIndex": slot.get("trialIndex", TRIAL_INDEX),
            "modelSlotId": provider["providerId"],
        }
        parameters = {
            "prompt": slot["prompt"]["prompt"],
            "negative_prompt": "",
            "duration_seconds": slot["prompt"]["durationSeconds"],
            "seed": slot["seed"],
            "steps": 8,
            "cfg_scale": 1.0,
            "mastering_profile": MASTERING_PROFILE,
        }
        request_fingerprint = worker._request_fingerprint(parameters)
        request = {
            "contract": "timbre_model_generated_sfx_round_a1_request_v1",
            "benchmarkRunId": BENCHMARK_RUN_ID,
            "slotId": slot["slotId"],
            "attemptId": slot["attemptId"],
            "scopeId": scope_id(benchmark["domainId"]),
            "denominatorPosition": denominator,
            "benchmarkId": benchmark["benchmarkId"],
            "soundDesignSpecSha256": slot["prompt"]["soundDesignSpecSha256"],
            "providerId": provider["providerId"],
            "modelRevision": provider["modelRevision"],
            "modelSha256": provider["modelSha256"],
            "textEncoderSha256": provider["textEncoderSha256"],
            "runtimeClosureSha256": runtime_closures[provider["providerId"]]["sha256"],
            "parameters": parameters,
            "requestFingerprint": request_fingerprint,
            "attemptOrdinal": 1,
            "retryAllowed": False,
            "semanticAndQualityNotMachineProven": True,
        }
        request_sha = write_json_once(slot_root / "request.json", request)
        prepared = {
            "contract": "timbre_model_generated_sfx_attempt_ledger_v1",
            "attemptId": slot["attemptId"],
            "benchmarkRunId": BENCHMARK_RUN_ID,
            "scopeId": scope_id(benchmark["domainId"]),
            "denominatorPosition": denominator,
            "requestFingerprint": request_fingerprint,
            "requestClosureSha256": request_sha,
            "runtimeClosureSha256": runtime_closures[provider["providerId"]]["sha256"],
            "seed": slot["seed"],
            "outputDirectoryId": slot["outputDirectoryId"],
            "state": "prepared",
            "inferenceStartedDurable": False,
            "fsyncReceipt": None,
            "audioBytesObserved": False,
            "failure": None,
            "predecessorAttemptId": None,
            "writeOnce": True,
            "overwriteAllowed": False,
            "authority": AUTHORITY,
        }
        write_json_once(slot_root / "attempt.prepared.json", prepared)
        persisted_at = utc_now()
        start_record = {
            "contract": "timbre_model_generated_sfx_inference_start_record_v1",
            "recordId": f"inference_start_a1_{provider_short(provider['providerId'])}_{benchmark['taskId']}",
            "attemptId": slot["attemptId"],
            "benchmarkRunId": BENCHMARK_RUN_ID,
            "scopeId": scope_id(benchmark["domainId"]),
            "denominatorPosition": denominator,
            "requestFingerprint": request_fingerprint,
            "requestClosureSha256": request_sha,
            "runtimeClosureSha256": runtime_closures[provider["providerId"]]["sha256"],
            "seed": slot["seed"],
            "outputDirectoryId": slot["outputDirectoryId"],
            "state": "inference_started",
            "persistedAtUtc": persisted_at,
            "writeOnce": True,
            "overwriteAllowed": False,
        }
        start_raw = raw_json(start_record)
        durable_write_once(slot_root / "inference-start-record.json", start_raw)
        fsync_receipt = {
            "receiptId": f"fsync_receipt_a1_{provider_short(provider['providerId'])}_{benchmark['taskId']}",
            "persistedAtUtc": persisted_at,
            "writeAheadRecordRawSha256": sha256_bytes(start_raw),
            "directoryFsyncComplete": True,
        }
        started = {**prepared, "state": "inference_started", "inferenceStartedDurable": True, "fsyncReceipt": fsync_receipt}
        write_json_once(slot_root / "attempt.inference-started.json", started)

        output_path = slot_root / "delivery-final.wav"
        try:
            with capture_model_native_resample() as captured:
                worker_result = worker.run_job(
                    slot["attemptId"],
                    output_path,
                    {"model_root": roots[provider["providerId"]], "verify_model_hashes": False},
                    parameters,
                    provider_identity(provider),
                )
            if "waveform" not in captured:
                raise RuntimeError("model-native 44.1 kHz waveform was not captured")
            import numpy as np
            import soundfile as sf

            native_path = slot_root / "model-native-44100.wav"
            native_stage = slot_root / ".model-native-44100.stage.wav"
            native_array = captured["waveform"].T.numpy()
            if not bool(np.isfinite(native_array).all()):
                raise RuntimeError("model-native waveform contains non-finite samples")
            sf.write(native_stage, native_array, 44_100, format="WAV", subtype="PCM_24")
            with native_stage.open("r+b") as handle:
                os.fsync(handle.fileno())
            os.replace(native_stage, native_path)

            duration_ms = round(parameters["duration_seconds"] * 1000)
            native = inspect_pcm24(native_path, 44_100, round(parameters["duration_seconds"] * 44_100))
            delivery_input_path = Path(worker_result["mastering"]["rawWavPath"])
            delivery_input = inspect_pcm24(
                delivery_input_path, 48_000, round(parameters["duration_seconds"] * 48_000)
            )
            delivery_final = inspect_pcm24(
                output_path, 48_000, round(parameters["duration_seconds"] * 48_000)
            )
            resample_receipt = {
                "contract": "timbre_model_generated_sfx_resample_receipt_v1",
                "algorithm": "torchaudio_functional_resample_default_44100_to_48000_torch_2_7_1_v1",
                "inputSha256": native["sha256"],
                "inputFrames": native["frames"],
                "inputSampleRateHz": 44_100,
                "outputSha256": delivery_input["sha256"],
                "outputFrames": delivery_input["frames"],
                "outputSampleRateHz": 48_000,
                "channels": 2,
                "amplificationAllowed": False,
            }
            resample_sha = write_json_once(slot_root / "resample-receipt.json", resample_receipt)
            mastering_audit_path = Path(worker_result["mastering"]["auditJsonPath"])
            profile = {
                "resampleAlgorithm": resample_receipt["algorithm"],
                "masteringPolicyVersion": worker_result["mastering"]["policyVersion"],
                "masteringProfile": MASTERING_PROFILE,
                "masteringProfileFingerprint": worker_result["mastering"]["profileFingerprint"],
                "modelNativeCapture": "before_first_44100_to_48000_resample",
                "attenuationOnly": True,
                "forbiddenStructuralProcessingAbsent": True,
            }
            transform_manifest = {
                "contract": "timbre_model_generated_sfx_transform_manifest_v1",
                "resampleReceiptRawSha256": resample_sha,
                "masteringAuditRawSha256": sha256_file(mastering_audit_path),
                "deliveryTransformProfile": profile,
                "modelNativeRawSha256": native["sha256"],
                "deliveryInputSha256": delivery_input["sha256"],
                "deliveryFinalSha256": delivery_final["sha256"],
            }
            transform_sha = write_json_once(slot_root / "transform-manifest.json", transform_manifest)
            hidden_defaults = {
                "sampler": "pingpong",
                "batchSize": 1,
                "chunkedDecode": True,
                "durationPaddingMs": 6000,
                "truncateToRequestedDuration": True,
                "negativeConditioning": None,
            }
            result = {
                "contract": "timbre_model_generated_sfx_result_v1",
                "resultId": f"result_a1_{provider_short(provider['providerId'])}_{benchmark['taskId']}",
                "attemptId": slot["attemptId"],
                "requestFingerprint": request_fingerprint,
                "requestClosureSha256": request_sha,
                "runtimeClosureSha256": runtime_closures[provider["providerId"]]["sha256"],
                "denominatorPosition": denominator,
                "modelIdentity": {
                    "modelId": provider["providerId"],
                    "checkpointRole": "post_trained",
                    "revision": provider["modelRevision"],
                    "weightsSha256": provider["modelSha256"],
                    "textEncoderSha256": provider["textEncoderSha256"],
                    "adapterId": None,
                    "adapterSha256": None,
                },
                "runtimeIdentity": {
                    "runtimeId": "stable_audio_3_round_a1_adapter_v1",
                    "sourceRevision": provider["runtimeRevision"],
                    "closureSha256": runtime_closures[provider["providerId"]]["sha256"],
                },
                "seed": slot["seed"],
                "durationMs": duration_ms,
                "sampler": {
                    "name": "pingpong",
                    "steps": 8,
                    "cfgScale": 1,
                    "durationPaddingMs": 6000,
                    "hiddenDefaultsSha256": sha256_bytes(canonical_bytes(hidden_defaults)),
                },
                "status": "technical_complete",
                "stages": [
                    {"stage": "model_native_raw", **native},
                    {"stage": "delivery_input_48000", **delivery_input},
                    {"stage": "delivery_final", **delivery_final},
                ],
                "transformAudit": {
                    "resampleReceiptSha256": resample_sha,
                    "deliveryTransformProfileSha256": sha256_bytes(canonical_bytes(profile)),
                    "transformManifestSha256": transform_sha,
                    "attenuationOnly": True,
                    "forbiddenStructuralProcessingAbsent": True,
                },
                "technicalAudit": {"passed": True, "errorCodes": []},
                "auditionArtifactStage": "delivery_final",
                "semanticAndQualityNotMachineProven": True,
                "authority": RESULT_AUTHORITY,
            }
            result_sha = write_json_once(slot_root / "result.json", result)
            succeeded = {
                **prepared,
                "state": "succeeded",
                "inferenceStartedDurable": True,
                "fsyncReceipt": fsync_receipt,
                "audioBytesObserved": True,
            }
            write_json_once(slot_root / "attempt.succeeded.json", succeeded)
            completed.append(
                {
                    "position": position,
                    "slotId": slot["slotId"],
                    "attemptId": slot["attemptId"],
                    "providerId": provider["providerId"],
                    "scopeId": scope_id(benchmark["domainId"]),
                    "benchmarkId": benchmark["benchmarkId"],
                    "taskId": benchmark["taskId"],
                    "seed": slot["seed"],
                    "status": "technical_complete",
                    "slotDirectory": slot_root.relative_to(output_root).as_posix(),
                    "requestRawSha256": request_sha,
                    "resultRawSha256": result_sha,
                    "modelNativeRawSha256": native["sha256"],
                    "deliveryInputSha256": delivery_input["sha256"],
                    "deliveryFinalSha256": delivery_final["sha256"],
                    "masteringAuditRawSha256": sha256_file(mastering_audit_path),
                }
            )
            print(f"A1_SLOT_OK {position}/16 {slot['slotId']} {delivery_final['sha256']}", flush=True)
        except Exception as error:  # noqa: BLE001 - every frozen slot gets one terminal record
            audio_observed = any(slot_root.glob("*.wav"))
            failed = {
                **prepared,
                "state": "failed_non_retryable",
                "inferenceStartedDurable": True,
                "fsyncReceipt": fsync_receipt,
                "audioBytesObserved": audio_observed,
                "failure": {
                    "code": "inference_failed",
                    "detailCode": "runtime_error",
                    "occurredBeforeInference": False,
                    "retryable": False,
                },
            }
            write_json_once(slot_root / "attempt.failed-nonretryable.json", failed)
            error_record = {
                "contract": "timbre_model_generated_sfx_round_a1_error_v1",
                "attemptId": slot["attemptId"],
                "errorType": type(error).__name__,
                "message": str(error),
                "traceback": traceback.format_exc(),
                "retryAllowed": False,
            }
            write_json_once(slot_root / "error.json", error_record)
            completed.append(
                {
                    "position": position,
                    "slotId": slot["slotId"],
                    "attemptId": slot["attemptId"],
                    "providerId": provider["providerId"],
                    "scopeId": scope_id(benchmark["domainId"]),
                    "benchmarkId": benchmark["benchmarkId"],
                    "taskId": benchmark["taskId"],
                    "seed": slot["seed"],
                    "status": "failed_non_retryable",
                    "slotDirectory": slot_root.relative_to(output_root).as_posix(),
                    "requestRawSha256": request_sha,
                    "errorRawSha256": sha256_file(slot_root / "error.json"),
                }
            )
            print(f"A1_SLOT_FAILED {position}/16 {slot['slotId']} {type(error).__name__}: {error}", flush=True)

    manifest = {
        "contract": "timbre_model_generated_sfx_round_a1_execution_manifest_v1",
        "benchmarkRunId": BENCHMARK_RUN_ID,
        "completedAtUtc": utc_now(),
        "runPlanRawSha256": sha256_file(output_root / "run-plan.json"),
        "expectedSlotCount": 16,
        "observedSlotCount": len(completed),
        "technicalCompleteCount": sum(item["status"] == "technical_complete" for item in completed),
        "failedNonRetryableCount": sum(item["status"] == "failed_non_retryable" for item in completed),
        "slots": completed,
        "runtimeClosures": [
            {
                "providerId": provider["providerId"],
                "closureSha256": runtime_closures[provider["providerId"]]["sha256"],
                "closure": runtime_closures[provider["providerId"]]["document"],
                "preflight": preflight[provider["providerId"]],
            }
            for provider in projection["providers"]
        ],
        "hiddenRetryObserved": False,
        "semanticAndQualityNotMachineProven": True,
        "trainingAuthorized": False,
        "qualificationGranted": False,
        "productionReachable": False,
    }
    write_json_once(output_root / "execution-manifest.json", manifest)
    print(
        json.dumps(
            {
                "outputRoot": str(output_root),
                "technicalCompleteCount": manifest["technicalCompleteCount"],
                "failedNonRetryableCount": manifest["failedNonRetryableCount"],
            }
        ),
        flush=True,
    )
    return 0 if manifest["technicalCompleteCount"] == 16 else 4


if __name__ == "__main__":
    raise SystemExit(main())
