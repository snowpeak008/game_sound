"""Closed Wave 01 GitHub-release probe and quarantine downloader.

This is intentionally *not* a general downloader.  The public operations take
only one of six frozen source IDs.  Repository/tag/asset name, all hosts,
quarantine location, output location, timeout, byte limits, redirect policy,
and TLS policy are checked-in constants or derive from the checked-in registry.

It creates a pin proposal only.  It never changes the material registry, never
promotes a source to ``acquired``/``ready``, never extracts to ``vendor/``, and
never executes archive content.
"""

from __future__ import annotations

import argparse
import hashlib
import http.client
import ipaddress
import json
import os
import queue
import re
import secrets
import socket
import ssl
import stat as stat_module
import sys
import threading
import time
import unicodedata
import zipfile
from contextlib import contextmanager
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path
from typing import Any, Callable, Iterator, Mapping, Protocol
from urllib.parse import quote, urlsplit

if os.name == "nt":  # pragma: win32 cover - exercised by the Windows acceptance lane
    import ctypes as _win_ctypes
    from ctypes import wintypes as _win_types

from . import intake as intake_core
from .schema_contract import ContractValidationError, validate_named_schema


WAVE_ID = "pop-arrangement-wave01-cc0-github-release-v1"
WAVE_PURPOSE = "pin_proposal_only"
WAVE_SOURCE_IDS = (
    "virtuosity-drums",
    "swirly-drums",
    "growlybass",
    "swagbass",
    "dsmolken-double-bass",
    "emilyguitar",
)
WAVE_MANIFEST_SCHEMA = "material-acquisition-wave-manifest.v1.schema.json"
PIN_PROPOSAL_SCHEMA = "material-acquisition-pin-proposal.v1.schema.json"
METADATA_HOSTS = frozenset({"api.github.com"})
INITIAL_ASSET_HOSTS = frozenset({"github.com"})
ASSET_REDIRECT_HOSTS = frozenset({"github.com", "release-assets.githubusercontent.com"})
MAX_REDIRECTS = 5
MAX_METADATA_BYTES = 2 * 1024 * 1024
MAX_LICENSE_BYTES = 1024 * 1024
STREAM_CHUNK_BYTES = 128 * 1024
GLOBAL_QUARANTINE_BYTES = 12 * 1024 * 1024 * 1024
CONNECT_OR_READ_TIMEOUT_SECONDS = 30.0
METADATA_DEADLINE_SECONDS = 90.0
ASSET_DEADLINE_SECONDS = 30.0 * 60.0
PARTIAL_POLICY = "retain-unresumable-partials-v1"
_PARTIAL_SUFFIX = ".partial"
_PROPOSAL_DIRECTORY = "wave-01-proposals"
_QUARANTINE_LOCK_FILENAME = ".wave01-budget.lock"
_QUARANTINE_LOCK_PREFIX = b"wave01-budget-lock-v1:"
_QUARANTINE_LOCK_RE = re.compile(rb"^wave01-budget-lock-v1:[a-f0-9]{32}\n$")
_QUARANTINE_LOCK_POLL_SECONDS = 0.05
_QUARANTINE_LOCK_CLEANUP_DEADLINE_SECONDS = 0.5
_QUARANTINE_LOCK_CLEANUP_POLL_SECONDS = 0.01
_QUARANTINE_LOCK_CLEANUP_HARD_MAX_ATTEMPTS = 48
_QUARANTINE_LOCK_CLEANUP_MAX_ATTEMPTS = min(
    _QUARANTINE_LOCK_CLEANUP_HARD_MAX_ATTEMPTS,
    int(_QUARANTINE_LOCK_CLEANUP_DEADLINE_SECONDS / _QUARANTINE_LOCK_CLEANUP_POLL_SECONDS) + 1,
)
_WINDOWS_SHARING_ERRORS = frozenset({32, 33})
_WINDOWS_DELETE_PENDING_HANDOFF_SECONDS = 0.5
_WINDOWS_DELETE_PENDING_POLL_SECONDS = 0.01
_REAL_MONOTONIC = time.monotonic
_REAL_SLEEP = time.sleep
_SHA256_RE = re.compile(r"^[a-f0-9]{64}$")
_COMMIT_RE = re.compile(r"^[a-f0-9]{40}$")
_SOURCE_ID_RE = re.compile(r"^[a-z0-9][a-z0-9._-]{0,95}$")
_QUARANTINE_FINAL_NAME_RE = re.compile(r"^[a-f0-9]{64}\.zip$")
_QUARANTINE_PARTIAL_NAME_RE = re.compile(r"^[a-f0-9]{32}\.partial$")
_SAFE_ASSET_NAME_RE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._ -]{0,155}\.zip$")
_CANONICAL_OWNER_OR_REPOSITORY_RE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,99}$")
_CANONICAL_RELEASE_TAG_RE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,95}$")
_CANONICAL_ASSET_NAME_RE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,155}\.zip$")
_SIGNED_RELEASE_ASSET_PATH_RE = re.compile(
    r"^/github-production-release-asset/[1-9][0-9]*/"
    r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"
)
_SAFE_HTTP_TEXT_RE = re.compile(r"^[^\x00-\x1f\x7f-\x9f]*$")
_PROHIBITED_ASSET_WORDS = ("source", "code", "maps-only", "map-only")
_ACCEPTED_ZIP_CONTENT_TYPES = frozenset(
    {"application/zip", "application/x-zip-compressed", "application/octet-stream"}
)
_FIXED_API_HEADERS = {
    "User-Agent": "Timbre-material-intake-wave01/1.0",
    "Accept": "application/vnd.github+json",
}
_FIXED_ASSET_HEADERS = {"User-Agent": "Timbre-material-intake-wave01/1.0"}
_LICENSE_BASENAMES = frozenset(
    {
        "license",
        "license.txt",
        "license.md",
        "copying",
        "copying.txt",
        "copying.md",
        "cc0.txt",
        "cc0.md",
    }
)
_NON_CLAIMS = (
    "This proposal is not a final license or redistribution approval.",
    "This proposal does not establish sfizz compatibility or runtime admission.",
    "This proposal does not establish audio quality, role fulfillment, or style readiness.",
    "This proposal does not mark the source acquired, compatible, role-ready, or ready.",
    "This proposal does not replace independent human review or listening review.",
)


ACQUISITION_CODES = {
    "SOURCE_NOT_ALLOWLISTED": "MATERIAL_WAVE01_SOURCE_NOT_ALLOWLISTED",
    "MANIFEST_INVALID": "MATERIAL_WAVE01_MANIFEST_INVALID",
    "REGISTRY_CONFLICT": "MATERIAL_WAVE01_REGISTRY_CONFLICT",
    "NETWORK_REJECTED": "MATERIAL_WAVE01_NETWORK_REJECTED",
    "NETWORK_TIMEOUT": "MATERIAL_WAVE01_NETWORK_TIMEOUT",
    "NETWORK_PROTOCOL": "MATERIAL_WAVE01_NETWORK_PROTOCOL",
    "METADATA_INVALID": "MATERIAL_WAVE01_METADATA_INVALID",
    "TAG_MISMATCH": "MATERIAL_WAVE01_TAG_MISMATCH",
    "ASSET_SELECTION": "MATERIAL_WAVE01_ASSET_SELECTION",
    "RESOURCE_LIMIT": "MATERIAL_WAVE01_RESOURCE_LIMIT",
    "DOWNLOAD_MISMATCH": "MATERIAL_WAVE01_DOWNLOAD_MISMATCH",
    "QUARANTINE_UNSAFE": "MATERIAL_WAVE01_QUARANTINE_UNSAFE",
    "LOCK_CLEANUP": "MATERIAL_WAVE01_LOCK_CLEANUP_FAILED",
    "ARCHIVE_UNSAFE": "MATERIAL_WAVE01_ARCHIVE_UNSAFE",
    "LICENSE_UNRESOLVED": "MATERIAL_WAVE01_LICENSE_UNRESOLVED",
    "PROMOTION_CONFLICT": "MATERIAL_WAVE01_PROMOTION_CONFLICT",
    "PROPOSAL_INVALID": "MATERIAL_WAVE01_PROPOSAL_INVALID",
}


class MaterialAcquisitionError(RuntimeError):
    """A stable, non-sensitive Wave 01 failure."""

    def __init__(self, code: str, field: str, guidance: str) -> None:
        self.code = code
        self.field = field
        self.guidance = guidance
        super().__init__(f"{code}:{field}")

    def reason(self) -> dict[str, str]:
        return {"code": self.code, "field": self.field}


if os.name == "nt":  # pragma: win32 cover - definitions are validated on Windows
    class _WinByHandleFileInformation(_win_ctypes.Structure):
        _fields_ = [
            ("dwFileAttributes", _win_types.DWORD),
            ("ftCreationTime", _win_types.FILETIME),
            ("ftLastAccessTime", _win_types.FILETIME),
            ("ftLastWriteTime", _win_types.FILETIME),
            ("dwVolumeSerialNumber", _win_types.DWORD),
            ("nFileSizeHigh", _win_types.DWORD),
            ("nFileSizeLow", _win_types.DWORD),
            ("nNumberOfLinks", _win_types.DWORD),
            ("nFileIndexHigh", _win_types.DWORD),
            ("nFileIndexLow", _win_types.DWORD),
        ]


    class _WinFileDispositionInformation(_win_ctypes.Structure):
        _fields_ = [("DeleteFile", _win_types.BOOL)]


    _WIN_KERNEL32 = _win_ctypes.WinDLL("kernel32", use_last_error=True)
    _WIN_CREATE_FILE = _WIN_KERNEL32.CreateFileW
    _WIN_CREATE_FILE.argtypes = [
        _win_types.LPCWSTR,
        _win_types.DWORD,
        _win_types.DWORD,
        _win_types.LPVOID,
        _win_types.DWORD,
        _win_types.DWORD,
        _win_types.HANDLE,
    ]
    _WIN_CREATE_FILE.restype = _win_types.HANDLE
    _WIN_GET_FILE_INFORMATION = _WIN_KERNEL32.GetFileInformationByHandle
    _WIN_GET_FILE_INFORMATION.argtypes = [
        _win_types.HANDLE,
        _win_ctypes.POINTER(_WinByHandleFileInformation),
    ]
    _WIN_GET_FILE_INFORMATION.restype = _win_types.BOOL
    _WIN_SET_FILE_POINTER = _WIN_KERNEL32.SetFilePointerEx
    _WIN_SET_FILE_POINTER.argtypes = [
        _win_types.HANDLE,
        _win_ctypes.c_longlong,
        _win_ctypes.POINTER(_win_ctypes.c_longlong),
        _win_types.DWORD,
    ]
    _WIN_SET_FILE_POINTER.restype = _win_types.BOOL
    _WIN_READ_FILE = _WIN_KERNEL32.ReadFile
    _WIN_READ_FILE.argtypes = [
        _win_types.HANDLE,
        _win_types.LPVOID,
        _win_types.DWORD,
        _win_ctypes.POINTER(_win_types.DWORD),
        _win_types.LPVOID,
    ]
    _WIN_READ_FILE.restype = _win_types.BOOL
    _WIN_WRITE_FILE = _WIN_KERNEL32.WriteFile
    _WIN_WRITE_FILE.argtypes = [
        _win_types.HANDLE,
        _win_types.LPCVOID,
        _win_types.DWORD,
        _win_ctypes.POINTER(_win_types.DWORD),
        _win_types.LPVOID,
    ]
    _WIN_WRITE_FILE.restype = _win_types.BOOL
    _WIN_FLUSH_FILE = _WIN_KERNEL32.FlushFileBuffers
    _WIN_FLUSH_FILE.argtypes = [_win_types.HANDLE]
    _WIN_FLUSH_FILE.restype = _win_types.BOOL
    _WIN_SET_FILE_INFORMATION = _WIN_KERNEL32.SetFileInformationByHandle
    _WIN_SET_FILE_INFORMATION.argtypes = [
        _win_types.HANDLE,
        _win_types.DWORD,
        _win_types.LPVOID,
        _win_types.DWORD,
    ]
    _WIN_SET_FILE_INFORMATION.restype = _win_types.BOOL
    _WIN_CLOSE_HANDLE = _WIN_KERNEL32.CloseHandle
    _WIN_CLOSE_HANDLE.argtypes = [_win_types.HANDLE]
    _WIN_CLOSE_HANDLE.restype = _win_types.BOOL

    _WIN_INVALID_HANDLE_VALUE = _win_ctypes.c_void_p(-1).value
    _WIN_GENERIC_READ = 0x80000000
    _WIN_GENERIC_WRITE = 0x40000000
    _WIN_DELETE = 0x00010000
    _WIN_FILE_SHARE_READ = 0x00000001
    _WIN_FILE_SHARE_WRITE = 0x00000002
    _WIN_FILE_SHARE_DELETE = 0x00000004
    _WIN_CREATE_NEW = 1
    _WIN_OPEN_EXISTING = 3
    _WIN_FILE_ATTRIBUTE_DIRECTORY = 0x00000010
    _WIN_FILE_ATTRIBUTE_NORMAL = 0x00000080
    _WIN_FILE_ATTRIBUTE_REPARSE_POINT = 0x00000400
    _WIN_FILE_FLAG_OPEN_REPARSE_POINT = 0x00200000
    _WIN_FILE_BEGIN = 0
    _WIN_FILE_DISPOSITION_INFO_CLASS = 4
    _WIN_ERROR_FILE_EXISTS = frozenset({80, 183})


@dataclass(frozen=True)
class _HttpResponse:
    url: str
    status: int
    headers: Mapping[str, str]
    read: Callable[[int], bytes]
    close: Callable[[], None]


class _Transport(Protocol):
    def open(self, url: str, *, deadline_monotonic: float) -> _HttpResponse:
        """Open one controlled HTTPS request without automatic redirects."""


