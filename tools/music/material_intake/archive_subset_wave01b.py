"""Closed, read-only Wave 01B archive subset inspection.

This module deliberately has no network, extraction, vendor, worker, audio, or
generic-path API.  Its two public operations accept only one of the six frozen
source IDs and derive the exact SHA-named quarantine ZIP, bytes, historical
Wave 01A proposal, manifests, and output directory from checked-in constants.

Unlike the promotion intake, this inspector never writes a ZIP member to disk.
It validates explicit ZIP directory entries as metadata only, streams every
regular entry through ``zipfile``, and reuses the established restricted SFZ
token/reference and RIFF/RF64 PCM parser boundaries without widening them.
"""

from __future__ import annotations

import hashlib
import json
import os
import re
import secrets
import stat as stat_module
import threading
import time
import unicodedata
import zipfile
from dataclasses import dataclass
from functools import lru_cache
from pathlib import Path
from typing import Any, Callable, Mapping

from . import intake as intake_core
from . import schema_contract
from .schema_contract import ContractValidationError, validate_named_schema


WAVE01B_ID = "pop-arrangement-wave01b-safe-archive-subset-v1"
WAVE01B_PURPOSE = "read_only_safe_archive_subset_proposal"
INSPECTOR_VERSION = "wave01b-safe-archive-inspector-repair03-v4"
LIMITS_VERSION = "wave01b-archive-limits-repair03-v4"
WAVE01B_SOURCE_IDS = (
    "virtuosity-drums",
    "swirly-drums",
    "growlybass",
    "swagbass",
    "dsmolken-double-bass",
    "emilyguitar",
)
WAVE01B_MANIFEST_SCHEMA = "material-archive-subset-wave-manifest.v1.schema.json"
SUBSET_PROPOSAL_SCHEMA = "material-archive-subset-proposal.v1.schema.json"
WAVE01A_MANIFEST_NAME = "material-acquisition-wave-01.v1.json"
WAVE01A_PROPOSAL_DIRECTORY = "wave-01-proposals"
WAVE01B_PROPOSAL_DIRECTORY = "wave-01b-subset-proposals"
RETAINED_PARTIAL_SOURCE_ID = "virtuosity-drums"
RETAINED_PARTIAL_NAME = "c93a12af866a9e8e84b14e1469f3c26d.partial"

ENTRY_READ_CHUNK_BYTES = 128 * 1024
MAX_TEXT_BYTES = 1024 * 1024
GUI_SIDECAR_MAX_BYTES = 4096
MAX_PROPOSAL_BYTES = 32 * 1024 * 1024
MAX_RAW_SFZ_TOTAL_TEXT_BYTES = 64 * 1024 * 1024
MAX_RAW_SFZ_TOTAL_LINES = 1_000_000
MAX_RAW_SFZ_LINE_CHARS = 8192
MAX_RAW_SFZ_LINE_BYTES = 32 * 1024
MAX_RAW_SFZ_OPCODE_TOKENS = 1_000_000
MAX_RAW_SFZ_STATE_TRANSITIONS = 4_000_000
MAX_RAW_SFZ_COMMENT_CHARS = 64 * 1024 * 1024
MAX_RAW_SFZ_SCRIPT_CHARS = 64 * 1024 * 1024
MAX_RAW_SFZ_QUOTED_CHARS = 64 * 1024 * 1024
MAX_RAW_SFZ_BLOCK_COMMENT_DEPTH = 1
MAX_RAW_SFZ_LOGICAL_DIRECTIVES = 1_000_000
MAX_RAW_SFZ_DIRECTIVE_CONTINUATIONS = 1_000_000
MAX_RAW_SFZ_DIRECTIVE_BYTES = 64 * 1024 * 1024
MAX_NON_WAV_REFERENCE_EVIDENCE = 100_000
MAX_NON_WAV_REFERENCE_EVIDENCE_PER_DEPENDENCY = 4096
MAX_STATIC_INCLUDE_ROOTS = 100_000
MAX_STATIC_INCLUDE_GRAPH_NODES = 1_000_000
MAX_STATIC_INCLUDE_GRAPH_BYTES = 64 * 1024 * 1024
MAX_STATIC_INCLUDE_GRAPH_LINES = 2_000_000
MAX_STATIC_INCLUDE_GRAPH_TOKENS = 1_000_000
MAX_STATIC_INCLUDE_GRAPH_EDGES = 1_000_000
MAX_STATIC_INCLUDE_DEPTH = 32
MAX_PARSER_PROJECTION_DEPTH = 128
MAX_STATIC_CONTEXT_ROOTS_PER_TOKEN = 4096
INSPECTION_DEADLINE_SECONDS = 45.0 * 60.0
PROPOSAL_README_BYTES = 3059
PROPOSAL_README_SHA256 = "1866a2676f9f1fac72a362817b4543b2293b83519bdf4f7fabd6c2aa35cacb6a"
_SHA256_RE = re.compile(r"^[a-f0-9]{64}$")
_SOURCE_ID_RE = re.compile(r"^[a-z0-9][a-z0-9._-]{0,95}$")
_PROPOSAL_FILE_RE = re.compile(r"^[a-z0-9][a-z0-9._-]{0,95}--[a-f0-9]{16}--[a-f0-9]{16}\.v1\.json$")
_PROPOSAL_NAME_RE = re.compile(r"^(?P<source>[a-z0-9][a-z0-9._-]{0,95})--(?P<archive>[a-f0-9]{16})--(?P<identity>[a-f0-9]{16})\.v1\.json$")
_LICENSE_BASENAMES = frozenset({"license", "license.txt", "license.md", "copying", "copying.txt", "copying.md", "cc0.txt", "cc0.md"})
_README_BASENAMES = frozenset({"readme", "readme.txt", "readme.md"})
_KONTAKT_SUFFIXES = frozenset({".nki", ".nkr", ".nkc"})
_NON_WAV_AUDIO_SUFFIXES = frozenset({".flac", ".ogg", ".aif", ".aiff", ".mp3"})
_GUI_SIDECAR_LEGAL_TOKENS = ("license", "licence", "copying", "notice", "readme", "changelog", "authors", "credits")
_GUI_SIDECAR_SCRIPT_MARKERS = ("#!", "<script", "<?php", "<%", "powershell", "cmd.exe", "wscript", ".ps1", ".bat", ".cmd", "javascript:", "vbscript:")
_GUI_SIDECAR_BINARY_PREFIXES = (b"\x89PNG\r\n\x1a\n", b"MZ", b"%PDF-", b"PK\x03\x04", b"RIFF", b"RF64", b"fLaC")
_GUI_SIDECAR_URL_RE = re.compile(r"\b[a-z][a-z0-9+.-]{1,31}://", re.IGNORECASE)
_GUI_SIDECAR_ABSOLUTE_PATH_RE = re.compile(r"(?<![A-Za-z0-9._-])(?:[A-Za-z]:[\\/]|\\\\|/)")
_RESTRICTIVE_README_TERMS = (
    "non-commercial",
    "noncommercial",
    "no redistribution",
    "no distribution",
    "do not redistribute",
    "must not redistribute",
    "redistribution is prohibited",
    "redistribution prohibited",
    "commercial redistribution",
    "all rights reserved",
)
_NON_CLAIMS = (
    "This proposal is not an acquisition, promotion, or registry update.",
    "This proposal is not a final license or redistribution approval.",
    "This proposal does not establish sfizz compatibility or runtime admission.",
    "This proposal does not establish audio quality, role fulfillment, or style readiness.",
    "This proposal does not mark the source acquired, compatible, role-ready, product-ready, or ready.",
    "This proposal does not replace independent legal review or listening review.",
)

# The public production path checks these values against the checked-in Wave
# 01B manifest.  Duplicating this compact frozen identity in code prevents the
# manifest from becoming a caller-controlled input surface.
_FROZEN_SOURCES = (
    {
        "source_id": "virtuosity-drums",
        "archive_sha256": "c6c5d0fe11a394e94be3146a950c3377ec102cb57d189d5a23cec26183d1963a",
        "archive_bytes": 1227151376,
        "wave01a_proposal_file": "virtuosity-drums--c6c5d0fe11a394e9--3a88edaa85a944ac.v1.json",
        "wave01a_proposal_sha256": "decec26c70ce7765355d1f929706cfdd70f2eb72bcbd360a9391e13e017130f3",
    },
    {
        "source_id": "swirly-drums",
        "archive_sha256": "dbeb1ad04052da1bada490ced8cc7d9fdd3b21ea90f7c6020269968b70f836c3",
        "archive_bytes": 868594745,
        "wave01a_proposal_file": "swirly-drums--dbeb1ad04052da1b--2eac94138dcde268.v1.json",
        "wave01a_proposal_sha256": "72f4daf8198c73d2806cc98fbbe882163e1b24b05d521884b0af8c7b21343a90",
    },
    {
        "source_id": "growlybass",
        "archive_sha256": "b92dca75494fa39d6e8d8b8addaabfe70c5aaa59b5f9a0f624be6de51a2374bc",
        "archive_bytes": 167454256,
        "wave01a_proposal_file": "growlybass--b92dca75494fa39d--71dd52f8432cbf0d.v1.json",
        "wave01a_proposal_sha256": "3a960a59d7f18426f5f9805eee1ad5e3339e448b828ef0bb644ca05a24538bf6",
    },
    {
        "source_id": "swagbass",
        "archive_sha256": "4b4db964413be99a597da246651961e1c4dbb0004db49daccd11387c5f9a535a",
        "archive_bytes": 144579232,
        "wave01a_proposal_file": "swagbass--4b4db964413be99a--3a14cdb90640a750.v1.json",
        "wave01a_proposal_sha256": "a421a141aa2c5cff9cd732d613c7a01203841688dab15df63269eafc0ba5dfbc",
    },
    {
        "source_id": "dsmolken-double-bass",
        "archive_sha256": "380986bb52ee6b6469d28e9089792a3ed37cbd163fe5a19160bf4f98785e7ccb",
        "archive_bytes": 265232156,
        "wave01a_proposal_file": "dsmolken-double-bass--380986bb52ee6b64--673b0d682bec2c69.v1.json",
        "wave01a_proposal_sha256": "1ef58c0bcde6c75baae9e99781bb1fac81092fb7b78fa5e8dfed54b2c2837ebf",
    },
    {
        "source_id": "emilyguitar",
        "archive_sha256": "ffef3b28972763820bee73660a25cf47ea6e13b184342fd5d325a5631598cacb",
        "archive_bytes": 103484350,
        "wave01a_proposal_file": "emilyguitar--ffef3b2897276382--a42a85825c405556.v1.json",
        "wave01a_proposal_sha256": "72882ca86669b110cf5b9170c2aa3cded01cf020b3548262c2e05123c6fb8862",
    },
)

SUBSET_CODES = {
    "SOURCE_NOT_ALLOWLISTED": "MATERIAL_WAVE01B_SOURCE_NOT_ALLOWLISTED",
    "MANIFEST_INVALID": "MATERIAL_WAVE01B_MANIFEST_INVALID",
    "REGISTRY_CONFLICT": "MATERIAL_WAVE01B_REGISTRY_CONFLICT",
    "QUARANTINE_UNSAFE": "MATERIAL_WAVE01B_QUARANTINE_UNSAFE",
    "ARCHIVE_MISMATCH": "MATERIAL_WAVE01B_ARCHIVE_MISMATCH",
    "ARCHIVE_UNSAFE": "MATERIAL_WAVE01B_ARCHIVE_UNSAFE",
    "PROPOSAL_INVALID": "MATERIAL_WAVE01B_PROPOSAL_INVALID",
    "PROPOSAL_CONFLICT": "MATERIAL_WAVE01B_PROPOSAL_CONFLICT",
    "PROPOSAL_CLEANUP": "MATERIAL_WAVE01B_PROPOSAL_CLEANUP_FAILED",
}


class MaterialArchiveSubsetError(RuntimeError):
    """Stable, non-sensitive Wave 01B inspection failure."""

    def __init__(self, code: str, field: str, guidance: str) -> None:
        self.code = code
        self.field = field
        self.guidance = guidance
        super().__init__(f"{code}:{field}")


class _ArchiveContentBlocked(RuntimeError):
    """A safe-to-report archive-content blocker after physical ZIP verification."""

    def __init__(self, field: str, relative_path: str | None = None) -> None:
        self.field = field
        self.relative_path = relative_path
        super().__init__(field)


class _SfzClosureBlocked(RuntimeError):
    def __init__(self, field: str, relative_path: str | None = None) -> None:
        self.field = field
        self.relative_path = relative_path
        super().__init__(field)


@dataclass
class _EntryRecord:
    central_index: int
    info: zipfile.ZipInfo
    relative_path: str
    suffix: str
    category: str
    sha256: str | None = None
    bytes: int | None = None
    text_bytes: bytes | None = None
    text_too_large: bool = False
    reference_state: str | None = None


@dataclass(frozen=True)
class _RawSfzToken:
    kind: str
    source_line: int
    value: str
    source_ordinal: int


@dataclass
class _RawSfzLexerBudget:
    opcode_tokens: int = 0
    state_transitions: int = 0
    comment_chars: int = 0
    script_chars: int = 0
    quoted_chars: int = 0
    logical_directives: int = 0
    directive_continuations: int = 0
    directive_bytes: int = 0


_PROPOSAL_PUBLICATION_LOCK = threading.RLock()


def inspect_wave01b_source(source_id: str) -> dict[str, Any]:
    """Inspect exactly one frozen quarantine ZIP by source ID only."""

    manifest, registry, wave_source, registry_source = _resolve_wave01b_source(source_id)
    root = _managed_workspace_root()
    archive_path = root / "offline-cache" / "material-intake" / "quarantine" / source_id / f"{wave_source['archive_sha256']}.zip"
    old_proposal_path = root / "workers" / "instrument-render" / "intake" / WAVE01A_PROPOSAL_DIRECTORY / wave_source["wave01a_proposal_file"]
    partial_path = root / "offline-cache" / "material-intake" / "quarantine" / RETAINED_PARTIAL_SOURCE_ID / RETAINED_PARTIAL_NAME
    proposal_root = root / "workers" / "instrument-render" / "intake" / WAVE01B_PROPOSAL_DIRECTORY
    return _inspect_wave01b_core(
        source_id=source_id,
        archive_path=archive_path,
        proposal_root=proposal_root,
        old_proposal_path=old_proposal_path,
        partial_path=partial_path,
        manifest=manifest,
        registry=registry,
        wave_source=wave_source,
        registry_source=registry_source,
        strict_production=True,
        inspector_version=INSPECTOR_VERSION,
    )


def inspect_wave01b_all() -> list[dict[str, Any]]:
    """Inspect the six exact frozen inputs in their checked-in order."""

    return [inspect_wave01b_source(source_id) for source_id in WAVE01B_SOURCE_IDS]


def load_wave01b_manifest() -> dict[str, Any]:
    """Load the only production Wave 01B manifest, never a caller path."""

    path = _managed_workspace_root() / "workers" / "instrument-render" / "intake" / "material-archive-subset-wave-01b.v1.json"
    value = _read_checked_in_json(path, "wave01b.manifest")
    _validate_wave01b_manifest(value, strict_frozen=True)
    return value


def _validate_subset_proposal(value: Any) -> None:
    """Internal structural + semantic validation for bounded Wave 01B output."""

    try:
        _validate_against_local_schema(value, SUBSET_PROPOSAL_SCHEMA)
        _validate_subset_semantics(value)
    except MaterialArchiveSubsetError:
        raise
    except (ContractValidationError, KeyError, TypeError, ValueError) as error:
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.schema",
            "Use the exact bounded Wave 01B subset proposal contract.",
        ) from error


def _inspect_wave01b_for_test(
    *,
    source_id: str,
    archive_path: Path,
    proposal_root: Path,
    old_proposal_path: Path,
    partial_path: Path,
    manifest_override: Mapping[str, Any],
    registry_override: Mapping[str, Any],
    inspector_version: str | None = None,
) -> dict[str, Any]:
    """Private temp-root test seam; production code never exposes these paths."""

    manifest, registry, wave_source, registry_source = _resolve_wave01b_source(
        source_id,
        manifest_override=manifest_override,
        registry_override=registry_override,
        strict_frozen=False,
    )
    return _inspect_wave01b_core(
        source_id=source_id,
        archive_path=archive_path,
        proposal_root=proposal_root,
        old_proposal_path=old_proposal_path,
        partial_path=partial_path,
        manifest=manifest,
        registry=registry,
        wave_source=wave_source,
        registry_source=registry_source,
        strict_production=False,
        inspector_version=inspector_version or INSPECTOR_VERSION,
    )


def _inspect_wave01b_core(
    *,
    source_id: str,
    archive_path: Path,
    proposal_root: Path,
    old_proposal_path: Path,
    partial_path: Path,
    manifest: Mapping[str, Any],
    registry: Mapping[str, Any],
    wave_source: Mapping[str, Any],
    registry_source: Mapping[str, Any],
    strict_production: bool,
    inspector_version: str,
) -> dict[str, Any]:
    if not isinstance(inspector_version, str) or not re.fullmatch(r"[a-z0-9][a-z0-9._-]{0,127}", inspector_version):
        raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_INVALID"], "inspector.version", "Use a frozen inspector identity.")
    partial_before = _snapshot_partial_metadata(partial_path)
    archive_before = _snapshot_regular_metadata(archive_path, "quarantine.archive")
    old_proposal_sha = _verify_old_wave01a_proposal(old_proposal_path, wave_source, source_id)
    if old_proposal_sha != wave_source["wave01a_proposal_sha256"]:
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_CONFLICT"],
            "wave01a.proposal_sha256",
            "Retain the frozen Wave 01A proposal exactly; do not replace historical evidence.",
        )
    wave01a_manifest_sha = _sha256_checked_in_file(
        _managed_workspace_root() / "workers" / "instrument-render" / "intake" / WAVE01A_MANIFEST_NAME,
        "wave01a.manifest",
    )
    manifest_sha = intake_core.sha256_canonical(manifest)
    registry_sha = intake_core.sha256_canonical(registry)
    registry_source_sha = intake_core.sha256_canonical(registry_source)
    archive_sha, archive_bytes, analysis = _inspect_exact_archive(
        archive_path=archive_path,
        source=registry_source,
        expected_sha256=wave_source["archive_sha256"],
        expected_bytes=wave_source["archive_bytes"],
    )
    proposal = _build_subset_proposal(
        source_id=source_id,
        archive_sha256=archive_sha,
        archive_bytes=archive_bytes,
        manifest=manifest,
        wave01a_manifest_sha=wave01a_manifest_sha,
        wave01b_manifest_sha=manifest_sha,
        registry=registry,
        registry_sha=registry_sha,
        registry_source_sha=registry_source_sha,
        wave_source=wave_source,
        inspector_version=inspector_version,
        analysis=analysis,
    )
    _validate_subset_proposal(proposal)

    def precommit_check() -> None:
        if _snapshot_regular_metadata(archive_path, "quarantine.archive") != archive_before:
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["QUARANTINE_UNSAFE"],
                "quarantine.archive",
                "The archive identity changed immediately before proposal publication.",
            )
        if _verify_old_wave01a_proposal(old_proposal_path, wave_source, source_id) != old_proposal_sha:
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_CONFLICT"],
                "wave01a.proposal_sha256",
                "The frozen Wave 01A proposal changed immediately before publication.",
            )
        if _sha256_checked_in_file(
            _managed_workspace_root() / "workers" / "instrument-render" / "intake" / WAVE01A_MANIFEST_NAME,
            "wave01a.manifest",
        ) != wave01a_manifest_sha:
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_CONFLICT"],
                "wave01a.manifest",
                "The frozen Wave 01A manifest changed immediately before publication.",
            )
        if strict_production:
            current_manifest = load_wave01b_manifest()
            current_registry = intake_core.load_registry()
            try:
                intake_core.validate_registry(current_registry)
            except intake_core.MaterialIntakeError as error:
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["REGISTRY_CONFLICT"],
                    "registry",
                    "The registry became invalid immediately before publication.",
                ) from error
            current_source = next(
                (item for item in current_registry["sources"] if item["source_id"] == source_id),
                None,
            )
            if (
                intake_core.sha256_canonical(current_manifest) != manifest_sha
                or intake_core.sha256_canonical(current_registry) != registry_sha
                or not isinstance(current_source, Mapping)
                or intake_core.sha256_canonical(current_source) != registry_source_sha
            ):
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["PROPOSAL_CONFLICT"],
                    "proposal.precommit_identity",
                    "Manifest or registry identity changed immediately before publication.",
                )
        elif (
            intake_core.sha256_canonical(manifest) != manifest_sha
            or intake_core.sha256_canonical(registry) != registry_sha
            or intake_core.sha256_canonical(registry_source) != registry_source_sha
        ):
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_CONFLICT"],
                "proposal.precommit_identity",
                "Fixture manifest or registry identity changed immediately before publication.",
            )
        if _snapshot_partial_metadata(partial_path) != partial_before:
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["QUARANTINE_UNSAFE"],
                "quarantine.retained_partial",
                "The retained partial changed immediately before publication.",
            )

    proposal_path, idempotent = _write_subset_proposal(
        proposal_root,
        proposal,
        precommit_check=precommit_check,
    )
    partial_after = _snapshot_partial_metadata(partial_path)
    if partial_before != partial_after:
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["QUARANTINE_UNSAFE"],
            "quarantine.retained_partial",
            "The retained partial changed during read-only inspection; do not continue.",
        )
    return {
        "source_id": source_id,
        "status": proposal["status"],
        "proposal_relative": proposal_path.name,
        "proposal_idempotent": idempotent,
        "archive_sha256": archive_sha,
        "archive_bytes_read": archive_bytes,
        "partial_metadata_unchanged": True,
        "strict_production": strict_production,
    }


