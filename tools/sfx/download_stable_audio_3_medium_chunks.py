"""Download the pinned Medium weight as proxy-safe resumable 96 MiB CDN ranges."""

from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
import hashlib
import os
from pathlib import Path
import shutil
import threading
import time

import httpx
from huggingface_hub import HfApi, get_token, hf_hub_url


REPOSITORY = "stabilityai/stable-audio-3-medium"
REVISION = "27b5a21b791b1b033d193a9e1e3ce78493f102f9"
FILENAME = "model.safetensors"
CHUNK_BYTES = 96 * 1024 * 1024
PRINT_LOCK = threading.Lock()


def parse_args() -> argparse.Namespace:
    root = Path(__file__).resolve().parents[2]
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--target",
        type=Path,
        default=root / "offline-cache" / "staging" / "stable-audio-3-medium" / FILENAME,
    )
    parser.add_argument("--workers", type=int, default=8, choices=range(1, 17))
    return parser.parse_args()


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(8 * 1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def authoritative_file() -> tuple[int, str]:
    info = HfApi().model_info(REPOSITORY, revision=REVISION, files_metadata=True)
    if info.sha != REVISION:
        raise RuntimeError("Hugging Face did not retain the pinned Medium revision")
    sibling = next((item for item in info.siblings if item.rfilename == FILENAME), None)
    lfs = getattr(sibling, "lfs", None) if sibling else None
    size = getattr(sibling, "size", None) if sibling else None
    expected_sha256 = getattr(lfs, "sha256", None)
    if expected_sha256 is None and isinstance(lfs, dict):
        expected_sha256 = lfs.get("sha256")
    if not isinstance(size, int) or size < 1 or not isinstance(expected_sha256, str):
        raise RuntimeError("Medium weight lacks authoritative LFS size/SHA-256 metadata")
    return size, expected_sha256


def resolved_cdn_url() -> str:
    token = get_token()
    if not token:
        raise RuntimeError("Hugging Face CLI is not logged in")
    source = hf_hub_url(REPOSITORY, FILENAME, revision=REVISION)
    with httpx.Client(follow_redirects=True, timeout=60) as client:
        response = client.head(source, headers={"Authorization": f"Bearer {token}"})
        response.raise_for_status()
        if response.headers.get("accept-ranges") != "bytes":
            raise RuntimeError("official CDN does not advertise byte-range support")
        return str(response.url)


def seed_from_huggingface_prefix(target: Path, parts_root: Path, total_bytes: int) -> int:
    cache = target.parent / ".cache" / "huggingface" / "download"
    candidates = sorted(cache.glob("*.incomplete"), key=lambda path: path.stat().st_size, reverse=True)
    if not candidates:
        return 0
    prefix = candidates[0]
    available = min(prefix.stat().st_size, total_bytes)
    if available == 0:
        return 0
    copied = 0
    with prefix.open("rb") as source:
        index = 0
        while copied < available:
            expected = min(CHUNK_BYTES, total_bytes - index * CHUNK_BYTES)
            length = min(expected, available - copied)
            part = parts_root / f"chunk-{index:04}.bin"
            if not part.exists() or part.stat().st_size < length:
                with part.open("wb") as output:
                    remaining = length
                    while remaining:
                        block = source.read(min(8 * 1024 * 1024, remaining))
                        if not block:
                            raise RuntimeError("Hugging Face prefix ended before its reported length")
                        output.write(block)
                        remaining -= len(block)
            else:
                source.seek(length, 1)
            copied += length
            index += 1
    print(f"PREFIX_REUSED bytes={copied} source={prefix.name}", flush=True)
    return copied


def download_chunk(url: str, path: Path, start: int, end: int, index: int) -> int:
    expected = end - start + 1
    existing = path.stat().st_size if path.is_file() else 0
    if existing > expected:
        raise RuntimeError(f"chunk {index} is longer than its frozen range")
    for attempt in range(1, 16):
        existing = path.stat().st_size if path.is_file() else 0
        if existing == expected:
            return existing
        request_start = start + existing
        try:
            with httpx.Client(follow_redirects=True, timeout=httpx.Timeout(60, read=180)) as client:
                with client.stream("GET", url, headers={"Range": f"bytes={request_start}-{end}"}) as response:
                    if response.status_code != 206:
                        raise RuntimeError(
                            f"chunk {index} expected HTTP 206, got {response.status_code}"
                        )
                    content_range = response.headers.get("content-range", "")
                    if not content_range.startswith(f"bytes {request_start}-{end}/"):
                        raise RuntimeError(f"chunk {index} received a mismatched Content-Range")
                    with path.open("ab") as output:
                        for block in response.iter_bytes(4 * 1024 * 1024):
                            output.write(block)
            if path.stat().st_size == expected:
                return expected
        except (httpx.HTTPError, OSError, RuntimeError) as error:
            if attempt == 15:
                raise RuntimeError(f"chunk {index} failed after 15 attempts: {error}") from error
            time.sleep(min(2**attempt, 30))
    raise AssertionError("retry loop must return or raise")


def main() -> int:
    args = parse_args()
    target = args.target.resolve()
    target.parent.mkdir(parents=True, exist_ok=True)
    expected_size, expected_sha256 = authoritative_file()
    if target.is_file() and target.stat().st_size == expected_size:
        observed = sha256_file(target)
        if observed == expected_sha256:
            print(f"WEIGHT_ALREADY_VERIFIED bytes={expected_size} sha256={observed}")
            return 0
        raise RuntimeError("existing complete-size Medium weight has the wrong SHA-256")

    url = resolved_cdn_url()
    parts_root = target.parent / ".medium-weight-chunks"
    parts_root.mkdir(exist_ok=True)
    seed_from_huggingface_prefix(target, parts_root, expected_size)
    ranges = []
    for index, start in enumerate(range(0, expected_size, CHUNK_BYTES)):
        ranges.append((index, start, min(expected_size - 1, start + CHUNK_BYTES - 1)))
    print(
        f"CHUNK_DOWNLOAD_START revision={REVISION} bytes={expected_size} "
        f"chunks={len(ranges)} workers={args.workers}",
        flush=True,
    )
    with ThreadPoolExecutor(max_workers=args.workers) as executor:
        futures = {
            executor.submit(
                download_chunk,
                url,
                parts_root / f"chunk-{index:04}.bin",
                start,
                end,
                index,
            ): index
            for index, start, end in ranges
        }
        completed = 0
        for future in as_completed(futures):
            index = futures[future]
            future.result()
            completed += 1
            with PRINT_LOCK:
                print(f"CHUNK_COMPLETE index={index} completed={completed}/{len(ranges)}", flush=True)

    stage = target.with_suffix(".safetensors.assembling")
    with stage.open("wb") as output:
        for index, _, _ in ranges:
            with (parts_root / f"chunk-{index:04}.bin").open("rb") as source:
                shutil.copyfileobj(source, output, length=8 * 1024 * 1024)
    if stage.stat().st_size != expected_size:
        raise RuntimeError("assembled Medium weight has the wrong byte length")
    observed_sha256 = sha256_file(stage)
    if observed_sha256 != expected_sha256:
        raise RuntimeError("assembled Medium weight does not match official LFS SHA-256")
    os.replace(stage, target)
    for part in parts_root.glob("chunk-*.bin"):
        part.unlink()
    parts_root.rmdir()
    cache = target.parent / ".cache" / "huggingface" / "download"
    for incomplete in cache.glob("*.incomplete"):
        incomplete.unlink()
    print(f"WEIGHT_VERIFIED bytes={expected_size} sha256={observed_sha256}", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