class _SecureGithubTransport:
    """A no-proxy, no-cookie, no-auth HTTPS-only stdlib transport."""

    def __init__(self) -> None:
        self._context = ssl.create_default_context()

    def open(self, url: str, *, deadline_monotonic: float) -> _HttpResponse:
        parsed = _validate_https_url(url, allowed_hosts=METADATA_HOSTS | ASSET_REDIRECT_HOSTS)
        timeout = _socket_timeout(deadline_monotonic)
        connection = http.client.HTTPSConnection(
            parsed.hostname,
            port=443,
            timeout=timeout,
            context=self._context,
        )
        target = parsed.path or "/"
        if parsed.query:
            target = f"{target}?{parsed.query}"
        try:
            # These are immutable protocol headers, not caller input.  GitHub
            # requires a User-Agent for REST API requests.  No credentials,
            # cookies, tokens, proxy headers, or caller-controlled headers are
            # ever accepted or attached.
            headers = _FIXED_API_HEADERS if parsed.hostname == "api.github.com" else _FIXED_ASSET_HEADERS
            connection.request("GET", target, headers=headers)
            response = connection.getresponse()
        except (OSError, http.client.HTTPException) as error:
            connection.close()
            raise _network_error(error, "network.connect") from error
        headers = {name.lower(): value for name, value in response.getheaders()}

        def close() -> None:
            try:
                response.close()
            finally:
                connection.close()

        return _HttpResponse(
            url=url,
            status=int(response.status),
            headers=headers,
            read=response.read,
            close=close,
        )


def load_wave_manifest() -> dict[str, Any]:
    """Load and validate the fixed checked-in Wave 01 manifest."""

    path = _managed_workspace_root() / "workers" / "instrument-render" / "intake" / "material-acquisition-wave-01.v1.json"
    value = _read_checked_in_json(path, "wave_manifest")
    try:
        validate_named_schema(value, WAVE_MANIFEST_SCHEMA)
    except ContractValidationError as error:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["MANIFEST_INVALID"],
            "wave_manifest.schema",
            "Repair the checked-in Wave 01 manifest before probing a source.",
        ) from error
    _validate_wave_manifest_semantics(value)
    return value


def probe_wave01_source(source_id: str) -> dict[str, Any]:
    """Read only official metadata for one frozen source; never downloads an asset."""

    manifest, registry, wave_source, source = _resolve_wave_source(source_id)
    transport = _SecureGithubTransport()
    resolved_commit = _resolve_tag_commit(wave_source, transport, time.monotonic() + METADATA_DEADLINE_SECONDS)
    release = _fetch_release_metadata(wave_source, transport, time.monotonic() + METADATA_DEADLINE_SECONDS)
    _validate_release_tag(release, wave_source)
    candidates = _release_asset_candidates(release, source)
    selected = _select_frozen_asset(release, wave_source, source)
    # The result remains an in-memory observation.  It contains no signed
    # final asset URL and it cannot update the frozen manifest or registry.
    return {
        "wave_id": manifest["wave_id"],
        "source_id": source_id,
        "resolved_commit_sha": resolved_commit,
        "release_id": release["id"],
        "release_tag": release["tag_name"],
        "published_at": release["published_at"],
        "selected_asset_id": selected["id"],
        "selected_asset_name": selected["name"],
        "assets": [
            {
                "asset_id": item["id"],
                "asset_name": item["name"],
                "asset_size": item["size"],
                "asset_content_type": item["content_type"],
                "initial_host": urlsplit(item["browser_download_url"]).hostname,
                "initial_path": urlsplit(item["browser_download_url"]).path,
            }
            for item in candidates
        ],
    }


def acquire_wave01_source(source_id: str) -> dict[str, Any]:
    """Create a review-only pin proposal for one frozen source ID.

    The signature intentionally accepts no URL, path, root, headers,
    credential, proxy, timeout, or arbitrary manifest input.
    """

    return _acquire_wave01_source(
        source_id=source_id,
        transport=_SecureGithubTransport(),
        now_utc=_utc_now,
        monotonic=time.monotonic,
        quarantine_root=None,
        proposal_root=None,
    )


def acquire_wave01_all() -> list[dict[str, Any]]:
    """Run the six fixed sources sequentially; no caller-provided source list exists."""

    return [acquire_wave01_source(source_id) for source_id in WAVE_SOURCE_IDS]


def _acquire_wave01_source(
    *,
    source_id: str,
    transport: _Transport,
    now_utc: Callable[[], str],
    monotonic: Callable[[], float],
    quarantine_root: Path | None,
    proposal_root: Path | None,
    manifest_override: Mapping[str, Any] | None = None,
    registry_override: Mapping[str, Any] | None = None,
) -> dict[str, Any]:
    """Private test seam.  It shares the exact production validation core."""

    manifest, registry, wave_source, source = _resolve_wave_source(
        source_id,
        manifest_override=manifest_override,
        registry_override=registry_override,
    )
    if wave_source["expected_asset_name"] == "PENDING-METADATA-PIN.zip":
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["MANIFEST_INVALID"],
            "wave_manifest.expected_asset_name",
            "Use the metadata-only probe and independently freeze an exact release asset name first.",
        )
    root = quarantine_root if quarantine_root is not None else _managed_quarantine_root()
    proposals = proposal_root if proposal_root is not None else _managed_proposal_root()
    _prepare_private_directory(root, "quarantine_root")
    _prepare_private_directory(proposals, "proposal_root")
    observed_at = now_utc()
    _validate_timestamp(observed_at, "observed_at")
    source_base = _proposal_base(source_id, manifest, registry, source, wave_source, observed_at)
    stage = "metadata"
    release_observation: dict[str, Any] | None = None
    archive_observation: dict[str, Any] | None = None
    inspection_observation: dict[str, Any] | None = None
    try:
        metadata_deadline = monotonic() + METADATA_DEADLINE_SECONDS
        resolved_commit = _resolve_tag_commit(wave_source, transport, metadata_deadline, monotonic=monotonic)
        source_base["frozen_source"]["resolved_commit_sha"] = resolved_commit
        release = _fetch_release_metadata(wave_source, transport, metadata_deadline, monotonic=monotonic)
        _validate_release_tag(release, wave_source)
        stage = "asset_selection"
        asset = _select_frozen_asset(release, wave_source, source)
        stage = "download"
        asset_deadline = monotonic() + ASSET_DEADLINE_SECONDS
        with _quarantine_budget_lock(root, deadline_monotonic=asset_deadline, monotonic=monotonic):
            _assert_asset_budget(asset, source, root)
            response, chain = _open_following_redirects(
                asset["browser_download_url"],
                transport=transport,
                allowed_hosts=ASSET_REDIRECT_HOSTS,
                deadline_monotonic=asset_deadline,
                monotonic=monotonic,
                release_asset_initial_url=asset["browser_download_url"],
            )
            try:
                content_type = _normalized_content_type(response.headers.get("content-type"))
                if content_type not in _ACCEPTED_ZIP_CONTENT_TYPES:
                    raise MaterialAcquisitionError(
                        ACQUISITION_CODES["DOWNLOAD_MISMATCH"],
                        "download.content_type",
                        "The official release asset must declare an accepted ZIP content type.",
                    )
                content_length_verified = _validate_declared_content_length(
                    response.headers.get("content-length"),
                    expected_bytes=asset["size"],
                    maximum_bytes=source["limits"]["max_archive_bytes"],
                )
                archive_sha256, archive_bytes, archive_path, reused = _stream_to_quarantine(
                    response=response,
                    source_id=source_id,
                    source=source,
                    root=root,
                    expected_bytes=asset["size"],
                    deadline_monotonic=asset_deadline,
                    monotonic=monotonic,
                )
            finally:
                response.close()
        release_observation = _build_release_observation(release, asset, chain, response.headers)
        archive_observation = {
            "sha256": archive_sha256,
            "bytes": archive_bytes,
            "quarantine_locator": f"{source_id}/{archive_sha256}.zip",
            "partial_policy": PARTIAL_POLICY,
            "content_type": content_type,
            "content_length_verified": content_length_verified,
        }
        stage = "archive_inspection"
        inspection_observation = _inspect_archive_for_proposal(
            archive_path=archive_path,
            source=source,
            deadline_monotonic=asset_deadline,
            monotonic=monotonic,
        )
        stage = "proposal"
        proposal = dict(source_base)
        proposal.update(
            proposal_id=_proposal_id(source_id, archive_sha256),
            status="requires_independent_review",
            release=release_observation,
            archive=archive_observation,
            inspection=inspection_observation,
        )
        if _prior_proposal_conflicts(proposals, proposal=proposal):
            proposal = _blocked_proposal(
                source_base,
                stage="proposal",
                error=MaterialAcquisitionError(
                    ACQUISITION_CODES["PROMOTION_CONFLICT"],
                    "proposal.identity",
                    "A previous proposal for this frozen source/tag has different archive or registry/legal evidence.",
                ),
                release=release_observation,
                archive=archive_observation,
                inspection=inspection_observation,
            )
        proposal_path, idempotent = _write_pin_proposal(proposals, proposal)
        result = {
            "source_id": source_id,
            "status": proposal["status"],
            "proposal_relative": proposal_path.name,
            "proposal_idempotent": idempotent,
            "archive_reused": reused,
            "archive_sha256": archive_sha256,
            "archive_bytes": archive_bytes,
        }
        if proposal["status"] == "blocked":
            reason = proposal["block_reasons"][0]
            result["block_code"] = reason["code"]
            result["block_field"] = reason["field"]
        return result
    except MaterialAcquisitionError as error:
        proposal = _blocked_proposal(
            source_base,
            stage=stage,
            error=error,
            release=release_observation,
            archive=archive_observation,
            inspection=inspection_observation,
        )
        proposal_path, idempotent = _write_pin_proposal(proposals, proposal)
        return {
            "source_id": source_id,
            "status": "blocked",
            "proposal_relative": proposal_path.name,
            "proposal_idempotent": idempotent,
            "block_code": error.code,
            "block_field": error.field,
        }


def _resolve_wave_source(
    source_id: str,
    *,
    manifest_override: Mapping[str, Any] | None = None,
    registry_override: Mapping[str, Any] | None = None,
) -> tuple[dict[str, Any], dict[str, Any], Mapping[str, Any], Mapping[str, Any]]:
    if not isinstance(source_id, str) or source_id not in WAVE_SOURCE_IDS:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["SOURCE_NOT_ALLOWLISTED"],
            "source_id",
            "Use exactly one frozen Wave 01 source ID.",
        )
    manifest = dict(manifest_override) if manifest_override is not None else load_wave_manifest()
    if manifest_override is not None:
        try:
            validate_named_schema(manifest, WAVE_MANIFEST_SCHEMA)
        except ContractValidationError as error:
            raise MaterialAcquisitionError(
                ACQUISITION_CODES["MANIFEST_INVALID"],
                "wave_manifest.schema",
                "The private fixture Wave 01 manifest must satisfy the checked-in schema.",
            ) from error
        _validate_wave_manifest_semantics(manifest)
    registry = dict(registry_override) if registry_override is not None else intake_core.load_registry()
    try:
        intake_core.validate_registry(registry)
    except intake_core.MaterialIntakeError as error:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["REGISTRY_CONFLICT"],
            "registry.schema",
            "Repair the checked-in material registry before Wave 01 acquisition.",
        ) from error
    wave_by_id = {item["source_id"]: item for item in manifest["sources"]}
    source_by_id = {item["source_id"]: item for item in registry["sources"]}
    wave_source = wave_by_id[source_id]
    source = source_by_id.get(source_id)
    if source is None:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["REGISTRY_CONFLICT"],
            "registry.sources",
            "The frozen Wave 01 source is missing from the checked-in registry.",
        )
    _assert_registry_matches_wave(source, wave_source)
    return manifest, registry, wave_source, source


def _validate_wave_manifest_semantics(manifest: Mapping[str, Any]) -> None:
    if not isinstance(manifest, Mapping) or set(manifest) != {"schema_version", "wave_id", "purpose", "sources"}:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["MANIFEST_INVALID"],
            "wave_manifest.keys",
            "Use the exact Wave 01 manifest object shape.",
        )
    sources = manifest["sources"]
    if not isinstance(sources, list) or tuple(item.get("source_id") for item in sources if isinstance(item, Mapping)) != WAVE_SOURCE_IDS:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["MANIFEST_INVALID"],
            "wave_manifest.sources",
            "Keep exactly the six frozen source IDs in their checked-in order.",
        )
    if len({item["source_id"] for item in sources}) != len(WAVE_SOURCE_IDS):
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["MANIFEST_INVALID"],
            "wave_manifest.sources",
            "Wave 01 source IDs must be unique.",
        )
    for item in sources:
        _canonical_initial_asset_url(
            item,
            error_code=ACQUISITION_CODES["MANIFEST_INVALID"],
            field="wave_manifest.canonical_initial_url",
        )


def _canonical_initial_asset_url(
    frozen_source: Mapping[str, Any],
    *,
    error_code: str,
    field: str,
) -> str:
    """Return the one literal initial URL admitted by the frozen source.

    The component grammar is deliberately narrower than generic URL syntax:
    every character is emitted verbatim from checked-in ASCII text, so there
    is no percent-encoding, Unicode-normalization, case-folding, dot-segment,
    port, userinfo, query, or fragment equivalence class to interpret.
    """

    components = {
        "owner": (frozen_source.get("owner"), _CANONICAL_OWNER_OR_REPOSITORY_RE),
        "repository": (frozen_source.get("repository"), _CANONICAL_OWNER_OR_REPOSITORY_RE),
        "release_tag": (frozen_source.get("release_tag"), _CANONICAL_RELEASE_TAG_RE),
        "expected_asset_name": (frozen_source.get("expected_asset_name"), _CANONICAL_ASSET_NAME_RE),
    }
    for name, (value, pattern) in components.items():
        if (
            not isinstance(value, str)
            or not value.isascii()
            or unicodedata.normalize("NFC", value) != value
            or pattern.fullmatch(value) is None
        ):
            raise MaterialAcquisitionError(
                error_code,
                f"{field}.{name}",
                "Canonical initial URL components must use the exact frozen ASCII literal grammar.",
            )
    return (
        f"https://github.com/{components['owner'][0]}/{components['repository'][0]}/releases/download/"
        f"{components['release_tag'][0]}/{components['expected_asset_name'][0]}"
    )