def _resolve_wave01b_source(
    source_id: Any,
    *,
    manifest_override: Mapping[str, Any] | None = None,
    registry_override: Mapping[str, Any] | None = None,
    strict_frozen: bool = True,
) -> tuple[dict[str, Any], dict[str, Any], Mapping[str, Any], Mapping[str, Any]]:
    if not isinstance(source_id, str) or source_id not in WAVE01B_SOURCE_IDS:
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["SOURCE_NOT_ALLOWLISTED"],
            "source_id",
            "Use exactly one of the six frozen Wave 01B source IDs.",
        )
    manifest = dict(manifest_override) if manifest_override is not None else load_wave01b_manifest()
    if manifest_override is not None:
        _validate_wave01b_manifest(manifest, strict_frozen=strict_frozen)
    registry = dict(registry_override) if registry_override is not None else intake_core.load_registry()
    try:
        intake_core.validate_registry(registry)
    except intake_core.MaterialIntakeError as error:
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["REGISTRY_CONFLICT"],
            "registry",
            "Use the unchanged strict Batch 4A registry for read-only inspection.",
        ) from error
    wave_sources = manifest["sources"]
    wave_source = next((item for item in wave_sources if item["source_id"] == source_id), None)
    registry_source = next((item for item in registry["sources"] if item["source_id"] == source_id), None)
    if not isinstance(wave_source, Mapping) or not isinstance(registry_source, Mapping):
        raise MaterialArchiveSubsetError(SUBSET_CODES["SOURCE_NOT_ALLOWLISTED"], "source_id", "Use a frozen source present in both contracts.")
    if (
        registry_source["status"] != "candidate_only"
        or registry_source["acquisition_state"] != "not_acquired"
        or registry_source["readiness"] != "inspection_only"
        or registry_source["acquisition_policy"]["enabled"] is not False
        or registry_source["expected_archive_sha256"] is not None
        or registry_source["expected_archive_bytes"] is not None
    ):
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["REGISTRY_CONFLICT"],
            "registry.state",
            "Wave 01B may inspect only the unchanged zero-admission registry state.",
        )
    return manifest, registry, wave_source, registry_source


def _validate_wave01b_manifest(value: Any, *, strict_frozen: bool) -> None:
    try:
        _validate_against_local_schema(value, WAVE01B_MANIFEST_SCHEMA)
        if not isinstance(value, Mapping):
            raise ContractValidationError("$", "manifest must be an object")
        if (
            value["wave_id"] != WAVE01B_ID
            or value["purpose"] != WAVE01B_PURPOSE
            or value["inspector_version"] != INSPECTOR_VERSION
            or value["limits_version"] != LIMITS_VERSION
            or tuple(item["source_id"] for item in value["sources"]) != WAVE01B_SOURCE_IDS
        ):
            raise ContractValidationError("$", "manifest identity is not the frozen Wave 01B identity")
        if strict_frozen and tuple(dict(item) for item in value["sources"]) != _FROZEN_SOURCES:
            raise ContractValidationError("$.sources", "manifest source identities differ from checked-in production constants")
    except (ContractValidationError, KeyError, TypeError, ValueError) as error:
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["MANIFEST_INVALID"],
            "wave01b.manifest",
            "Use the exact checked-in six-source Wave 01B manifest.",
        ) from error


def _inspect_exact_archive(
    *,
    archive_path: Path,
    source: Mapping[str, Any],
    expected_sha256: str,
    expected_bytes: int,
) -> tuple[str, int, dict[str, Any]]:
    _assert_safe_regular_file(archive_path, "quarantine.archive")
    before = os.lstat(archive_path)
    descriptor = _open_regular_readonly(archive_path, "quarantine.archive")
    try:
        opened = os.fstat(descriptor)
        if not stat_module.S_ISREG(opened.st_mode) or opened.st_dev != before.st_dev or opened.st_ino != before.st_ino:
            raise MaterialArchiveSubsetError(SUBSET_CODES["QUARANTINE_UNSAFE"], "quarantine.archive", "The archive changed while being opened.")
        digest = hashlib.sha256()
        total = 0
        with os.fdopen(descriptor, "rb", closefd=False) as archive_file:
            while True:
                chunk = archive_file.read(ENTRY_READ_CHUNK_BYTES)
                if not chunk:
                    break
                total += len(chunk)
                if total > expected_bytes:
                    raise MaterialArchiveSubsetError(SUBSET_CODES["ARCHIVE_MISMATCH"], "archive.bytes", "The archive exceeds its frozen byte identity.")
                digest.update(chunk)
            if total != expected_bytes or digest.hexdigest() != expected_sha256:
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["ARCHIVE_MISMATCH"],
                    "archive.sha256",
                    "Use the exact frozen SHA-named quarantine ZIP; do not substitute archive bytes.",
                )
            archive_file.seek(0)
            try:
                with zipfile.ZipFile(archive_file, "r") as archive:
                    analysis = _inspect_verified_zip(archive, source)
            except zipfile.BadZipFile as error:
                raise MaterialArchiveSubsetError(SUBSET_CODES["ARCHIVE_UNSAFE"], "archive.zip", "The exact archive is not a safe readable ZIP.") from error
    finally:
        try:
            os.close(descriptor)
        except OSError:
            pass
    after = os.lstat(archive_path)
    if after.st_dev != before.st_dev or after.st_ino != before.st_ino or after.st_size != before.st_size:
        raise MaterialArchiveSubsetError(SUBSET_CODES["QUARANTINE_UNSAFE"], "quarantine.archive", "The archive changed during read-only inspection.")
    return expected_sha256, expected_bytes, analysis


def _inspect_verified_zip(archive: zipfile.ZipFile, source: Mapping[str, Any]) -> dict[str, Any]:
    deadline = time.monotonic() + INSPECTION_DEADLINE_SECONDS
    abort = intake_core.AbortContext(deadline_monotonic=deadline, cancel_event=threading.Event())
    infos = archive.infolist()
    if not infos:
        raise MaterialArchiveSubsetError(SUBSET_CODES["ARCHIVE_UNSAFE"], "archive.entries", "An archive must have a non-empty central directory.")
    limits = source["limits"]
    if len(infos) > limits["max_entries"]:
        raise MaterialArchiveSubsetError(SUBSET_CODES["ARCHIVE_UNSAFE"], "archive.entries", "The central directory exceeds the frozen entry budget.")

    records: dict[str, _EntryRecord] = {}
    directories: list[dict[str, Any]] = []
    rejected_entries: list[dict[str, Any]] = []
    blockers: list[dict[str, Any]] = []
    seen_nfc: dict[str, str] = {}
    seen_casefold: dict[str, str] = {}
    path_kinds: dict[str, str] = {}
    raw_directory_entry_count = 0
    raw_non_directory_entry_count = 0
    compressed_bytes = 0
    unpacked_bytes = 0
    max_depth = 1

    for central_index, info in enumerate(infos):
        abort.check()
        raw_name = getattr(info, "orig_filename", info.filename)
        if raw_name != info.filename:
            raise MaterialArchiveSubsetError(SUBSET_CODES["ARCHIVE_UNSAFE"], "archive.path", "Embedded-NUL archive names are forbidden.")
        is_directory = info.is_dir()
        if is_directory:
            raw_directory_entry_count += 1
        else:
            raw_non_directory_entry_count += 1
        compressed_bytes += int(info.compress_size)
        unpacked_bytes += int(info.file_size)
        try:
            normalized_path = _validate_entry_path(raw_name, limits, is_directory=is_directory)
        except _ArchiveContentBlocked as error:
            raise MaterialArchiveSubsetError(SUBSET_CODES["ARCHIVE_UNSAFE"], error.field, "The ZIP central-directory path is unsafe.") from error
        entry_depth = len(normalized_path.split("/"))
        max_depth = max(max_depth, entry_depth)
        nfc_name = unicodedata.normalize("NFC", normalized_path)
        casefold_name = nfc_name.casefold()
        if nfc_name in seen_nfc or casefold_name in seen_casefold:
            _append_rejected_central_entry(
                rejected_entries,
                blockers,
                central_index=central_index,
                entry_kind="directory" if is_directory else "non_directory",
                relative_path=normalized_path,
                compressed_bytes=int(info.compress_size),
                unpacked_bytes=int(info.file_size),
                depth=entry_depth,
                field="archive.path_collision",
                blocker_relative_path=raw_name,
            )
            continue
        seen_nfc[nfc_name] = raw_name
        seen_casefold[casefold_name] = raw_name
        if normalized_path in path_kinds:
            _append_rejected_central_entry(
                rejected_entries,
                blockers,
                central_index=central_index,
                entry_kind="directory" if is_directory else "non_directory",
                relative_path=normalized_path,
                compressed_bytes=int(info.compress_size),
                unpacked_bytes=int(info.file_size),
                depth=entry_depth,
                field="archive.path_collision",
                blocker_relative_path=raw_name,
            )
            continue
        if is_directory:
            try:
                metadata_kind = _validate_directory_metadata(info)
            except _ArchiveContentBlocked as error:
                _append_rejected_central_entry(
                    rejected_entries,
                    blockers,
                    central_index=central_index,
                    entry_kind="directory",
                    relative_path=normalized_path,
                    compressed_bytes=int(info.compress_size),
                    unpacked_bytes=int(info.file_size),
                    depth=entry_depth,
                    field=error.field,
                    blocker_relative_path=raw_name,
                )
                continue
            path_kinds[normalized_path] = "directory"
            directories.append(
                {
                    "central_index": central_index,
                    "relative_path": raw_name,
                    "metadata_kind": metadata_kind,
                    "external_attr": int(info.external_attr),
                    "flag_bits": int(info.flag_bits),
                }
            )
            continue
        try:
            _validate_regular_entry_metadata(info, normalized_path, source)
        except _ArchiveContentBlocked as error:
            # A safe spelled regular path can still be represented as forbidden
            # while all other entries are hashed.  Unsafe paths above never get
            # serialized into a proposal.
            category = "forbidden"
            _append_blocker(blockers, "MATERIAL_WAVE01B_ARCHIVE_UNSAFE", error.field, raw_name)
        else:
            category = _initial_entry_category(normalized_path)
            if category == "forbidden":
                _append_blocker(blockers, "MATERIAL_WAVE01B_ARCHIVE_UNSAFE", "archive.extension", raw_name)
        path_kinds[normalized_path] = "file"
        records[normalized_path] = _EntryRecord(
            central_index=central_index,
            info=info,
            relative_path=normalized_path,
            suffix=_suffix(normalized_path),
            category=category,
        )
    if compressed_bytes > limits["max_archive_bytes"] or unpacked_bytes > limits["max_unpacked_bytes"]:
        _append_blocker(blockers, "MATERIAL_WAVE01B_ARCHIVE_UNSAFE", "archive.total_size", None)

    for path, kind in path_kinds.items():
        parts = path.split("/")
        for depth in range(1, len(parts)):
            parent = "/".join(parts[:depth])
            if path_kinds.get(parent) == "file":
                _append_blocker(blockers, "MATERIAL_WAVE01B_ARCHIVE_UNSAFE", "archive.parent_file", path)

    for record in records.values():
        if record.info.file_size > limits["max_file_bytes"]:
            _append_blocker(blockers, "MATERIAL_WAVE01B_ARCHIVE_UNSAFE", "archive.file_size", record.relative_path)
        if record.info.file_size > 0 and record.info.file_size / max(1, record.info.compress_size) > limits["max_compression_ratio"]:
            _append_blocker(blockers, "MATERIAL_WAVE01B_ARCHIVE_UNSAFE", "archive.compression_ratio", record.relative_path)

    # Only content that this closed inspector is permitted to parse is held in
    # memory.  SFZ and uniquely named license/README candidates retain the
    # existing 1 MiB bound; Amendment 02 GUI sidecars use a separate 4 KiB
    # bound.  All other text remains raw-hashed metadata, never an unbounded
    # text cache.
    text_limits: dict[str, int] = {}
    for path, record in records.items():
        basename = record.relative_path.rsplit("/", 1)[-1].casefold()
        if record.suffix == ".sfz" or (record.category == "legal_metadata" and basename in (_LICENSE_BASENAMES | _README_BASENAMES)):
            text_limits[path] = MAX_TEXT_BYTES
        elif record.category == "excluded_ancillary" and _is_swirly_picture_sidecar_path(path):
            text_limits[path] = GUI_SIDECAR_MAX_BYTES
    for record in sorted(records.values(), key=lambda value: value.relative_path):
        abort.check()
        try:
            _stream_entry_and_hash(archive, record, capture_limit=text_limits.get(record.relative_path), abort=abort)
        except _ArchiveContentBlocked as error:
            _append_blocker(blockers, "MATERIAL_WAVE01B_ARCHIVE_UNSAFE", error.field, error.relative_path or record.relative_path)
            record.category = "forbidden"

    for record in sorted(records.values(), key=lambda value: value.relative_path):
        if record.category != "excluded_ancillary" or not _is_swirly_picture_sidecar_path(record.relative_path):
            continue
        try:
            _validate_swirly_picture_sidecar(record)
        except _ArchiveContentBlocked as error:
            _append_blocker(blockers, "MATERIAL_WAVE01B_ARCHIVE_UNSAFE", error.field, record.relative_path)
            record.category = "forbidden"

    # Strict RIFF/RF64 PCM inspection is deliberately the existing parser,
    # operating over a ZIP member stream and never an extracted file.
    for record in sorted(records.values(), key=lambda value: value.relative_path):
        if record.category != "runtime_candidate" or record.suffix != ".wav":
            continue
        try:
            with archive.open(record.info, "r") as stream:
                intake_core._probe_wav_stream(stream, int(record.bytes or 0), record.relative_path, abort)
        except (intake_core.MaterialIntakeError, zipfile.BadZipFile, OSError) as error:
            _append_blocker(blockers, "MATERIAL_WAVE01B_ARCHIVE_UNSAFE", "sample.header", record.relative_path)
            record.category = "forbidden"

    sfz = _inspect_sfz_from_member_text(records, source, abort)
    parser_sample_relations = sfz.pop("_parser_sample_relations")
    raw_non_wav_evidence, raw_evidence_blockers, static_include_contexts = _scan_raw_non_wav_reference_evidence(
        records,
        parser_sample_relations,
        abort,
    )
    # Keep the scanner's canonical evidence-only output separate from the
    # per-dependency projection.  The standalone semantic validator can then
    # prove the two serialized views are bidirectionally identical, while a
    # real archive inspection still re-derives this array from captured SFZ
    # text on every run.
    sfz["raw_non_wav_reference_evidence"] = raw_non_wav_evidence
    sfz["static_include_contexts"] = static_include_contexts
    if raw_evidence_blockers:
        sfz["status"] = "blocked"
        for blocker in raw_evidence_blockers:
            _append_blocker(sfz["blockers"], blocker["code"], blocker["field"], blocker["relative_path"])
        sfz["blockers"].sort(key=lambda item: (item["field"], item["relative_path"] or "", item["code"]))
    # Orphan WAVs are still fully header-validated above.  Their explicit
    # state makes it impossible for a reviewer to mistake archive presence for
    # SFZ closure membership.
    for record in records.values():
        if record.category == "runtime_candidate" and record.suffix == ".wav" and record.reference_state is None:
            record.reference_state = "orphan"
    unsupported_by_path = _unsupported_dependencies(records, sfz["references"], raw_non_wav_evidence)
    sfz["non_wav_evidence"] = _summarize_non_wav_evidence(unsupported_by_path)
    root_layout = _derive_root_layout(
        [
            {
                "relative_path": record.relative_path,
            }
            for record in records.values()
        ],
        directories,
        rejected_entries,
    )
    license_evidence = _inspect_license_evidence(records)
    return {
        "central_directory": {
            "entry_count": len(infos),
            "non_directory_entry_count": raw_non_directory_entry_count,
            "directory_entry_count": raw_directory_entry_count,
            "accepted_non_directory_entry_count": len(records),
            "accepted_directory_entry_count": len(directories),
            "rejected_entry_count": len(rejected_entries),
            "rejected_entries": sorted(rejected_entries, key=lambda item: item["central_index"]),
            "compressed_bytes": compressed_bytes,
            "unpacked_bytes": unpacked_bytes,
            "max_depth": max_depth,
        },
        "validated_directory_metadata": sorted(directories, key=lambda item: item["relative_path"]),
        "root_layout": root_layout,
        "records": records,
        "sfz": sfz,
        "unsupported": unsupported_by_path,
        "license_evidence": license_evidence,
        "forbidden_blockers": sorted(blockers, key=lambda item: (item["field"], item["relative_path"] or "", item["code"])),
    }


def _validate_entry_path(name: str, limits: Mapping[str, Any], *, is_directory: bool) -> str:
    if not isinstance(name, str) or not name:
        raise _ArchiveContentBlocked("archive.path")
    if is_directory:
        if not name.endswith("/") or name == "/" or name.endswith("//"):
            raise _ArchiveContentBlocked("archive.directory_entry")
        normalized = name[:-1]
    else:
        if name.endswith("/"):
            raise _ArchiveContentBlocked("archive.directory_entry")
        normalized = name
    try:
        intake_core._validate_archive_entry_name(normalized, limits)
    except intake_core.MaterialIntakeError as error:
        raise _ArchiveContentBlocked(error.field, name) from error
    return normalized


def _validate_directory_metadata(info: zipfile.ZipInfo) -> str:
    if info.compress_size != 0 or info.file_size != 0 or info.CRC != 0 or (info.flag_bits & 0x9):
        raise _ArchiveContentBlocked("archive.directory_metadata")
    if int(info.external_attr) & 0x400:
        raise _ArchiveContentBlocked("archive.reparse_entry")
    unix_mode = info.external_attr >> 16
    unix_type = stat_module.S_IFMT(unix_mode)
    dos_directory = bool(info.external_attr & 0x10)
    if unix_type == stat_module.S_IFLNK:
        raise _ArchiveContentBlocked("archive.link_entry")
    if unix_type not in {0, stat_module.S_IFDIR}:
        raise _ArchiveContentBlocked("archive.special_entry")
    if unix_type != stat_module.S_IFDIR and not dos_directory:
        raise _ArchiveContentBlocked("archive.directory_metadata")
    if unix_type == stat_module.S_IFDIR and dos_directory:
        return "unix_and_dos_directory"
    if unix_type == stat_module.S_IFDIR:
        return "unix_directory"
    return "dos_directory"


def _validate_regular_entry_metadata(info: zipfile.ZipInfo, path: str, source: Mapping[str, Any]) -> None:
    if int(info.external_attr) & 0x400:
        raise _ArchiveContentBlocked("archive.reparse_entry", path)
    try:
        intake_core._validate_zip_info_type(info)
    except intake_core.MaterialIntakeError as error:
        raise _ArchiveContentBlocked(error.field, path) from error
    if info.flag_bits & 0x1:
        raise _ArchiveContentBlocked("archive.encryption", path)
    if info.compress_type not in {zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED}:
        raise _ArchiveContentBlocked("archive.compression", path)
    suffix = _suffix(path)
    if suffix in intake_core._SCRIPT_OR_EXECUTABLE_SUFFIXES:
        raise _ArchiveContentBlocked("archive.executable_entry", path)
    if path.casefold().endswith(intake_core._NESTED_ARCHIVE_SUFFIXES):
        raise _ArchiveContentBlocked("archive.nested_archive", path)
    if info.file_size > source["limits"]["max_file_bytes"]:
        raise _ArchiveContentBlocked("archive.file_size", path)


