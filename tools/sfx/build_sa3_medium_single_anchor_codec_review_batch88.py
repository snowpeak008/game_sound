"""Build the hash-bound Batch88 source/resample/codec listening package."""

from __future__ import annotations

import argparse
import importlib.util
from pathlib import Path
import shutil
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
DEFAULT_ROOT = ROOT / "outputs/sfx-batch88/sa3-medium-single-anchor-codec-diagnostic-v1"
PAGE = ROOT / "tools/sfx/sa3_medium_single_anchor_codec_review_batch88.html"
SCHEMA = ROOT / "schemas/sfx/model-generated-sfx-single-anchor-codec-review-pack.v1.schema.json"
AUTHORITY = {
    "codecGateAuthorized": False,
    "baseCheckpointDownloadAuthorized": False,
    "trainingAuthorized": False,
    "qualificationGranted": False,
    "productionReachable": False,
    "productionReady": False,
}
AUDITION_ALGORITHM = "signed_pcm24le_arithmetic_shift_right_8_to_pcm16le_v1"


def load_runner():
    path = ROOT / "tools/sfx/run_sa3_medium_single_anchor_codec_diagnostic_batch88.py"
    spec = importlib.util.spec_from_file_location("batch88_codec_runner", path)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot import Batch88 runner")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


RUNNER = load_runner()


def review_content(value: dict[str, Any]) -> dict[str, Any]:
    return {
        key: value[key]
        for key in (
            "contract",
            "diagnosticManifestRawSha256",
            "diagnosticPackageId",
            "diagnosticPackageSha256",
            "scopeId",
            "anchorItemId",
            "playbackProtocol",
            "artifacts",
            "reviewFields",
            "authority",
        )
    }


def validate_diagnostic(root: Path) -> dict[str, Any]:
    path = root / "diagnostic-manifest.json"
    value = RUNNER.strict_json(path)
    if value.get("contract") != "timbre_sa3_single_anchor_codec_diagnostic_v1":
        raise RuntimeError("diagnostic contract rebound")
    if value.get("authority") != AUTHORITY:
        raise RuntimeError("diagnostic authority rebound")
    if value.get("packageSha256") != RUNNER.sha256_bytes(
        RUNNER.canonical_bytes(RUNNER.build_package_content(value))
    ):
        raise RuntimeError("diagnostic package SHA rebound")
    expected_id = f"sa3_codec_diagnostic_{value['packageSha256'][:16]}"
    if value.get("packageId") != expected_id:
        raise RuntimeError("diagnostic package ID rebound")
    for artifact in value["artifacts"].values():
        artifact_path = root / artifact["path"]
        if RUNNER.sha256_file(artifact_path) != artifact["sha256"]:
            raise RuntimeError(f"diagnostic artifact rebound: {artifact_path.name}")
    return value


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--review-root", type=Path, default=DEFAULT_ROOT)
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    root = args.review_root.resolve(strict=True)
    diagnostic_path = root / "diagnostic-manifest.json"
    diagnostic = validate_diagnostic(root)
    audition_rows = [
        (
            "source_original",
            "1 · 已通过人工验收的原声",
            "sourceOriginal",
            "source-original-48000.audition-pcm16.wav",
        ),
        (
            "resample_only_control",
            "2 · 仅 48↔44.1 kHz 重采样对照",
            "resampleOnlyControl",
            "resample-control-48000.audition-pcm16.wav",
        ),
        (
            "codec_reconstruction",
            "3 · SA3 Medium codec 重建声",
            "codecReconstruction",
            "codec-reconstruction-48000.audition-pcm16.wav",
        ),
    ]
    artifacts: list[dict[str, Any]] = []
    for order, (role, label, authority_key, audition_file) in enumerate(audition_rows, 1):
        audition_path = root / audition_file
        if not audition_path.is_file():
            raise RuntimeError(f"missing audition derivative: {audition_file}")
        artifacts.append(
            {
                "order": order,
                "role": role,
                "label": label,
                "authorityWavSha256": diagnostic["artifacts"][authority_key]["sha256"],
                "auditionFile": audition_file,
                "auditionWavSha256": RUNNER.sha256_file(audition_path),
                "derivedBy": AUDITION_ALGORITHM,
            }
        )
    pack: dict[str, Any] = {
        "contract": "timbre_model_generated_sfx_single_anchor_codec_review_pack_v1",
        "diagnosticManifestRawSha256": RUNNER.sha256_file(diagnostic_path),
        "diagnosticPackageId": diagnostic["packageId"],
        "diagnosticPackageSha256": diagnostic["packageSha256"],
        "scopeId": "single_reviewed_ui_anchor_codec_diagnostic",
        "anchorItemId": "dry_tactile--item_docked",
        "playbackProtocol": {
            "protocolId": "manual_single_play_replay_unbounded_v1",
            "minimumCompletedPlayCountPerArtifact": 1,
            "manualReplayAllowed": True,
            "scheduledRepeatRequirement": False,
            "digitalGain": 1,
        },
        "artifacts": artifacts,
        "reviewFields": [
            "resampleOnlyTransparent",
            "sourceIdentityPreserved",
            "temporalEnvelopePreserved",
            "materialPreserved",
            "noNewArtifact",
            "comfort",
            "qualityTier",
            "decisionConfidence",
            "notes",
        ],
        "authority": AUTHORITY,
    }
    package_sha = RUNNER.sha256_bytes(RUNNER.canonical_bytes(review_content(pack)))
    pack["reviewPackageId"] = f"sa3_codec_review_{package_sha[:16]}"
    pack["reviewPackageSha256"] = package_sha
    # The schema is parsed here; the focused tests apply Draft 2020-12 validation.
    RUNNER.strict_json(SCHEMA)
    RUNNER.write_json_once(root / "review-manifest.json", pack)
    for name in ("index.html", "review.html"):
        destination = root / name
        if destination.exists():
            raise RuntimeError(f"refusing to overwrite {destination}")
        shutil.copyfile(PAGE, destination)
    print(
        f"{pack['reviewPackageId']} {pack['reviewPackageSha256']} "
        f"{RUNNER.sha256_file(root / 'review-manifest.json')}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