def _assert_registry_matches_wave(source: Mapping[str, Any], wave_source: Mapping[str, Any]) -> None:
    expected_project = f"https://github.com/{wave_source['owner']}/{wave_source['repository']}"
    checks = {
        "source_id": source.get("source_id") == wave_source["source_id"],
        "official_project_url": source.get("official_project_url") == expected_project,
        "release_tag": source.get("release_tag") == wave_source["release_tag"],
        "commit_sha": source.get("commit_sha") == wave_source["commit_short_prefix"],
        "license": source.get("declared_sample_license") == "CC0-1.0" and source.get("redistribution_profile") == "cc0",
        "state": source.get("status") == "candidate_only" and source.get("acquisition_state") == "not_acquired" and source.get("readiness") == "inspection_only",
        "pins": source.get("expected_archive_sha256") is None and source.get("expected_archive_bytes") is None,
        "policy": source.get("acquisition_policy", {}).get("enabled") is False,
    }
    for field, matches in checks.items():
        if not matches:
            raise MaterialAcquisitionError(
                ACQUISITION_CODES["REGISTRY_CONFLICT"],
                f"registry.{field}",
                "The frozen source and checked-in registry must agree without changing candidate-only state.",
            )


def _resolve_tag_commit(
    wave_source: Mapping[str, Any],
    transport: _Transport,
    deadline_monotonic: float,
    *,
    monotonic: Callable[[], float] = time.monotonic,
) -> str:
    owner = wave_source["owner"]
    repository = wave_source["repository"]
    tag = quote(wave_source["release_tag"], safe="")
    payload = _fetch_json(
        f"https://api.github.com/repos/{owner}/{repository}/git/ref/tags/{tag}",
        transport=transport,
        deadline_monotonic=deadline_monotonic,
        monotonic=monotonic,
    )
    object_value = _mapping_field(payload, "object", "tag_ref.object")
    object_type = _text_field(object_value, "type", "tag_ref.object.type", maximum=16)
    object_sha = _text_field(object_value, "sha", "tag_ref.object.sha", maximum=64).lower()
    if object_type not in {"commit", "tag"} or not _COMMIT_RE.fullmatch(object_sha):
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["TAG_MISMATCH"],
            "tag_ref.object",
            "The official tag must resolve to a full Git commit identity.",
        )
    seen: set[str] = set()
    while object_type == "tag":
        if object_sha in seen:
            raise MaterialAcquisitionError(
                ACQUISITION_CODES["TAG_MISMATCH"],
                "tag_ref.object.sha",
                "Annotated tag resolution must not form a cycle.",
            )
        seen.add(object_sha)
        payload = _fetch_json(
            f"https://api.github.com/repos/{owner}/{repository}/git/tags/{object_sha}",
            transport=transport,
            deadline_monotonic=deadline_monotonic,
            monotonic=monotonic,
        )
        object_value = _mapping_field(payload, "object", "git_tag.object")
        object_type = _text_field(object_value, "type", "git_tag.object.type", maximum=16)
        object_sha = _text_field(object_value, "sha", "git_tag.object.sha", maximum=64).lower()
        if object_type not in {"commit", "tag"} or not _COMMIT_RE.fullmatch(object_sha):
            raise MaterialAcquisitionError(
                ACQUISITION_CODES["TAG_MISMATCH"],
                "git_tag.object",
                "Annotated tags must terminate in a full Git commit identity.",
            )
    if not object_sha.startswith(wave_source["commit_short_prefix"]):
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["TAG_MISMATCH"],
            "tag_ref.commit_sha",
            "The resolved release tag does not match the frozen commit prefix.",
        )
    return object_sha


def _fetch_release_metadata(
    wave_source: Mapping[str, Any],
    transport: _Transport,
    deadline_monotonic: float,
    *,
    monotonic: Callable[[], float] = time.monotonic,
) -> Mapping[str, Any]:
    owner = wave_source["owner"]
    repository = wave_source["repository"]
    tag = quote(wave_source["release_tag"], safe="")
    return _fetch_json(
        f"https://api.github.com/repos/{owner}/{repository}/releases/tags/{tag}",
        transport=transport,
        deadline_monotonic=deadline_monotonic,
        monotonic=monotonic,
    )


def _fetch_json(
    url: str,
    *,
    transport: _Transport,
    deadline_monotonic: float,
    monotonic: Callable[[], float],
) -> Mapping[str, Any]:
    response, _ = _open_following_redirects(
        url,
        transport=transport,
        allowed_hosts=METADATA_HOSTS,
        deadline_monotonic=deadline_monotonic,
        monotonic=monotonic,
    )
    try:
        content_type = _normalized_content_type(response.headers.get("content-type"))
        if content_type not in {"application/json", "application/vnd.github+json"}:
            raise MaterialAcquisitionError(
                ACQUISITION_CODES["METADATA_INVALID"],
                "metadata.content_type",
                "The official API must return JSON metadata.",
            )
        body = _read_response_bounded(
            response,
            maximum_bytes=MAX_METADATA_BYTES,
            deadline_monotonic=deadline_monotonic,
            monotonic=monotonic,
        )
    finally:
        response.close()
    try:
        value = json.loads(body.decode("utf-8"), object_pairs_hook=_reject_duplicate_keys)
    except (UnicodeDecodeError, ValueError, json.JSONDecodeError) as error:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["METADATA_INVALID"],
            "metadata.json",
            "The official API response must be bounded strict UTF-8 JSON without duplicate keys.",
        ) from error
    if not isinstance(value, dict):
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["METADATA_INVALID"],
            "metadata.root",
            "The official API response must be a JSON object.",
        )
    return value


def _open_following_redirects(
    url: str,
    *,
    transport: _Transport,
    allowed_hosts: frozenset[str],
    deadline_monotonic: float,
    monotonic: Callable[[], float],
    release_asset_initial_url: str | None = None,
) -> tuple[_HttpResponse, list[dict[str, Any]]]:
    current = url
    chain: list[dict[str, Any]] = []
    for redirects in range(MAX_REDIRECTS + 1):
        _check_deadline(deadline_monotonic, monotonic, "network.deadline")
        if release_asset_initial_url is not None:
            if redirects == 0:
                if current != release_asset_initial_url:
                    raise MaterialAcquisitionError(
                        ACQUISITION_CODES["NETWORK_REJECTED"],
                        "network.release_asset_chain",
                        "The release-asset chain must begin with the exact stable initial URL.",
                    )
            elif redirects == 1:
                _validate_signed_release_asset_url(current)
            else:
                raise MaterialAcquisitionError(
                    ACQUISITION_CODES["NETWORK_REJECTED"],
                    "network.release_asset_chain",
                    "Wave 01 accepts exactly one stable-to-signed release-asset redirect.",
                )
        _validate_https_url(current, allowed_hosts=allowed_hosts)
        response = transport.open(current, deadline_monotonic=deadline_monotonic)
        chain.append(_url_observation(current))
        if 200 <= response.status < 300:
            if release_asset_initial_url is not None and len(chain) != 2:
                response.close()
                raise MaterialAcquisitionError(
                    ACQUISITION_CODES["NETWORK_REJECTED"],
                    "network.release_asset_chain",
                    "Wave 01 accepts exactly the stable initial URL and one signed final URL.",
                )
            return response, chain
        if response.status not in {301, 302, 303, 307, 308}:
            response.close()
            raise MaterialAcquisitionError(
                ACQUISITION_CODES["NETWORK_PROTOCOL"],
                "network.status",
                "The controlled official endpoint returned a non-success status.",
            )
        location = response.headers.get("location")
        response.close()
        if release_asset_initial_url is not None and redirects != 0:
            raise MaterialAcquisitionError(
                ACQUISITION_CODES["NETWORK_REJECTED"],
                "network.release_asset_chain",
                "The signed release-asset URL must be the final response URL.",
            )
        if redirects >= MAX_REDIRECTS or not isinstance(location, str) or not location:
            raise MaterialAcquisitionError(
                ACQUISITION_CODES["NETWORK_REJECTED"],
                "network.redirect",
                "Use at most five absolute HTTPS redirects to an approved official host.",
            )
        # Relative and scheme-relative redirects can smuggle an unreviewed
        # base/path interpretation, so this closed client intentionally rejects
        # them instead of applying urljoin.
        parts = urlsplit(location)
        if not parts.scheme or location.startswith("//"):
            raise MaterialAcquisitionError(
                ACQUISITION_CODES["NETWORK_REJECTED"],
                "network.redirect_location",
                "Redirect locations must be absolute approved HTTPS URLs.",
            )
        _validate_https_url(location, allowed_hosts=allowed_hosts)
        if release_asset_initial_url is not None:
            _validate_signed_release_asset_url(location)
        current = location
    raise MaterialAcquisitionError(
        ACQUISITION_CODES["NETWORK_REJECTED"],
        "network.redirect",
        "The official endpoint exceeded the redirect limit.",
    )


def _validate_release_tag(release: Mapping[str, Any], wave_source: Mapping[str, Any]) -> None:
    tag = _text_field(release, "tag_name", "release.tag_name", maximum=96)
    if tag != wave_source["release_tag"]:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["TAG_MISMATCH"],
            "release.tag_name",
            "The official release tag must exactly match the frozen tag.",
        )
    _positive_integer_field(release, "id", "release.id")
    _timestamp_field(release, "published_at", "release.published_at")
    assets = release.get("assets")
    if not isinstance(assets, list) or len(assets) > 128:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["METADATA_INVALID"],
            "release.assets",
            "The official release must expose a bounded asset array.",
        )


def _release_asset_candidates(release: Mapping[str, Any], source: Mapping[str, Any]) -> list[dict[str, Any]]:
    assets = release["assets"]
    candidates: list[dict[str, Any]] = []
    for index, raw in enumerate(assets):
        if not isinstance(raw, Mapping):
            raise MaterialAcquisitionError(
                ACQUISITION_CODES["METADATA_INVALID"],
                f"release.assets.{index}",
                "Each official release asset must be an object.",
            )
        name = _text_field(raw, "name", f"release.assets.{index}.name", maximum=160)
        content_type = _normalized_content_type(_text_field(raw, "content_type", f"release.assets.{index}.content_type", maximum=128))
        asset = {
            "id": _positive_integer_field(raw, "id", f"release.assets.{index}.id"),
            "name": name,
            "size": _positive_integer_field(raw, "size", f"release.assets.{index}.size"),
            "content_type": content_type,
            "browser_download_url": _text_field(raw, "browser_download_url", f"release.assets.{index}.browser_download_url", maximum=2048),
        }
        if name.lower().endswith(".zip"):
            _validate_release_asset(asset, source)
            candidates.append(asset)
    return candidates


def _select_frozen_asset(release: Mapping[str, Any], wave_source: Mapping[str, Any], source: Mapping[str, Any]) -> dict[str, Any]:
    candidates = _release_asset_candidates(release, source)
    matching = [item for item in candidates if item["name"] == wave_source["expected_asset_name"]]
    if len(matching) != 1:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["ASSET_SELECTION"],
            "release.assets",
            "Exactly one official ZIP asset must match the frozen Wave 01 asset name.",
        )
    if len(candidates) != 1:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["ASSET_SELECTION"],
            "release.assets",
            "The closed Wave 01 release rule requires exactly one accepted ZIP asset.",
        )
    selected = matching[0]
    expected_url = _canonical_initial_asset_url(
        wave_source,
        error_code=ACQUISITION_CODES["MANIFEST_INVALID"],
        field="wave_manifest.canonical_initial_url",
    )
    if selected["browser_download_url"] != expected_url:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["ASSET_SELECTION"],
            "release.assets.browser_download_url",
            "The official release asset URL must be byte-for-byte equal to the one frozen canonical literal.",
        )
    _validate_selected_release_asset_url(selected, source)
    return selected


def _validate_release_asset(asset: Mapping[str, Any], source: Mapping[str, Any]) -> None:
    name = asset["name"]
    if not _SAFE_ASSET_NAME_RE.fullmatch(name) or any(word in name.lower() for word in _PROHIBITED_ASSET_WORDS):
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["ASSET_SELECTION"],
            "release.assets.name",
            "Only a reviewed non-source ZIP release asset may be selected.",
        )
    if asset["content_type"] not in _ACCEPTED_ZIP_CONTENT_TYPES:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["ASSET_SELECTION"],
            "release.assets.content_type",
            "Only an official ZIP release asset is accepted.",
        )
    if asset["size"] > source["limits"]["max_archive_bytes"]:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["RESOURCE_LIMIT"],
            "release.assets.size",
            "The declared archive size exceeds the checked-in source budget.",
        )


def _validate_selected_release_asset_url(asset: Mapping[str, Any], source: Mapping[str, Any]) -> None:
    parsed = _validate_https_url(asset["browser_download_url"], allowed_hosts=INITIAL_ASSET_HOSTS)
    expected_prefix = f"/{source['official_project_url'].rsplit('/', 2)[-2]}/{source['official_project_url'].rsplit('/', 1)[-1]}/releases/download/"
    if not parsed.path.startswith(expected_prefix) or parsed.query or parsed.fragment:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["ASSET_SELECTION"],
            "release.assets.browser_download_url",
            "The asset must use the official GitHub release-download URL without query data.",
        )


def _assert_asset_budget(asset: Mapping[str, Any], source: Mapping[str, Any], root: Path) -> None:
    existing = _quarantine_occupied_bytes(root)
    if asset["size"] > source["limits"]["max_archive_bytes"] or existing + asset["size"] > GLOBAL_QUARANTINE_BYTES:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["RESOURCE_LIMIT"],
            "quarantine.bytes",
            "The checked-in Wave 01 quarantine budget would be exceeded.",
        )