def _initial_entry_category(path: str) -> str:
    suffix = _suffix(path)
    basename = path.rsplit("/", 1)[-1].casefold()
    components = [component.casefold() for component in path.split("/")[:-1]]
    if suffix in {".sfz", ".wav"}:
        return "runtime_candidate"
    if suffix in _NON_WAV_AUDIO_SUFFIXES:
        return "unsupported_runtime_dependency"
    if basename in _LICENSE_BASENAMES or basename in _README_BASENAMES:
        return "legal_metadata"
    if _is_swirly_picture_sidecar_path(path):
        return "excluded_ancillary"
    if suffix in {".txt", ".md"}:
        return "legal_metadata"
    if suffix == ".xml" and ("gui" in components or basename.endswith(".bank.xml")):
        return "excluded_ancillary"
    if suffix == ".png" and _is_gui_png_path(path):
        return "excluded_ancillary"
    if suffix == ".pdf" or suffix in _KONTAKT_SUFFIXES:
        return "excluded_ancillary"
    return "forbidden"


def _is_gui_png_path(path: str) -> bool:
    components = path.split("/")
    folded_components = [component.casefold() for component in components[:-1]]
    if "gui" in folded_components:
        return True
    return len(components) == 3 and components[0] == "Resources" and components[1] == "pictures" and _suffix(path) == ".png"


def _is_swirly_picture_sidecar_path(path: str) -> bool:
    components = path.split("/")
    if len(components) != 3 or components[0] != "Resources" or components[1] != "pictures":
        return False
    basename = components[2]
    if not basename.endswith(".txt"):
        return False
    folded_path = path.casefold()
    return not any(token in folded_path for token in _GUI_SIDECAR_LEGAL_TOKENS)


def _stream_entry_and_hash(
    archive: zipfile.ZipFile,
    record: _EntryRecord,
    *,
    capture_limit: int | None,
    abort: intake_core.AbortContext,
) -> None:
    digest = hashlib.sha256()
    total = 0
    prefix = bytearray()
    collected = bytearray()
    too_large = False
    try:
        with archive.open(record.info, "r") as stream:
            while True:
                abort.check()
                chunk = stream.read(ENTRY_READ_CHUNK_BYTES)
                if not chunk:
                    break
                if len(chunk) > ENTRY_READ_CHUNK_BYTES:
                    raise _ArchiveContentBlocked("archive.entry_chunk", record.relative_path)
                total += len(chunk)
                if total > record.info.file_size:
                    raise _ArchiveContentBlocked("archive.entry_bytes", record.relative_path)
                digest.update(chunk)
                if len(prefix) < len(intake_core.LFS_POINTER_PREFIX):
                    prefix.extend(chunk[: len(intake_core.LFS_POINTER_PREFIX) - len(prefix)])
                if capture_limit is not None and not too_large:
                    remaining = capture_limit + 1 - len(collected)
                    collected.extend(chunk[:remaining])
                    if len(collected) > capture_limit:
                        too_large = True
    except zipfile.BadZipFile as error:
        raise _ArchiveContentBlocked("archive.crc", record.relative_path) from error
    if total != record.info.file_size:
        raise _ArchiveContentBlocked("archive.entry_bytes", record.relative_path)
    record.sha256 = digest.hexdigest()
    record.bytes = total
    if bytes(prefix).startswith(intake_core.LFS_POINTER_PREFIX):
        raise _ArchiveContentBlocked("archive.git_lfs_pointer", record.relative_path)
    if capture_limit is not None:
        record.text_too_large = too_large
        record.text_bytes = None if too_large else bytes(collected)


def _validate_swirly_picture_sidecar(record: _EntryRecord) -> None:
    """Validate the Amendment 02 4 KiB text-sidecar grammar without parsing it."""

    if (
        record.bytes is None
        or record.bytes < 1
        or record.bytes > GUI_SIDECAR_MAX_BYTES
        or record.text_too_large
        or record.text_bytes is None
    ):
        raise _ArchiveContentBlocked("archive.gui_sidecar_bytes", record.relative_path)
    raw = record.text_bytes
    if any(raw.startswith(prefix) for prefix in _GUI_SIDECAR_BINARY_PREFIXES):
        raise _ArchiveContentBlocked("archive.gui_sidecar_binary", record.relative_path)
    if raw.startswith(intake_core.LFS_POINTER_PREFIX):
        raise _ArchiveContentBlocked("archive.git_lfs_pointer", record.relative_path)
    try:
        text = raw.decode("utf-8", errors="strict")
    except UnicodeDecodeError as error:
        raise _ArchiveContentBlocked("archive.gui_sidecar_utf8", record.relative_path) from error
    if any((ord(character) < 32 and character not in "\t\n\r") or 127 <= ord(character) <= 159 for character in text):
        raise _ArchiveContentBlocked("archive.gui_sidecar_control", record.relative_path)
    folded = text.casefold()
    if _GUI_SIDECAR_URL_RE.search(text):
        raise _ArchiveContentBlocked("archive.gui_sidecar_url", record.relative_path)
    if _GUI_SIDECAR_ABSOLUTE_PATH_RE.search(text):
        raise _ArchiveContentBlocked("archive.gui_sidecar_absolute_path", record.relative_path)
    if any(marker in folded for marker in _GUI_SIDECAR_SCRIPT_MARKERS):
        raise _ArchiveContentBlocked("archive.gui_sidecar_script", record.relative_path)


def _inspect_sfz_from_member_text(
    records: Mapping[str, _EntryRecord],
    source: Mapping[str, Any],
    abort: intake_core.AbortContext,
) -> dict[str, Any]:
    sfz_paths = sorted(path for path, record in records.items() if record.category == "runtime_candidate" and record.suffix == ".sfz")
    references: list[dict[str, Any]] = []
    reference_keys: set[tuple[Any, ...]] = set()
    blockers: list[dict[str, Any]] = []
    patches: list[dict[str, Any]] = []
    parser_sample_relations: dict[tuple[str, int, int], dict[str, Any]] = {}
    if not sfz_paths:
        _append_blocker(blockers, "MATERIAL_WAVE01B_SFZ_CLOSURE_BLOCKED", "sfz.none", None)
        return {
            "status": "blocked",
            "root_patch_count": 0,
            "patches": patches,
            "references": references,
            "blockers": blockers,
            "_parser_sample_relations": parser_sample_relations,
        }
    file_paths = set(records)
    casefold_paths = {unicodedata.normalize("NFC", path).casefold(): path for path in file_paths}
    facts_by_path: dict[str, dict[str, Any]] = {}
    for sfz_path in sfz_paths:
        try:
            facts = _parse_one_sfz_member(
                sfz_path=sfz_path,
                records=records,
                file_paths=file_paths,
                casefold_paths=casefold_paths,
                source=source,
                abort=abort,
                references=references,
                reference_keys=reference_keys,
                parser_sample_relations=parser_sample_relations,
            )
        except _SfzClosureBlocked as error:
            _append_blocker(blockers, "MATERIAL_WAVE01B_SFZ_CLOSURE_BLOCKED", error.field, error.relative_path or sfz_path)
            continue
        facts_by_path[sfz_path] = facts
    patch_paths = set(facts_by_path)
    all_include_targets = {
        target
        for facts in facts_by_path.values()
        for target in facts["include_targets"]
    }
    root_paths = sorted(patch_paths - all_include_targets)
    if patch_paths and not root_paths:
        _append_blocker(blockers, "MATERIAL_WAVE01B_SFZ_CLOSURE_BLOCKED", "sfz.include_cycle", None)
    for sfz_path in sorted(facts_by_path):
        facts = facts_by_path[sfz_path]
        patches.append(
            {
                "sfz_path": sfz_path,
                "is_root_patch": sfz_path in root_paths,
                "region_count": facts["region_count"],
                "sample_reference_count": len(facts["sample_relation_keys"]),
                "include_targets": sorted(facts["include_targets"]),
                "sample_paths": sorted(facts["sample_paths"]),
            }
        )
    if root_paths and not any(item["sample_reference_count"] > 0 for item in patches if item["is_root_patch"]):
        _append_blocker(blockers, "MATERIAL_WAVE01B_SFZ_CLOSURE_BLOCKED", "sfz.sample", None)
    return {
        "status": "blocked" if blockers else "complete",
        "root_patch_count": len(root_paths),
        "patches": patches,
        "references": sorted(references, key=_sfz_reference_sort_key),
        "blockers": sorted(blockers, key=lambda item: (item["field"], item["relative_path"] or "")),
        "_parser_sample_relations": parser_sample_relations,
    }


def _parse_one_sfz_member(
    *,
    sfz_path: str,
    records: Mapping[str, _EntryRecord],
    file_paths: set[str],
    casefold_paths: Mapping[str, str],
    source: Mapping[str, Any],
    abort: intake_core.AbortContext,
    references: list[dict[str, Any]],
    reference_keys: set[tuple[Any, ...]],
    parser_sample_relations: dict[tuple[str, int, int], dict[str, Any]],
) -> dict[str, Any]:
    facts = {
        "include_targets": set(),
        "sample_paths": set(),
        "sample_relation_keys": set(),
        "region_count": 0,
    }
    active: set[str] = set()
    macros: dict[str, str] = {}
    include_count = 0
    limits = source["limits"]

    def resolve_existing(path: str, *, field: str) -> _EntryRecord:
        if path in file_paths:
            return records[path]
        if unicodedata.normalize("NFC", path).casefold() in casefold_paths:
            raise _SfzClosureBlocked(f"{field}_case", path)
        raise _SfzClosureBlocked(f"{field}_missing", path)

    def parse_file(current_path: str, depth: int) -> None:
        nonlocal include_count
        abort.check()
        if depth > limits["max_sfz_include_depth"]:
            raise _SfzClosureBlocked("sfz.include_depth", current_path)
        if current_path in active:
            raise _SfzClosureBlocked("sfz.include_cycle", current_path)
        record = resolve_existing(current_path, field="sfz.include")
        if record.category != "runtime_candidate" or record.suffix != ".sfz":
            raise _SfzClosureBlocked("sfz.include_extension", current_path)
        if record.text_too_large or record.text_bytes is None:
            raise _SfzClosureBlocked("sfz.text_bytes", current_path)
        try:
            text = record.text_bytes.decode("utf-8", errors="strict")
        except UnicodeDecodeError as error:
            raise _SfzClosureBlocked("sfz.text", current_path) from error
        active.add(current_path)
        try:
            default_path = ""
            current_section: str | None = None
            for source_line, raw_line in enumerate(text.splitlines(), start=1):
                abort.check()
                line = raw_line.split("//", 1)[0].strip()
                if not line:
                    continue
                include_match = intake_core._INCLUDE_RE.fullmatch(line)
                if include_match:
                    include_count += 1
                    if include_count > limits["max_sfz_include_count"]:
                        raise _SfzClosureBlocked("sfz.include_count", current_path)
                    try:
                        include_value = intake_core._expand_static_macros(include_match.group(1), macros)
                        include_path = intake_core._resolve_sfz_reference(current_path, "", include_value, "sfz.include")
                    except intake_core.MaterialIntakeError as error:
                        raise _SfzClosureBlocked(error.field, current_path) from error
                    reference = {
                        "source_sfz": current_path,
                        "source_line": source_line,
                        "reference_kind": "include",
                        "requested": include_value,
                        "resolved_path": include_path,
                        "target_category": None,
                        "target_entry_sha256": None,
                        "target_entry_bytes": None,
                        "target_runtime_format": None,
                        "parser_verification": "invalid",
                        "state": "invalid",
                    }
                    try:
                        target = resolve_existing(include_path, field="sfz.include")
                    except _SfzClosureBlocked:
                        reference["state"] = "missing"
                        reference["parser_verification"] = "missing"
                        _append_sfz_reference(references, reference_keys, reference)
                        raise
                    reference["target_category"] = target.category
                    _add_sfz_reference_target(reference, target, parser_verification="blocked")
                    if _suffix(include_path) != ".sfz" or target.category != "runtime_candidate":
                        _append_sfz_reference(references, reference_keys, reference)
                        field = "sfz.include_extension" if _suffix(include_path) != ".sfz" else "sfz.include_target"
                        raise _SfzClosureBlocked(field, include_path)
                    reference["state"] = "resolved"
                    reference["parser_verification"] = "not_applicable"
                    _append_sfz_reference(references, reference_keys, reference)
                    facts["include_targets"].add(include_path)
                    parse_file(include_path, depth + 1)
                    continue
                define_match = intake_core._DEFINE_RE.fullmatch(line)
                if define_match:
                    macro_value = define_match.group(2) if define_match.group(2) is not None else define_match.group(3)
                    if macro_value is None:
                        raise _SfzClosureBlocked("sfz.macro", current_path)
                    try:
                        expanded = intake_core._expand_static_macros(macro_value, macros)
                        intake_core._validate_relative_reference(expanded, "sfz.macro")
                    except intake_core.MaterialIntakeError as error:
                        raise _SfzClosureBlocked(error.field, current_path) from error
                    macros[define_match.group(1)] = expanded
                    continue
                if line.startswith("#"):
                    raise _SfzClosureBlocked("sfz.preprocessor", current_path)
                try:
                    current_section, headers, opcodes = intake_core._tokenize_sfz_statement(line, current_section, abort)
                except intake_core.MaterialIntakeError as error:
                    raise _SfzClosureBlocked(error.field, current_path) from error
                facts["region_count"] += sum(1 for header in headers if header == "region")
                sample_ordinal = 0
                for key, raw_value, section in opcodes:
                    abort.check()
                    try:
                        value = intake_core._expand_static_macros(raw_value, macros)
                    except intake_core.MaterialIntakeError as error:
                        raise _SfzClosureBlocked(error.field, current_path) from error
                    if "$" in value:
                        raise _SfzClosureBlocked("sfz.dynamic_value", current_path)
                    if key == "default_path":
                        if section != "control":
                            raise _SfzClosureBlocked("sfz.default_path_section", current_path)
                        default_path = value.rstrip("/")
                        try:
                            intake_core._validate_relative_reference(default_path, "sfz.default_path", allow_empty=True)
                        except intake_core.MaterialIntakeError as error:
                            raise _SfzClosureBlocked(error.field, current_path) from error
                        continue
                    if key == "sample":
                        sample_ordinal += 1
                        if section != "region":
                            raise _SfzClosureBlocked("sfz.sample_section", current_path)
                        try:
                            sample_path = intake_core._resolve_sfz_reference(current_path, default_path, value, "sfz.sample")
                        except intake_core.MaterialIntakeError as error:
                            raise _SfzClosureBlocked(error.field, current_path) from error
                        reference = {
                            "source_sfz": current_path,
                            "source_line": source_line,
                            "reference_kind": "sample",
                            "requested": value,
                            "resolved_path": sample_path,
                            "target_category": None,
                            "target_entry_sha256": None,
                            "target_entry_bytes": None,
                            "target_runtime_format": None,
                            "parser_verification": "invalid",
                            "state": "invalid",
                        }
                        try:
                            target = resolve_existing(sample_path, field="sfz.sample")
                        except _SfzClosureBlocked:
                            reference["state"] = "missing"
                            reference["parser_verification"] = "missing"
                            _append_sfz_reference(references, reference_keys, reference)
                            parser_sample_relations[(current_path, source_line, sample_ordinal)] = dict(reference)
                            raise
                        reference["target_category"] = target.category
                        _add_sfz_reference_target(reference, target, parser_verification="blocked")
                        if target.category == "runtime_candidate" and target.suffix == ".wav":
                            reference["state"] = "resolved"
                            reference["parser_verification"] = "validated_wav"
                            target.reference_state = "referenced"
                        elif target.category == "unsupported_runtime_dependency":
                            reference["state"] = "unsupported_runtime_dependency"
                            reference["parser_verification"] = "unsupported_runtime_dependency"
                        elif target.category == "excluded_ancillary":
                            reference["state"] = "excluded_ancillary"
                            reference["parser_verification"] = "excluded_ancillary"
                            _append_sfz_reference(references, reference_keys, reference)
                            parser_sample_relations[(current_path, source_line, sample_ordinal)] = dict(reference)
                            raise _SfzClosureBlocked("sfz.sample_excluded_ancillary", sample_path)
                        else:
                            _append_sfz_reference(references, reference_keys, reference)
                            parser_sample_relations[(current_path, source_line, sample_ordinal)] = dict(reference)
                            raise _SfzClosureBlocked("sfz.sample_extension", sample_path)
                        _append_sfz_reference(references, reference_keys, reference)
                        parser_sample_relations[(current_path, source_line, sample_ordinal)] = dict(reference)
                        facts["sample_paths"].add(sample_path)
                        facts["sample_relation_keys"].add(
                            (
                                current_path,
                                source_line,
                                value,
                                sample_path,
                            )
                        )
                        continue
                    try:
                        if section != "region":
                            raise _SfzClosureBlocked("sfz.opcode_section", current_path)
                        if key in intake_core._SFZ_KEY_OPCODES:
                            intake_core._parse_sfz_integer(value, 0, 127, "sfz.key")
                        elif key in intake_core._SFZ_VELOCITY_OPCODES:
                            intake_core._parse_sfz_integer(value, 0, 127, "sfz.velocity")
                        elif key in {"seq_length", "seq_position"}:
                            intake_core._parse_sfz_integer(value, 1, 128, f"sfz.{key}")
                        elif key in {"lorand", "hirand"}:
                            intake_core._parse_sfz_probability(value, f"sfz.{key}")
                        else:
                            raise _SfzClosureBlocked("sfz.opcode", current_path)
                    except intake_core.MaterialIntakeError as error:
                        raise _SfzClosureBlocked(error.field, current_path) from error
        finally:
            active.remove(current_path)

    parse_file(sfz_path, 0)
    return facts


def _sfz_physical_lines(text: str) -> list[str]:
    """Split only on LF, CRLF, or bare CR, matching lexer line semantics."""

    lines: list[str] = []
    start = 0
    index = 0
    while index < len(text):
        if text[index] == "\r":
            lines.append(text[start:index])
            index += 2 if index + 1 < len(text) and text[index + 1] == "\n" else 1
            start = index
            continue
        if text[index] == "\n":
            lines.append(text[start:index])
            index += 1
            start = index
            continue
        index += 1
    if start < len(text):
        lines.append(text[start:])
    return lines


