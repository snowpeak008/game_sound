"""Prepare a local Stable Audio 3 Medium diagnostic snapshot after human authorization.

This tool never accepts gated terms and never accepts a token on the command line. It uses only
an existing Hugging Face CLI login or HF_TOKEN environment variable, pins the resolved commit,
and writes the model inside the repository's source-development staging area.
"""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
from typing import Any


REPOSITORY = "stabilityai/stable-audio-3-medium"
TEXT_ENCODER_REPOSITORY = "google/t5gemma-b-b-ul2"
MODEL_FILES = ("model_config.json", "model.safetensors")
TEXT_ENCODER_FILE = "model.safetensors"


def parse_args() -> argparse.Namespace:
    root = Path(__file__).resolve().parents[2]
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--target",
        type=Path,
        default=root / "offline-cache" / "staging" / "stable-audio-3-medium",
    )
    parser.add_argument(
        "--reuse-t5-root",
        type=Path,
        default=root
        / "offline-cache"
        / "staging"
        / "stable-audio-3-small-sfx"
        / "t5gemma-b-b-ul2",
        help="Authorized local T5Gemma snapshot to copy instead of downloading it again.",
    )
    parser.add_argument("--download", action="store_true", help="Download after the access probe succeeds.")
    return parser.parse_args()


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(4 * 1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def directory_bytes(path: Path) -> int:
    return sum(item.stat().st_size for item in path.rglob("*") if item.is_file())


def runtime_revision(root: Path) -> str:
    source = root / "offline-cache" / "staging" / "stable-audio-3-official-source"
    result = subprocess.run(
        ["git", "-C", str(source), "rev-parse", "HEAD"],
        check=False,
        capture_output=True,
        encoding="utf-8",
        timeout=10,
        creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
    )
    revision = result.stdout.strip()
    if result.returncode != 0 or len(revision) != 40:
        raise RuntimeError("cannot freeze the local Stable Audio 3 runtime revision")
    return revision


def write_json(path: Path, value: Any) -> None:
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def main() -> int:
    args = parse_args()
    root = Path(__file__).resolve().parents[2]
    try:
        from huggingface_hub import HfApi, snapshot_download
        from huggingface_hub.errors import HfHubHTTPError
    except ImportError as error:
        print(f"BLOCKED_PYTHON_DEPENDENCY: {error}", file=sys.stderr)
        return 3

    api = HfApi()
    try:
        info = api.model_info(REPOSITORY)
    except HfHubHTTPError as error:
        status = getattr(error.response, "status_code", None)
        print(
            "BLOCKED_GATED_ACCESS: open https://huggingface.co/stabilityai/stable-audio-3-medium, "
            "complete the human license/access step, then run `hf auth login` locally. "
            f"HTTP status={status}",
            file=sys.stderr,
        )
        return 2

    revision = info.sha
    if not isinstance(revision, str) or len(revision) != 40:
        print("BLOCKED_IDENTITY: Hugging Face did not return an immutable commit revision", file=sys.stderr)
        return 4
    print(f"ACCESS_OK repository={REPOSITORY} revision={revision}")
    if not args.download:
        print("CHECK_ONLY: rerun with --download to write the local diagnostic snapshot")
        return 0

    target = args.target.resolve()
    target.mkdir(parents=True, exist_ok=True)
    allow_patterns = ["model_config.json", "README.md", "LICENSE*", ".gitattributes"]
    if not (target / "model.safetensors").is_file():
        allow_patterns.append("model.safetensors")
    snapshot_download(
        repo_id=REPOSITORY,
        revision=revision,
        local_dir=target,
        allow_patterns=allow_patterns,
    )
    for name in MODEL_FILES:
        if not (target / name).is_file():
            raise RuntimeError(f"downloaded snapshot is missing {name}")

    t5_target = target / "t5gemma-b-b-ul2"
    reusable = args.reuse_t5_root.resolve()
    if (reusable / TEXT_ENCODER_FILE).is_file():
        shutil.copytree(reusable, t5_target, dirs_exist_ok=True)
        text_encoder_source = f"local-authorized-copy:{reusable}"
    else:
        snapshot_download(
            repo_id=TEXT_ENCODER_REPOSITORY,
            local_dir=t5_target,
            allow_patterns=["*.json", "*.model", "*.safetensors", "tokenizer*", "README.md", "LICENSE*"],
        )
        text_encoder_source = TEXT_ENCODER_REPOSITORY
    if not (t5_target / TEXT_ENCODER_FILE).is_file():
        raise RuntimeError("T5Gemma snapshot is missing model.safetensors")

    identity = {
        "schema_version": "1.0.0",
        "model_variant": "medium",
        "model_revision": revision,
        "runtime_revision": runtime_revision(root),
        "model_sha256": sha256_file(target / "model.safetensors"),
        "text_encoder_sha256": sha256_file(t5_target / TEXT_ENCODER_FILE),
    }
    write_json(target / "timbre-model-identity.v1.json", identity)
    receipt = {
        "schema_version": "1.0.0",
        "status": "downloaded_diagnostic_only_not_qualified",
        "repository": REPOSITORY,
        "revision": revision,
        "target": str(target),
        "bytes": directory_bytes(target),
        "model_identity": identity,
        "text_encoder_source": text_encoder_source,
        "terms_accepted_by_ai": False,
        "network_required_at_inference": False,
        "qualification_granted": False,
    }
    write_json(target / "stable-audio-3-medium-download-receipt.v1.json", receipt)
    print(
        f"DOWNLOAD_OK target={target} bytes={receipt['bytes']} model_sha256={identity['model_sha256']}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