@dataclass(frozen=True)
class _WindowsLockSnapshot:
    identity: tuple[int, int]
    size: int
    attributes: int


class _WindowsQuarantineOwnership:
    """The one CREATE_NEW handle that owns a Windows budget marker."""

    def __init__(self, handle: int, payload: bytes, identity: tuple[int, int]) -> None:
        self._handle = handle
        self.payload = payload
        self.identity = identity
        self._closed = False

    def verify(self, *, deadline: float | None = None) -> None:
        if self._closed:
            raise _lock_cleanup_error("The quarantine ownership handle was already closed.")
        _check_real_cleanup_budget(deadline)
        snapshot = _windows_lock_snapshot(
            self._handle,
            code=ACQUISITION_CODES["LOCK_CLEANUP"],
            field="quarantine.lock_cleanup.identity",
        )
        if snapshot.identity != self.identity or snapshot.size != len(self.payload):
            raise _lock_cleanup_error(
                "The ownership handle identity or marker size changed; the marker was retained."
            )
        _check_real_cleanup_budget(deadline)
        observed = _windows_read_lock_handle(self._handle, len(self.payload) + 1)
        if observed != self.payload:
            raise _lock_cleanup_error(
                "The ownership handle payload changed; the marker was retained."
            )
        _check_real_cleanup_budget(deadline)
        final = _windows_lock_snapshot(
            self._handle,
            code=ACQUISITION_CODES["LOCK_CLEANUP"],
            field="quarantine.lock_cleanup.identity",
        )
        if final.identity != self.identity or final.size != len(self.payload):
            raise _lock_cleanup_error(
                "The ownership handle identity or size changed after verification; the marker was retained."
            )

    def set_delete_disposition(self, *, deadline: float) -> None:
        _check_real_cleanup_budget(deadline)
        _windows_set_delete_disposition(self._handle)

    def close(self) -> None:
        if not self._closed:
            self._closed = True
            _windows_close_lock_handle(self._handle)


def _assert_module_lock_path(path: Path) -> None:
    if path.name != _QUARANTINE_LOCK_FILENAME or path.parent == path:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["QUARANTINE_UNSAFE"],
            "quarantine.lock",
            "The Windows lock wrapper is restricted to the fixed module-owned marker name.",
        )


def _windows_error() -> OSError:
    return _win_ctypes.WinError(_win_ctypes.get_last_error())


def _windows_create_lock_handle(root: Path) -> int:
    path = root / _QUARANTINE_LOCK_FILENAME
    _assert_module_lock_path(path)
    handle = _WIN_CREATE_FILE(
        str(path),
        _WIN_GENERIC_READ | _WIN_GENERIC_WRITE | _WIN_DELETE,
        _WIN_FILE_SHARE_READ,
        None,
        _WIN_CREATE_NEW,
        _WIN_FILE_ATTRIBUTE_NORMAL | _WIN_FILE_FLAG_OPEN_REPARSE_POINT,
        None,
    )
    if handle == _WIN_INVALID_HANDLE_VALUE:
        winerror = _win_ctypes.get_last_error()
        if winerror in _WIN_ERROR_FILE_EXISTS:
            error = FileExistsError(17, "the fixed quarantine marker already exists", str(path))
            error.winerror = winerror
            raise error
        raise _win_ctypes.WinError(winerror)
    return handle


def _windows_open_lock_reader(path: Path) -> int:
    _assert_module_lock_path(path)
    handle = _WIN_CREATE_FILE(
        str(path),
        _WIN_GENERIC_READ,
        _WIN_FILE_SHARE_READ | _WIN_FILE_SHARE_WRITE | _WIN_FILE_SHARE_DELETE,
        None,
        _WIN_OPEN_EXISTING,
        _WIN_FILE_ATTRIBUTE_NORMAL | _WIN_FILE_FLAG_OPEN_REPARSE_POINT,
        None,
    )
    if handle == _WIN_INVALID_HANDLE_VALUE:
        raise _windows_error()
    return handle


def _windows_lock_snapshot(handle: int, *, code: str, field: str) -> _WindowsLockSnapshot:
    value = _WinByHandleFileInformation()
    if not _WIN_GET_FILE_INFORMATION(handle, _win_ctypes.byref(value)):
        raise _windows_error()
    attributes = int(value.dwFileAttributes)
    volume = int(value.dwVolumeSerialNumber)
    file_index = (int(value.nFileIndexHigh) << 32) | int(value.nFileIndexLow)
    if (
        attributes & (_WIN_FILE_ATTRIBUTE_DIRECTORY | _WIN_FILE_ATTRIBUTE_REPARSE_POINT)
        or volume <= 0
        or file_index <= 0
    ):
        raise MaterialAcquisitionError(
            code,
            field,
            "A Windows quarantine marker must be a regular non-reparse file with positive volume/file identity.",
        )
    size = (int(value.nFileSizeHigh) << 32) | int(value.nFileSizeLow)
    return _WindowsLockSnapshot((volume, file_index), size, attributes)


def _windows_seek_lock_start(handle: int) -> None:
    new_position = _win_ctypes.c_longlong()
    if not _WIN_SET_FILE_POINTER(handle, 0, _win_ctypes.byref(new_position), _WIN_FILE_BEGIN):
        raise _windows_error()
    if new_position.value != 0:
        raise OSError("the Windows quarantine marker seek did not return to byte zero")


def _windows_read_lock_handle(handle: int, maximum: int) -> bytes:
    if maximum <= 0 or maximum > len(_QUARANTINE_LOCK_PREFIX) + 32 + 2:
        raise ValueError("Windows quarantine marker reads are fixed and bounded")
    _windows_seek_lock_start(handle)
    buffer = _win_ctypes.create_string_buffer(maximum)
    count = _win_types.DWORD()
    if not _WIN_READ_FILE(handle, buffer, maximum, _win_ctypes.byref(count), None):
        raise _windows_error()
    if count.value > maximum:
        raise OSError("the Windows quarantine marker read exceeded its fixed bound")
    return buffer.raw[: count.value]


def _windows_write_lock_handle(handle: int, payload: bytes) -> None:
    if _QUARANTINE_LOCK_RE.fullmatch(payload) is None:
        raise ValueError("Windows quarantine marker writes require the exact random module payload")
    buffer = _win_ctypes.create_string_buffer(payload)
    count = _win_types.DWORD()
    if not _WIN_WRITE_FILE(handle, buffer, len(payload), _win_ctypes.byref(count), None):
        raise _windows_error()
    if count.value != len(payload):
        raise OSError("short Windows quarantine marker write")
    if not _WIN_FLUSH_FILE(handle):
        raise _windows_error()


def _windows_set_delete_disposition(handle: int) -> None:
    disposition = _WinFileDispositionInformation(True)
    if not _WIN_SET_FILE_INFORMATION(
        handle,
        _WIN_FILE_DISPOSITION_INFO_CLASS,
        _win_ctypes.byref(disposition),
        _win_ctypes.sizeof(disposition),
    ):
        raise _windows_error()


def _windows_close_lock_handle(handle: int) -> None:
    if not _WIN_CLOSE_HANDLE(handle):
        raise _windows_error()


def _create_windows_quarantine_ownership(root: Path, payload: bytes) -> _WindowsQuarantineOwnership:
    handle = _windows_create_lock_handle(root)
    ownership: _WindowsQuarantineOwnership | None = None
    primary: BaseException | None = None
    try:
        before = _windows_lock_snapshot(
            handle,
            code=ACQUISITION_CODES["QUARANTINE_UNSAFE"],
            field="quarantine.lock",
        )
        if before.size != 0:
            raise MaterialAcquisitionError(
                ACQUISITION_CODES["QUARANTINE_UNSAFE"],
                "quarantine.lock",
                "A CREATE_NEW quarantine ownership handle must begin with an empty marker.",
            )
        _windows_write_lock_handle(handle, payload)
        ownership = _WindowsQuarantineOwnership(handle, payload, before.identity)
        ownership.verify()
        return ownership
    except BaseException as error:
        primary = error
        raise
    finally:
        if ownership is None:
            try:
                _windows_close_lock_handle(handle)
            except OSError as close_error:
                if primary is not None:
                    primary.add_note(f"Windows quarantine ownership handle close failed: {close_error!r}")
                else:
                    raise


def _check_real_cleanup_budget(deadline: float | None) -> float:
    if deadline is None:
        return float("inf")
    remaining = deadline - _REAL_MONOTONIC()
    if remaining <= 0:
        raise _lock_cleanup_error(
            "The exact-owned quarantine marker cleanup exceeded its independent 0.5 second real-clock bound."
        )
    return remaining


def _release_windows_quarantine_ownership(ownership: _WindowsQuarantineOwnership) -> None:
    deadline = _REAL_MONOTONIC() + _QUARANTINE_LOCK_CLEANUP_DEADLINE_SECONDS
    attempts = 0
    failure: BaseException | None = None
    try:
        while attempts < _QUARANTINE_LOCK_CLEANUP_MAX_ATTEMPTS:
            _check_real_cleanup_budget(deadline)
            attempts += 1
            try:
                ownership.verify(deadline=deadline)
                ownership.set_delete_disposition(deadline=deadline)
                break
            except MaterialAcquisitionError as error:
                if not _caused_by_windows_sharing_error(error):
                    raise
                sharing_error: BaseException = error
            except OSError as error:
                if not _is_windows_sharing_error(error):
                    raise _lock_cleanup_error(
                        "The exact-owned Windows marker could not be verified and delete-committed safely."
                    ) from error
                sharing_error = error
            remaining = _check_real_cleanup_budget(deadline)
            if attempts >= _QUARANTINE_LOCK_CLEANUP_MAX_ATTEMPTS:
                raise _lock_cleanup_error(
                    "The exact-owned Windows marker reached the fixed cleanup attempt bound."
                ) from sharing_error
            _REAL_SLEEP(min(_QUARANTINE_LOCK_CLEANUP_POLL_SECONDS, remaining))
        else:
            raise _lock_cleanup_error(
                "The exact-owned Windows marker exceeded the fixed cleanup attempt bound."
            )
    except BaseException as error:
        failure = error
    try:
        # This is the only close for the CREATE_NEW ownership handle.  On a
        # successful disposition it commits deletion; on failure it retains the
        # exact object for typed fail-closed recovery.
        ownership.close()
    except OSError as close_error:
        close_failure = _lock_cleanup_error(
            "The Windows quarantine ownership handle could not be closed after cleanup."
        )
        close_failure.__cause__ = close_error
        if failure is None:
            failure = close_failure
        else:
            failure.add_note(f"Additional Windows CloseHandle failure: {close_error!r}")
    if failure is not None:
        raise failure.with_traceback(failure.__traceback__)