def _lex_raw_sfz_evidence_tokens(
    source_path: str,
    text: str,
    budget: _RawSfzLexerBudget,
    abort: intake_core.AbortContext,
) -> tuple[list[_RawSfzToken], list[dict[str, Any]]]:
    """Single token/state stream for runtime text and logical directives."""

    tokens: list[_RawSfzToken] = []
    blockers: list[dict[str, Any]] = []
    sample_ordinals: dict[int, int] = {}
    index = 0
    source_line = 1
    line_has_code = False
    token_boundary = True
    state = "normal"
    block_depth = 0
    directive_active = False
    directive_name: str | None = None
    directive_include: tuple[int, str] | None = None

    def fail(field: str) -> None:
        _append_blocker(
            blockers,
            "MATERIAL_WAVE01B_SFZ_CLOSURE_BLOCKED",
            field,
            source_path,
        )

    def check_limit(field: str, exceeded: bool) -> None:
        if exceeded:
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["ARCHIVE_UNSAFE"],
                field,
                "The bounded single-pass raw SFZ lexer resource budget was exceeded.",
            )

    def transition(next_state: str) -> None:
        nonlocal state
        if state == next_state:
            return
        budget.state_transitions += 1
        check_limit(
            "sfz.raw_lexer_state_transitions",
            budget.state_transitions > MAX_RAW_SFZ_STATE_TRANSITIONS,
        )
        state = next_state

    def count_token() -> None:
        budget.opcode_tokens += 1
        check_limit(
            "sfz.raw_evidence_tokens",
            budget.opcode_tokens > MAX_RAW_SFZ_OPCODE_TOKENS,
        )

    def count_directive(fragment: str) -> None:
        if not fragment:
            return
        budget.directive_bytes += len(fragment.encode("utf-8"))
        check_limit(
            "sfz.raw_lexer_directive_bytes",
            budget.directive_bytes > MAX_RAW_SFZ_DIRECTIVE_BYTES,
        )

    def newline_span(position: int) -> int:
        if position >= len(text):
            return 0
        if text[position] == "\r":
            return 2 if position + 1 < len(text) and text[position + 1] == "\n" else 1
        return 1 if text[position] == "\n" else 0

    def continuation_before(position: int) -> str:
        """Return none, exact, or trailing-space for the current physical EOL."""

        cursor = position
        while cursor > 0 and text[cursor - 1] in " \t":
            cursor -= 1
        if cursor == 0 or text[cursor - 1] != "\\":
            return "none"
        return "exact" if cursor == position else "trailing-space"

    def count_continuation() -> None:
        budget.directive_continuations += 1
        check_limit(
            "sfz.raw_lexer_directive_continuations",
            budget.directive_continuations > MAX_RAW_SFZ_DIRECTIVE_CONTINUATIONS,
        )

    def finish_directive() -> None:
        nonlocal directive_active, directive_name, directive_include
        if directive_include is not None:
            include_line, include_value = directive_include
            count_token()
            tokens.append(_RawSfzToken("include", include_line, include_value, 1))
        directive_active = False
        directive_name = None
        directive_include = None

    def parse_quoted(
        start: int,
        *,
        field: str,
        return_state: str,
        inside_directive: bool,
    ) -> tuple[str | None, int]:
        """Decode only quote/backslash escapes using the shared newline state."""

        transition("quoted")
        if inside_directive:
            count_directive(text[start : start + 1])
        cursor = start + 1
        value: list[str] = []
        while cursor < len(text):
            abort.check()
            character = text[cursor]
            span = newline_span(cursor)
            budget.quoted_chars += 1
            check_limit(
                "sfz.raw_lexer_quoted_chars",
                budget.quoted_chars > MAX_RAW_SFZ_QUOTED_CHARS,
            )
            if span:
                fail(f"{field}_unterminated_quote")
                return None, cursor
            if character == '"':
                if inside_directive:
                    count_directive(character)
                transition(return_state)
                return "".join(value), cursor + 1
            if character == "\\":
                if cursor + 1 >= len(text) or text[cursor + 1] not in {'"', "\\"}:
                    if inside_directive:
                        count_directive(character)
                    fail(f"{field}_illegal_escape")
                    return None, cursor
                escaped = text[cursor + 1]
                budget.quoted_chars += 1
                check_limit(
                    "sfz.raw_lexer_quoted_chars",
                    budget.quoted_chars > MAX_RAW_SFZ_QUOTED_CHARS,
                )
                if inside_directive:
                    count_directive(text[cursor : cursor + 2])
                value.append(escaped)
                cursor += 2
                continue
            if inside_directive:
                count_directive(character)
            value.append(character)
            cursor += 1
        fail(f"{field}_unterminated_quote")
        return None, cursor

    while index < len(text):
        abort.check()
        character = text[index]
        span = newline_span(index)

        if state == "line_comment":
            amount = span or 1
            budget.comment_chars += amount
            check_limit(
                "sfz.raw_lexer_comment_chars",
                budget.comment_chars > MAX_RAW_SFZ_COMMENT_CHARS,
            )
            if directive_active and not span:
                count_directive(text[index : index + amount])
            if span:
                continuation = continuation_before(index) if directive_active else "none"
                if continuation == "trailing-space":
                    fail("sfz.raw_lexer_directive_continuation")
                    return tokens, blockers
                if continuation == "exact":
                    count_continuation()
                    source_line += 1
                    line_has_code = True
                    token_boundary = True
                    index += amount
                    continue
                if directive_active:
                    finish_directive()
                source_line += 1
                line_has_code = False
                token_boundary = True
                transition("normal")
            index += amount
            continue

        if state == "block_comment":
            if text.startswith("/*", index):
                budget.comment_chars += 2
                check_limit(
                    "sfz.raw_lexer_comment_chars",
                    budget.comment_chars > MAX_RAW_SFZ_COMMENT_CHARS,
                )
                if directive_active:
                    count_directive("/*")
                block_depth += 1
                if block_depth > MAX_RAW_SFZ_BLOCK_COMMENT_DEPTH:
                    fail("sfz.raw_lexer_comment_depth")
                    return tokens, blockers
                index += 2
                continue
            if text.startswith("*/", index):
                budget.comment_chars += 2
                check_limit(
                    "sfz.raw_lexer_comment_chars",
                    budget.comment_chars > MAX_RAW_SFZ_COMMENT_CHARS,
                )
                if directive_active:
                    count_directive("*/")
                block_depth -= 1
                index += 2
                if block_depth == 0:
                    token_boundary = True
                    transition("preprocessor" if directive_active else "normal")
                continue
            amount = span or 1
            budget.comment_chars += amount
            check_limit(
                "sfz.raw_lexer_comment_chars",
                budget.comment_chars > MAX_RAW_SFZ_COMMENT_CHARS,
            )
            if directive_active and not span:
                count_directive(text[index : index + amount])
            if span:
                continuation = continuation_before(index) if directive_active else "none"
                if continuation == "trailing-space":
                    fail("sfz.raw_lexer_directive_continuation")
                    return tokens, blockers
                if continuation == "exact":
                    count_continuation()
                    source_line += 1
                    line_has_code = True
                    token_boundary = True
                    index += amount
                    continue
                if directive_active:
                    finish_directive()
                source_line += 1
                line_has_code = False
                token_boundary = True
            index += amount
            continue

        if state == "script":
            if text.startswith("<script>", index):
                fail("sfz.raw_lexer_script_depth")
                return tokens, blockers
            if text.startswith("</script>", index):
                budget.script_chars += len("</script>")
                check_limit(
                    "sfz.raw_lexer_script_chars",
                    budget.script_chars > MAX_RAW_SFZ_SCRIPT_CHARS,
                )
                index += len("</script>")
                line_has_code = True
                token_boundary = True
                transition("normal")
                continue
            amount = span or 1
            budget.script_chars += amount
            check_limit(
                "sfz.raw_lexer_script_chars",
                budget.script_chars > MAX_RAW_SFZ_SCRIPT_CHARS,
            )
            if span:
                source_line += 1
                line_has_code = False
                token_boundary = True
            index += amount
            continue

        if directive_active:
            if span:
                finish_directive()
                source_line += 1
                line_has_code = False
                token_boundary = True
                transition("normal")
                index += span
                continue
            if character in " \t\f\v":
                count_directive(character)
                index += 1
                continue
            if text.startswith("//", index):
                count_directive("//")
                budget.comment_chars += 2
                check_limit(
                    "sfz.raw_lexer_comment_chars",
                    budget.comment_chars > MAX_RAW_SFZ_COMMENT_CHARS,
                )
                transition("line_comment")
                index += 2
                continue
            if text.startswith("/*", index):
                count_directive("/*")
                budget.comment_chars += 2
                check_limit(
                    "sfz.raw_lexer_comment_chars",
                    budget.comment_chars > MAX_RAW_SFZ_COMMENT_CHARS,
                )
                block_depth = 1
                transition("block_comment")
                index += 2
                continue
            if character == "\\":
                next_position = index + 1
                next_span = newline_span(next_position)
                cursor = next_position
                while cursor < len(text) and text[cursor] in " \t":
                    cursor += 1
                trailing_span = newline_span(cursor)
                if directive_name == "include":
                    fail("sfz.raw_include_syntax")
                    return tokens, blockers
                if next_span:
                    count_directive(character)
                    count_continuation()
                    source_line += 1
                    line_has_code = True
                    token_boundary = True
                    index = next_position + next_span
                    continue
                if cursor > next_position and trailing_span:
                    count_directive(text[index:cursor])
                else:
                    count_directive(character)
                fail("sfz.raw_lexer_directive_continuation")
                return tokens, blockers
            if character == '"' and directive_name != "include":
                _, cursor = parse_quoted(
                    index,
                    field="sfz.raw_lexer",
                    return_state="preprocessor",
                    inside_directive=True,
                )
                if state != "preprocessor":
                    return tokens, blockers
                index = cursor
                continue
            if directive_name == "include":
                fail("sfz.raw_include_dynamic" if character == "$" else "sfz.raw_include_syntax")
                return tokens, blockers
            count_directive(character)
            index += 1
            continue

        if span:
            source_line += 1
            line_has_code = False
            token_boundary = True
            index += span
            continue
        if character in " \t\f\v":
            token_boundary = True
            index += 1
            continue
        if text.startswith("//", index):
            transition("line_comment")
            budget.comment_chars += 2
            check_limit(
                "sfz.raw_lexer_comment_chars",
                budget.comment_chars > MAX_RAW_SFZ_COMMENT_CHARS,
            )
            index += 2
            continue
        if text.startswith("/*", index):
            transition("block_comment")
            block_depth = 1
            budget.comment_chars += 2
            check_limit(
                "sfz.raw_lexer_comment_chars",
                budget.comment_chars > MAX_RAW_SFZ_COMMENT_CHARS,
            )
            index += 2
            continue
        if text.startswith("<script>", index):
            transition("script")
            budget.script_chars += len("<script>")
            check_limit(
                "sfz.raw_lexer_script_chars",
                budget.script_chars > MAX_RAW_SFZ_SCRIPT_CHARS,
            )
            line_has_code = True
            index += len("<script>")
            continue

        if character == "#" and not line_has_code:
            directive_active = True
            directive_include = None
            budget.logical_directives += 1
            check_limit(
                "sfz.raw_lexer_logical_directives",
                budget.logical_directives > MAX_RAW_SFZ_LOGICAL_DIRECTIVES,
            )
            transition("preprocessor")
            directive_line = source_line
            cursor = index + 1
            while cursor < len(text) and text[cursor] in " \t":
                cursor += 1
            name_start = cursor
            while cursor < len(text) and (text[cursor].isalpha() or text[cursor] == "_"):
                cursor += 1
            directive_name = text[name_start:cursor]
            count_directive(text[index:cursor])
            if directive_name == "include":
                if cursor >= len(text) or text[cursor] not in " \t":
                    fail("sfz.raw_include_syntax")
                    return tokens, blockers
                spacing_start = cursor
                while cursor < len(text) and text[cursor] in " \t":
                    cursor += 1
                count_directive(text[spacing_start:cursor])
                if cursor >= len(text) or text[cursor] != '"':
                    fail(
                        "sfz.raw_include_dynamic"
                        if cursor < len(text) and text[cursor] == "$"
                        else "sfz.raw_include_syntax"
                    )
                    return tokens, blockers
                value, cursor = parse_quoted(
                    cursor,
                    field="sfz.raw_include",
                    return_state="preprocessor",
                    inside_directive=True,
                )
                if value is None:
                    return tokens, blockers
                directive_include = (directive_line, value)
            index = cursor
            line_has_code = True
            token_boundary = False
            continue

        if character == '"':
            _, cursor = parse_quoted(
                index,
                field="sfz.raw_lexer",
                return_state="normal",
                inside_directive=False,
            )
            if state != "normal":
                return tokens, blockers
            index = cursor
            line_has_code = True
            token_boundary = False
            continue

        if character == "<":
            cursor = index + 1
            while cursor < len(text) and text[cursor] in " \t":
                cursor += 1
            name_start = cursor
            if cursor < len(text) and (text[cursor].isalpha() or text[cursor] == "_"):
                cursor += 1
                while cursor < len(text) and (text[cursor].isalnum() or text[cursor] == "_"):
                    cursor += 1
            while cursor < len(text) and text[cursor] in " \t":
                cursor += 1
            if cursor > name_start and cursor < len(text) and text[cursor] == ">":
                index = cursor + 1
                line_has_code = True
                token_boundary = True
                continue

        if (character.isalpha() or character == "_" or character == "$") and token_boundary:
            start = index
            index += 1
            while index < len(text) and (text[index].isalnum() or text[index] in "_$"):
                index += 1
            identifier = text[start:index]
            cursor = index
            while cursor < len(text) and text[cursor] in " \t":
                cursor += 1
            if cursor >= len(text) or text[cursor] != "=":
                line_has_code = True
                token_boundary = cursor > index
                index = cursor
                continue
            count_token()
            cursor += 1
            value_gap_start = cursor
            while cursor < len(text) and text[cursor] in " \t":
                cursor += 1
            value: str | None
            if text.startswith("//", cursor) and cursor == value_gap_start:
                if identifier.casefold() == "sample":
                    fail("sfz.raw_sample_dynamic")
                value = ""
            elif cursor >= len(text) or newline_span(cursor) or text.startswith("//", cursor) or text.startswith("/*", cursor):
                value = ""
            elif text[cursor] == '"':
                value, cursor = parse_quoted(
                    cursor,
                    field="sfz.raw_sample" if identifier.casefold() == "sample" else "sfz.raw_lexer",
                    return_state="normal",
                    inside_directive=False,
                )
                if value is None:
                    return tokens, blockers
            else:
                value_start = cursor
                while (
                    cursor < len(text)
                    and not newline_span(cursor)
                    and text[cursor] not in " \t"
                    and not text.startswith("//", cursor)
                    and not text.startswith("/*", cursor)
                ):
                    cursor += 1
                value = text[value_start:cursor]
            if identifier.casefold() == "sample":
                if not value:
                    fail("sfz.raw_sample_empty")
                else:
                    sample_ordinals[source_line] = sample_ordinals.get(source_line, 0) + 1
                    tokens.append(
                        _RawSfzToken(
                            "sample",
                            source_line,
                            value,
                            sample_ordinals[source_line],
                        )
                    )
            index = cursor
            line_has_code = True
            token_boundary = False
            continue

        line_has_code = True
        token_boundary = False
        index += 1

    if state == "block_comment":
        fail("sfz.raw_lexer_unterminated_block_comment")
    elif state == "script":
        fail("sfz.raw_lexer_unterminated_script")
    elif state == "line_comment":
        if directive_active:
            finish_directive()
    elif directive_active and state == "preprocessor":
        finish_directive()
        transition("normal")
    elif state != "normal":
        fail("sfz.raw_lexer_unterminated_state")
    return tokens, blockers


def _scan_raw_non_wav_reference_evidence(
    records: Mapping[str, _EntryRecord],
    parser_sample_relations: Mapping[tuple[str, int, int], Mapping[str, Any]],
    abort: intake_core.AbortContext,
) -> tuple[list[dict[str, Any]], list[dict[str, Any]], list[dict[str, Any]]]:
    """Collect bounded, evidence-only static sample literals after parser stop.

    This scanner deliberately does not alter or retry the restricted parser.
    It does not expand macros, interpret unknown sections/opcodes, validate
    runtime compatibility, or feed the runtime subset.  Static includes are
    followed only by the separate bounded fixed-base evidence proof below.
    """

    exact_paths = set(records)
    casefold_paths: dict[str, list[str]] = {}
    nfc_paths: dict[str, list[str]] = {}
    for path in exact_paths:
        casefold_paths.setdefault(unicodedata.normalize("NFC", path).casefold(), []).append(path)
        nfc_paths.setdefault(unicodedata.normalize("NFC", path), []).append(path)
    evidence_by_key: dict[tuple[str, int, str], dict[str, Any]] = {}
    blockers: list[dict[str, Any]] = []
    total_text_bytes = 0
    total_lines = 0
    per_dependency: dict[str, int] = {}
    sfz_records = sorted(
        (
            record
            for record in records.values()
            if record.category == "runtime_candidate" and record.suffix == ".sfz"
        ),
        key=lambda item: item.relative_path,
    )
    texts: dict[str, str] = {}
    line_counts: dict[str, int] = {}
    tokens_by_path: dict[str, list[_RawSfzToken]] = {}
    lexer_budget = _RawSfzLexerBudget()
    lexically_blocked_sources: set[str] = set()
    for record in sfz_records:
        abort.check()
        if record.text_too_large or record.text_bytes is None:
            continue
        try:
            text = record.text_bytes.decode("utf-8", errors="strict")
        except UnicodeDecodeError:
            continue
        texts[record.relative_path] = text
        physical_lines = _sfz_physical_lines(text)
        line_counts[record.relative_path] = len(physical_lines)
        total_text_bytes += len(record.text_bytes)
        if total_text_bytes > MAX_RAW_SFZ_TOTAL_TEXT_BYTES:
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["ARCHIVE_UNSAFE"],
                "sfz.raw_evidence_text_bytes",
                "The evidence-only SFZ text budget was exceeded; no incomplete relation proposal is produced.",
            )
        for raw_line in physical_lines:
            abort.check()
            total_lines += 1
            if total_lines > MAX_RAW_SFZ_TOTAL_LINES:
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["ARCHIVE_UNSAFE"],
                    "sfz.raw_evidence_lines",
                    "The evidence-only SFZ line budget was exceeded; no incomplete relation proposal is produced.",
                )
            if len(raw_line) > MAX_RAW_SFZ_LINE_CHARS:
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["ARCHIVE_UNSAFE"],
                    "sfz.raw_evidence_line_chars",
                    "An SFZ evidence line exceeded the frozen bound; no incomplete relation proposal is produced.",
                )
            if len(raw_line.encode("utf-8")) > MAX_RAW_SFZ_LINE_BYTES:
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["ARCHIVE_UNSAFE"],
                    "sfz.raw_evidence_line_bytes",
                    "An SFZ evidence physical line exceeded the frozen byte bound; no incomplete relation proposal is produced.",
                )
        lexed, lexical_blockers = _lex_raw_sfz_evidence_tokens(
            record.relative_path,
            text,
            lexer_budget,
            abort,
        )
        tokens_by_path[record.relative_path] = lexed
        if lexical_blockers:
            lexically_blocked_sources.add(record.relative_path)
            for blocker in lexical_blockers:
                _append_blocker(blockers, blocker["code"], blocker["field"], blocker["relative_path"])
    contexts_by_source, context_proofs, context_blockers = _build_static_include_contexts(
        records,
        texts,
        line_counts,
        tokens_by_path,
        lexically_blocked_sources,
        abort,
    )
    for blocker in context_blockers:
        _append_blocker(blockers, blocker["code"], blocker["field"], blocker["relative_path"])

    for record in sfz_records:
        if record.relative_path not in texts or record.relative_path in lexically_blocked_sources:
            continue
        for token in tokens_by_path[record.relative_path]:
            abort.check()
            if token.kind != "sample":
                continue
            source_line = token.source_line
            raw_value = token.value
            parser_relation = parser_sample_relations.get(
                (record.relative_path, source_line, token.source_ordinal)
            )
            if parser_relation is not None and (
                parser_relation["state"] == "unsupported_runtime_dependency"
                or (
                    parser_relation["state"] == "resolved"
                    and parser_relation["parser_verification"] == "validated_wav"
                )
            ):
                # Only a completed canonical parser relation may suppress the
                # raw evidence layer.  Merely observing a token before a parser
                # failure is never enough.
                continue
            roots = contexts_by_source.get(record.relative_path, [])
            if len(roots) > MAX_STATIC_CONTEXT_ROOTS_PER_TOKEN:
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["ARCHIVE_UNSAFE"],
                    "sfz.raw_context_roots_per_token",
                    "A lexical token exceeded the bounded static root-context budget.",
                )
            candidates: dict[str, set[str]] = {}
            failure_fields: set[str] = set()
            for context_root in roots:
                fixed_base = context_proofs[context_root]["fixed_base"] or ""
                try:
                    target_path = _resolve_static_context_literal(
                        fixed_base,
                        raw_value,
                        field_prefix="sfz.raw_sample",
                    )
                except _SfzClosureBlocked as error:
                    failure_fields.add(error.field)
                    continue
                target = records.get(target_path)
                if target is None:
                    normalized_target = unicodedata.normalize("NFC", target_path)
                    if normalized_target != target_path and normalized_target in nfc_paths:
                        failure_fields.add("sfz.raw_non_wav_nfc")
                    elif normalized_target.casefold() in casefold_paths:
                        failure_fields.add("sfz.raw_non_wav_case")
                    else:
                        failure_fields.add("sfz.raw_non_wav_missing")
                    continue
                if target.category == "unsupported_runtime_dependency" and target.suffix in _NON_WAV_AUDIO_SUFFIXES:
                    candidates.setdefault(target_path, set()).add(context_root)
                elif target.suffix == ".wav":
                    failure_fields.add("sfz.raw_sample_wav_unverified")
                elif target.category == "excluded_ancillary":
                    failure_fields.add("sfz.raw_sample_ancillary")
                elif target.category == "unsupported_runtime_dependency":
                    failure_fields.add("sfz.raw_non_wav_target_category")
                else:
                    failure_fields.add("sfz.raw_sample_unknown_target")
            if len(candidates) > 1:
                _append_blocker(
                    blockers,
                    "MATERIAL_WAVE01B_SFZ_CLOSURE_BLOCKED",
                    "sfz.raw_context_ambiguous_target",
                    record.relative_path,
                )
                continue
            if not candidates:
                if not roots:
                    failure_fields.add("sfz.raw_context_unproven")
                for field in sorted(failure_fields):
                    _append_blocker(
                        blockers,
                        "MATERIAL_WAVE01B_SFZ_CLOSURE_BLOCKED",
                        field,
                        record.relative_path,
                    )
                continue
            target_path, supporting_roots = next(iter(candidates.items()))
            key = (record.relative_path, source_line, target_path)
            existing = evidence_by_key.get(key)
            if existing is not None:
                existing["context_root_sfzs"] = sorted(
                    set(existing["context_root_sfzs"]) | supporting_roots
                )
                continue
            per_dependency[target_path] = per_dependency.get(target_path, 0) + 1
            if per_dependency[target_path] > MAX_NON_WAV_REFERENCE_EVIDENCE_PER_DEPENDENCY:
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["ARCHIVE_UNSAFE"],
                    "sfz.raw_evidence_per_dependency",
                    "A dependency exceeded its bounded evidence relation budget.",
                )
            evidence_by_key[key] = {
                "source_sfz": record.relative_path,
                "source_entry_sha256": record.sha256,
                "source_line": source_line,
                "target_path": target_path,
                "verification": "raw_unverified_non_wav",
                "requested": raw_value,
                "context_root_sfzs": sorted(supporting_roots),
            }
            if len(evidence_by_key) > MAX_NON_WAV_REFERENCE_EVIDENCE:
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["ARCHIVE_UNSAFE"],
                    "sfz.raw_evidence_count",
                    "The evidence-only non-WAV relation budget was exceeded.",
                )
    evidence = sorted(evidence_by_key.values(), key=_non_wav_evidence_sort_key)
    used_context_roots = {
        root
        for item in evidence
        for root in item["context_root_sfzs"]
    }
    serialized_contexts = [context_proofs[root] for root in sorted(used_context_roots)]
    evidence.sort(key=_non_wav_evidence_sort_key)
    blockers.sort(key=lambda item: (item["field"], item["relative_path"] or "", item["code"]))
    return evidence, blockers, serialized_contexts


