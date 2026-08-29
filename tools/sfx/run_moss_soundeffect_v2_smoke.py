#!/usr/bin/env python3
"""Run the bounded offline MOSS-SoundEffect v2 8 GiB feasibility smoke.

This is an intake probe, not a production provider and not a quality approval.
It deliberately generates three frozen cases only.  The official pipeline is
loaded on CPU first and its text encoder, DiT and VAE are moved to CUDA in
stages by the upstream VRAM-management path.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import sys
import time
from typing import Any


MODEL_REPOSITORY = "OpenMOSS-Team/MOSS-SoundEffect-v2.0"
MODEL_REVISION = "e35df4d82fbe87fcd5d14e5d100e349c0c3c076d"
SOURCE_REVISION = "58b20a0d5fcc6766658d50967a90a9d890009a46"
EXPECTED_ARTIFACTS = {
    "transformer/diffusion_pytorch_model.safetensors": (
        5_664_274_560,
        "bda86e4d6730ff47cea47851d219880191e9d21d4d264b21a6ffe7cb2db9dfb0",
    ),
    "text_encoder/model-00001-of-00002.safetensors": (
        3_441_185_608,
        "169ad53ec313c3a34b06c0809216e4fc072cce444a5d4ff2b59690d064130ed5",
    ),
    "text_encoder/model-00002-of-00002.safetensors": (
        622_329_984,
        "912becff8d60672aa8628ef08c05898d9adf17c2ad4ae3caf99b065622fdeff9",
    ),
    "vae/vae_128d_48k.pth": (
        1_486_465_965,
        "07e6139ff33bd21ba8a7a7f40ed24aab13ac0d100cd686f8a9f3e03dc5251cb1",
    ),
}

SMOKE_CASES = (
    {
        "caseId": "ui-confirmation-1500ms",
        "prompt": (
            "A clean, short user-interface confirmation sound: one soft glassy click "
            "with a warm rounded chime tail, close and dry, no music, no voice."
        ),
        "durationSeconds": 1.5,
        "seed": 2_026_081_501,
    },
    {
        "caseId": "wood-crate-impact-3000ms",
        "prompt": (
            "A medium wooden crate dropped once onto a hard warehouse floor, a clear "
            "wood impact followed by a brief hollow body resonance and small debris, "
            "close recording, no music, no voice."
        ),
        "durationSeconds": 3.0,
        "seed": 2_026_081_502,
    },
    {
        "caseId": "forest-ambience-10000ms",
        "prompt": (
            "A natural quiet forest ambience with gentle leaves in a light breeze and "
            "sparse distant birds, stable background texture, no footsteps, no speech, "
            "no music."
        ),
        "durationSeconds": 10.0,
        "seed": 2_026_081_503,
    },
)


def configure_offline_environment() -> None:
    os.environ["HF_HUB_OFFLINE"] = "1"
    os.environ["TRANSFORMERS_OFFLINE"] = "1"
    os.environ["DIFFUSERS_OFFLINE"] = "1"
    os.environ["HF_HUB_DISABLE_TELEMETRY"] = "1"
    os.environ["DO_NOT_TRACK"] = "1"
    os.environ["TORCHDYNAMO_DISABLE"] = "1"
    os.environ.setdefault("CUBLAS_WORKSPACE_CONFIG", ":4096:8")


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        while chunk := handle.read(8 * 1024 * 1024):
            digest.update(chunk)
    return digest.hexdigest()


def cast_floating_module_preserving_complex(module: Any, dtype: Any) -> Any:
    """Cast floating module state without destroying complex RoPE buffers."""

    return module._apply(
        lambda tensor: tensor.to(dtype=dtype) if tensor.is_floating_point() else tensor
    )


def verify_model_artifacts(model_root: Path) -> list[dict[str, Any]]:
    verified: list[dict[str, Any]] = []
    for relative_path, (expected_bytes, expected_sha256) in EXPECTED_ARTIFACTS.items():
        artifact = model_root / relative_path
        if not artifact.is_file():
            raise RuntimeError(f"missing frozen MOSS artifact: {relative_path}")
        actual_bytes = artifact.stat().st_size
        if actual_bytes != expected_bytes:
            raise RuntimeError(
                f"MOSS artifact byte mismatch for {relative_path}: "
                f"expected {expected_bytes}, got {actual_bytes}"
            )
        actual_sha256 = sha256_file(artifact)
        if actual_sha256 != expected_sha256:
            raise RuntimeError(f"MOSS artifact SHA-256 mismatch for {relative_path}")
        verified.append(
            {
                "relativePath": relative_path,
                "bytes": actual_bytes,
                "sha256": actual_sha256,
            }
        )
    return verified


def frozen_cases() -> list[dict[str, Any]]:
    return [dict(case) for case in SMOKE_CASES]


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model-root", type=Path, required=True)
    parser.add_argument("--source-root", type=Path, required=True)
    parser.add_argument("--output-root", type=Path, required=True)
    parser.add_argument("--steps", type=int, default=30)
    parser.add_argument("--cfg-scale", type=float, default=4.0)
    parser.add_argument("--sigma-shift", type=float, default=5.0)
    parser.add_argument("--skip-artifact-hashes", action="store_true")
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    if not 1 <= args.steps <= 100:
        raise SystemExit("--steps must be in 1..100")
    model_root = args.model_root.resolve(strict=True)
    source_root = args.source_root.resolve(strict=True)
    package_root = source_root / "moss_soundeffect_v2"
    if not package_root.is_dir():
        raise SystemExit(f"MOSS source package missing: {package_root}")
    output_root = args.output_root.resolve()
    output_root.mkdir(parents=True, exist_ok=True)

    configure_offline_environment()
    sys.path.insert(0, str(source_root))

    verified_artifacts = (
        [] if args.skip_artifact_hashes else verify_model_artifacts(model_root)
    )

    import numpy as np
    import soundfile as sf
    import torch

    from moss_soundeffect_v2 import MossSoundEffectPipeline

    if not torch.cuda.is_available():
        raise RuntimeError("CUDA is unavailable")
    device = torch.device("cuda")
    properties = torch.cuda.get_device_properties(device)
    total_vram = int(properties.total_memory)
    if total_vram > 8_192 * 1024 * 1024:
        # The smoke targets the product's 8 GiB tier. More memory is allowed,
        # but the measured peak must still remain below the same hard ceiling.
        pass

    torch.backends.cudnn.benchmark = False
    torch.backends.cudnn.deterministic = True
    torch.use_deterministic_algorithms(True, warn_only=True)

    load_started = time.perf_counter()
    pipeline = MossSoundEffectPipeline.from_pretrained(
        str(model_root),
        torch_dtype=torch.bfloat16,
        device="cpu",
        local_files_only=True,
    )
    # Upstream currently applies torch_dtype to Qwen but constructs DiT/VAE in
    # fp32.  Cast only the DiT; the VAE remains fp32 and is onloaded separately.
    cast_floating_module_preserving_complex(pipeline.engine.dit, torch.bfloat16)
    pipeline.engine.device = device
    pipeline.engine.torch_dtype = torch.bfloat16
    pipeline.engine.vram_management_enabled = True
    initialize_seconds = time.perf_counter() - load_started

    results: list[dict[str, Any]] = []
    for case in frozen_cases():
        torch.cuda.empty_cache()
        torch.cuda.reset_peak_memory_stats(device)
        started = time.perf_counter()
        full_seconds = int(math.ceil(float(case["durationSeconds"])))
        with torch.inference_mode():
            audio = pipeline(
                prompt=str(case["prompt"]),
                seconds=float(case["durationSeconds"]),
                num_inference_steps=args.steps,
                cfg_scale=args.cfg_scale,
                sigma_shift=args.sigma_shift,
                seed=int(case["seed"]),
                negative_prompt="",
                max_inference_seconds=full_seconds,
            )
        torch.cuda.synchronize(device)
        generation_seconds = time.perf_counter() - started
        peak_allocated = int(torch.cuda.max_memory_allocated(device))
        peak_reserved = int(torch.cuda.max_memory_reserved(device))
        waveform = audio[0].detach().to(torch.float32).cpu().numpy()
        del audio
        if waveform.ndim != 2 or waveform.shape[0] != 1 or waveform.shape[1] == 0:
            raise RuntimeError(
                f"unexpected waveform for {case['caseId']}: {waveform.shape}"
            )
        if not bool(np.isfinite(waveform).all()):
            raise RuntimeError(f"non-finite waveform for {case['caseId']}")
        expected_frames = round(float(case["durationSeconds"]) * 48_000)
        if waveform.shape[1] != expected_frames:
            raise RuntimeError(
                f"frame mismatch for {case['caseId']}: "
                f"expected {expected_frames}, got {waveform.shape[1]}"
            )
        if peak_reserved >= 8_192 * 1024 * 1024:
            raise RuntimeError(
                f"8 GiB VRAM ceiling exceeded for {case['caseId']}: {peak_reserved}"
            )

        output_path = output_root / f"{case['caseId']}.raw.wav"
        sf.write(output_path, waveform.T, 48_000, format="WAV", subtype="PCM_24")
        results.append(
            {
                **case,
                "maxInferenceSeconds": full_seconds,
                "outputFile": output_path.name,
                "outputBytes": output_path.stat().st_size,
                "outputSha256": sha256_file(output_path),
                "sampleRateHz": 48_000,
                "channels": 1,
                "frames": expected_frames,
                "generationSeconds": generation_seconds,
                "gpuPeakAllocatedBytes": peak_allocated,
                "gpuPeakReservedBytes": peak_reserved,
                "passed8GiBCeiling": True,
            }
        )

    report = {
        "schemaVersion": "1.0.0",
        "kind": "sfx_batch7_moss_v2_bounded_smoke",
        "modelRepository": MODEL_REPOSITORY,
        "modelRevision": MODEL_REVISION,
        "sourceRevision": SOURCE_REVISION,
        "artifactHashesVerified": not args.skip_artifact_hashes,
        "verifiedArtifacts": verified_artifacts,
        "gpuName": properties.name,
        "gpuTotalBytes": total_vram,
        "dtype": "bfloat16_dit_and_text_encoder_fp32_vae",
        "cpuOffload": True,
        "fixedThirtySecondLatent": False,
        "initializeSeconds": initialize_seconds,
        "steps": args.steps,
        "cfgScale": args.cfg_scale,
        "sigmaShift": args.sigma_shift,
        "caseCount": len(results),
        "passedCaseCount": sum(item["passed8GiBCeiling"] for item in results),
        "results": results,
        "qualityQualificationGranted": False,
        "userListeningRequired": False,
    }
    report_path = output_root / "smoke-report.json"
    report_path.write_text(
        json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(json.dumps({"report": str(report_path), "caseCount": len(results)}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