@contextmanager
def _quarantine_budget_lock(
    root: Path,
    *,
    deadline_monotonic: float,
    monotonic: Callable[[], float],
) -> Iterator[None]:
    """Serialize the budget check and stream commit across Wave 01 processes.

    A per-process mutex would leave two CLI processes able to observe the same
    free capacity and stream beyond the fixed global budget.  The fixed,
    module-owned lock file is created exclusively under the fixed quarantine
    root.  A stale or malformed lock is retained and fails closed instead of
    being deleted by a later process.
    """

    _prepare_private_directory(root, "quarantine_root")
    lock_path = root / _QUARANTINE_LOCK_FILENAME
    token = secrets.token_hex(16).encode("ascii")
    payload = _QUARANTINE_LOCK_PREFIX + token + b"\n"
    if os.name == "nt":
        ownership: _WindowsQuarantineOwnership | None = None
        delete_pending_deadline: float | None = None
        while ownership is None:
            _check_deadline(deadline_monotonic, monotonic, "quarantine.lock")
            try:
                ownership = _create_windows_quarantine_ownership(root, payload)
            except FileExistsError:
                try:
                    _quarantine_budget_lock_is_complete(lock_path)
                except MaterialAcquisitionError as error:
                    if _caused_by_file_not_found(error) or _caused_by_windows_sharing_error(error):
                        continue
                    if _caused_by_windows_delete_pending_access_denied(error):
                        if delete_pending_deadline is None:
                            delete_pending_deadline = _REAL_MONOTONIC() + _WINDOWS_DELETE_PENDING_HANDOFF_SECONDS
                        remaining_handoff = delete_pending_deadline - _REAL_MONOTONIC()
                        if remaining_handoff > 0:
                            _REAL_SLEEP(min(_WINDOWS_DELETE_PENDING_POLL_SECONDS, remaining_handoff))
                            continue
                    raise
                delete_pending_deadline = None
                remaining = deadline_monotonic - monotonic()
                if remaining <= 0:
                    _check_deadline(deadline_monotonic, monotonic, "quarantine.lock")
                time.sleep(min(_QUARANTINE_LOCK_POLL_SECONDS, remaining))
            except OSError as error:
                if _is_windows_sharing_error(error):
                    remaining = deadline_monotonic - monotonic()
                    if remaining > 0:
                        time.sleep(min(_QUARANTINE_LOCK_POLL_SECONDS, remaining))
                        continue
                if _is_windows_delete_pending_access_denied(error):
                    if delete_pending_deadline is None:
                        delete_pending_deadline = _REAL_MONOTONIC() + _WINDOWS_DELETE_PENDING_HANDOFF_SECONDS
                    remaining_handoff = delete_pending_deadline - _REAL_MONOTONIC()
                    if remaining_handoff > 0:
                        _REAL_SLEEP(min(_WINDOWS_DELETE_PENDING_POLL_SECONDS, remaining_handoff))
                        continue
                raise MaterialAcquisitionError(
                    ACQUISITION_CODES["QUARANTINE_UNSAFE"],
                    "quarantine.lock",
                    "The fixed Windows quarantine marker requires a CREATE_NEW read/write/delete ownership handle.",
                ) from error
        body_error: BaseException | None = None
        try:
            yield
        except BaseException as error:
            body_error = error
            raise
        finally:
            try:
                _release_windows_quarantine_ownership(ownership)
            except MaterialAcquisitionError as cleanup_error:
                if body_error is None:
                    raise
                body_error.add_note(
                    f"Additional typed quarantine cleanup failure: {cleanup_error.code}:{cleanup_error.field}"
                )
        return
    descriptor: int | None = None
    created_identity: tuple[int, int] | None = None
    while descriptor is None:
        _check_deadline(deadline_monotonic, monotonic, "quarantine.lock")
        try:
            descriptor = os.open(
                lock_path,
                os.O_WRONLY | os.O_CREAT | os.O_EXCL | getattr(os, "O_BINARY", 0) | getattr(os, "O_NOFOLLOW", 0),
                0o600,
            )
            try:
                created_identity = _stable_file_identity(
                    os.fstat(descriptor),
                    code=ACQUISITION_CODES["QUARANTINE_UNSAFE"],
                    field="quarantine.lock",
                )
            except MaterialAcquisitionError:
                try:
                    os.close(descriptor)
                finally:
                    descriptor = None
                raise
            except OSError as error:
                try:
                    os.close(descriptor)
                finally:
                    descriptor = None
                raise MaterialAcquisitionError(
                    ACQUISITION_CODES["QUARANTINE_UNSAFE"],
                    "quarantine.lock",
                    "The created budget marker must expose a stable file identity from its creation handle.",
                ) from error
        except FileExistsError:
            try:
                _quarantine_budget_lock_is_complete(lock_path)
            except MaterialAcquisitionError as error:
                if _caused_by_file_not_found(error) or _caused_by_windows_sharing_error(error):
                    # The exact owner can unlink between our O_EXCL collision
                    # and lstat/read.  Retry creation; any replacement that is
                    # still present is validated afresh on the next loop.
                    continue
                raise
            remaining = deadline_monotonic - monotonic()
            if remaining <= 0:
                _check_deadline(deadline_monotonic, monotonic, "quarantine.lock")
            time.sleep(min(_QUARANTINE_LOCK_POLL_SECONDS, remaining))
        except OSError as error:
            if _is_windows_sharing_error(error):
                remaining = deadline_monotonic - monotonic()
                if remaining > 0:
                    time.sleep(min(_QUARANTINE_LOCK_POLL_SECONDS, remaining))
                    continue
            raise MaterialAcquisitionError(
                ACQUISITION_CODES["QUARANTINE_UNSAFE"],
                "quarantine.lock",
                "The global quarantine budget lock must be created exclusively without following links.",
            ) from error
    try:
        try:
            with os.fdopen(descriptor, "wb") as lock_stream:
                descriptor = None
                written = lock_stream.write(payload)
                if written != len(payload):
                    raise OSError("short quarantine lock write")
                lock_stream.flush()
        except OSError as error:
            raise MaterialAcquisitionError(
                ACQUISITION_CODES["QUARANTINE_UNSAFE"],
                "quarantine.lock",
                "The global quarantine budget lock marker could not be written completely.",
            ) from error
        finally:
            if descriptor is not None:
                try:
                    os.close(descriptor)
                except OSError:
                    pass
        if not _quarantine_budget_lock_is_complete(lock_path):
            raise MaterialAcquisitionError(
                ACQUISITION_CODES["QUARANTINE_UNSAFE"],
                "quarantine.lock",
                "The global quarantine budget lock did not reach its complete module-owned marker state.",
            )
        if created_identity is None:
            raise MaterialAcquisitionError(
                ACQUISITION_CODES["QUARANTINE_UNSAFE"],
                "quarantine.lock",
                "The global quarantine budget lock must retain its creation-handle identity.",
            )
        yield
    finally:
        if created_identity is not None:
            _release_owned_quarantine_budget_lock(
                root,
                payload,
                created_identity,
                monotonic=monotonic,
            )


def _validate_declared_content_length(value: str | None, *, expected_bytes: int, maximum_bytes: int) -> bool:
    if value is None:
        return False
    if not isinstance(value, str) or not value.isascii() or not value.isdigit() or len(value) > 16:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["DOWNLOAD_MISMATCH"],
            "download.content_length",
            "A declared Content-Length must be a bounded decimal byte count.",
        )
    actual = int(value)
    if actual != expected_bytes or actual > maximum_bytes:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["DOWNLOAD_MISMATCH"],
            "download.content_length",
            "The download Content-Length must match the official release asset size and budget.",
        )
    return True


def _stream_to_quarantine(
    *,
    response: _HttpResponse,
    source_id: str,
    source: Mapping[str, Any],
    root: Path,
    expected_bytes: int,
    deadline_monotonic: float,
    monotonic: Callable[[], float],
) -> tuple[str, int, Path, bool]:
    source_root = root / source_id
    _prepare_private_directory(source_root, "quarantine.source")
    nonce = secrets.token_hex(16)
    partial = source_root / f"{nonce}{_PARTIAL_SUFFIX}"
    descriptor = _open_new_regular_file(partial, "quarantine.partial")
    digest = hashlib.sha256()
    total = 0
    try:
        with os.fdopen(descriptor, "wb") as output:
            for chunk in _response_chunks(
                response,
                deadline_monotonic=deadline_monotonic,
                monotonic=monotonic,
            ):
                _check_deadline(deadline_monotonic, monotonic, "download.deadline")
                if not isinstance(chunk, bytes) or not chunk or len(chunk) > STREAM_CHUNK_BYTES:
                    raise MaterialAcquisitionError(
                        ACQUISITION_CODES["NETWORK_PROTOCOL"],
                        "download.chunk",
                        "The controlled download stream must yield bounded non-empty byte chunks.",
                    )
                total += len(chunk)
                if total > expected_bytes or total > source["limits"]["max_archive_bytes"]:
                    raise MaterialAcquisitionError(
                        ACQUISITION_CODES["RESOURCE_LIMIT"],
                        "download.bytes",
                        "Stop the archive stream at the checked-in byte budget.",
                    )
                digest.update(chunk)
                output.write(chunk)
        if total != expected_bytes:
            raise MaterialAcquisitionError(
                ACQUISITION_CODES["DOWNLOAD_MISMATCH"],
                "download.bytes",
                "The downloaded byte count must exactly match official release metadata.",
            )
        archive_sha256 = digest.hexdigest()
        final_path = source_root / f"{archive_sha256}.zip"
        reused = _publish_quarantine_archive(partial, final_path, archive_sha256, total)
        return archive_sha256, total, final_path, reused
    except Exception:
        # Intentionally retain a clearly non-final, unresumable .partial file.
        # No future invocation treats it as an archive and no recursive cleanup
        # is attempted against shared filesystem state.
        raise


def _response_chunks(
    response: _HttpResponse,
    *,
    deadline_monotonic: float,
    monotonic: Callable[[], float],
):
    """Move potentially blocking reads behind a bounded daemon-reader queue."""

    messages: queue.Queue[tuple[str, Any]] = queue.Queue(maxsize=1)
    stop = threading.Event()

    def reader() -> None:
        try:
            while not stop.is_set():
                chunk = response.read(STREAM_CHUNK_BYTES)
                if not chunk:
                    _queue_put(messages, ("eof", None), stop, deadline_monotonic, monotonic)
                    return
                if not _queue_put(messages, ("chunk", chunk), stop, deadline_monotonic, monotonic):
                    return
        except Exception as error:  # normalizes platform socket errors below
            _queue_put(messages, ("error", error), stop, deadline_monotonic, monotonic)

    thread = threading.Thread(target=reader, name="timbre-wave01-download-reader", daemon=True)
    thread.start()
    try:
        while True:
            remaining = deadline_monotonic - monotonic()
            if remaining <= 0:
                raise MaterialAcquisitionError(
                    ACQUISITION_CODES["NETWORK_TIMEOUT"],
                    "download.deadline",
                    "The controlled download exceeded its overall deadline before proposal generation.",
                )
            try:
                kind, value = messages.get(timeout=min(remaining, 0.25))
            except queue.Empty:
                continue
            if kind == "chunk":
                yield value
                continue
            if kind == "eof":
                return
            raise _network_error(value, "download.read")
    finally:
        stop.set()


def _queue_put(
    messages: queue.Queue[tuple[str, Any]],
    item: tuple[str, Any],
    stop: threading.Event,
    deadline_monotonic: float,
    monotonic: Callable[[], float],
) -> bool:
    while not stop.is_set():
        remaining = deadline_monotonic - monotonic()
        if remaining <= 0:
            return False
        try:
            messages.put(item, timeout=min(0.05, remaining))
            return True
        except queue.Full:
            continue
    return False


def _publish_quarantine_archive(partial: Path, final_path: Path, archive_sha256: str, archive_bytes: int) -> bool:
    _assert_regular_file(partial, "quarantine.partial")
    if final_path.exists() or final_path.is_symlink():
        _verify_existing_archive(final_path, archive_sha256, archive_bytes)
        # The random partial was exclusively created by this invocation.  Once
        # a byte-identical final archive is verified, retaining this losing
        # concurrent attempt would needlessly consume the global quarantine
        # budget.  This is deliberately a single-file operation, never a
        # recursive cleanup of shared state.
        _retire_own_nonfinal_file(partial, "quarantine.partial")
        return True
    published_by_rename = os.name == "nt"
    try:
        if os.name == "nt":
            # The Windows contract used by Timbre is a same-volume atomic
            # rename: unlike POSIX, os.rename refuses an existing destination
            # here, so a concurrent final archive cannot be overwritten.
            os.rename(partial, final_path)
        else:
            # POSIX rename can overwrite an existing destination.  Publish a
            # second hard link instead, which is an atomic no-overwrite commit
            # on the same private filesystem; then retire the non-final name.
            os.link(partial, final_path)
    except FileExistsError:
        _verify_existing_archive(final_path, archive_sha256, archive_bytes)
        _retire_own_nonfinal_file(partial, "quarantine.partial")
        return True
    except OSError as error:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["QUARANTINE_UNSAFE"],
            "quarantine.publish",
            "The completed archive could not be atomically published without overwrite.",
        ) from error
    _verify_existing_archive(final_path, archive_sha256, archive_bytes)
    # This is a single regular file created by this invocation, not recursive
    # cleanup.  Failure simply retains a harmless non-final hard-link alias.
    if not published_by_rename:
        try:
            _assert_regular_file(partial, "quarantine.partial")
            partial.unlink()
        except (OSError, MaterialAcquisitionError):
            pass
    return False


def _verify_existing_archive(path: Path, expected_sha256: str, expected_bytes: int) -> None:
    _assert_regular_file(path, "quarantine.archive")
    try:
        size = path.stat().st_size
    except OSError as error:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["QUARANTINE_UNSAFE"],
            "quarantine.archive",
            "The quarantine archive must remain a readable regular file.",
        ) from error
    if size != expected_bytes or _sha256_file(path) != expected_sha256:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["PROMOTION_CONFLICT"],
            "quarantine.archive",
            "A pre-existing archive path has different bytes and cannot be overwritten.",
        )


def _inspect_archive_for_proposal(
    *,
    archive_path: Path,
    source: Mapping[str, Any],
    deadline_monotonic: float,
    monotonic: Callable[[], float],
) -> dict[str, Any]:
    abort = intake_core.AbortContext(deadline_monotonic=deadline_monotonic, cancel_event=threading.Event())
    _assert_regular_file(archive_path, "archive.path")
    try:
        with zipfile.ZipFile(archive_path, "r") as archive:
            inspected = intake_core._inspect_zip(archive, source, abort)
            entries = inspected.entries
            roots = {entry.relative_path.split("/")[0] for entry in entries if "/" in entry.relative_path}
            if len(roots) != 1 or any("/" not in entry.relative_path for entry in entries):
                raise MaterialAcquisitionError(
                    ACQUISITION_CODES["ARCHIVE_UNSAFE"],
                    "archive.root_layout",
                    "The release ZIP must have exactly one non-empty top-level root directory.",
                )
            for entry in entries:
                _check_deadline(deadline_monotonic, monotonic, "archive.lfs")
                with archive.open(entry.info, "r") as stream:
                    prefix = stream.read(len(intake_core.LFS_POINTER_PREFIX))
                if prefix.startswith(intake_core.LFS_POINTER_PREFIX):
                    raise MaterialAcquisitionError(
                        ACQUISITION_CODES["ARCHIVE_UNSAFE"],
                        "archive.git_lfs_pointer",
                        "A Git LFS pointer cannot stand in for release source or sample bytes.",
                    )
            license_entry = _select_license_entry(entries)
            license_bytes = _read_zip_entry_bounded(
                archive,
                license_entry.info,
                maximum_bytes=MAX_LICENSE_BYTES,
                deadline_monotonic=deadline_monotonic,
                monotonic=monotonic,
            )
            try:
                license_text = license_bytes.decode("utf-8", errors="strict")
            except UnicodeDecodeError as error:
                raise MaterialAcquisitionError(
                    ACQUISITION_CODES["LICENSE_UNRESOLVED"],
                    "license.utf8",
                    "The candidate license file must be strict UTF-8 within the frozen size limit.",
                ) from error
            normalized_license = " ".join(license_text.casefold().split())
            if not all(term in normalized_license for term in ("creative commons", "cc0", "public domain")):
                raise MaterialAcquisitionError(
                    ACQUISITION_CODES["LICENSE_UNRESOLVED"],
                    "license.cc0_text",
                    "The candidate license text did not provide the required CC0 lexical evidence.",
                )
            sfz_count = sum(1 for item in entries if item.suffix == ".sfz")
            sample_count = sum(1 for item in entries if item.suffix == ".wav")
            if sfz_count < 1 or sample_count < 1:
                raise MaterialAcquisitionError(
                    ACQUISITION_CODES["ARCHIVE_UNSAFE"],
                    "archive.sfz_or_samples",
                    "The candidate ZIP must contain at least one SFZ file and one allowed sample file.",
                )
            return {
                "entry_count": len(entries),
                "compressed_bytes": inspected.compressed_bytes,
                "unpacked_bytes": inspected.unpacked_bytes,
                "root_directory": next(iter(roots)),
                "checks": {
                    "path": "passed",
                    "link_and_special_file": "passed",
                    "lfs_pointer": "passed",
                    "extensions": "passed",
                    "resource_limits": "passed",
                },
                "license": {
                    "archive_path": license_entry.relative_path,
                    "text_sha256": hashlib.sha256(license_bytes).hexdigest(),
                    "utf8_status": "strict_utf8_within_limit",
                    "bytes": len(license_bytes),
                    "cc0_text_evidence": "matched_required_terms_not_a_legal_approval",
                },
                "sfz_file_count": sfz_count,
                "sample_file_count": sample_count,
            }
    except intake_core.MaterialIntakeError as error:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["ARCHIVE_UNSAFE"],
            _safe_intake_field(error.field),
            "The accepted offline ZIP inspector rejected the candidate archive.",
        ) from error
    except zipfile.BadZipFile as error:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["ARCHIVE_UNSAFE"],
            "archive.zip",
            "The downloaded candidate must be a readable non-encrypted ZIP archive.",
        ) from error