def _build_static_include_contexts(
    records: Mapping[str, _EntryRecord],
    texts: Mapping[str, str],
    line_counts: Mapping[str, int],
    tokens_by_path: Mapping[str, list[_RawSfzToken]],
    lexically_blocked_sources: set[str],
    abort: intake_core.AbortContext,
) -> tuple[dict[str, list[str]], dict[str, dict[str, Any]], list[dict[str, Any]]]:
    """Build bounded evidence-only fixed-base include proofs for every SFZ candidate root."""

    roots = sorted(texts)
    if len(roots) > MAX_STATIC_INCLUDE_ROOTS:
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["ARCHIVE_UNSAFE"],
            "sfz.raw_include_roots",
            "The static include candidate-root budget was exceeded.",
        )
    include_statements = {
        source_path: [token for token in tokens_by_path[source_path] if token.kind == "include"]
        for source_path in roots
    }

    sfz_paths = set(texts)
    nfc_paths: dict[str, list[str]] = {}
    casefold_paths: dict[str, list[str]] = {}
    for path in records:
        nfc_paths.setdefault(unicodedata.normalize("NFC", path), []).append(path)
        casefold_paths.setdefault(unicodedata.normalize("NFC", path).casefold(), []).append(path)
    contexts_by_source: dict[str, list[str]] = {}
    proofs: dict[str, dict[str, Any]] = {}
    blockers: list[dict[str, Any]] = []
    graph_nodes = 0
    graph_bytes = 0
    graph_lines = 0
    graph_tokens = 0
    graph_edges = 0

    def budget(field: str, exceeded: bool) -> None:
        if exceeded:
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["ARCHIVE_UNSAFE"],
                field,
                "The bounded evidence-only static include graph budget was exceeded.",
            )

    for context_root in roots:
        abort.check()
        fixed_base = context_root.rsplit("/", 1)[0] if "/" in context_root else ""
        visited: set[str] = set()
        active: set[str] = set()
        edges: list[dict[str, Any]] = []
        failed = False

        def fail(field: str, relative_path: str) -> None:
            nonlocal failed
            failed = True
            _append_blocker(
                blockers,
                "MATERIAL_WAVE01B_SFZ_CLOSURE_BLOCKED",
                field,
                relative_path,
            )

        def visit(source_path: str, depth: int) -> None:
            nonlocal graph_nodes, graph_bytes, graph_lines, graph_tokens, graph_edges, failed
            if failed:
                return
            abort.check()
            if depth > MAX_STATIC_INCLUDE_DEPTH:
                fail("sfz.raw_include_depth", source_path)
                return
            if source_path in active:
                fail("sfz.raw_include_cycle", source_path)
                return
            if source_path in visited:
                return
            if source_path in lexically_blocked_sources:
                failed = True
                return
            active.add(source_path)
            visited.add(source_path)
            graph_nodes += 1
            graph_bytes += len(records[source_path].text_bytes or b"")
            graph_lines += line_counts[source_path]
            graph_tokens += len(include_statements[source_path])
            budget("sfz.raw_include_graph_nodes", graph_nodes > MAX_STATIC_INCLUDE_GRAPH_NODES)
            budget("sfz.raw_include_graph_bytes", graph_bytes > MAX_STATIC_INCLUDE_GRAPH_BYTES)
            budget("sfz.raw_include_graph_lines", graph_lines > MAX_STATIC_INCLUDE_GRAPH_LINES)
            budget("sfz.raw_include_graph_tokens", graph_tokens > MAX_STATIC_INCLUDE_GRAPH_TOKENS)
            for token in include_statements[source_path]:
                source_line = token.source_line
                requested = token.value
                graph_edges += 1
                budget("sfz.raw_include_graph_edges", graph_edges > MAX_STATIC_INCLUDE_GRAPH_EDGES)
                try:
                    target_path = _resolve_static_context_literal(
                        fixed_base,
                        requested,
                        field_prefix="sfz.raw_include",
                    )
                except _SfzClosureBlocked as error:
                    fail(error.field, source_path)
                    break
                target = records.get(target_path)
                if target is None:
                    normalized_target = unicodedata.normalize("NFC", target_path)
                    if normalized_target != target_path and normalized_target in nfc_paths:
                        field = "sfz.raw_include_nfc"
                    elif normalized_target.casefold() in casefold_paths:
                        field = "sfz.raw_include_case"
                    else:
                        field = "sfz.raw_include_missing"
                    fail(field, source_path)
                    break
                if target_path not in sfz_paths or target.suffix != ".sfz" or target.category != "runtime_candidate":
                    fail("sfz.raw_include_target", source_path)
                    break
                edges.append(
                    {
                        "source_sfz": source_path,
                        "source_line": source_line,
                        "requested": requested,
                        "target_sfz": target_path,
                    }
                )
                visit(target_path, depth + 1)
                if failed:
                    break
            active.remove(source_path)

        visit(context_root, 0)
        if failed:
            continue
        proof = {
            "context_root_sfz": context_root,
            "fixed_base": fixed_base or None,
            "reachable_sfzs": sorted(visited),
            "include_edges": sorted(
                edges,
                key=lambda item: (
                    item["source_sfz"],
                    item["source_line"],
                    item["requested"],
                    item["target_sfz"],
                ),
            ),
        }
        proofs[context_root] = proof
        for source_path in visited:
            contexts_by_source.setdefault(source_path, []).append(context_root)
    for source_path in contexts_by_source:
        contexts_by_source[source_path].sort()
    blockers.sort(key=lambda item: (item["field"], item["relative_path"] or "", item["code"]))
    return contexts_by_source, proofs, blockers


def _resolve_static_context_literal(fixed_base: str, value: str, *, field_prefix: str) -> str:
    if (
        not value
        or "$" in value
        or "\\" in value
        or ":" in value
        or value.startswith("/")
        or value.startswith("//")
        or any(ord(character) < 32 or 127 <= ord(character) <= 159 for character in value)
    ):
        raise _SfzClosureBlocked(f"{field_prefix}_dynamic", None)
    components = fixed_base.split("/") if fixed_base else []
    for component in value.split("/"):
        if not component or component == ".":
            raise _SfzClosureBlocked(f"{field_prefix}_path", None)
        if component == "..":
            if not components:
                raise _SfzClosureBlocked(f"{field_prefix}_escape", None)
            components.pop()
            continue
        try:
            intake_core._validate_single_component(component, field_prefix)
        except intake_core.MaterialIntakeError as error:
            raise _SfzClosureBlocked(f"{field_prefix}_path", None) from error
        components.append(component)
    if not components:
        raise _SfzClosureBlocked(f"{field_prefix}_escape", None)
    return "/".join(components)


def _strip_sfz_line_comment(line: str) -> str:
    quoted = False
    index = 0
    while index < len(line):
        character = line[index]
        if character == '"':
            quoted = not quoted
        elif not quoted and character == "/" and index + 1 < len(line) and line[index + 1] == "/":
            return line[:index]
        index += 1
    return line


def _non_wav_evidence_sort_key(item: Mapping[str, Any]) -> tuple[Any, ...]:
    return (
        item["target_path"],
        item["source_sfz"],
        item["source_line"],
        item["verification"],
    )


def _unsupported_dependencies(
    records: Mapping[str, _EntryRecord],
    references: list[dict[str, Any]],
    raw_evidence: list[dict[str, Any]],
) -> list[dict[str, Any]]:
    evidence_by_path: dict[str, list[dict[str, Any]]] = {}
    for reference in references:
        target_path = reference["resolved_path"]
        target = records.get(target_path) if isinstance(target_path, str) else None
        if (
            reference["reference_kind"] != "sample"
            or target is None
            or target.category != "unsupported_runtime_dependency"
        ):
            continue
        source = records.get(reference["source_sfz"])
        if source is None or source.sha256 is None:
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_INVALID"],
                "sfz.reference_source",
                "Parser-verified non-WAV evidence requires its exact hashed SFZ source entry.",
            )
        evidence_by_path.setdefault(target_path, []).append(
            {
                "source_sfz": reference["source_sfz"],
                "source_entry_sha256": source.sha256,
                "source_line": reference["source_line"],
                "target_path": target_path,
                "verification": "parser_verified_non_wav",
            }
        )
    for item in raw_evidence:
        evidence_by_path.setdefault(item["target_path"], []).append(dict(item))
    result = []
    for path, record in sorted(records.items()):
        if record.category != "unsupported_runtime_dependency":
            continue
        relation_evidence = sorted(evidence_by_path.get(path, []), key=_non_wav_evidence_sort_key)
        relation_keys = {
            (item["source_sfz"], item["source_line"], item["target_path"])
            for item in relation_evidence
        }
        if len(relation_keys) != len(relation_evidence):
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_INVALID"],
                "sfz.reference_evidence",
                "The same source/line/target non-WAV relation cannot be serialized twice.",
            )
        result.append(
            {
                "relative_path": path,
                "bytes": int(record.bytes or 0),
                "sha256": record.sha256 or "0" * 64,
                "kind": "flac" if record.suffix == ".flac" else "non_wav_audio",
                "referenced_by": sorted({item["source_sfz"] for item in relation_evidence}),
                "reference_evidence": relation_evidence,
            }
        )
    return result


def _summarize_non_wav_evidence(dependencies: list[Mapping[str, Any]]) -> dict[str, Any]:
    flattened = sorted(
        [dict(item) for dependency in dependencies for item in dependency["reference_evidence"]],
        key=_non_wav_evidence_sort_key,
    )
    parser_verified_count = sum(item["verification"] == "parser_verified_non_wav" for item in flattened)
    raw_unverified_count = sum(item["verification"] == "raw_unverified_non_wav" for item in flattened)
    return {
        "parser_verified_count": parser_verified_count,
        "raw_unverified_count": raw_unverified_count,
        "total_count": len(flattened),
        "canonical_sha256": intake_core.sha256_canonical(flattened),
    }


def _add_sfz_reference_target(reference: dict[str, Any], target: _EntryRecord, *, parser_verification: str) -> None:
    """Attach only already-streamed target facts to a canonical SFZ relation."""

    reference["target_entry_sha256"] = target.sha256
    reference["target_entry_bytes"] = target.bytes
    if target.suffix == ".wav":
        target_format = "wav"
    elif target.suffix == ".flac":
        target_format = "flac"
    elif target.category == "unsupported_runtime_dependency":
        target_format = "non_wav_audio"
    elif target.suffix == ".sfz":
        target_format = "sfz"
    else:
        target_format = None
    reference["target_runtime_format"] = target_format
    reference["parser_verification"] = parser_verification


def _append_sfz_reference(
    references: list[dict[str, Any]],
    reference_keys: set[tuple[Any, ...]],
    reference: Mapping[str, Any],
) -> None:
    """Keep closure relations canonical even when includes are parsed twice."""

    key = (
        reference["source_sfz"],
        reference["source_line"],
        reference["reference_kind"],
        reference["requested"],
        reference["resolved_path"],
        reference["target_category"],
        reference["target_entry_sha256"],
        reference["target_entry_bytes"],
        reference["target_runtime_format"],
        reference["parser_verification"],
        reference["state"],
    )
    if key not in reference_keys:
        reference_keys.add(key)
        references.append(dict(reference))


def _inspect_license_evidence(records: Mapping[str, _EntryRecord]) -> dict[str, Any]:
    licenses = sorted(path for path in records if path.rsplit("/", 1)[-1].casefold() in _LICENSE_BASENAMES)
    readmes = sorted(path for path in records if path.rsplit("/", 1)[-1].casefold() in _README_BASENAMES)
    blockers: list[str] = []
    if len(licenses) != 1:
        blockers.append("license_candidate_count")
    if len(readmes) > 1:
        blockers.append("readme_candidate_count")
    known_legal_paths = set(licenses) | set(readmes)
    if any(
        record.category == "legal_metadata" and path not in known_legal_paths
        for path, record in records.items()
    ):
        # Text whose purpose is not a uniquely named license or README cannot
        # silently be treated as non-binding.  Its raw bytes/hash remain in
        # ``entry_classifications`` for an independent legal reviewer.
        blockers.append("unreviewed_legal_metadata")
    license_record = records.get(licenses[0]) if len(licenses) == 1 else None
    readme_record = records.get(readmes[0]) if len(readmes) == 1 else None
    license_text: str | None = None
    if license_record is not None:
        if license_record.text_too_large or license_record.text_bytes is None:
            blockers.append("license_text_bytes")
        else:
            try:
                license_text = license_record.text_bytes.decode("utf-8", errors="strict")
            except UnicodeDecodeError:
                blockers.append("license_utf8")
    readme_text: str | None = None
    if readme_record is not None:
        if readme_record.text_too_large or readme_record.text_bytes is None:
            blockers.append("readme_text_bytes")
        else:
            try:
                readme_text = readme_record.text_bytes.decode("utf-8", errors="strict")
            except UnicodeDecodeError:
                blockers.append("readme_utf8")
    normalized = " ".join(license_text.casefold().split()) if license_text is not None else ""
    cc0_match = all(term in normalized for term in ("creative commons", "cc0", "public domain"))
    if license_text is not None and not cc0_match:
        blockers.append("license_cc0_text")
    if readme_text is not None:
        folded_readme = " ".join(readme_text.casefold().split())
        if any(term in folded_readme for term in _RESTRICTIVE_README_TERMS):
            blockers.append("readme_additional_restriction")
    return {
        "status": "blocked" if blockers else "requires_independent_review",
        "archive_path": license_record.relative_path if license_record is not None else None,
        "entry_sha256": license_record.sha256 if license_record is not None else None,
        "text_sha256": hashlib.sha256(license_record.text_bytes).hexdigest() if license_record is not None and license_record.text_bytes is not None else None,
        "bytes": license_record.bytes if license_record is not None else None,
        "detected_spdx": "CC0-1.0" if cc0_match else None,
        "cc0_text_evidence": "matched_required_terms_not_a_legal_approval" if cc0_match else ("not_matched" if license_text is not None else "not_checked"),
        "readme_path": readme_record.relative_path if readme_record is not None else None,
        "readme_entry_sha256": readme_record.sha256 if readme_record is not None else None,
        "readme_bytes": readme_record.bytes if readme_record is not None else None,
        "obligation_summary": "cc0_text_detected_requires_independent_review" if not blockers else "license_or_readme_requires_blocked_review",
        "blockers": sorted(set(blockers)),
    }


def _count_unpaired_gui_sidecars(
    png_entries: list[Mapping[str, Any]],
    sidecar_entries: list[Mapping[str, Any]],
) -> int:
    """Use exact parent + casefolded stem matching; pairing is not required."""

    png_stems = {
        item["relative_path"].rsplit("/", 1)[-1].rsplit(".", 1)[0].casefold()
        for item in png_entries
        if item["relative_path"].startswith("Resources/pictures/")
        and item["relative_path"].count("/") == 2
    }
    return sum(
        item["relative_path"].rsplit("/", 1)[-1].rsplit(".", 1)[0].casefold() not in png_stems
        for item in sidecar_entries
    )


def _build_subset_proposal(
    *,
    source_id: str,
    archive_sha256: str,
    archive_bytes: int,
    manifest: Mapping[str, Any],
    wave01a_manifest_sha: str,
    wave01b_manifest_sha: str,
    registry: Mapping[str, Any],
    registry_sha: str,
    registry_source_sha: str,
    wave_source: Mapping[str, Any],
    inspector_version: str,
    analysis: Mapping[str, Any],
) -> dict[str, Any]:
    records: Mapping[str, _EntryRecord] = analysis["records"]
    classifications = []
    runtime = []
    ancillary: dict[str, Any] = {"xml": [], "png": [], "pdf": [], "kontakt": []}
    for path, record in sorted(records.items()):
        if record.sha256 is None or record.bytes is None:
            raise MaterialArchiveSubsetError(SUBSET_CODES["ARCHIVE_UNSAFE"], "archive.entry_hash", "Every regular entry must stream to a complete hash.")
        classifications.append(
            {
                "central_index": record.central_index,
                "relative_path": path,
                "category": record.category,
                "suffix": record.suffix,
                "compressed_bytes": int(record.info.compress_size),
                "bytes": record.bytes,
                "sha256": record.sha256,
                "reference_state": record.reference_state,
            }
        )
        if record.category == "runtime_candidate":
            runtime.append(
                {
                    "relative_path": path,
                    "kind": "sfz" if record.suffix == ".sfz" else "wav",
                    "bytes": record.bytes,
                    "sha256": record.sha256,
                    "reference_state": record.reference_state,
                }
            )
        elif record.category == "excluded_ancillary":
            family = (
                "xml"
                if record.suffix == ".xml"
                else "png"
                if record.suffix == ".png"
                else "pdf"
                if record.suffix == ".pdf"
                else "kontakt"
                if record.suffix in _KONTAKT_SUFFIXES
                else "gui_sidecar_txt"
                if record.suffix == ".txt" and _is_swirly_picture_sidecar_path(path)
                else None
            )
            if family is None:
                raise MaterialArchiveSubsetError(SUBSET_CODES["ARCHIVE_UNSAFE"], "archive.ancillary_category", "Every ancillary entry must remain in an explicit closed family.")
            if family == "gui_sidecar_txt":
                ancillary.setdefault("gui_sidecar_txt", [])
            ancillary[family].append({"relative_path": path, "bytes": record.bytes, "sha256": record.sha256})
    if "gui_sidecar_txt" in ancillary:
        ancillary["unpaired_gui_sidecar_count"] = _count_unpaired_gui_sidecars(ancillary["png"], ancillary["gui_sidecar_txt"])
    sfz = analysis["sfz"]
    forbidden = list(analysis["forbidden_blockers"])
    license_evidence = analysis["license_evidence"]
    unsupported = list(analysis["unsupported"])
    status, next_step = _derive_canonical_disposition(
        forbidden,
        license_evidence,
        sfz,
        unsupported,
    )
    subset = None
    if status == "requires_independent_review":
        subset_preimage = {
            "subset_schema_version": "runtime-subset-v1",
            "source_id": source_id,
            "archive_sha256": archive_sha256,
            "entries": runtime,
        }
        if not runtime:
            raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_INVALID"], "runtime_candidates", "A reviewable runtime subset requires SFZ/WAV candidates.")
        subset = {
            "subset_schema_version": "runtime-subset-v1",
            "entry_count": len(runtime),
            "sha256": intake_core.sha256_canonical(subset_preimage),
        }
    proposal = {
        "schema_version": 1,
        "proposal_id": "pending",
        "wave": {
            "wave_id": manifest["wave_id"],
            "wave01a_manifest_sha256": wave01a_manifest_sha,
            "wave01b_manifest_sha256": wave01b_manifest_sha,
        },
        "source": {
            "source_id": source_id,
            "archive_sha256": archive_sha256,
            "archive_bytes": archive_bytes,
            "wave01a_proposal_file": wave_source["wave01a_proposal_file"],
            "wave01a_proposal_sha256": wave_source["wave01a_proposal_sha256"],
        },
        "inspector": {"version": inspector_version, "limits_version": manifest["limits_version"]},
        "registry": {
            "registry_id": registry["registry_id"],
            "canonical_sha256": registry_sha,
            "source_entry_sha256": registry_source_sha,
            "acquisition_state": "not_acquired",
            "readiness": "inspection_only",
            "pins_present": False,
        },
        "central_directory": analysis["central_directory"],
        "validated_directory_metadata": analysis["validated_directory_metadata"],
        "root_layout": analysis["root_layout"],
        "license_evidence": license_evidence,
        "entry_classifications": classifications,
        "runtime_candidates": runtime,
        "sfz_closure": sfz,
        "excluded_ancillary": ancillary,
        "unsupported_runtime_dependencies": unsupported,
        "forbidden_blockers": forbidden,
        "canonical_runtime_subset": subset,
        "status": status,
        "next_step": next_step,
        "non_claims": list(_NON_CLAIMS),
    }
    identity = hashlib.sha256(_proposal_identity(proposal)).hexdigest()
    proposal["proposal_id"] = f"wave01b.{source_id}.{archive_sha256[:16]}.{identity[:16]}"
    return proposal


