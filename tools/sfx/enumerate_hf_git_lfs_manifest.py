from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys


MAX_GIT_BLOB_BYTES = 2 * 1024 * 1024
LFS_POINTER = re.compile(
    rb"version https://git-lfs\.github\.com/spec/v1\n"
    rb"oid sha256:([0-9a-f]{64})\n"
    rb"size ([1-9][0-9]*)\n?\Z"
)
ALLOWED_REPOSITORIES = {
    "stabilityai/stable-audio-3-medium-base",
    "stabilityai/stable-audio-3-small-sfx-base",
}


def git(git_dir: Path, *arguments: str) -> bytes:
    environment = os.environ.copy()
    environment["GIT_LFS_SKIP_SMUDGE"] = "1"
    environment["GIT_TERMINAL_PROMPT"] = "0"
    result = subprocess.run(
        ["git", f"--git-dir={git_dir}", *arguments],
        check=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        env=environment,
    )
    return result.stdout


def git_blob_sha1(raw: bytes) -> str:
    header = f"blob {len(raw)}\0".encode("ascii")
    return hashlib.sha1(header + raw).hexdigest()


def file_bytes_under(path: Path) -> int:
    if not path.exists():
        return 0
    return sum(item.stat().st_size for item in path.rglob("*") if item.is_file())


def lfs_object_count(git_dir: Path) -> int:
    lfs_objects = git_dir / "lfs" / "objects"
    if not lfs_objects.exists():
        return 0
    return sum(1 for item in lfs_objects.rglob("*") if item.is_file())


def enumerate_manifest(
    git_dir: Path,
    repository_id: str,
    remote_url: str,
    enumerated_at_utc: str,
) -> dict:
    if repository_id not in ALLOWED_REPOSITORIES:
        raise ValueError(f"repository not allowed: {repository_id}")
    if not git_dir.is_dir():
        raise ValueError(f"bare Git directory missing: {git_dir}")
    revision = git(git_dir, "rev-parse", "HEAD").decode("ascii").strip()
    if not re.fullmatch(r"[0-9a-f]{40}", revision):
        raise ValueError("invalid Git revision")
    tree = git(git_dir, "ls-tree", "-rz", "HEAD")
    records = [record for record in tree.split(b"\0") if record]
    files = []
    for order, record in enumerate(records, 1):
        metadata, path_bytes = record.split(b"\t", 1)
        mode, kind, blob_sha1 = metadata.decode("ascii").split(" ")
        if mode != "100644" or kind != "blob":
            raise ValueError(f"unsupported tree entry: {record!r}")
        path = path_bytes.decode("utf-8", errors="strict")
        if path.startswith("/") or "\\" in path or ".." in Path(path).parts:
            raise ValueError(f"unsafe repository path: {path}")
        declared_blob_bytes = int(git(git_dir, "cat-file", "-s", blob_sha1).decode("ascii"))
        if declared_blob_bytes > MAX_GIT_BLOB_BYTES:
            raise ValueError(
                f"refusing to fetch Git blob over metadata cap: {path} {declared_blob_bytes}"
            )
        raw = git(git_dir, "cat-file", "blob", blob_sha1)
        if len(raw) != declared_blob_bytes:
            raise ValueError(f"Git blob byte mismatch: {path}")
        if git_blob_sha1(raw) != blob_sha1:
            raise ValueError(f"Git blob SHA-1 mismatch: {path}")
        raw_sha256 = hashlib.sha256(raw).hexdigest()
        pointer_match = LFS_POINTER.fullmatch(raw)
        if pointer_match:
            oid = pointer_match.group(1).decode("ascii")
            size = int(pointer_match.group(2))
            storage_kind = "git_lfs_pointer_v1"
            content_sha256 = oid
            content_bytes = size
            lfs_pointer = {
                "version": "https://git-lfs.github.com/spec/v1",
                "oid": oid,
                "size": size,
            }
        else:
            storage_kind = "git_blob"
            content_sha256 = raw_sha256
            content_bytes = len(raw)
            lfs_pointer = None
        files.append(
            {
                "order": order,
                "path": path,
                "mode": mode,
                "gitBlobSha1": blob_sha1,
                "gitBlobBytes": len(raw),
                "gitBlobRawSha256": raw_sha256,
                "storageKind": storage_kind,
                "contentSha256": content_sha256,
                "contentBytes": content_bytes,
                "lfsPointer": lfs_pointer,
            }
        )
    lfs_count = sum(item["storageKind"] == "git_lfs_pointer_v1" for item in files)
    inline_count = len(files) - lfs_count
    lfs_bytes = sum(
        item["contentBytes"] for item in files if item["storageKind"] == "git_lfs_pointer_v1"
    )
    inline_bytes = sum(
        item["contentBytes"] for item in files if item["storageKind"] == "git_blob"
    )
    local_lfs_count = lfs_object_count(git_dir)
    if local_lfs_count != 0:
        raise ValueError("LFS object content was downloaded; refusing manifest")
    return {
        "contract": "timbre_model_generated_sfx_gated_repository_manifest_v1",
        "repositoryId": repository_id,
        "remoteUrl": remote_url,
        "revision": revision,
        "refName": "main",
        "enumeratedAtUtc": enumerated_at_utc,
        "metadataAccess": {
            "method": "bare_depth1_partial_clone_then_read_git_lfs_pointers",
            "partialCloneBlobFilter": "blob:none",
            "gitLfsSkipSmudge": True,
            "maxFetchedGitBlobBytes": MAX_GIT_BLOB_BYTES,
            "gitObjectBytesAfter": file_bytes_under(git_dir / "objects"),
            "lfsObjectFileCountAfter": local_lfs_count,
            "credentialsSerialized": False,
            "weightContentDownloaded": False,
        },
        "files": files,
        "totals": {
            "fileCount": len(files),
            "lfsFileCount": lfs_count,
            "gitBlobFileCount": inline_count,
            "repositoryContentBytes": lfs_bytes + inline_bytes,
            "lfsContentBytes": lfs_bytes,
            "inlineContentBytes": inline_bytes,
        },
        "authority": {
            "metadataEnumerationAuthorized": True,
            "weightDownloadAuthorized": False,
            "inferenceAuthorized": False,
            "trainingAuthorized": False,
            "qualificationGranted": False,
            "productionReachable": False,
        },
    }


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--git-dir", required=True, type=Path)
    parser.add_argument("--repository-id", required=True)
    parser.add_argument("--remote-url", required=True)
    parser.add_argument("--enumerated-at-utc", required=True)
    parser.add_argument("--output", required=True, type=Path)
    return parser.parse_args()


def main() -> int:
    arguments = parse_args()
    if not re.fullmatch(
        r"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z",
        arguments.enumerated_at_utc,
    ):
        raise ValueError("enumerated-at-utc must be an exact UTC second")
    manifest = enumerate_manifest(
        arguments.git_dir,
        arguments.repository_id,
        arguments.remote_url,
        arguments.enumerated_at_utc,
    )
    arguments.output.parent.mkdir(parents=True, exist_ok=True)
    with arguments.output.open("x", encoding="utf-8", newline="\n") as handle:
        json.dump(manifest, handle, ensure_ascii=False, indent=2)
        handle.write("\n")
    print(json.dumps({"output": str(arguments.output), "revision": manifest["revision"], **manifest["totals"]}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