def _select_license_entry(entries: tuple[intake_core.SafeZipEntry, ...]) -> intake_core.SafeZipEntry:
    matches = [entry for entry in entries if entry.relative_path.rsplit("/", 1)[-1].casefold() in _LICENSE_BASENAMES]
    if len(matches) != 1:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["LICENSE_UNRESOLVED"],
            "license.archive_path",
            "The candidate archive must contain exactly one recognized license file.",
        )
    return matches[0]


def _read_zip_entry_bounded(
    archive: zipfile.ZipFile,
    info: zipfile.ZipInfo,
    *,
    maximum_bytes: int,
    deadline_monotonic: float,
    monotonic: Callable[[], float],
) -> bytes:
    chunks: list[bytes] = []
    total = 0
    try:
        with archive.open(info, "r") as stream:
            while True:
                _check_deadline(deadline_monotonic, monotonic, "license.read")
                chunk = stream.read(min(STREAM_CHUNK_BYTES, maximum_bytes + 1 - total))
                if not chunk:
                    break
                total += len(chunk)
                if total > maximum_bytes:
                    raise MaterialAcquisitionError(
                        ACQUISITION_CODES["LICENSE_UNRESOLVED"],
                        "license.bytes",
                        "The candidate license file exceeds the frozen inspection limit.",
                    )
                chunks.append(chunk)
    except zipfile.BadZipFile as error:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["ARCHIVE_UNSAFE"],
            "license.crc",
            "The candidate license entry failed ZIP integrity checks.",
        ) from error
    return b"".join(chunks)


def _proposal_base(
    source_id: str,
    manifest: Mapping[str, Any],
    registry: Mapping[str, Any],
    source: Mapping[str, Any],
    wave_source: Mapping[str, Any],
    observed_at: str,
) -> dict[str, Any]:
    return {
        "schema_version": 1,
        "proposal_id": _proposal_id(source_id, None),
        "wave_id": manifest["wave_id"],
        "source_id": source_id,
        "status": "blocked",
        "observed_at": observed_at,
        "registry": {
            "registry_id": registry["registry_id"],
            "entry_sha256": intake_core.sha256_canonical(source),
            "acquisition_state": source["acquisition_state"],
            "readiness": source["readiness"],
            "pins_present": False,
        },
        "frozen_source": {
            "owner": wave_source["owner"],
            "repository": wave_source["repository"],
            "release_tag": wave_source["release_tag"],
            "commit_short_prefix": wave_source["commit_short_prefix"],
            "expected_asset_name": wave_source["expected_asset_name"],
        },
        "non_claims": list(_NON_CLAIMS),
    }


def _blocked_proposal(
    source_base: Mapping[str, Any],
    *,
    stage: str,
    error: MaterialAcquisitionError,
    release: Mapping[str, Any] | None,
    archive: Mapping[str, Any] | None,
    inspection: Mapping[str, Any] | None,
) -> dict[str, Any]:
    proposal = dict(source_base)
    proposal["status"] = "blocked"
    proposal["block_stage"] = stage
    proposal["block_reasons"] = [error.reason()]
    if archive is not None:
        proposal["proposal_id"] = _proposal_id(proposal["source_id"], archive["sha256"])
        proposal["archive"] = dict(archive)
    if release is not None:
        proposal["release"] = dict(release)
    if inspection is not None:
        proposal["inspection"] = dict(inspection)
    return proposal


def _build_release_observation(
    release: Mapping[str, Any],
    asset: Mapping[str, Any],
    chain: list[dict[str, Any]],
    headers: Mapping[str, str],
) -> dict[str, Any]:
    final = chain[-1]
    return {
        "release_id": release["id"],
        "published_at": release["published_at"],
        "asset_id": asset["id"],
        "asset_name": asset["name"],
        "asset_size": asset["size"],
        "asset_content_type": asset["content_type"],
        "initial_url": chain[0],
        "redirect_chain": chain,
        "final_url": final,
        "etag": _safe_optional_header(headers.get("etag"), maximum=512),
        "last_modified": _safe_optional_header(headers.get("last-modified"), maximum=128),
    }


def _url_observation(url: str) -> dict[str, Any]:
    parsed = urlsplit(url)
    # Dynamic release-asset URLs may carry short-lived signed query strings, so
    # raw URLs are never persisted here.  The stable initial URL is losslessly
    # reconstructed from frozen_source and checked against this observation by
    # _validate_pin_proposal_semantics; dynamic URLs retain only safe summaries.
    return {
        "scheme": parsed.scheme,
        # Preserve the literal authority spelling.  The strict release-asset
        # classifier, rather than a lossy lowercase/port normalization, decides
        # whether a URL is the one frozen signed-final class.
        "host": parsed.netloc,
        "path": parsed.path or "/",
        "exact_url_sha256": hashlib.sha256(url.encode("utf-8")).hexdigest(),
        "query_present": bool(parsed.query),
    }


def _write_pin_proposal(root: Path, proposal: Mapping[str, Any]) -> tuple[Path, bool]:
    try:
        validate_named_schema(proposal, PIN_PROPOSAL_SCHEMA)
    except ContractValidationError as error:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["PROPOSAL_INVALID"],
            "proposal.schema",
            "The proposal must satisfy the strict checked-in pin-proposal schema.",
        ) from error
    _validate_pin_proposal_semantics(proposal)
    source_id = proposal["source_id"]
    archive_sha = proposal.get("archive", {}).get("sha256") if isinstance(proposal.get("archive"), Mapping) else None
    archive_prefix = archive_sha[:16] if isinstance(archive_sha, str) else "blocked"
    identity_prefix = hashlib.sha256(_proposal_identity(proposal)).hexdigest()[:16]
    filename = f"{source_id}--{archive_prefix}--{identity_prefix}.v1.json"
    target = root / filename
    _prepare_private_directory(root, "proposal_root")
    payload = _canonical_json_bytes(proposal) + b"\n"
    temporary = root / f".{filename}.{secrets.token_hex(16)}.partial"
    try:
        descriptor = _open_new_regular_file(temporary, "proposal.temporary")
        with os.fdopen(descriptor, "wb") as output:
            output.write(payload)
        published = _publish_regular_file_no_replace(temporary, target, "proposal.publish")
    except OSError as error:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["QUARANTINE_UNSAFE"],
            "proposal.write",
            "The checked-in proposal directory must permit an exclusive atomic write.",
        ) from error
    if published:
        return target, False
    existing = _read_existing_proposal(target)
    if _proposal_identity(existing) != _proposal_identity(proposal):
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["PROMOTION_CONFLICT"],
            "proposal.identity",
            "An existing proposal at this content-derived path has different immutable evidence.",
        )
    _retire_own_nonfinal_file(temporary, "proposal.temporary")
    return target, True


def _publish_regular_file_no_replace(temporary: Path, target: Path, field: str) -> bool:
    """Atomically make a fully-written regular file visible without overwrite."""

    _assert_regular_file(temporary, field)
    if target.exists() or target.is_symlink():
        return False
    try:
        if os.name == "nt":
            os.rename(temporary, target)
        else:
            os.link(temporary, target)
            _retire_own_nonfinal_file(temporary, field)
    except FileExistsError:
        return False
    except OSError as error:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["QUARANTINE_UNSAFE"],
            field,
            "A completed proposal must be atomically published without overwriting an existing file.",
        ) from error
    _assert_regular_file(target, field)
    return True


def _retire_own_nonfinal_file(path: Path, field: str) -> None:
    """Best-effort single-file retirement; never recursive shared-tree cleanup."""

    try:
        _assert_regular_file(path, field)
        path.unlink()
    except (OSError, MaterialAcquisitionError):
        pass


def _read_existing_proposal(path: Path) -> Mapping[str, Any]:
    _assert_regular_file(path, "proposal.existing")
    try:
        raw = path.read_bytes()
    except OSError as error:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["QUARANTINE_UNSAFE"],
            "proposal.existing",
            "An existing pin proposal must remain a readable regular file.",
        ) from error
    if len(raw) > 2 * 1024 * 1024:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["PROPOSAL_INVALID"],
            "proposal.existing",
            "An existing pin proposal exceeds its bounded size.",
        )
    try:
        value = json.loads(raw.decode("utf-8"), object_pairs_hook=_reject_duplicate_keys)
        validate_named_schema(value, PIN_PROPOSAL_SCHEMA)
    except (UnicodeDecodeError, ValueError, json.JSONDecodeError, ContractValidationError) as error:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["PROPOSAL_INVALID"],
            "proposal.existing",
            "An existing pin proposal must remain strict schema-valid JSON.",
        ) from error
    _validate_pin_proposal_semantics(value)
    return value


def _validate_pin_proposal_semantics(proposal: Mapping[str, Any]) -> None:
    """Close cross-field provenance invariants that JSON Schema cannot hash."""

    release = proposal.get("release")
    if not isinstance(release, Mapping):
        return
    frozen_source = proposal.get("frozen_source")
    if not isinstance(frozen_source, Mapping):
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["PROPOSAL_INVALID"],
            "proposal.frozen_source",
            "A release observation requires the frozen source identity.",
        )
    canonical_url = _canonical_initial_asset_url(
        frozen_source,
        error_code=ACQUISITION_CODES["PROPOSAL_INVALID"],
        field="proposal.frozen_source",
    )
    expected_initial = _url_observation(canonical_url)
    initial = release.get("initial_url")
    redirect_chain = release.get("redirect_chain")
    final = release.get("final_url")
    if release.get("asset_name") != frozen_source.get("expected_asset_name"):
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["PROPOSAL_INVALID"],
            "proposal.release.asset_name",
            "The observed release asset name must equal the frozen asset name.",
        )
    if initial != expected_initial:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["PROPOSAL_INVALID"],
            "proposal.release.initial_url",
            "The stable initial URL components and SHA-256 must reconstruct the one canonical literal.",
        )
    if not isinstance(redirect_chain, list) or len(redirect_chain) != 2:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["PROPOSAL_INVALID"],
            "proposal.release.redirect_chain",
            "Wave 01 release evidence must contain exactly the stable initial and signed final observations.",
        )
    _classify_release_url_observation(
        redirect_chain[0],
        expected_initial=expected_initial,
        position=0,
        chain_length=len(redirect_chain),
    )
    _classify_release_url_observation(
        redirect_chain[1],
        expected_initial=expected_initial,
        position=1,
        chain_length=len(redirect_chain),
    )
    if final != redirect_chain[1]:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["PROPOSAL_INVALID"],
            "proposal.release.final_url",
            "The signed final URL observation must equal redirect_chain[1] field for field.",
        )
    _classify_release_url_observation(
        final,
        expected_initial=expected_initial,
        position=1,
        chain_length=len(redirect_chain),
    )


def _classify_release_url_observation(
    observation: Any,
    *,
    expected_initial: Mapping[str, Any],
    position: int,
    chain_length: int,
) -> str:
    """Classify only the two frozen Wave 01 release URL observations."""

    if chain_length != 2 or not isinstance(observation, Mapping):
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["PROPOSAL_INVALID"],
            "proposal.release.redirect_chain",
            "Wave 01 release evidence must use exactly two structured URL observations.",
        )
    if position == 0 and observation == expected_initial:
        return "stable_initial"
    if position == 1 and (
        observation.get("scheme") == "https"
        and observation.get("host") == "release-assets.githubusercontent.com"
        and isinstance(observation.get("path"), str)
        and _SIGNED_RELEASE_ASSET_PATH_RE.fullmatch(observation["path"]) is not None
        and observation.get("query_present") is True
        and isinstance(observation.get("exact_url_sha256"), str)
        and _SHA256_RE.fullmatch(observation["exact_url_sha256"]) is not None
        and set(observation) == {"scheme", "host", "path", "exact_url_sha256", "query_present"}
    ):
        return "ephemeral_signed_release_asset"
    raise MaterialAcquisitionError(
        ACQUISITION_CODES["PROPOSAL_INVALID"],
        f"proposal.release.redirect_chain.{position}",
        "Only the canonical stable initial URL followed by one strict signed release-asset URL is accepted.",
    )