def _proposal_identity(proposal: Mapping[str, Any]) -> bytes:
    preimage = dict(proposal)
    preimage.pop("proposal_id", None)
    return intake_core.canonical_json_bytes(preimage)


def _proposal_filename(proposal: Mapping[str, Any]) -> str:
    source_id = proposal["source"]["source_id"]
    archive_prefix = proposal["source"]["archive_sha256"][:16]
    identity_prefix = hashlib.sha256(_proposal_identity(proposal)).hexdigest()[:16]
    return f"{source_id}--{archive_prefix}--{identity_prefix}.v1.json"


def _scan_managed_proposal_directory(
    proposal_root: Path,
    *,
    owned_stage: tuple[Path, int, tuple[int, int]] | None = None,
) -> dict[str, tuple[Path, bytes]]:
    """Validate every managed file before any idempotent decision is allowed."""

    result: dict[str, tuple[Path, bytes]] = {}
    owned_stage_seen = False
    for existing in _safe_proposal_files(proposal_root):
        if owned_stage is not None and existing == owned_stage[0]:
            _assert_owned_path_identity(
                existing,
                owned_stage[1],
                owned_stage[2],
                "proposal.stage",
            )
            owned_stage_seen = True
            continue
        match = _PROPOSAL_NAME_RE.fullmatch(existing.name)
        if match is None:
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_CONFLICT"],
                "proposal.directory",
                "The managed Wave 01B proposal directory contains an unknown entry.",
            )
        source_id = match.group("source")
        if source_id not in WAVE01B_SOURCE_IDS:
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_CONFLICT"],
                "proposal.directory_source",
                "Every managed proposal source must belong to the frozen six-source allowlist.",
            )
        if source_id in result:
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_CONFLICT"],
                "proposal.directory_duplicate",
                "A managed source may have at most one current proposal identity.",
            )
        raw = _read_regular_bounded(existing, MAX_PROPOSAL_BYTES, "proposal.existing")
        try:
            value = _strict_json_loads(raw.decode("utf-8", errors="strict"))
            _validate_subset_proposal(value)
        except (UnicodeDecodeError, ValueError, MaterialArchiveSubsetError) as error:
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_CONFLICT"],
                "proposal.existing",
                "Every managed proposal must retain canonical strict validated bytes.",
            ) from error
        if (
            value["source"]["source_id"] != source_id
            or value["source"]["archive_sha256"][:16] != match.group("archive")
            or _proposal_filename(value) != existing.name
            or intake_core.canonical_json_bytes(value) != raw
        ):
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_CONFLICT"],
                "proposal.existing_identity",
                "Managed proposal filename, content identity, and canonical bytes must agree.",
            )
        result[source_id] = (existing, raw)
    if owned_stage is not None and not owned_stage_seen:
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_CONFLICT"],
            "proposal.stage",
            "The complete precommit directory scan did not retain the exact owned stage.",
        )
    return result


def _write_subset_proposal(
    proposal_root: Path,
    proposal: Mapping[str, Any],
    *,
    precommit_check: Callable[[], None] | None = None,
) -> tuple[Path, bool]:
    expected_name = _proposal_filename(proposal)
    expected_path = proposal_root / expected_name
    canonical = intake_core.canonical_json_bytes(proposal)
    if len(canonical) > MAX_PROPOSAL_BYTES:
        raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_INVALID"], "proposal.bytes", "The bounded proposal exceeds its frozen output budget.")
    with _PROPOSAL_PUBLICATION_LOCK:
        _ensure_safe_output_directory(proposal_root)
        existing_by_source = _scan_managed_proposal_directory(proposal_root)
        source_id = proposal["source"]["source_id"]
        current = existing_by_source.get(source_id)
        if current is not None:
            existing, existing_bytes = current
            if existing.name == expected_name and existing_bytes == canonical:
                return existing, True
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_CONFLICT"],
                "proposal.identity",
                "A source already has a different Wave 01B archive, manifest, registry, or inspector identity.",
            )
        return _publish_subset_proposal(
            proposal_root,
            expected_path,
            canonical,
            precommit_check=precommit_check,
        )


def _publish_subset_proposal(
    proposal_root: Path,
    expected_path: Path,
    canonical: bytes,
    *,
    precommit_check: Callable[[], None] | None,
) -> tuple[Path, bool]:
    """Publish verified bytes through an owned stage and atomic no-replace link."""

    descriptor: int | None = None
    stage_path: Path | None = None
    stage_identity: tuple[int, int] | None = None
    committed = False
    winner = False
    try:
        for _ in range(8):
            candidate = proposal_root / f".{expected_path.name}.owned-{secrets.token_hex(16)}.tmp"
            try:
                descriptor = _open_owned_stage(candidate)
            except FileExistsError:
                continue
            stage_path = candidate
            break
        if descriptor is None or stage_path is None:
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_CONFLICT"],
                "proposal.stage",
                "A unique owned proposal stage could not be created.",
            )
        stage_identity = _descriptor_identity(descriptor, "proposal.stage")
        _assert_owned_path_identity(stage_path, descriptor, stage_identity, "proposal.stage")
        offset = 0
        while offset < len(canonical):
            written = os.write(descriptor, canonical[offset:])
            if not isinstance(written, int) or isinstance(written, bool) or written <= 0:
                raise OSError("zero or invalid proposal stage write")
            if written > len(canonical) - offset:
                raise OSError("proposal stage write exceeded its input")
            offset += written
        os.fsync(descriptor)
        if _read_owned_descriptor(descriptor, len(canonical)) != canonical:
            raise OSError("proposal stage readback mismatch")
        _assert_owned_path_identity(stage_path, descriptor, stage_identity, "proposal.stage")
        if precommit_check is not None:
            precommit_check()
        # Re-enumerate the entire closed directory after all potentially slow
        # writing and source-pin checks.  Only this exact descriptor-bound stage
        # is skipped; every foreign/stale entry still conflicts before commit.
        precommit_entries = _scan_managed_proposal_directory(
            proposal_root,
            owned_stage=(stage_path, descriptor, stage_identity),
        )
        source_id = _PROPOSAL_NAME_RE.fullmatch(expected_path.name).group("source")
        current = precommit_entries.get(source_id)
        if current is not None:
            if current[0].name != expected_path.name or current[1] != canonical:
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["PROPOSAL_CONFLICT"],
                    "proposal.identity",
                    "A precommit no-replace winner has a different canonical identity.",
                )
            winner = True
        else:
            # The process-local lock closes thread races; the atomic hard-link
            # commit closes the remaining inter-process final-name race.
            try:
                os.link(stage_path, expected_path, follow_symlinks=False)
                committed = True
            except FileExistsError:
                winner = True
        if committed:
            _assert_owned_path_identity(expected_path, descriptor, stage_identity, "proposal.write")
            if _read_regular_bounded(expected_path, MAX_PROPOSAL_BYTES, "proposal.write") != canonical:
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["PROPOSAL_CONFLICT"],
                    "proposal.write",
                    "The no-replace proposal commit did not retain canonical bytes.",
                )
        _delete_owned_stage(descriptor, stage_path, stage_identity)
        descriptor = None
        stage_path = None
        stage_identity = None
        if winner:
            existing_by_source = _scan_managed_proposal_directory(proposal_root)
            current = existing_by_source.get(_PROPOSAL_NAME_RE.fullmatch(expected_path.name).group("source"))
            if current is None or current[0].name != expected_path.name or current[1] != canonical:
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["PROPOSAL_CONFLICT"],
                    "proposal.identity",
                    "A concurrent no-replace winner has a different canonical identity.",
                )
            return expected_path, True
        _sync_proposal_directory(proposal_root)
        existing_by_source = _scan_managed_proposal_directory(proposal_root)
        source_id = _PROPOSAL_NAME_RE.fullmatch(expected_path.name).group("source")
        current = existing_by_source.get(source_id)
        if current is None or current[0].name != expected_path.name or current[1] != canonical:
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_CONFLICT"],
                "proposal.write",
                "The closed directory rescan did not retain the committed canonical proposal.",
            )
        return expected_path, False
    except MaterialArchiveSubsetError:
        if descriptor is not None and stage_path is not None and stage_identity is not None:
            _delete_owned_stage_after_error(descriptor, stage_path, stage_identity)
        raise
    except (OSError, ValueError) as error:
        if descriptor is not None and stage_path is not None and stage_identity is not None:
            _delete_owned_stage_after_error(descriptor, stage_path, stage_identity)
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_CONFLICT"],
            "proposal.write",
            "The bounded proposal could not be published without overwrite or partial final bytes.",
        ) from error
    except BaseException:
        # Cancellation and process-level interruption must not leak an open
        # owned stage.  Preserve the original signal after handle-bound cleanup;
        # if identity-safe cleanup itself fails, its typed cleanup error wins.
        if descriptor is not None and stage_path is not None and stage_identity is not None:
            _delete_owned_stage_after_error(descriptor, stage_path, stage_identity)
        raise


def _open_owned_stage(path: Path) -> int:
    if os.name != "nt":
        return os.open(
            path,
            os.O_RDWR
            | os.O_CREAT
            | os.O_EXCL
            | getattr(os, "O_BINARY", 0)
            | getattr(os, "O_NOFOLLOW", 0),
            0o600,
        )

    import ctypes
    import msvcrt
    from ctypes import wintypes

    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    create_file = kernel32.CreateFileW
    create_file.argtypes = [
        wintypes.LPCWSTR,
        wintypes.DWORD,
        wintypes.DWORD,
        ctypes.c_void_p,
        wintypes.DWORD,
        wintypes.DWORD,
        wintypes.HANDLE,
    ]
    create_file.restype = wintypes.HANDLE
    close_handle = kernel32.CloseHandle
    close_handle.argtypes = [wintypes.HANDLE]
    close_handle.restype = wintypes.BOOL
    handle = create_file(
        str(path),
        0x80000000 | 0x40000000 | 0x00010000,  # GENERIC_READ | GENERIC_WRITE | DELETE
        0x00000001,  # FILE_SHARE_READ; replacement/delete remain impossible while owned
        None,
        1,  # CREATE_NEW
        0x00000080 | 0x00200000,  # FILE_ATTRIBUTE_NORMAL | FILE_FLAG_OPEN_REPARSE_POINT
        None,
    )
    invalid_handle = wintypes.HANDLE(-1).value
    if handle == invalid_handle:
        winerror = ctypes.get_last_error()
        if winerror in {80, 183}:
            raise FileExistsError(winerror, "owned stage already exists", str(path))
        raise OSError(winerror, "CreateFileW failed for owned proposal stage", str(path))
    try:
        return msvcrt.open_osfhandle(int(handle), os.O_RDWR | getattr(os, "O_BINARY", 0))
    except BaseException:
        close_handle(handle)
        raise


def _descriptor_identity(descriptor: int, field: str) -> tuple[int, int]:
    info = os.fstat(descriptor)
    device = info.st_dev
    inode = info.st_ino
    if (
        isinstance(device, bool)
        or isinstance(inode, bool)
        or not isinstance(device, int)
        or not isinstance(inode, int)
        or device <= 0
        or inode <= 0
        or not stat_module.S_ISREG(info.st_mode)
        or _is_link_or_reparse(info)
    ):
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_CONFLICT"],
            field,
            "An owned proposal stage requires a stable positive regular-file identity.",
        )
    return int(device), int(inode)


def _assert_owned_path_identity(
    path: Path,
    descriptor: int,
    expected_identity: tuple[int, int],
    field: str,
) -> None:
    info = os.lstat(path)
    opened = os.fstat(descriptor)
    if (
        _is_link_or_reparse(info)
        or not stat_module.S_ISREG(info.st_mode)
        or (int(info.st_dev), int(info.st_ino)) != expected_identity
        or (int(opened.st_dev), int(opened.st_ino)) != expected_identity
    ):
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_CONFLICT"],
            field,
            "The owned proposal stage path no longer identifies its creation handle.",
        )


def _read_owned_descriptor(descriptor: int, expected_bytes: int) -> bytes:
    os.lseek(descriptor, 0, os.SEEK_SET)
    chunks: list[bytes] = []
    total = 0
    while total < expected_bytes + 1:
        chunk = os.read(descriptor, min(ENTRY_READ_CHUNK_BYTES, expected_bytes + 1 - total))
        if not chunk:
            break
        chunks.append(chunk)
        total += len(chunk)
    return b"".join(chunks)


def _delete_owned_stage(descriptor: int, path: Path, identity: tuple[int, int]) -> None:
    _assert_owned_path_identity(path, descriptor, identity, "proposal.stage_cleanup")
    if os.name == "nt":
        _windows_delete_descriptor_link(descriptor)
    else:
        os.unlink(path)
    os.close(descriptor)
    if path.exists():
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_CLEANUP"],
            "proposal.stage_cleanup",
            "The exact owned stage did not disappear after its delete commit.",
        )


def _delete_owned_stage_after_error(descriptor: int, path: Path, identity: tuple[int, int]) -> None:
    try:
        _delete_owned_stage(descriptor, path, identity)
    except BaseException as cleanup_error:
        try:
            os.close(descriptor)
        except OSError:
            pass
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_CLEANUP"],
            "proposal.stage_cleanup",
            "The exact owned stage could not be removed safely; it was retained for diagnosis.",
        ) from cleanup_error


def _windows_delete_descriptor_link(descriptor: int) -> None:
    import ctypes
    import msvcrt
    from ctypes import wintypes

    class FileDispositionInfo(ctypes.Structure):
        _fields_ = [("DeleteFile", wintypes.BOOL)]

    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    set_information = kernel32.SetFileInformationByHandle
    set_information.argtypes = [wintypes.HANDLE, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD]
    set_information.restype = wintypes.BOOL
    disposition = FileDispositionInfo(True)
    if not set_information(
        wintypes.HANDLE(msvcrt.get_osfhandle(descriptor)),
        4,  # FileDispositionInfo
        ctypes.byref(disposition),
        ctypes.sizeof(disposition),
    ):
        winerror = ctypes.get_last_error()
        raise OSError(winerror, "SetFileInformationByHandle(FileDispositionInfo) failed")


def _sync_proposal_directory(root: Path) -> None:
    if os.name == "nt":
        return
    descriptor = os.open(root, os.O_RDONLY | getattr(os, "O_DIRECTORY", 0))
    try:
        os.fsync(descriptor)
    finally:
        os.close(descriptor)


def _validate_subset_semantics(proposal: Mapping[str, Any]) -> None:
    if proposal["wave"]["wave_id"] != WAVE01B_ID:
        raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_INVALID"], "proposal.wave", "Use the frozen Wave 01B identity.")
    if tuple(proposal["non_claims"]) != _NON_CLAIMS:
        raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_INVALID"], "proposal.non_claims", "Keep the frozen non-claims verbatim.")
    source_id = proposal["source"]["source_id"]
    if source_id not in WAVE01B_SOURCE_IDS:
        raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_INVALID"], "proposal.source", "Use a frozen source ID.")
    for item in proposal["validated_directory_metadata"]:
        _validate_proposal_relative_path(item["relative_path"][:-1], allow_null=False)
    classifications = proposal["entry_classifications"]
    paths = [item["relative_path"] for item in classifications]
    if paths != sorted(paths) or len(paths) != len(set(paths)):
        raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_INVALID"], "proposal.entry_classifications", "Entry classification paths must be unique canonical order.")
    classification_by_path = {item["relative_path"]: item for item in classifications}
    for path in paths:
        _validate_proposal_relative_path(path, allow_null=False)
    forbidden_paths = {
        item["relative_path"]
        for item in classifications
        if item["category"] == "forbidden"
    }
    blocker_paths = {
        item["relative_path"]
        for item in proposal["forbidden_blockers"]
        if item["relative_path"] is not None
    }
    if not forbidden_paths.issubset(blocker_paths):
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.forbidden_closure",
            "Every forbidden accepted-path classification must retain a matching archive blocker.",
        )
    _validate_central_directory_closure(
        proposal["central_directory"],
        classifications,
        proposal["validated_directory_metadata"],
        proposal["forbidden_blockers"],
    )
    _validate_root_layout(
        proposal["root_layout"],
        classifications,
        proposal["validated_directory_metadata"],
        proposal["central_directory"]["rejected_entries"],
    )
    runtime = proposal["runtime_candidates"]
    expected_runtime = [
        {
            "relative_path": item["relative_path"],
            "kind": "sfz" if item["suffix"] == ".sfz" else "wav",
            "bytes": item["bytes"],
            "sha256": item["sha256"],
            "reference_state": item["reference_state"],
        }
        for item in classifications
        if item["category"] == "runtime_candidate"
    ]
    if runtime != expected_runtime:
        raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_INVALID"], "proposal.runtime_candidates", "Runtime candidates must close exactly over runtime classification entries.")
    _validate_sfz_reference_closure(proposal["sfz_closure"]["references"], classification_by_path)
    _validate_parser_projection(proposal["sfz_closure"], classification_by_path)
    static_contexts = _validate_static_include_context_closure(
        proposal["sfz_closure"]["static_include_contexts"],
        classification_by_path,
    )
    _validate_unsupported_dependency_closure(
        proposal["unsupported_runtime_dependencies"],
        proposal["sfz_closure"]["references"],
        proposal["sfz_closure"]["raw_non_wav_reference_evidence"],
        static_contexts,
        proposal["sfz_closure"]["non_wav_evidence"],
        classification_by_path,
    )
    ancillary = proposal["excluded_ancillary"]
    listed_ancillary_paths: list[str] = []
    for family in ("xml", "png", "pdf", "kontakt"):
        family_paths = [item["relative_path"] for item in ancillary[family]]
        if family_paths != sorted(family_paths):
            raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_INVALID"], "proposal.ancillary", "Ancillary entries must use canonical path order.")
        for item in ancillary[family]:
            classified = classification_by_path.get(item["relative_path"])
            if classified is None or classified["category"] != "excluded_ancillary":
                raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_INVALID"], "proposal.ancillary", "Ancillary entries must have matching entry classifications.")
            listed_ancillary_paths.append(item["relative_path"])
    has_gui_sidecars = "gui_sidecar_txt" in ancillary
    has_unpaired_count = "unpaired_gui_sidecar_count" in ancillary
    if has_gui_sidecars != has_unpaired_count:
        raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_INVALID"], "proposal.ancillary", "GUI sidecar entries and their unpaired count must appear together.")
    if has_gui_sidecars:
        sidecar_paths = [item["relative_path"] for item in ancillary["gui_sidecar_txt"]]
        if not sidecar_paths:
            raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_INVALID"], "proposal.ancillary", "Empty GUI sidecar fields are non-canonical and must be omitted.")
        if sidecar_paths != sorted(sidecar_paths):
            raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_INVALID"], "proposal.ancillary", "GUI sidecars must use canonical path order.")
        for item in ancillary["gui_sidecar_txt"]:
            classified = classification_by_path.get(item["relative_path"])
            if (
                classified is None
                or classified["category"] != "excluded_ancillary"
                or classified["suffix"] != ".txt"
                or not _is_swirly_picture_sidecar_path(item["relative_path"])
            ):
                raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_INVALID"], "proposal.ancillary", "GUI sidecars must remain in the exact closed Resources/pictures path class.")
            listed_ancillary_paths.append(item["relative_path"])
        if ancillary["unpaired_gui_sidecar_count"] != _count_unpaired_gui_sidecars(ancillary["png"], ancillary["gui_sidecar_txt"]):
            raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_INVALID"], "proposal.ancillary", "The GUI sidecar pairing count must close over the raw ancillary entries.")
    expected_ancillary_paths = [item["relative_path"] for item in classifications if item["category"] == "excluded_ancillary"]
    if sorted(listed_ancillary_paths) != expected_ancillary_paths or len(listed_ancillary_paths) != len(set(listed_ancillary_paths)):
        raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_INVALID"], "proposal.ancillary", "Every excluded ancillary entry must occur once in its closed ancillary family.")
    subset = proposal["canonical_runtime_subset"]
    expected_license_status = (
        "blocked" if proposal["license_evidence"]["blockers"] else "requires_independent_review"
    )
    if proposal["license_evidence"]["status"] != expected_license_status:
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.license_status",
            "License evidence status must be blocked exactly when its canonical blocker set is non-empty.",
        )
    if subset is not None:
        expected_subset_hash = intake_core.sha256_canonical(
            {
                "subset_schema_version": "runtime-subset-v1",
                "source_id": source_id,
                "archive_sha256": proposal["source"]["archive_sha256"],
                "entries": runtime,
            }
        )
        if subset["entry_count"] != len(runtime) or subset["sha256"] != expected_subset_hash:
            raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_INVALID"], "proposal.runtime_subset", "The canonical runtime subset hash does not close.")
    expected_status, expected_next_step = _derive_canonical_disposition(
        proposal["forbidden_blockers"],
        proposal["license_evidence"],
        proposal["sfz_closure"],
        proposal["unsupported_runtime_dependencies"],
    )
    if proposal["status"] != expected_status or proposal["next_step"] != expected_next_step:
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.status",
            "Status and next step must equal the single canonical blocker-priority projection.",
        )
    identity_prefix = hashlib.sha256(_proposal_identity(proposal)).hexdigest()[:16]
    expected_id = f"wave01b.{source_id}.{proposal['source']['archive_sha256'][:16]}.{identity_prefix}"
    if proposal["proposal_id"] != expected_id:
        raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_INVALID"], "proposal.proposal_id", "Proposal identity must match canonical input facts.")