def _prior_proposal_conflicts(
    root: Path,
    *,
    proposal: Mapping[str, Any],
) -> bool:
    source_id = proposal["source_id"]
    archive = proposal.get("archive")
    registry = proposal.get("registry")
    archive_sha256 = archive.get("sha256") if isinstance(archive, Mapping) else None
    registry_entry_sha256 = registry.get("entry_sha256") if isinstance(registry, Mapping) else None
    _prepare_private_directory(root, "proposal_root")
    prefix = f"{source_id}--"
    try:
        entries = list(root.iterdir())
    except OSError as error:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["QUARANTINE_UNSAFE"],
            "proposal_root",
            "The proposal directory must be a readable regular directory.",
        ) from error
    for path in entries:
        if not path.name.startswith(prefix) or not path.name.endswith(".v1.json"):
            continue
        existing = _read_existing_proposal(path)
        existing_archive = existing.get("archive")
        if isinstance(existing_archive, Mapping):
            if existing_archive.get("sha256") != archive_sha256:
                return True
            existing_registry = existing.get("registry")
            if isinstance(existing_registry, Mapping) and existing_registry.get("entry_sha256") != registry_entry_sha256:
                return True
            if _proposal_identity(existing) != _proposal_identity(proposal):
                return True
    return False


def _proposal_identity(proposal: Mapping[str, Any]) -> bytes:
    _validate_pin_proposal_semantics(proposal)
    value = json.loads(_canonical_json_bytes(proposal))
    value.pop("observed_at", None)
    release = value.get("release")
    if isinstance(release, dict):
        release.pop("etag", None)
        release.pop("last_modified", None)
        # Semantic validation above proves these exact two positions are the
        # ephemeral signed URL class.  No flag, host, or arbitrary chain item
        # can opt itself into dynamic-hash stripping.
        release["final_url"].pop("exact_url_sha256", None)
        release["redirect_chain"][1].pop("exact_url_sha256", None)
    return _canonical_json_bytes(value)


def _proposal_id(source_id: str, archive_sha256: str | None) -> str:
    suffix = archive_sha256[:16] if isinstance(archive_sha256, str) else "blocked"
    return f"wave01.{source_id}.{suffix}"


def _quarantine_occupied_bytes(root: Path) -> int:
    """Return all budgeted Wave 01 quarantine bytes, including retained partials.

    A failed stream deliberately retains its marker-owned ``.partial`` rather
    than deleting data from shared state.  It must therefore consume the same
    global budget as a completed archive; otherwise repeated failed attempts
    could bypass the fixed 12 GiB isolation limit.  Any foreign name, link,
    special file, or directory is unsafe rather than ignored.
    """

    _prepare_private_directory(root, "quarantine_root")
    total = 0
    try:
        source_roots = list(root.iterdir())
    except OSError as error:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["QUARANTINE_UNSAFE"],
            "quarantine_root",
            "The managed quarantine root must be readable before enforcing its byte budget.",
        ) from error
    for source_root in source_roots:
        if source_root.name == _QUARANTINE_LOCK_FILENAME:
            if not _quarantine_budget_lock_is_complete(source_root):
                raise MaterialAcquisitionError(
                    ACQUISITION_CODES["QUARANTINE_UNSAFE"],
                    "quarantine.lock",
                    "The global quarantine budget lock must be complete before its capacity can be calculated.",
                )
            continue
        source_id = source_root.name
        if source_id not in WAVE_SOURCE_IDS:
            raise MaterialAcquisitionError(
                ACQUISITION_CODES["QUARANTINE_UNSAFE"],
                "quarantine.source",
                "The managed quarantine root may contain only frozen Wave 01 source directories.",
            )
        _assert_regular_directory(source_root, "quarantine.source")
        try:
            entries = list(source_root.iterdir())
        except OSError as error:
            raise MaterialAcquisitionError(
                ACQUISITION_CODES["QUARANTINE_UNSAFE"],
                "quarantine.source",
                "The source quarantine directory must be readable.",
            ) from error
        for path in entries:
            if _QUARANTINE_FINAL_NAME_RE.fullmatch(path.name):
                field = "quarantine.archive"
            elif _QUARANTINE_PARTIAL_NAME_RE.fullmatch(path.name):
                field = "quarantine.partial"
            else:
                raise MaterialAcquisitionError(
                    ACQUISITION_CODES["QUARANTINE_UNSAFE"],
                    "quarantine.entry",
                    "The source quarantine directory may contain only module-owned final archives or retained partial files.",
                )
            try:
                _assert_regular_file(path, field)
            except MaterialAcquisitionError:
                if _path_disappeared(path):
                    # A losing concurrent attempt may atomically publish or
                    # retire its own random partial after this iterator
                    # snapshot.  It was never a final archive supplied by a
                    # caller, so skip only a path that is now genuinely gone.
                    continue
                raise
            try:
                total += path.stat().st_size
            except FileNotFoundError:
                # Same snapshot race as above; a later call gets a fresh
                # enumeration and still fails closed for any retained file.
                continue
            except OSError as error:
                raise MaterialAcquisitionError(
                    ACQUISITION_CODES["QUARANTINE_UNSAFE"],
                    field,
                    "Every budgeted quarantine file must remain stat-able.",
                ) from error
            if total > GLOBAL_QUARANTINE_BYTES:
                raise MaterialAcquisitionError(
                    ACQUISITION_CODES["RESOURCE_LIMIT"],
                    "quarantine.bytes",
                    "The completed and retained-partial quarantine budget is already exceeded.",
                )
    return total


def _quarantine_budget_lock_is_complete(path: Path) -> bool:
    if os.name == "nt":
        handle: int | None = None
        primary: BaseException | None = None
        try:
            handle = _windows_open_lock_reader(path)
            before = _windows_lock_snapshot(
                handle,
                code=ACQUISITION_CODES["QUARANTINE_UNSAFE"],
                field="quarantine.lock",
            )
            if before.size > len(_QUARANTINE_LOCK_PREFIX) + 32 + 1:
                raise MaterialAcquisitionError(
                    ACQUISITION_CODES["QUARANTINE_UNSAFE"],
                    "quarantine.lock",
                    "The global quarantine budget lock must use the exact module-owned marker format.",
                )
            payload = _windows_read_lock_handle(handle, len(_QUARANTINE_LOCK_PREFIX) + 32 + 2)
            after = _windows_lock_snapshot(
                handle,
                code=ACQUISITION_CODES["QUARANTINE_UNSAFE"],
                field="quarantine.lock",
            )
            if before.identity != after.identity or after.size > len(_QUARANTINE_LOCK_PREFIX) + 32 + 1:
                raise MaterialAcquisitionError(
                    ACQUISITION_CODES["QUARANTINE_UNSAFE"],
                    "quarantine.lock",
                    "The global quarantine budget lock identity or bounded marker size changed unsafely.",
                )
        except MaterialAcquisitionError as error:
            primary = error
            raise
        except OSError as error:
            primary = error
            raise MaterialAcquisitionError(
                ACQUISITION_CODES["QUARANTINE_UNSAFE"],
                "quarantine.lock",
                "The global quarantine budget lock must remain a readable regular Windows file.",
            ) from error
        finally:
            if handle is not None:
                try:
                    _windows_close_lock_handle(handle)
                except OSError as close_error:
                    if primary is not None:
                        primary.add_note(f"Additional Windows lock-reader CloseHandle failure: {close_error!r}")
                    else:
                        raise MaterialAcquisitionError(
                            ACQUISITION_CODES["QUARANTINE_UNSAFE"],
                            "quarantine.lock",
                            "The Windows quarantine lock reader handle could not be closed.",
                        ) from close_error
    else:
        _assert_regular_file(path, "quarantine.lock")
        try:
            size = path.stat().st_size
            if size > len(_QUARANTINE_LOCK_PREFIX) + 32 + 1:
                raise MaterialAcquisitionError(
                    ACQUISITION_CODES["QUARANTINE_UNSAFE"],
                    "quarantine.lock",
                    "The global quarantine budget lock must use the exact module-owned marker format.",
                )
            payload = path.read_bytes()
        except MaterialAcquisitionError:
            raise
        except OSError as error:
            raise MaterialAcquisitionError(
                ACQUISITION_CODES["QUARANTINE_UNSAFE"],
                "quarantine.lock",
                "The global quarantine budget lock must remain a readable regular file.",
            ) from error
    if _QUARANTINE_LOCK_RE.fullmatch(payload):
        return True
    # A rival process can observe the exclusive file between O_EXCL creation
    # and its single bounded marker write.  Treat only that exact, bounded
    # prefix state as an in-progress lock and wait; every other payload fails
    # closed without being deleted.
    if payload == b"" or (
        payload.startswith(_QUARANTINE_LOCK_PREFIX)
        and re.fullmatch(rb"wave01-budget-lock-v1:[a-f0-9]{0,32}", payload) is not None
    ):
        return False
    raise MaterialAcquisitionError(
        ACQUISITION_CODES["QUARANTINE_UNSAFE"],
        "quarantine.lock",
        "The global quarantine budget lock must use the exact module-owned marker format.",
    )


def _release_owned_quarantine_budget_lock(
    root: Path,
    payload: bytes,
    created_identity: tuple[int, int],
    *,
    monotonic: Callable[[], float] = time.monotonic,
) -> None:
    """Non-Windows fallback; it does not claim Windows handle-bound safety.

    A Windows waiter may briefly hold a read handle that prevents ``unlink``.
    Retrying that sharing violation is safe only while every attempt proves the
    path still names the regular file created by our original handle and still
    contains this invocation's random payload.  Any other error or mismatch is
    a typed fail-closed result and the current path is retained.
    """

    if os.name == "nt":
        raise _lock_cleanup_error(
            "Path-based marker cleanup is disabled on Windows; the CREATE_NEW ownership handle is required."
        )
    path = root / _QUARANTINE_LOCK_FILENAME
    deadline = _REAL_MONOTONIC() + _QUARANTINE_LOCK_CLEANUP_DEADLINE_SECONDS
    attempts = 0
    while attempts < _QUARANTINE_LOCK_CLEANUP_MAX_ATTEMPTS:
        attempts += 1
        try:
            _verify_exact_owned_quarantine_marker(path, payload, created_identity)
        except MaterialAcquisitionError as error:
            if not _caused_by_windows_sharing_error(error):
                raise
            remaining = deadline - _REAL_MONOTONIC()
            if attempts >= _QUARANTINE_LOCK_CLEANUP_MAX_ATTEMPTS or remaining <= 0:
                raise _lock_cleanup_error(
                    "The exact-owned quarantine marker could not be reverified before the cleanup bound expired."
                ) from error
            _REAL_SLEEP(min(_QUARANTINE_LOCK_CLEANUP_POLL_SECONDS, remaining))
            continue
        try:
            path.unlink()
        except OSError as error:
            if not _is_windows_sharing_error(error):
                raise _lock_cleanup_error(
                    "The exact-owned quarantine marker could not be removed safely."
                ) from error
            remaining = deadline - _REAL_MONOTONIC()
            if attempts >= _QUARANTINE_LOCK_CLEANUP_MAX_ATTEMPTS or remaining <= 0:
                raise _lock_cleanup_error(
                    "The exact-owned quarantine marker remained share-locked until the cleanup bound expired."
                ) from error
            _REAL_SLEEP(min(_QUARANTINE_LOCK_CLEANUP_POLL_SECONDS, remaining))
            continue
        # Unlink success is the commit point for this exact-owned marker.  A
        # waiter may immediately create its own different marker at the same
        # canonical path; it is not ours to inspect or remove after handoff.
        return
    raise _lock_cleanup_error(
        "The exact-owned quarantine marker exceeded the fixed cleanup attempt bound."
    )


def _verify_exact_owned_quarantine_marker(
    path: Path,
    payload: bytes,
    created_identity: tuple[int, int],
) -> None:
    try:
        path_info = os.lstat(path)
    except OSError as error:
        raise _lock_cleanup_error(
            "The exact-owned quarantine marker is missing or unreadable during cleanup."
        ) from error
    current_identity = _stable_file_identity(
        path_info,
        code=ACQUISITION_CODES["LOCK_CLEANUP"],
        field="quarantine.lock_cleanup.identity",
    )
    if current_identity != created_identity or path_info.st_size != len(payload):
        raise _lock_cleanup_error(
            "The quarantine marker identity or size changed and the path was retained."
        )
    descriptor: int | None = None
    try:
        descriptor = os.open(
            path,
            os.O_RDONLY | getattr(os, "O_BINARY", 0) | getattr(os, "O_NOFOLLOW", 0),
        )
        handle_info = os.fstat(descriptor)
        handle_identity = _stable_file_identity(
            handle_info,
            code=ACQUISITION_CODES["LOCK_CLEANUP"],
            field="quarantine.lock_cleanup.identity",
        )
        if handle_identity != created_identity or handle_info.st_size != len(payload):
            raise _lock_cleanup_error(
                "The opened quarantine marker no longer matches the creation-handle identity."
            )
        observed = bytearray()
        while len(observed) <= len(payload):
            chunk = os.read(descriptor, len(payload) + 1 - len(observed))
            if not chunk:
                break
            observed.extend(chunk)
        if bytes(observed) != payload:
            raise _lock_cleanup_error(
                "The quarantine marker payload changed and the path was retained."
            )
    except MaterialAcquisitionError:
        raise
    except OSError as error:
        raise _lock_cleanup_error(
            "The exact-owned quarantine marker could not be opened for bounded verification."
        ) from error
    finally:
        if descriptor is not None:
            try:
                os.close(descriptor)
            except OSError:
                pass
    try:
        final_info = os.lstat(path)
    except OSError as error:
        raise _lock_cleanup_error(
            "The quarantine marker changed after payload verification and was retained."
        ) from error
    if _stable_file_identity(
        final_info,
        code=ACQUISITION_CODES["LOCK_CLEANUP"],
        field="quarantine.lock_cleanup.identity",
    ) != created_identity or final_info.st_size != len(payload):
        raise _lock_cleanup_error(
            "The quarantine marker changed after payload verification and was retained."
        )


def _stable_file_identity(info: os.stat_result, *, code: str, field: str) -> tuple[int, int]:
    device = getattr(info, "st_dev", None)
    inode = getattr(info, "st_ino", None)
    if (
        _is_link_or_reparse(info)
        or not stat_module.S_ISREG(info.st_mode)
        or isinstance(device, bool)
        or not isinstance(device, int)
        or device <= 0
        or isinstance(inode, bool)
        or not isinstance(inode, int)
        or inode <= 0
    ):
        raise MaterialAcquisitionError(
            code,
            field,
            "A quarantine marker must be a regular non-link file with stable device/file identity.",
        )
    return (device, inode)


def _is_windows_sharing_error(error: OSError) -> bool:
    winerror = getattr(error, "winerror", None)
    return (
        os.name == "nt"
        and isinstance(error, PermissionError)
        and (
            winerror in _WINDOWS_SHARING_ERRORS
            or (winerror is None and getattr(error, "errno", None) == 13)
        )
    )


def _is_windows_delete_pending_access_denied(error: OSError) -> bool:
    return (
        os.name == "nt"
        and isinstance(error, PermissionError)
        and getattr(error, "winerror", None) == 5
    )


def _lock_cleanup_error(guidance: str) -> MaterialAcquisitionError:
    return MaterialAcquisitionError(
        ACQUISITION_CODES["LOCK_CLEANUP"],
        "quarantine.lock_cleanup",
        guidance,
    )


def _path_disappeared(path: Path) -> bool:
    """Tell an iterator race from a linked/special-file safety violation."""

    try:
        path.lstat()
    except FileNotFoundError:
        return True
    except OSError:
        return False
    return False


def _caused_by_file_not_found(error: BaseException) -> bool:
    current: BaseException | None = error
    seen: set[int] = set()
    while current is not None and id(current) not in seen:
        if isinstance(current, FileNotFoundError):
            return True
        seen.add(id(current))
        current = current.__cause__ or current.__context__
    return False


def _caused_by_windows_sharing_error(error: BaseException) -> bool:
    current: BaseException | None = error
    seen: set[int] = set()
    while current is not None and id(current) not in seen:
        if isinstance(current, OSError) and _is_windows_sharing_error(current):
            return True
        seen.add(id(current))
        current = current.__cause__ or current.__context__
    return False


def _caused_by_windows_delete_pending_access_denied(error: BaseException) -> bool:
    current: BaseException | None = error
    seen: set[int] = set()
    while current is not None and id(current) not in seen:
        if isinstance(current, OSError) and _is_windows_delete_pending_access_denied(current):
            return True
        seen.add(id(current))
        current = current.__cause__ or current.__context__
    return False


def _read_response_bounded(
    response: _HttpResponse,
    *,
    maximum_bytes: int,
    deadline_monotonic: float,
    monotonic: Callable[[], float],
) -> bytes:
    chunks: list[bytes] = []
    total = 0
    for chunk in _response_chunks(response, deadline_monotonic=deadline_monotonic, monotonic=monotonic):
        if len(chunk) > STREAM_CHUNK_BYTES:
            raise MaterialAcquisitionError(
                ACQUISITION_CODES["NETWORK_PROTOCOL"],
                "metadata.chunk",
                "The official metadata response must use bounded read chunks.",
            )
        total += len(chunk)
        if total > maximum_bytes:
            raise MaterialAcquisitionError(
                ACQUISITION_CODES["RESOURCE_LIMIT"],
                "metadata.bytes",
                "The official metadata response exceeds its bounded size.",
            )
        chunks.append(chunk)
    return b"".join(chunks)


def _validate_https_url(url: str, *, allowed_hosts: frozenset[str]):
    if not isinstance(url, str) or len(url) > 2048 or not _SAFE_HTTP_TEXT_RE.fullmatch(url):
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["NETWORK_REJECTED"],
            "network.url",
            "Only a bounded official HTTPS URL is allowed.",
        )
    try:
        parsed = urlsplit(url)
        host = (parsed.hostname or "").lower()
        port = parsed.port
    except ValueError as error:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["NETWORK_REJECTED"],
            "network.url",
            "Only a syntactically valid allowlisted HTTPS URL is allowed.",
        ) from error
    if (
        parsed.scheme != "https"
        or not parsed.netloc
        or parsed.username is not None
        or parsed.password is not None
        or port not in {None, 443}
        or parsed.fragment
        or host not in allowed_hosts
        or not parsed.path.startswith("/")
    ):
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["NETWORK_REJECTED"],
            "network.url",
            "Only exact allowlisted HTTPS hosts without userinfo, fragments, IP literals, or non-default ports are allowed.",
        )
    try:
        ipaddress.ip_address(host)
    except ValueError:
        pass
    else:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["NETWORK_REJECTED"],
            "network.host",
            "IP-literal endpoints are not allowed for Wave 01 acquisition.",
        )
    return parsed


def _validate_signed_release_asset_url(url: str) -> None:
    """Reject every raw final URL outside GitHub's one frozen signed class."""

    parsed = _validate_https_url(url, allowed_hosts=frozenset({"release-assets.githubusercontent.com"}))
    if (
        not url.startswith("https://release-assets.githubusercontent.com/")
        or parsed.netloc != "release-assets.githubusercontent.com"
        or parsed.hostname != "release-assets.githubusercontent.com"
        or parsed.port is not None
        or _SIGNED_RELEASE_ASSET_PATH_RE.fullmatch(parsed.path) is None
        or not parsed.query
        or parsed.fragment
    ):
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["NETWORK_REJECTED"],
            "network.release_asset_final_url",
            "The signed final URL must use the exact lowercase release-assets host, strict production path, and a nonempty query.",
        )


def _network_error(error: Exception, field: str) -> MaterialAcquisitionError:
    if isinstance(error, (socket.timeout, TimeoutError)):
        return MaterialAcquisitionError(
            ACQUISITION_CODES["NETWORK_TIMEOUT"],
            field,
            "The controlled official request exceeded its bounded timeout.",
        )
    return MaterialAcquisitionError(
        ACQUISITION_CODES["NETWORK_PROTOCOL"],
        field,
        "The controlled official request failed without accepting a fallback endpoint.",
    )


def _socket_timeout(deadline_monotonic: float) -> float:
    remaining = deadline_monotonic - time.monotonic()
    if remaining <= 0:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["NETWORK_TIMEOUT"],
            "network.deadline",
            "The controlled request deadline expired before connecting.",
        )
    return max(0.001, min(CONNECT_OR_READ_TIMEOUT_SECONDS, remaining))


def _check_deadline(deadline_monotonic: float, monotonic: Callable[[], float], field: str) -> None:
    if monotonic() >= deadline_monotonic:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["NETWORK_TIMEOUT"],
            field,
            "The controlled operation exceeded its hard deadline.",
        )


def _managed_workspace_root() -> Path:
    return Path(__file__).absolute().parents[3]


def _managed_quarantine_root() -> Path:
    return _managed_workspace_root() / "offline-cache" / "material-intake" / "quarantine"


def _managed_proposal_root() -> Path:
    return _managed_workspace_root() / "workers" / "instrument-render" / "intake" / _PROPOSAL_DIRECTORY


def _prepare_private_directory(path: Path, field: str) -> None:
    # Create each component only under a path chosen by this module.  Existing
    # components must be ordinary directories, never symlinks/reparse points.
    absolute = path.absolute()
    parents = list(reversed(absolute.parents))
    for parent in parents:
        if parent == parent.parent:
            continue
        if parent.exists():
            _assert_regular_directory(parent, field)
    try:
        absolute.mkdir(parents=True, exist_ok=True)
    except OSError as error:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["QUARANTINE_UNSAFE"],
            field,
            "The module-owned directory cannot be created safely.",
        ) from error
    _assert_regular_directory(absolute, field)


def _open_new_regular_file(path: Path, field: str) -> int:
    try:
        return os.open(
            path,
            os.O_WRONLY | os.O_CREAT | os.O_EXCL | getattr(os, "O_BINARY", 0) | getattr(os, "O_NOFOLLOW", 0),
            0o600,
        )
    except OSError as error:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["QUARANTINE_UNSAFE"],
            field,
            "The module-owned file must be created exclusively without following links.",
        ) from error


def _assert_regular_directory(path: Path, field: str) -> None:
    try:
        info = os.lstat(path)
    except OSError as error:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["QUARANTINE_UNSAFE"],
            field,
            "A module-owned path is unavailable for strict lstat verification.",
        ) from error
    if _is_link_or_reparse(info) or not stat_module.S_ISDIR(info.st_mode):
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["QUARANTINE_UNSAFE"],
            field,
            "A module-owned directory must not be a link, reparse point, or special file.",
        )


def _assert_regular_file(path: Path, field: str) -> None:
    try:
        info = os.lstat(path)
    except OSError as error:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["QUARANTINE_UNSAFE"],
            field,
            "A module-owned file is unavailable for strict lstat verification.",
        ) from error
    if _is_link_or_reparse(info) or not stat_module.S_ISREG(info.st_mode):
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["QUARANTINE_UNSAFE"],
            field,
            "A module-owned file must be an ordinary non-link regular file.",
        )


def _is_link_or_reparse(info: os.stat_result) -> bool:
    return stat_module.S_ISLNK(info.st_mode) or bool(getattr(info, "st_file_attributes", 0) & 0x0400)


def _sha256_file(path: Path) -> str:
    _assert_regular_file(path, "quarantine.archive")
    digest = hashlib.sha256()
    try:
        with path.open("rb") as input_stream:
            while True:
                chunk = input_stream.read(STREAM_CHUNK_BYTES)
                if not chunk:
                    break
                digest.update(chunk)
    except OSError as error:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["QUARANTINE_UNSAFE"],
            "quarantine.archive",
            "The completed archive must remain readable for hash verification.",
        ) from error
    return digest.hexdigest()


def _read_checked_in_json(path: Path, field: str) -> Any:
    _assert_regular_file(path, field)
    try:
        raw = path.read_bytes()
    except OSError as error:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["MANIFEST_INVALID"],
            field,
            "The checked-in Wave 01 manifest must be readable.",
        ) from error
    if len(raw) > 1024 * 1024:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["MANIFEST_INVALID"],
            field,
            "The checked-in Wave 01 manifest exceeds its bounded size.",
        )
    try:
        return json.loads(raw.decode("utf-8"), object_pairs_hook=_reject_duplicate_keys)
    except (UnicodeDecodeError, ValueError, json.JSONDecodeError) as error:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["MANIFEST_INVALID"],
            field,
            "The checked-in Wave 01 manifest must be strict UTF-8 JSON without duplicate keys.",
        ) from error


def _reject_duplicate_keys(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
    result: dict[str, Any] = {}
    for key, value in pairs:
        if key in result:
            raise ValueError("duplicate JSON key")
        result[key] = value
    return result


def _canonical_json_bytes(value: Any) -> bytes:
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")


def _mapping_field(value: Mapping[str, Any], name: str, field: str) -> Mapping[str, Any]:
    result = value.get(name)
    if not isinstance(result, Mapping):
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["METADATA_INVALID"],
            field,
            "The official metadata field must be an object.",
        )
    return result


def _text_field(value: Mapping[str, Any], name: str, field: str, *, maximum: int) -> str:
    result = value.get(name)
    if not isinstance(result, str) or not result or len(result) > maximum or not _SAFE_HTTP_TEXT_RE.fullmatch(result):
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["METADATA_INVALID"],
            field,
            "The official metadata field must be bounded printable text.",
        )
    return result


def _positive_integer_field(value: Mapping[str, Any], name: str, field: str) -> int:
    result = value.get(name)
    if isinstance(result, bool) or not isinstance(result, int) or result < 1 or result > 9007199254740991:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["METADATA_INVALID"],
            field,
            "The official metadata field must be a safe positive integer.",
        )
    return result


def _timestamp_field(value: Mapping[str, Any], name: str, field: str) -> str:
    result = _text_field(value, name, field, maximum=64)
    _validate_timestamp(result, field)
    return result


def _validate_timestamp(value: str, field: str) -> None:
    try:
        datetime.fromisoformat(value.replace("Z", "+00:00"))
    except ValueError as error:
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["METADATA_INVALID"],
            field,
            "Timestamps must be UTC ISO-8601 values.",
        ) from error
    if not value.endswith("Z"):
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["METADATA_INVALID"],
            field,
            "Timestamps must use the explicit UTC Z suffix.",
        )


def _normalized_content_type(value: str | None) -> str:
    if not isinstance(value, str) or len(value) > 128 or not _SAFE_HTTP_TEXT_RE.fullmatch(value):
        return ""
    return value.split(";", 1)[0].strip().lower()


def _safe_optional_header(value: str | None, *, maximum: int) -> str | None:
    if value is None:
        return None
    if not isinstance(value, str) or len(value) > maximum or not _SAFE_HTTP_TEXT_RE.fullmatch(value):
        raise MaterialAcquisitionError(
            ACQUISITION_CODES["NETWORK_PROTOCOL"],
            "network.header",
            "Observed response headers must be bounded printable text.",
        )
    return value


def _safe_intake_field(value: Any) -> str:
    if isinstance(value, str) and re.fullmatch(r"[a-z0-9._/-]{1,160}", value):
        return value
    return "archive.inspection"


def _utc_now() -> str:
    return datetime.now(timezone.utc).replace(microsecond=0).isoformat().replace("+00:00", "Z")


def _cli() -> int:
    parser = argparse.ArgumentParser(description="Closed Wave 01 official GitHub release probe/downloader")
    parser.add_argument("operation", choices=("probe", "acquire", "acquire-all"))
    parser.add_argument("source_id", nargs="?")
    arguments = parser.parse_args()
    if arguments.operation == "acquire-all":
        if arguments.source_id is not None:
            parser.error("acquire-all accepts no source ID")
        result: Any = acquire_wave01_all()
    else:
        if arguments.source_id not in WAVE_SOURCE_IDS:
            parser.error("source_id must be one frozen Wave 01 source ID")
        result = probe_wave01_source(arguments.source_id) if arguments.operation == "probe" else acquire_wave01_source(arguments.source_id)
    sys.stdout.write(json.dumps(result, ensure_ascii=False, sort_keys=True) + "\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(_cli())