def _derive_canonical_disposition(
    forbidden_blockers: list[Mapping[str, Any]],
    license_evidence: Mapping[str, Any],
    sfz_closure: Mapping[str, Any],
    unsupported_dependencies: list[Mapping[str, Any]],
) -> tuple[str, str]:
    """Pure, shared Wave 01B blocker-priority projection."""

    if forbidden_blockers:
        return "blocked_archive", "remain_blocked"
    if license_evidence["status"] == "blocked":
        return "blocked_license", "license_review_required"
    if sfz_closure["status"] == "blocked":
        return "blocked_sfz_closure", "sfz_contract_required"
    if unsupported_dependencies:
        next_step = (
            "flac_parser_required"
            if any(item["kind"] == "flac" for item in unsupported_dependencies)
            else "sfz_contract_required"
        )
        return "blocked_runtime_dependency", next_step
    return "requires_independent_review", "independent_review"


def _validate_sfz_reference_closure(
    references: list[Mapping[str, Any]],
    classification_by_path: Mapping[str, Mapping[str, Any]],
) -> None:
    """Apply the one legal state/verifier projection for each target class."""

    ordered = sorted(references, key=_sfz_reference_sort_key)
    if references != ordered or len({_sfz_reference_identity(item) for item in references}) != len(references):
        raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_INVALID"], "proposal.sfz.references", "SFZ references must be unique canonical relations.")
    for item in references:
        _validate_proposal_relative_path(item["source_sfz"], allow_null=False)
        source = classification_by_path.get(item["source_sfz"])
        if source is None or source["category"] != "runtime_candidate" or source["suffix"] != ".sfz":
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_INVALID"],
                "proposal.sfz.reference_source",
                "Every SFZ relation must name one accepted hashed SFZ source entry.",
            )
        if not isinstance(item["resolved_path"], str):
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_INVALID"],
                "proposal.sfz.reference_target",
                "Serialized parser relations must retain their resolved safe relative target path.",
            )
        _validate_proposal_relative_path(item["resolved_path"], allow_null=False)
        target_path = item["resolved_path"]
        target = classification_by_path.get(target_path)
        if target is None:
            expected = {
                "target_category": None,
                "target_entry_sha256": None,
                "target_entry_bytes": None,
                "target_runtime_format": None,
                "parser_verification": "missing",
                "state": "missing",
            }
        else:
            target_format = _target_runtime_format(target)
            if item["reference_kind"] == "include":
                if target["category"] == "runtime_candidate" and target["suffix"] == ".sfz":
                    state, verification = "resolved", "not_applicable"
                else:
                    state, verification = "invalid", "blocked"
            elif target["category"] == "runtime_candidate" and target["suffix"] == ".wav":
                state, verification = "resolved", "validated_wav"
            elif target["category"] == "unsupported_runtime_dependency":
                state = verification = "unsupported_runtime_dependency"
            elif target["category"] == "excluded_ancillary":
                state = verification = "excluded_ancillary"
            else:
                state, verification = "invalid", "blocked"
            expected = {
                "target_category": target["category"],
                "target_entry_sha256": target["sha256"],
                "target_entry_bytes": target["bytes"],
                "target_runtime_format": target_format,
                "parser_verification": verification,
                "state": state,
            }
        if any(item[field] != value for field, value in expected.items()):
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_INVALID"],
                "proposal.sfz.reference_matrix",
                "Reference state, verifier, format, and target facts must equal the target-class projection.",
            )


def _target_runtime_format(target: Mapping[str, Any]) -> str | None:
    if target["suffix"] == ".sfz":
        return "sfz"
    if target["suffix"] == ".wav":
        return "wav"
    if target["suffix"] == ".flac":
        return "flac"
    if target["category"] == "unsupported_runtime_dependency":
        return "non_wav_audio"
    return None


def _sfz_reference_sort_key(item: Mapping[str, Any]) -> tuple[Any, ...]:
    return (
        item["source_sfz"],
        item["source_line"],
        item["reference_kind"],
        item["requested"],
        item["resolved_path"] or "",
        item["target_category"] or "",
        item["state"],
        item["parser_verification"],
    )


def _sfz_reference_identity(item: Mapping[str, Any]) -> tuple[Any, ...]:
    return (
        item["source_sfz"],
        item["source_line"],
        item["reference_kind"],
        item["requested"],
        item["resolved_path"],
        item["target_category"],
        item["target_entry_sha256"],
        item["target_entry_bytes"],
        item["target_runtime_format"],
        item["parser_verification"],
        item["state"],
    )


def _validate_parser_projection(
    sfz_closure: Mapping[str, Any],
    classification_by_path: Mapping[str, Mapping[str, Any]],
) -> None:
    """Bidirectionally close patches, parser relations, include graph, and roots."""

    references = sfz_closure["references"]
    patches = sfz_closure["patches"]
    patch_paths = [item["sfz_path"] for item in patches]
    if patch_paths != sorted(patch_paths) or len(patch_paths) != len(set(patch_paths)):
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.sfz.patches",
            "Parser patch paths must be unique canonical SFZ paths.",
        )
    patch_by_path = {item["sfz_path"]: item for item in patches}
    sfz_classification_paths = {
        path
        for path, item in classification_by_path.items()
        if item["category"] == "runtime_candidate" and item["suffix"] == ".sfz"
    }
    if sfz_closure["status"] == "complete" and set(patch_paths) != sfz_classification_paths:
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.sfz.complete_patches",
            "A complete parser projection must contain exactly every accepted SFZ path.",
        )
    if (sfz_closure["status"] == "blocked") != bool(sfz_closure["blockers"]):
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.sfz.status",
            "SFZ closure status must be blocked exactly when its canonical blocker set is non-empty.",
        )
    for path, patch in patch_by_path.items():
        classified = classification_by_path.get(path)
        if classified is None or classified["category"] != "runtime_candidate" or classified["suffix"] != ".sfz":
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_INVALID"],
                "proposal.sfz.patch_source",
                "Every parser patch must bind one accepted hashed SFZ entry.",
            )
        for field in ("include_targets", "sample_paths"):
            if patch[field] != sorted(patch[field]) or len(patch[field]) != len(set(patch[field])):
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["PROPOSAL_INVALID"],
                    "proposal.sfz.patch_order",
                    "Patch include and sample paths must be unique canonical arrays.",
                )

    include_by_source: dict[str, list[Mapping[str, Any]]] = {}
    sample_by_source: dict[str, list[Mapping[str, Any]]] = {}
    for reference in references:
        target = classification_by_path.get(reference["resolved_path"])
        successful_state = (
            reference["state"] == "resolved"
            if reference["reference_kind"] == "include"
            else reference["state"] in {"resolved", "unsupported_runtime_dependency"}
        )
        if reference["source_sfz"] in patch_by_path and not successful_state:
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_INVALID"],
                "proposal.sfz.patch_reference_state",
                "A successfully parsed patch cannot retain an invalid, missing, or excluded parser relation.",
            )
        if reference["reference_kind"] == "include" and reference["state"] == "resolved":
            include_by_source.setdefault(reference["source_sfz"], []).append(reference)
        elif reference["reference_kind"] == "sample":
            sample_by_source.setdefault(reference["source_sfz"], []).append(reference)
            if target is None and reference["state"] != "missing":
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["PROPOSAL_INVALID"],
                    "proposal.sfz.sample_projection",
                    "A parser sample relation without a target must remain missing.",
                )

    aggregate_include_targets: set[str] = set()
    for patch_path, patch in patch_by_path.items():
        visited: set[str] = set()
        active: set[str] = set()
        include_targets: set[str] = set()

        def walk(path: str, depth: int) -> None:
            if depth > MAX_PARSER_PROJECTION_DEPTH or path in active:
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["PROPOSAL_INVALID"],
                    "proposal.sfz.patch_graph",
                    "Parser patch include graphs must be bounded and acyclic.",
                )
            if path in visited:
                return
            active.add(path)
            visited.add(path)
            for relation in include_by_source.get(path, []):
                target_path = relation["resolved_path"]
                include_targets.add(target_path)
                walk(target_path, depth + 1)
            active.remove(path)

        walk(patch_path, 0)
        sample_relations = [
            relation
            for source_path in visited
            for relation in sample_by_source.get(source_path, [])
        ]
        if any(
            relation["state"] not in {"resolved", "unsupported_runtime_dependency"}
            for relation in sample_relations
        ):
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_INVALID"],
                "proposal.sfz.patch_sample_state",
                "A complete parser patch cannot contain missing, ancillary, or invalid sample relations.",
            )
        relation_keys = {
            (
                relation["source_sfz"],
                relation["source_line"],
                relation["requested"],
                relation["resolved_path"],
            )
            for relation in sample_relations
        }
        expected_sample_paths = sorted({relation["resolved_path"] for relation in sample_relations})
        if (
            patch["include_targets"] != sorted(include_targets)
            or patch["sample_paths"] != expected_sample_paths
            or patch["sample_reference_count"] != len(relation_keys)
        ):
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_INVALID"],
                "proposal.sfz.patch_projection",
                "Patch sample counts/paths and include targets must derive from parser relations.",
            )
        aggregate_include_targets.update(include_targets)

    expected_roots = set(patch_paths) - aggregate_include_targets
    if sfz_closure["root_patch_count"] != len(expected_roots):
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.sfz.root_patch_count",
            "Root patch count must derive from unique patch paths and their include graph.",
        )
    for path, patch in patch_by_path.items():
        if patch["is_root_patch"] != (path in expected_roots):
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_INVALID"],
                "proposal.sfz.root_patch",
                "Each root flag must derive from the complete parser include graph.",
            )


def _validate_unsupported_dependency_closure(
    dependencies: list[Mapping[str, Any]],
    parser_references: list[Mapping[str, Any]],
    canonical_raw_evidence: list[Mapping[str, Any]],
    static_contexts: Mapping[str, Mapping[str, Any]],
    evidence_summary: Mapping[str, Any],
    classification_by_path: Mapping[str, Mapping[str, Any]],
) -> None:
    dependency_paths = [item["relative_path"] for item in dependencies]
    expected_dependency_paths = sorted(
        path
        for path, item in classification_by_path.items()
        if item["category"] == "unsupported_runtime_dependency"
    )
    if dependency_paths != expected_dependency_paths or len(dependency_paths) != len(set(dependency_paths)):
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.unsupported",
            "Every unsupported classification must have exactly one canonical dependency record.",
        )
    flattened: list[dict[str, Any]] = []
    raw_evidence: list[dict[str, Any]] = []
    parser_evidence_keys: set[tuple[str, int, str]] = set()
    all_evidence_keys: set[tuple[str, int, str]] = set()
    used_context_roots: set[str] = set()
    for dependency in dependencies:
        path = dependency["relative_path"]
        classified = classification_by_path[path]
        expected_kind = "flac" if classified["suffix"] == ".flac" else "non_wav_audio"
        if (
            dependency["bytes"] != classified["bytes"]
            or dependency["sha256"] != classified["sha256"]
            or dependency["kind"] != expected_kind
        ):
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_INVALID"],
                "proposal.unsupported_target",
                "Unsupported dependency bytes/hash/kind must match its unique central classification.",
            )
        evidence = dependency["reference_evidence"]
        if evidence != sorted(evidence, key=_non_wav_evidence_sort_key):
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_INVALID"],
                "proposal.reference_evidence",
                "Non-WAV reference evidence must use canonical target/source/line ordering.",
            )
        source_paths: set[str] = set()
        for item in evidence:
            key = (item["source_sfz"], item["source_line"], item["target_path"])
            if key in all_evidence_keys:
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["PROPOSAL_INVALID"],
                    "proposal.reference_evidence",
                    "The same source/line/target non-WAV relation cannot appear twice.",
                )
            all_evidence_keys.add(key)
            if item["target_path"] != path:
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["PROPOSAL_INVALID"],
                    "proposal.reference_evidence_target",
                    "Each evidence relation must target the dependency record that contains it.",
                )
            _validate_proposal_relative_path(item["source_sfz"], allow_null=False)
            source = classification_by_path.get(item["source_sfz"])
            if (
                source is None
                or source["category"] != "runtime_candidate"
                or source["suffix"] != ".sfz"
                or item["source_entry_sha256"] != source["sha256"]
            ):
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["PROPOSAL_INVALID"],
                    "proposal.reference_evidence_source",
                    "Evidence must bind the exact accepted SFZ path and entry hash.",
                )
            if item["verification"] == "parser_verified_non_wav":
                parser_evidence_keys.add(key)
            else:
                roots = item["context_root_sfzs"]
                if roots != sorted(roots) or len(roots) != len(set(roots)) or not roots:
                    raise MaterialArchiveSubsetError(
                        SUBSET_CODES["PROPOSAL_INVALID"],
                        "proposal.raw_context_roots",
                        "Raw evidence context roots must be non-empty unique canonical paths.",
                    )
                for context_root in roots:
                    context = static_contexts.get(context_root)
                    if context is None or item["source_sfz"] not in context["reachable_sfzs"]:
                        raise MaterialArchiveSubsetError(
                            SUBSET_CODES["PROPOSAL_INVALID"],
                            "proposal.raw_context_roots",
                            "Every raw evidence root must prove an exact static include path to its lexical source.",
                        )
                    try:
                        context_target = _resolve_static_context_literal(
                            context["fixed_base"] or "",
                            item["requested"],
                            field_prefix="proposal.raw_sample",
                        )
                    except _SfzClosureBlocked as error:
                        raise MaterialArchiveSubsetError(
                            SUBSET_CODES["PROPOSAL_INVALID"],
                            "proposal.raw_context_target",
                            "Raw evidence must retain one safe fixed-base target relation.",
                        ) from error
                    if context_target != path:
                        raise MaterialArchiveSubsetError(
                            SUBSET_CODES["PROPOSAL_INVALID"],
                            "proposal.raw_context_target",
                            "Every supporting context root must resolve the lexical token to its containing dependency.",
                        )
                    used_context_roots.add(context_root)
                raw_evidence.append(dict(item))
            source_paths.add(item["source_sfz"])
            flattened.append(dict(item))
        if dependency["referenced_by"] != sorted(source_paths):
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_INVALID"],
                "proposal.referenced_by",
                "referenced_by must equal the deduplicated union of both evidence verification classes.",
            )
    expected_parser_keys = set()
    for item in parser_references:
        target_path = item["resolved_path"]
        target = classification_by_path.get(target_path) if isinstance(target_path, str) else None
        if (
            item["reference_kind"] == "sample"
            and target is not None
            and target["category"] == "unsupported_runtime_dependency"
        ):
            expected_parser_keys.add((item["source_sfz"], item["source_line"], target_path))
    if parser_evidence_keys != expected_parser_keys:
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.parser_non_wav_evidence",
            "Parser-verified non-WAV references and evidence must be bidirectionally identical.",
        )
    raw_evidence.sort(key=_non_wav_evidence_sort_key)
    if list(canonical_raw_evidence) != raw_evidence:
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.raw_non_wav_evidence",
            "The canonical raw scanner output and per-dependency raw evidence must be bidirectionally identical.",
        )
    if set(static_contexts) != used_context_roots:
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.raw_context_roots",
            "Serialized static include contexts must equal the exact roots used by raw lexical evidence.",
        )
    flattened.sort(key=_non_wav_evidence_sort_key)
    if len(flattened) > MAX_NON_WAV_REFERENCE_EVIDENCE:
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.reference_evidence_count",
            "Non-WAV evidence exceeds the frozen proposal relation budget.",
        )
    expected_summary = _summarize_non_wav_evidence(dependencies)
    if dict(evidence_summary) != expected_summary:
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.reference_evidence_summary",
            "The non-WAV evidence summary must close over every dependency relation.",
        )


def _validate_static_include_context_closure(
    contexts: list[Mapping[str, Any]],
    classification_by_path: Mapping[str, Mapping[str, Any]],
) -> dict[str, Mapping[str, Any]]:
    roots = [item["context_root_sfz"] for item in contexts]
    if roots != sorted(roots) or len(roots) != len(set(roots)):
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.static_include_contexts",
            "Static include contexts must use unique canonical root order.",
        )
    if len(contexts) > MAX_STATIC_INCLUDE_ROOTS:
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.static_include_contexts",
            "Static include contexts exceed the frozen root budget.",
        )
    total_nodes = 0
    total_bytes = 0
    total_edges = 0
    result: dict[str, Mapping[str, Any]] = {}
    for context in contexts:
        root = context["context_root_sfz"]
        _validate_proposal_relative_path(root, allow_null=False)
        expected_base = root.rsplit("/", 1)[0] if "/" in root else None
        if context["fixed_base"] != expected_base:
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_INVALID"],
                "proposal.static_include_base",
                "A static context fixed base must be exactly its candidate root parent.",
            )
        reachable = context["reachable_sfzs"]
        if reachable != sorted(reachable) or len(reachable) != len(set(reachable)) or root not in reachable:
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_INVALID"],
                "proposal.static_include_reachable",
                "Reachable SFZ paths must be a unique canonical graph containing its root.",
            )
        for path in reachable:
            _validate_proposal_relative_path(path, allow_null=False)
            classified = classification_by_path.get(path)
            if classified is None or classified["category"] != "runtime_candidate" or classified["suffix"] != ".sfz":
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["PROPOSAL_INVALID"],
                    "proposal.static_include_reachable",
                    "Every static context node must bind an accepted hashed SFZ entry.",
                )
            total_nodes += 1
            total_bytes += classified["bytes"]
        edges = context["include_edges"]
        ordered_edges = sorted(
            edges,
            key=lambda item: (
                item["source_sfz"],
                item["source_line"],
                item["requested"],
                item["target_sfz"],
            ),
        )
        edge_keys = {
            (item["source_sfz"], item["source_line"], item["requested"], item["target_sfz"])
            for item in edges
        }
        if edges != ordered_edges or len(edge_keys) != len(edges):
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_INVALID"],
                "proposal.static_include_edges",
                "Static include edges must be unique canonical relations.",
            )
        adjacency: dict[str, list[str]] = {path: [] for path in reachable}
        for edge in edges:
            if edge["source_sfz"] not in adjacency or edge["target_sfz"] not in adjacency:
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["PROPOSAL_INVALID"],
                    "proposal.static_include_edges",
                    "Every static include edge must remain inside its serialized reachable graph.",
                )
            try:
                expected_target = _resolve_static_context_literal(
                    context["fixed_base"] or "",
                    edge["requested"],
                    field_prefix="proposal.raw_include",
                )
            except _SfzClosureBlocked as error:
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["PROPOSAL_INVALID"],
                    "proposal.static_include_edges",
                    "Static include edges must retain safe fixed-base literals.",
                ) from error
            if expected_target != edge["target_sfz"]:
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["PROPOSAL_INVALID"],
                    "proposal.static_include_edges",
                    "Each static include edge target must derive exactly from its fixed base and literal.",
                )
            adjacency[edge["source_sfz"]].append(edge["target_sfz"])
        visited: set[str] = set()
        active: set[str] = set()

        def walk(path: str, depth: int) -> None:
            if depth > MAX_STATIC_INCLUDE_DEPTH or path in active:
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["PROPOSAL_INVALID"],
                    "proposal.static_include_graph",
                    "Static include proof graphs must be bounded and acyclic.",
                )
            if path in visited:
                return
            active.add(path)
            visited.add(path)
            for target in adjacency[path]:
                walk(target, depth + 1)
            active.remove(path)

        walk(root, 0)
        if visited != set(reachable):
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_INVALID"],
                "proposal.static_include_graph",
                "Every serialized context node must be reachable from its candidate root.",
            )
        total_edges += len(edges)
        result[root] = context
    if (
        total_nodes > MAX_STATIC_INCLUDE_GRAPH_NODES
        or total_bytes > MAX_STATIC_INCLUDE_GRAPH_BYTES
        or total_edges > MAX_STATIC_INCLUDE_GRAPH_EDGES
    ):
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.static_include_graph",
            "Serialized static include proof resources exceed their frozen bounds.",
        )
    return result


def _validate_central_directory_closure(
    central: Mapping[str, Any],
    classifications: list[Mapping[str, Any]],
    directories: list[Mapping[str, Any]],
    forbidden_blockers: list[Mapping[str, Any]],
) -> None:
    rejected = central["rejected_entries"]
    rejected_indices = [item["central_index"] for item in rejected]
    if rejected_indices != sorted(rejected_indices) or len(rejected_indices) != len(set(rejected_indices)):
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.central.rejected_entries",
            "Rejected central entries must have unique canonical central-index order.",
        )
    if central["rejected_entry_count"] != len(rejected):
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.central.rejected_count",
            "Rejected entry count must equal unique rejected central indices.",
        )
    if central["accepted_non_directory_entry_count"] != len(classifications):
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.central.accepted_non_directory",
            "Accepted non-directory count must equal the classification array.",
        )
    if central["accepted_directory_entry_count"] != len(directories):
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.central.accepted_directory",
            "Accepted directory count must equal validated directory metadata.",
        )
    rejected_directories = sum(item["entry_kind"] == "directory" for item in rejected)
    rejected_non_directories = sum(item["entry_kind"] == "non_directory" for item in rejected)
    if central["directory_entry_count"] != len(directories) + rejected_directories:
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.central.raw_directory",
            "Raw directory count must include accepted and rejected directory members.",
        )
    if central["non_directory_entry_count"] != len(classifications) + rejected_non_directories:
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.central.raw_non_directory",
            "Raw non-directory count must include accepted and rejected regular members.",
        )
    if (
        central["entry_count"] != central["directory_entry_count"] + central["non_directory_entry_count"]
        or central["entry_count"]
        != central["accepted_directory_entry_count"]
        + central["accepted_non_directory_entry_count"]
        + central["rejected_entry_count"]
    ):
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.central.entry_count",
            "Raw and accepted/rejected central counts must close exactly.",
        )
    accepted_indices = [item["central_index"] for item in classifications] + [item["central_index"] for item in directories]
    all_indices = accepted_indices + rejected_indices
    if sorted(all_indices) != list(range(central["entry_count"])) or len(all_indices) != len(set(all_indices)):
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.central.indices",
            "Accepted and rejected arrays must partition every raw central index exactly once.",
        )
    forbidden_set = {
        (item["code"], item["field"], item["relative_path"])
        for item in forbidden_blockers
    }
    for item in rejected:
        if item["relative_path"] is not None:
            _validate_proposal_relative_path(item["relative_path"], allow_null=False)
            if item["depth"] != len(item["relative_path"].split("/")):
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["PROPOSAL_INVALID"],
                    "proposal.central.rejected_depth",
                    "Rejected safe-path depth must match its canonical relative path.",
                )
        blocker_keys = [
            (blocker["code"], blocker["field"], blocker["relative_path"])
            for blocker in item["blockers"]
        ]
        if blocker_keys != sorted(blocker_keys, key=lambda value: (value[1], value[2] or "", value[0])) or len(blocker_keys) != len(set(blocker_keys)):
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_INVALID"],
                "proposal.central.rejected_blockers",
                "Rejected member blocker identities must be unique canonical facts.",
            )
        if not set(blocker_keys).issubset(forbidden_set):
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_INVALID"],
                "proposal.central.rejected_blockers",
                "Every rejected-member blocker must also exist in the proposal blocker closure.",
            )
    expected_compressed = sum(item["compressed_bytes"] for item in classifications) + sum(
        item["compressed_bytes"] for item in rejected
    )
    expected_unpacked = sum(item["bytes"] for item in classifications) + sum(
        item["unpacked_bytes"] for item in rejected
    )
    depths = [len(item["relative_path"].split("/")) for item in classifications]
    depths.extend(len(item["relative_path"][:-1].split("/")) for item in directories)
    depths.extend(item["depth"] for item in rejected)
    if central["compressed_bytes"] != expected_compressed or central["unpacked_bytes"] != expected_unpacked:
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.central.bytes",
            "Raw compressed/unpacked totals must close over accepted and rejected central members.",
        )
    if not depths or central["max_depth"] != max(depths):
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.central.max_depth",
            "Raw max depth must close over every accepted and rejected central member.",
        )


def _validate_root_layout(
    root_layout: Mapping[str, Any],
    classifications: list[Mapping[str, Any]],
    directories: list[Mapping[str, Any]],
    rejected_entries: list[Mapping[str, Any]],
) -> None:
    """Close raw root layout over every accepted or safely-spelled member."""

    expected = _derive_root_layout(classifications, directories, rejected_entries)
    if dict(root_layout) != expected:
        raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_INVALID"], "proposal.root_layout", "Root layout must retain its canonical archive-relative component closure.")


def _derive_root_layout(
    classifications: list[Mapping[str, Any]],
    directories: list[Mapping[str, Any]],
    rejected_entries: list[Mapping[str, Any]],
) -> dict[str, Any]:
    """Pure raw-layout projection; unsafe raw names never enter this helper."""

    component_types: dict[str, set[str]] = {}

    def add_path(path: str, *, entry_kind: str) -> None:
        parts = path.split("/")
        kind = "file" if entry_kind == "non_directory" and len(parts) == 1 else "directory_prefix"
        component_types.setdefault(parts[0], set()).add(kind)

    for item in classifications:
        add_path(item["relative_path"], entry_kind="non_directory")
    for item in directories:
        add_path(item["relative_path"][:-1], entry_kind="directory")
    for item in rejected_entries:
        path = item.get("relative_path")
        if isinstance(path, str):
            add_path(path, entry_kind=item["entry_kind"])
    if not component_types:
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_INVALID"],
            "proposal.root_layout",
            "At least one safely-spelled archive member must define raw root layout.",
        )
    components: list[dict[str, str]] = []
    for name in sorted(component_types):
        if "/" in name:
            raise MaterialArchiveSubsetError(
                SUBSET_CODES["PROPOSAL_INVALID"],
                "proposal.root_layout",
                "Top-level components must remain single safe path components.",
            )
        _validate_proposal_relative_path(name, allow_null=False)
        kinds = component_types[name]
        component_kind = next(iter(kinds)) if len(kinds) == 1 else "mixed"
        components.append({"name": name, "kind": component_kind})
    names = [item["name"] for item in components]
    if len(components) == 1 and components[0]["kind"] == "directory_prefix":
        layout_kind = "single_directory_root"
        root_directory: str | None = components[0]["name"]
    elif all(item["kind"] == "file" for item in components):
        layout_kind = "flat_root"
        root_directory = None
    else:
        layout_kind = "multi_component_root"
        root_directory = None
    preimage = {
        "layout_schema_version": "archive-root-layout-v1",
        "layout_kind": layout_kind,
        "root_directory": root_directory,
        "top_level_components": names,
        "components": components,
    }
    return {**preimage, "canonical_sha256": intake_core.sha256_canonical(preimage)}


def _validate_proposal_relative_path(path: Any, *, allow_null: bool) -> None:
    if path is None and allow_null:
        return
    if not isinstance(path, str) or not path:
        raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_INVALID"], "proposal.path", "Proposal paths must be safe relative archive paths.")
    try:
        intake_core._validate_archive_entry_name(path, {"max_path_chars": 240, "max_depth": 16})
    except intake_core.MaterialIntakeError as error:
        raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_INVALID"], "proposal.path", "Proposal paths must be safe relative archive paths.") from error


def _verify_old_wave01a_proposal(path: Path, wave_source: Mapping[str, Any], source_id: str) -> str:
    raw = _read_regular_bounded(path, MAX_PROPOSAL_BYTES, "wave01a.proposal")
    digest = hashlib.sha256(raw).hexdigest()
    try:
        value = _strict_json_loads(raw.decode("utf-8", errors="strict"))
        validate_named_schema(value, "material-acquisition-pin-proposal.v1.schema.json")
    except (UnicodeDecodeError, ValueError, ContractValidationError) as error:
        raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_CONFLICT"], "wave01a.proposal", "The frozen Wave 01A proposal is unavailable or malformed.") from error
    if (
        value.get("source_id") != source_id
        or value.get("status") != "blocked"
        or value.get("archive", {}).get("sha256") != wave_source["archive_sha256"]
        or value.get("archive", {}).get("bytes") != wave_source["archive_bytes"]
    ):
        raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_CONFLICT"], "wave01a.proposal", "The historical proposal no longer closes over the frozen archive.")
    return digest


def _snapshot_partial_metadata(path: Path) -> tuple[int, int, int, int]:
    # Intentionally lstat only: the retained partial is never opened, hashed,
    # renamed, reused, extracted, or otherwise read as an archive.
    return _snapshot_regular_metadata(path, "quarantine.retained_partial")


def _snapshot_regular_metadata(path: Path, field: str) -> tuple[int, int, int, int]:
    _assert_safe_regular_file(path, field)
    info = os.lstat(path)
    return (int(info.st_dev), int(info.st_ino), int(info.st_size), int(info.st_mtime_ns))


def _suffix(path: str) -> str:
    name = path.rsplit("/", 1)[-1]
    return Path(name).suffix.casefold()


def _append_blocker(blockers: list[dict[str, Any]], code: str, field: str, relative_path: str | None) -> None:
    candidate = {"code": code, "field": field, "relative_path": relative_path}
    if candidate not in blockers:
        blockers.append(candidate)


def _append_rejected_central_entry(
    rejected_entries: list[dict[str, Any]],
    blockers: list[dict[str, Any]],
    *,
    central_index: int,
    entry_kind: str,
    relative_path: str | None,
    compressed_bytes: int,
    unpacked_bytes: int,
    depth: int,
    field: str,
    blocker_relative_path: str | None,
) -> None:
    """Record one pre-acceptance central member without losing raw facts."""

    blocker = {
        "code": "MATERIAL_WAVE01B_ARCHIVE_UNSAFE",
        "field": field,
        "relative_path": blocker_relative_path,
    }
    _append_blocker(blockers, blocker["code"], blocker["field"], blocker["relative_path"])
    existing = next((item for item in rejected_entries if item["central_index"] == central_index), None)
    if existing is None:
        rejected_entries.append(
            {
                "central_index": central_index,
                "entry_kind": entry_kind,
                "relative_path": relative_path,
                "compressed_bytes": compressed_bytes,
                "unpacked_bytes": unpacked_bytes,
                "depth": depth,
                "blockers": [blocker],
            }
        )
        return
    if (
        existing["entry_kind"] != entry_kind
        or existing["relative_path"] != relative_path
        or existing["compressed_bytes"] != compressed_bytes
        or existing["unpacked_bytes"] != unpacked_bytes
        or existing["depth"] != depth
    ):
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["ARCHIVE_UNSAFE"],
            "archive.central_index",
            "A rejected central member must retain one stable raw identity.",
        )
    if blocker not in existing["blockers"]:
        existing["blockers"].append(blocker)
        existing["blockers"].sort(key=lambda item: (item["field"], item["relative_path"] or "", item["code"]))


@lru_cache(maxsize=4)
def _load_local_schema(schema_name: str) -> dict[str, Any]:
    if schema_name not in {WAVE01B_MANIFEST_SCHEMA, SUBSET_PROPOSAL_SCHEMA}:
        raise ContractValidationError("$", "unknown Wave 01B schema")
    path = _managed_workspace_root() / "schemas" / "music" / schema_name
    value = _read_checked_in_json(path, "schema")
    if not isinstance(value, dict):
        raise ContractValidationError("$", "schema root must be an object")
    schema_contract._assert_supported_schema(value, "$")
    return value


def _validate_against_local_schema(value: Any, schema_name: str) -> None:
    schema = _load_local_schema(schema_name)
    schema_contract._validate(value, schema, schema, "$", None)


def _managed_workspace_root() -> Path:
    return Path(__file__).absolute().parents[3]


def _read_checked_in_json(path: Path, field: str) -> Any:
    raw = _read_regular_bounded(path, MAX_PROPOSAL_BYTES, field)
    try:
        return _strict_json_loads(raw.decode("utf-8", errors="strict"))
    except (UnicodeDecodeError, ValueError) as error:
        raise MaterialArchiveSubsetError(SUBSET_CODES["MANIFEST_INVALID"], field, "The checked-in JSON contract must be strict UTF-8 JSON.") from error


def _strict_json_loads(text: str) -> Any:
    def reject_duplicate_keys(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
        result: dict[str, Any] = {}
        for key, value in pairs:
            if key in result:
                raise ValueError("duplicate JSON key")
            result[key] = value
        return result

    return json.loads(text, object_pairs_hook=reject_duplicate_keys)


def _sha256_checked_in_file(path: Path, field: str) -> str:
    return hashlib.sha256(_read_regular_bounded(path, MAX_PROPOSAL_BYTES, field)).hexdigest()


def _read_regular_bounded(path: Path, maximum: int, field: str) -> bytes:
    _assert_safe_regular_file(path, field)
    descriptor = _open_regular_readonly(path, field)
    try:
        chunks: list[bytes] = []
        total = 0
        while True:
            chunk = os.read(descriptor, min(ENTRY_READ_CHUNK_BYTES, maximum + 1 - total))
            if not chunk:
                break
            total += len(chunk)
            if total > maximum:
                raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_CONFLICT"], field, "A bounded checked-in contract file is too large.")
            chunks.append(chunk)
        return b"".join(chunks)
    except OSError as error:
        raise MaterialArchiveSubsetError(SUBSET_CODES["QUARANTINE_UNSAFE"], field, "A required regular file cannot be read safely.") from error
    finally:
        try:
            os.close(descriptor)
        except OSError:
            pass


def _ensure_safe_output_directory(path: Path) -> None:
    parent = path.parent
    _assert_safe_regular_directory(parent, "proposal.parent")
    try:
        os.lstat(path)
    except FileNotFoundError as error:
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_CONFLICT"],
            "proposal.readme",
            "The managed proposal directory and its frozen README must already exist before publication.",
        ) from error
    except OSError as error:
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_CONFLICT"],
            "proposal.directory",
            "The managed proposal directory cannot be inspected safely.",
        ) from error
    _assert_safe_regular_directory(path, "proposal.directory")


def _safe_proposal_files(root: Path) -> list[Path]:
    try:
        values = list(root.iterdir())
    except OSError as error:
        raise MaterialArchiveSubsetError(SUBSET_CODES["PROPOSAL_CONFLICT"], "proposal.directory", "The proposal directory cannot be enumerated safely.") from error
    result = []
    readme_seen = False
    for value in values:
        _assert_safe_regular_file(value, "proposal.directory")
        if value.name == "README.md":
            if readme_seen:
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["PROPOSAL_CONFLICT"],
                    "proposal.readme",
                    "The managed directory must contain exactly one frozen README.md.",
                )
            raw = _read_regular_bounded(value, PROPOSAL_README_BYTES, "proposal.readme")
            if (
                len(raw) != PROPOSAL_README_BYTES
                or hashlib.sha256(raw).hexdigest() != PROPOSAL_README_SHA256
            ):
                raise MaterialArchiveSubsetError(
                    SUBSET_CODES["PROPOSAL_CONFLICT"],
                    "proposal.readme",
                    "The exact README.md bytes do not match the frozen managed-directory identity.",
                )
            readme_seen = True
            continue
        result.append(value)
    if not readme_seen:
        raise MaterialArchiveSubsetError(
            SUBSET_CODES["PROPOSAL_CONFLICT"],
            "proposal.readme",
            "The managed proposal directory must contain its exact frozen README.md.",
        )
    return sorted(result, key=lambda item: item.name)


def _assert_safe_regular_directory(path: Path, field: str) -> None:
    _assert_safe_directory_chain(path, field)


def _assert_safe_regular_file(path: Path, field: str) -> None:
    try:
        _assert_safe_directory_chain(path.parent, field)
        info = os.lstat(path)
    except MaterialArchiveSubsetError:
        raise
    except OSError as error:
        raise MaterialArchiveSubsetError(SUBSET_CODES["QUARANTINE_UNSAFE"], field, "A managed file is missing or unsafe.") from error
    if _is_link_or_reparse(info) or not stat_module.S_ISREG(info.st_mode):
        raise MaterialArchiveSubsetError(SUBSET_CODES["QUARANTINE_UNSAFE"], field, "A managed file must be a non-link regular file.")


def _assert_safe_directory_chain(path: Path, field: str) -> None:
    """lstat every managed directory component before a file is opened.

    Production paths are all derived beneath the workspace root, so their
    complete lexical chain is checked.  The private tiny-fixture seam may use
    a system temporary directory; there we deliberately check only the direct
    fixture parent rather than asserting trust over unrelated OS ancestors.
    """

    root = _managed_workspace_root()
    try:
        relative = path.relative_to(root)
    except ValueError:
        candidates = (path,)
    else:
        current = root
        candidates_list = [current]
        for component in relative.parts:
            current = current / component
            candidates_list.append(current)
        candidates = tuple(candidates_list)
    for candidate in candidates:
        try:
            info = os.lstat(candidate)
        except OSError as error:
            raise MaterialArchiveSubsetError(SUBSET_CODES["QUARANTINE_UNSAFE"], field, "A managed directory is missing or unsafe.") from error
        if _is_link_or_reparse(info) or not stat_module.S_ISDIR(info.st_mode):
            raise MaterialArchiveSubsetError(SUBSET_CODES["QUARANTINE_UNSAFE"], field, "A managed directory must be a non-link regular directory.")


def _open_regular_readonly(path: Path, field: str) -> int:
    try:
        descriptor = os.open(path, os.O_RDONLY | getattr(os, "O_BINARY", 0) | getattr(os, "O_NOFOLLOW", 0))
    except OSError as error:
        raise MaterialArchiveSubsetError(SUBSET_CODES["QUARANTINE_UNSAFE"], field, "A managed regular file could not be opened safely.") from error
    try:
        info = os.fstat(descriptor)
        if not stat_module.S_ISREG(info.st_mode):
            raise OSError("not regular")
    except OSError as error:
        os.close(descriptor)
        raise MaterialArchiveSubsetError(SUBSET_CODES["QUARANTINE_UNSAFE"], field, "A managed regular file changed while opening.") from error
    return descriptor


def _is_link_or_reparse(info: os.stat_result) -> bool:
    return stat_module.S_ISLNK(info.st_mode) or bool(getattr(info, "st_file_attributes", 0) & 0x0400)
