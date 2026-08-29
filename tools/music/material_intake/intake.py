"""Fail-closed, offline ZIP intake for Batch 4A music-material candidates.

The production entry loads the checked-in closed registry, derives the one
managed ``workers/instrument-render/vendor`` root from this source workspace,
and consumes a chunk stream selected only by ``source_id``.  It exposes no URL,
credential, archive path, raw archive bytes, output root, or shell surface.
"""

from __future__ import annotations

import codecs
import hashlib
import json
import math
import os
import queue
import re
import stat as stat_module
import threading
import time
import unicodedata
import uuid
import zipfile
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Iterable, Mapping, Protocol
from urllib.parse import urlparse

from .schema_contract import (
    ARTIFACT_SCHEMA_FILES,
    REGISTRY_SCHEMA_FILE,
    ContractValidationError,
    validate_artifact_bundle,
    validate_named_schema,
)


TOOL_NAME = "timbre-material-intake"
TOOL_VERSION = "1.0.0"
STAGING_MARKER_NAME = ".timbre-material-intake-staging.v1.json"
ARTIFACT_DIRECTORY = ".timbre-material-intake"
LOCK_FILE_NAME = "material-sbom-lock.v1.json"
ARCHIVE_TEMP_NAME = ".timbre-material-intake-archive.zip"
NOTICE_FILE_NAME = "NOTICE.timbre-generated.txt"
PRODUCTION_OVERALL_TIMEOUT_SECONDS = 300.0
MAX_ARCHIVE_STREAM_CHUNK_BYTES = 128 * 1024
MAX_ARTIFACT_JSON_BYTES = 128 * 1024 * 1024
READER_QUEUE_POLL_SECONDS = 0.01
LFS_POINTER_PREFIX = b"version https://git-lfs.github.com/spec/v1"
_WINDOWS_RESERVED = {"con", "prn", "aux", "nul"}
_SCRIPT_OR_EXECUTABLE_SUFFIXES = {
    ".bat",
    ".cmd",
    ".com",
    ".dll",
    ".exe",
    ".jar",
    ".js",
    ".msi",
    ".ps1",
    ".py",
    ".scr",
    ".sh",
    ".vbs",
}
_NESTED_ARCHIVE_SUFFIXES = (".zip", ".tar", ".tgz", ".tar.gz", ".7z", ".rar")
_AUDIO_SUFFIX_TO_CONTAINER = {".wav": "wav"}
_INCLUDE_RE = re.compile(r'^\s*#include\s+"([^"]+)"\s*$', re.IGNORECASE)
_DEFINE_RE = re.compile(r'^\s*#define\s+(\$[A-Za-z_][A-Za-z0-9_]*)\s+(?:"([^"]+)"|([^\s]+))\s*$', re.IGNORECASE)
_SFZ_HEADER_RE = re.compile(r"<\s*(?P<section>[A-Za-z_][A-Za-z0-9_]*)\s*>")
_SFZ_OPCODE_RE = re.compile(r'(?P<key>[A-Za-z_][A-Za-z0-9_]*)\s*=\s*(?:"(?P<quoted>[^"]*)"|(?P<bare>[^\s<]+))')
_MACRO_RE = re.compile(r'\$[A-Za-z_][A-Za-z0-9_]*')
_SFZ_ALLOWED_SECTIONS = {"control", "region"}
_SFZ_ALLOWED_OPCODES = {
    "default_path",
    "sample",
    "key",
    "lokey",
    "hikey",
    "lovel",
    "hivel",
    "seq_length",
    "seq_position",
    "lorand",
    "hirand",
}
_SFZ_KEY_OPCODES = {"key", "lokey", "hikey"}
_SFZ_VELOCITY_OPCODES = {"lovel", "hivel"}
_SFZ_ROUND_ROBIN_OPCODES = {"seq_length", "seq_position", "lorand", "hirand"}


MATERIAL_CODES = {
    "SOURCE_NOT_ALLOWLISTED": "MATERIAL_SOURCE_NOT_ALLOWLISTED",
    "ACQUISITION_NOT_AUTHORIZED": "MATERIAL_ACQUISITION_NOT_AUTHORIZED",
    "LICENSE_UNRESOLVED": "MATERIAL_LICENSE_UNRESOLVED",
    "ARCHIVE_HASH_UNPINNED": "MATERIAL_ARCHIVE_HASH_UNPINNED",
    "ARCHIVE_UNSAFE": "MATERIAL_ARCHIVE_UNSAFE",
    "RESOURCE_LIMIT_EXCEEDED": "MATERIAL_RESOURCE_LIMIT_EXCEEDED",
    "SOURCE_HASH_MISMATCH": "MATERIAL_SOURCE_HASH_MISMATCH",
    "LICENSE_HASH_MISMATCH": "MATERIAL_LICENSE_HASH_MISMATCH",
    "SFZ_REFERENCE_INVALID": "MATERIAL_SFZ_REFERENCE_INVALID",
    "SAMPLE_MISSING": "MATERIAL_SAMPLE_MISSING",
    "FORMAT_UNSUPPORTED": "MATERIAL_FORMAT_UNSUPPORTED",
    "PROMOTION_CONFLICT": "MATERIAL_PROMOTION_CONFLICT",
    "COMPATIBILITY_UNVERIFIED": "MATERIAL_COMPATIBILITY_UNVERIFIED",
    "INTAKE_CANCELLED": "MATERIAL_INTAKE_CANCELLED",
    "INTAKE_TIMEOUT": "MATERIAL_INTAKE_TIMEOUT",
    "ARTIFACT_SCHEMA_INVALID": "MATERIAL_ARTIFACT_SCHEMA_INVALID",
}


class MaterialIntakeError(RuntimeError):
    """A stable material-intake error with non-sensitive diagnostic metadata."""

    def __init__(self, code: str, field: str, guidance: str, message: str | None = None) -> None:
        self.code = code
        self.field = field
        self.guidance = guidance
        super().__init__(message or f"{code}: {field}")

    def public_metadata(self, source_id: str) -> dict[str, str]:
        return {
            "source_id": source_id,
            "category": self.code,
            "field": self.field,
            "guidance": self.guidance,
        }


class ArchiveStreamAdapter(Protocol):
    """Registry-bound chunk source with a mandatory overall deadline.

    A future production adapter must apply the supplied absolute deadline to
    connect and every blocking read.  The intake core additionally checks the
    same deadline and exact standard-library cancellation event before and
    after every yielded chunk. No URL, path, credential, header, or proxy
    crosses this boundary.
    """

    def iter_archive_chunks(
        self,
        source_id: str,
        *,
        deadline_monotonic: float,
        cancel_event: threading.Event,
    ) -> Iterable[bytes]:
        """Yield bounded archive chunks for one already allowlisted source ID."""


@dataclass(frozen=True)
class AbortContext:
    """Tool-validated non-callback cancellation and absolute deadline state."""

    deadline_monotonic: float
    cancel_event: threading.Event

    def check(self) -> None:
        _check_abort(self)


@dataclass(frozen=True)
class SafeZipEntry:
    info: zipfile.ZipInfo
    relative_path: str
    suffix: str


@dataclass(frozen=True)
class ArchiveInspection:
    entries: tuple[SafeZipEntry, ...]
    compressed_bytes: int
    unpacked_bytes: int


@dataclass
class SfzPatchFacts:
    sfz_path: str
    samples: set[str]
    include_targets: set[str]
    region_count: int = 0
    key_values: list[int] | None = None
    velocity_values: list[int] | None = None
    key_opcode_count: int = 0
    velocity_opcode_count: int = 0
    round_robin_opcode_count: int = 0
    sample_reference_count: int = 0

    def __post_init__(self) -> None:
        if self.key_values is None:
            self.key_values = []
        if self.velocity_values is None:
            self.velocity_values = []

    def as_report(self) -> dict[str, Any]:
        return {
            "sfz_path": self.sfz_path,
            "region_count": self.region_count,
            "sample_reference_count": self.sample_reference_count,
            "key_range": _range_fact(self.key_values, self.key_opcode_count),
            "velocity_range": _range_fact(self.velocity_values, self.velocity_opcode_count),
            "round_robin_opcode_count": self.round_robin_opcode_count,
        }


def canonical_json_bytes(value: Any) -> bytes:
    """Canonical JSON bytes used for stable, non-time-based content hashes."""

    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")


def _strict_json_loads(text: str) -> Any:
    def reject_duplicate_keys(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                raise ValueError("duplicate JSON object key")
            result[key] = value
        return result

    return json.loads(text, object_pairs_hook=reject_duplicate_keys)


def sha256_bytes(value: bytes) -> str:
    return hashlib.sha256(value).hexdigest()


def sha256_canonical(value: Any, abort: AbortContext | None = None) -> str:
    if abort is None:
        return sha256_bytes(canonical_json_bytes(value))
    digest = hashlib.sha256()
    encoder = json.JSONEncoder(ensure_ascii=False, sort_keys=True, separators=(",", ":"))
    for fragment in encoder.iterencode(value):
        _check_abort(abort)
        digest.update(fragment.encode("utf-8"))
    _check_abort(abort)
    return digest.hexdigest()


def load_registry() -> dict[str, Any]:
    """Load only the checked-in closed registry from the managed workspace."""

    root = _managed_workspace_root()
    registry_parent = root / "workers" / "instrument-render" / "intake"
    path = registry_parent / "material-source-registry.v1.json"
    try:
        for parent in (
            root / "workers",
            root / "workers" / "instrument-render",
            registry_parent,
        ):
            _assert_regular_directory(parent, "registry.parent")
        path_stat = os.lstat(path)
        if _is_link_or_reparse(path_stat) or not stat_module.S_ISREG(path_stat.st_mode):
            raise OSError("registry is not a regular managed file")
        registry = _strict_json_loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, ValueError) as error:
        raise MaterialIntakeError(
            MATERIAL_CODES["SOURCE_NOT_ALLOWLISTED"],
            "registry",
            "Use the versioned material source registry with strict valid JSON.",
        ) from error
    validate_registry(registry)
    return registry


def validate_registry(registry: Mapping[str, Any]) -> None:
    """Validate the actual registry schema, then its cross-field semantics."""

    try:
        validate_named_schema(registry, REGISTRY_SCHEMA_FILE)
        _require_mapping(registry, "registry")
        _require_exact_keys(registry, {"schema_version", "registry_id", "sources"}, "registry")
        if registry["schema_version"] != 1 or not _valid_identifier(registry["registry_id"]):
            _registry_error("registry identity")
        sources = registry["sources"]
        if not isinstance(sources, list) or not 1 <= len(sources) <= 64:
            _registry_error("sources")
        source_ids: set[str] = set()
        for source in sources:
            _validate_source(source)
            source_id = source["source_id"]
            if source_id in source_ids:
                _registry_error("sources.source_id")
            source_ids.add(source_id)
    except MaterialIntakeError:
        raise
    except ContractValidationError as error:
        raise MaterialIntakeError(
            MATERIAL_CODES["SOURCE_NOT_ALLOWLISTED"],
            "registry.schema",
            "Correct the strict versioned registry before attempting intake.",
        ) from error
    except Exception as error:
        raise MaterialIntakeError(
            MATERIAL_CODES["SOURCE_NOT_ALLOWLISTED"],
            "registry",
            "Correct the strict versioned registry before attempting intake.",
        ) from error


def intake_source(
    *,
    source_id: str,
    adapter: ArchiveStreamAdapter,
    obtained_at: str,
    cancel_event: threading.Event,
) -> dict[str, Any]:
    """Production intake at the one checked-in registry and managed root.

    The overall deadline is fixed by the tool.  A future separately reviewed
    fetch adapter may implement the chunk protocol, but cannot receive a URL,
    output path, credential, header, proxy, or archive path through this API.
    """

    deadline_monotonic = time.monotonic() + PRODUCTION_OVERALL_TIMEOUT_SECONDS
    return _intake_core(
        registry=load_registry(),
        source_id=source_id,
        adapter=adapter,
        vendor_root=_managed_vendor_root_path(),
        obtained_at=obtained_at,
        operator_kind="human",
        cancel_event=cancel_event,
        deadline_monotonic=deadline_monotonic,
    )


def _intake_core(
    *,
    registry: Mapping[str, Any],
    source_id: str,
    adapter: ArchiveStreamAdapter,
    vendor_root: Path,
    obtained_at: str,
    operator_kind: str,
    cancel_event: threading.Event,
    deadline_monotonic: float,
) -> dict[str, Any]:
    """Shared private stream/inspection/rights/promotion core."""

    validate_registry(registry)
    source = _resolve_source(registry, source_id)
    _assert_acquisition_authorized(source)
    _assert_obtained_at(obtained_at)
    if operator_kind not in {"human", "local_fixture"}:
        raise MaterialIntakeError(
            MATERIAL_CODES["ACQUISITION_NOT_AUTHORIZED"],
            "operator_kind",
            "Use a human receipt or the private local-fixture harness only.",
        )
    if type(cancel_event) is not threading.Event:
        raise MaterialIntakeError(
            MATERIAL_CODES["ACQUISITION_NOT_AUTHORIZED"],
            "cancel_event",
            "Use an exact standard-library threading.Event cancellation boundary.",
        )
    now = time.monotonic()
    if (
        not isinstance(deadline_monotonic, (int, float))
        or isinstance(deadline_monotonic, bool)
        or not math.isfinite(deadline_monotonic)
        or deadline_monotonic > now + PRODUCTION_OVERALL_TIMEOUT_SECONDS
    ):
        raise MaterialIntakeError(
            MATERIAL_CODES["INTAKE_TIMEOUT"],
            "intake.deadline",
            "Use the mandatory bounded overall intake deadline.",
        )
    abort = AbortContext(deadline_monotonic=float(deadline_monotonic), cancel_event=cancel_event)
    _check_abort(abort)

    vendor_root = _prepare_private_vendor_root(vendor_root)
    _assert_existing_registry_compatibility(vendor_root, source, abort)
    staging: Path | None = None
    nonce = uuid.uuid4().hex
    try:
        staging = _create_staging_directory(vendor_root, source_id, nonce)
        archive_path = staging / ARCHIVE_TEMP_NAME
        archive_sha256, archive_bytes = _stream_archive_to_staging(
            adapter=adapter,
            source_id=source_id,
            archive_path=archive_path,
            max_archive_bytes=source["limits"]["max_archive_bytes"],
            abort=abort,
        )
        if archive_sha256 != source["expected_archive_sha256"]:
            raise MaterialIntakeError(
                MATERIAL_CODES["SOURCE_HASH_MISMATCH"],
                "archive_sha256",
                "Use the exact SHA-256 pinned in the registry; do not self-approve a new archive.",
            )
        expected_archive_bytes = source["expected_archive_bytes"]
        if expected_archive_bytes is not None and archive_bytes != expected_archive_bytes:
            raise MaterialIntakeError(
                MATERIAL_CODES["SOURCE_HASH_MISMATCH"],
                "archive_bytes",
                "Use the exact byte count pinned with the archive receipt.",
            )
        with zipfile.ZipFile(archive_path, mode="r") as zip_source:
            inspected = _inspect_zip(zip_source, source, abort)
            _assert_source_layout(inspected.entries, source, abort)
            records = _extract_verified_entries(
                zip_source,
                inspected.entries,
                staging,
                source,
                abort,
            )
        _check_abort(abort)
        _remove_regular_temp_file(archive_path)

        _check_abort(abort)
        artifacts, canonical_source_sha256 = _build_artifacts(
            source=source,
            source_id=source_id,
            archive_sha256=archive_sha256,
            archive_bytes=archive_bytes,
            obtained_at=obtained_at,
            operator_kind=operator_kind,
            records=records,
            inspected=inspected,
            staging=staging,
            abort=abort,
        )
        try:
            _check_abort(abort)
            validate_artifact_bundle(artifacts, checkpoint=abort.check)
            _check_abort(abort)
            _validate_artifact_closure(artifacts, staging, source, abort)
        except ContractValidationError as error:
            raise MaterialIntakeError(
                MATERIAL_CODES["ARTIFACT_SCHEMA_INVALID"],
                "artifacts.schema",
                "Generated intake artifacts must satisfy the frozen strict schemas before promotion.",
            ) from error
        _write_artifacts(staging, artifacts, abort)
        promotion = _promote_or_detect_exact_retry(
            vendor_root=vendor_root,
            source=source,
            staging=staging,
            canonical_source_sha256=canonical_source_sha256,
            registry_entry_sha256=sha256_canonical(source, abort),
            abort=abort,
        )
        if promotion["promoted"]:
            staging = None
        return {
            "source_id": source_id,
            "status": "inspection_only",
            "canonical_source_sha256": canonical_source_sha256,
            "promotion": promotion,
            "compatibility": {
                "code": MATERIAL_CODES["COMPATIBILITY_UNVERIFIED"],
                "state": "unverified",
            },
            "boundaries": {
                "network_used": False,
                "archive_executed": False,
                "model_inference_run": False,
                "ready": False,
            },
        }
    except MaterialIntakeError as error:
        if staging is not None:
            retained = _retained_owned_staging_relative(staging, source_id, nonce)
            _write_diagnostic(vendor_root, source_id, nonce, error, retained)
        raise
    except (OSError, zipfile.BadZipFile, zipfile.LargeZipFile) as error:
        wrapped = MaterialIntakeError(
            MATERIAL_CODES["ARCHIVE_UNSAFE"],
            "archive",
            "Use a valid, bounded ZIP containing only allowed regular files.",
        )
        if staging is not None:
            retained = _retained_owned_staging_relative(staging, source_id, nonce)
            _write_diagnostic(vendor_root, source_id, nonce, wrapped, retained)
        raise wrapped from error


def recover_owned_staging(
) -> dict[str, list[str]]:
    """Recover marker-verified staging only at the fixed production root."""

    return _recover_owned_staging_core(registry=load_registry(), vendor_root=_managed_vendor_root_path())


def _recover_owned_staging_core(
    *,
    registry: Mapping[str, Any],
    vendor_root: Path,
) -> dict[str, list[str]]:
    """Private recovery core used by production and the isolated test harness.

    Production recovery is report-only. Exact-owned and unknown directories
    are both intentionally retained for a human to inspect.
    """

    validate_registry(registry)
    known_ids = {source["source_id"] for source in registry["sources"]}
    if not os.path.lexists(vendor_root):
        return {"removed": [], "retained_owned": [], "retained_unknown": []}
    _assert_regular_directory(vendor_root, "vendor_root")
    staging_root = vendor_root / ".material-intake-staging"
    if not os.path.lexists(staging_root):
        return {"removed": [], "retained_owned": [], "retained_unknown": []}
    _assert_regular_directory(staging_root, "staging_root")
    retained_owned: list[str] = []
    retained_unknown: list[str] = []
    for child in sorted(staging_root.iterdir(), key=lambda item: item.name):
        try:
            identity = _verify_owned_staging_marker(child, known_source_ids=known_ids)
            if identity is None:
                retained_unknown.append(child.name)
                continue
            retained_owned.append(child.name)
        except (OSError, UnicodeDecodeError, json.JSONDecodeError):
            retained_unknown.append(child.name)
    return {"removed": [], "retained_owned": retained_owned, "retained_unknown": retained_unknown}


def _validate_source(source: Any) -> None:
    _require_mapping(source, "source")
    expected = {
        "source_id", "display_name", "status", "acquisition_state", "readiness", "archive_format",
        "official_project_url", "license_url", "acquisition_urls", "version", "release_tag", "commit_sha",
        "expected_archive_sha256", "expected_archive_bytes", "declared_sample_license",
        "declared_code_mapping_license", "redistribution_profile", "obligations", "attribution", "acquisition_policy",
        "source_layout", "limits", "allowed_extensions", "allowed_header_families", "candidate_roles",
        "candidate_styles", "non_claims", "sfz_compatibility",
    }
    _require_exact_keys(source, expected, "source")
    if (
        not _valid_identifier(source["source_id"])
        or source["status"] != "candidate_only"
        or source["acquisition_state"] != "not_acquired"
        or source["readiness"] != "inspection_only"
        or source["archive_format"] != "zip"
        or source["sfz_compatibility"] != "unverified"
    ):
        _registry_error("source identity/state")
    try:
        _validate_single_component(source["source_id"], "source.source_id")
    except MaterialIntakeError:
        _registry_error("source.source_id")
    try:
        _validate_single_component(source["version"], "source.version")
    except MaterialIntakeError as error:
        raise MaterialIntakeError(
            MATERIAL_CODES["SOURCE_NOT_ALLOWLISTED"],
            "source.version",
            "Use a safe single-component source version in the registry.",
        ) from error
    for field in ("official_project_url", "license_url"):
        _validate_https_url(source[field], f"source.{field}")
    if not isinstance(source["acquisition_urls"], list) or not source["acquisition_urls"]:
        _registry_error("source.acquisition_urls")
    for value in source["acquisition_urls"]:
        _require_mapping(value, "source.acquisition_urls")
        _require_exact_keys(value, {"url", "host", "path_prefix"}, "source.acquisition_urls")
        parsed = _validate_https_url(value["url"], "source.acquisition_urls.url")
        if (
            not isinstance(value["host"], str)
            or not re.fullmatch(r"[a-z0-9.-]{1,253}", value["host"])
            or not isinstance(value["path_prefix"], str)
            or not value["path_prefix"].startswith("/")
            or parsed.hostname != value["host"]
            or not parsed.path.startswith(value["path_prefix"])
        ):
            _registry_error("source.acquisition_urls allowlist")
    for nullable_hash in ("expected_archive_sha256",):
        if source[nullable_hash] is not None and not _valid_sha256(source[nullable_hash]):
            _registry_error(nullable_hash)
    if source["expected_archive_bytes"] is not None and (
        not _is_json_integer(source["expected_archive_bytes"]) or source["expected_archive_bytes"] <= 0
    ):
        _registry_error("expected_archive_bytes")
    if source["commit_sha"] is not None and not re.fullmatch(r"[a-f0-9]{7,64}", source["commit_sha"]):
        _registry_error("commit_sha")
    if source["redistribution_profile"] not in {"cc0", "cc_by", "blocked", "unknown"}:
        _registry_error("redistribution_profile")
    attribution = source["attribution"]
    _require_mapping(attribution, "source.attribution")
    _require_exact_keys(
        attribution,
        {
            "required", "complete", "work_title", "creator", "canonical_source_uri", "license_id",
            "license_uri", "copyright_notice", "attribution_text", "modification_notice_required",
            "actual_modification_notice",
        },
        "source.attribution",
    )
    if source["redistribution_profile"] == "cc_by":
        if (
            not attribution["required"]
            or not attribution["modification_notice_required"]
            or source["obligations"] != {
                "attribution": True,
                "license_link": True,
                "modification_notice": True,
                "no_additional_restrictions": True,
            }
        ):
            _registry_error("source.attribution.cc_by")
    elif source["redistribution_profile"] == "cc0" and (
        attribution["required"]
        or attribution["modification_notice_required"]
        or any(source["obligations"].values())
    ):
        _registry_error("source.attribution.required")
    for field, expected in (
        ("canonical_source_uri", source["official_project_url"]),
        ("license_id", source["declared_sample_license"]),
        ("license_uri", source["license_url"]),
    ):
        if attribution[field] is not None and attribution[field] != expected:
            _registry_error(f"source.attribution.{field}")
    _require_mapping(source["acquisition_policy"], "source.acquisition_policy")
    _require_exact_keys(
        source["acquisition_policy"],
        {"enabled", "requires_login", "requires_payment", "requires_clickthrough", "requires_manual_terms"},
        "source.acquisition_policy",
    )
    if any(not isinstance(value, bool) for value in source["acquisition_policy"].values()):
        _registry_error("source.acquisition_policy")
    if source["redistribution_profile"] in {"blocked", "unknown"} and source["acquisition_policy"]["enabled"]:
        _registry_error("blocked source acquisition_policy.enabled")
    if source["acquisition_policy"]["enabled"] and source["redistribution_profile"] == "cc_by":
        required_text = (
            "work_title", "creator", "canonical_source_uri", "license_id", "license_uri",
            "copyright_notice", "attribution_text", "actual_modification_notice",
        )
        if not attribution["complete"] or any(not isinstance(attribution[field], str) for field in required_text):
            _registry_error("source.attribution.incomplete")
    _require_mapping(source["source_layout"], "source.source_layout")
    _require_exact_keys(source["source_layout"], {"expected_root_directory", "license_archive_path", "license_text_sha256"}, "source.source_layout")
    layout = source["source_layout"]
    if layout["expected_root_directory"] is not None:
        try:
            _validate_single_component(layout["expected_root_directory"], "source_layout.expected_root_directory")
        except MaterialIntakeError:
            _registry_error("source_layout.expected_root_directory")
    if layout["license_archive_path"] is not None:
        try:
            _validate_relative_path(layout["license_archive_path"], "source_layout.license_archive_path")
        except MaterialIntakeError:
            _registry_error("source_layout.license_archive_path")
    if layout["license_text_sha256"] is not None and not _valid_sha256(layout["license_text_sha256"]):
        _registry_error("source_layout.license_text_sha256")
    _require_mapping(source["limits"], "source.limits")
    required_limits = {
        "max_archive_bytes", "max_unpacked_bytes", "max_entries", "max_depth", "max_path_chars",
        "max_file_bytes", "max_compression_ratio", "max_sfz_include_depth", "max_sfz_include_count",
    }
    _require_exact_keys(source["limits"], required_limits, "source.limits")
    integer_limits = required_limits - {"max_compression_ratio"}
    for field, value in source["limits"].items():
        if field in integer_limits and (not _is_json_integer(value) or value < 0):
            _registry_error(f"source.limits.{field}")
        if field == "max_compression_ratio" and (not isinstance(value, (int, float)) or isinstance(value, bool) or value < 1):
            _registry_error(f"source.limits.{field}")
    for list_field in ("allowed_extensions", "allowed_header_families", "candidate_roles", "candidate_styles", "non_claims"):
        value = source[list_field]
        if not isinstance(value, list) or not value or any(not isinstance(item, str) for item in value) or len(value) != len(set(value)):
            _registry_error(f"source.{list_field}")
    if any(not isinstance(extension, str) or not re.fullmatch(r"\.[a-z0-9]{1,12}", extension) for extension in source["allowed_extensions"]):
        _registry_error("source.allowed_extensions")
    if source["allowed_header_families"] != ["wav"]:
        _registry_error("source.allowed_header_families")
    if ".wav" not in source["allowed_extensions"] or any(
        extension in {".flac", ".ogg"} for extension in source["allowed_extensions"]
    ):
        _registry_error("source.allowed_extensions.media")


def _registry_error(field: str) -> None:
    raise MaterialIntakeError(
        MATERIAL_CODES["SOURCE_NOT_ALLOWLISTED"],
        field,
        "Correct the strict versioned registry before attempting intake.",
    )


def _resolve_source(registry: Mapping[str, Any], source_id: str) -> Mapping[str, Any]:
    if not _valid_identifier(source_id):
        raise MaterialIntakeError(
            MATERIAL_CODES["SOURCE_NOT_ALLOWLISTED"],
            "source_id",
            "Use a source ID present in the closed registry.",
        )
    for source in registry["sources"]:
        if source["source_id"] == source_id:
            return source
    raise MaterialIntakeError(
        MATERIAL_CODES["SOURCE_NOT_ALLOWLISTED"],
        "source_id",
        "Use a source ID present in the closed registry.",
    )


def _assert_acquisition_authorized(source: Mapping[str, Any]) -> None:
    policy = source["acquisition_policy"]
    if (
        not policy["enabled"]
        or policy["requires_login"]
        or policy["requires_payment"]
        or policy["requires_clickthrough"]
        or policy["requires_manual_terms"]
        or source["redistribution_profile"] not in {"cc0", "cc_by"}
    ):
        raise MaterialIntakeError(
            MATERIAL_CODES["ACQUISITION_NOT_AUTHORIZED"],
            "acquisition_policy",
            "Wait for a separately authorized source-specific receipt; terms, payment, login, and unknown rights are blocked.",
        )
    if source["expected_archive_sha256"] is None:
        raise MaterialIntakeError(
            MATERIAL_CODES["ARCHIVE_HASH_UNPINNED"],
            "expected_archive_sha256",
            "A human or trusted receipt must pin the archive SHA-256 before promotion.",
        )


def _assert_obtained_at(value: str) -> None:
    if not isinstance(value, str) or not re.fullmatch(r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d{1,6})?Z", value):
        raise MaterialIntakeError(
            MATERIAL_CODES["ACQUISITION_NOT_AUTHORIZED"],
            "obtained_at",
            "Record a UTC RFC3339 timestamp in the acquisition receipt.",
        )


def _stream_archive_to_staging(
    *,
    adapter: ArchiveStreamAdapter,
    source_id: str,
    archive_path: Path,
    max_archive_bytes: int,
    abort: AbortContext,
) -> tuple[str, int]:
    """Stream via one bounded daemon reader; only this thread writes files."""

    _check_abort(abort)
    try:
        descriptor = os.open(
            archive_path,
            os.O_WRONLY | os.O_CREAT | os.O_EXCL | getattr(os, "O_BINARY", 0) | getattr(os, "O_NOFOLLOW", 0),
            0o600,
        )
    except OSError as error:
        raise MaterialIntakeError(
            MATERIAL_CODES["ARCHIVE_UNSAFE"],
            "archive.staging_file",
            "Archive streaming requires a newly created regular file in owned staging.",
        ) from error
    digest = hashlib.sha256()
    total = 0
    messages: queue.Queue[tuple[str, bytes | None]] = queue.Queue(maxsize=1)
    reader_stop = threading.Event()
    adapter_cancel = threading.Event()
    reader = threading.Thread(
        target=_archive_reader,
        kwargs={
            "adapter": adapter,
            "source_id": source_id,
            "abort": abort,
            "reader_stop": reader_stop,
            "adapter_cancel": adapter_cancel,
            "messages": messages,
            "max_archive_bytes": max_archive_bytes,
        },
        name="timbre-material-intake-reader",
        daemon=True,
    )
    reader.start()
    try:
        with os.fdopen(descriptor, "wb") as output:
            descriptor = -1
            while True:
                _check_abort(abort)
                try:
                    kind, payload = messages.get(timeout=min(READER_QUEUE_POLL_SECONDS, _remaining_seconds(abort)))
                except queue.Empty:
                    continue
                if kind == "eof":
                    break
                if kind == "resource_limit":
                    raise MaterialIntakeError(
                        MATERIAL_CODES["RESOURCE_LIMIT_EXCEEDED"],
                        "archive.stream_bytes",
                        "Use bounded chunks and stop when the registry archive-byte budget is exceeded.",
                    )
                if kind != "chunk" or payload is None:
                    raise MaterialIntakeError(
                        MATERIAL_CODES["ARCHIVE_UNSAFE"],
                        "archive.stream",
                        "The registry-bound archive stream failed before completion.",
                    )
                chunk_bytes = len(payload)
                if total + chunk_bytes > max_archive_bytes:
                    raise MaterialIntakeError(
                        MATERIAL_CODES["RESOURCE_LIMIT_EXCEEDED"],
                        "archive.stream_bytes",
                        "Use bounded chunks and stop when the registry archive-byte budget is exceeded.",
                    )
                total += chunk_bytes
                digest.update(payload)
                output.write(payload)
                _check_abort(abort)
        if total == 0:
            raise MaterialIntakeError(
                MATERIAL_CODES["ARCHIVE_UNSAFE"],
                "archive.stream_bytes",
                "Archive streams must contain at least one byte.",
            )
        _check_abort(abort)
        return digest.hexdigest(), total
    finally:
        reader_stop.set()
        adapter_cancel.set()
        if descriptor >= 0:
            os.close(descriptor)


def _archive_reader(
    *,
    adapter: ArchiveStreamAdapter,
    source_id: str,
    abort: AbortContext,
    reader_stop: threading.Event,
    adapter_cancel: threading.Event,
    messages: queue.Queue[tuple[str, bytes | None]],
    max_archive_bytes: int,
) -> None:
    """Daemon-only adapter reader; it never receives or opens a project path."""

    try:
        chunks = iter(
            adapter.iter_archive_chunks(
                source_id,
                deadline_monotonic=abort.deadline_monotonic,
                cancel_event=adapter_cancel,
            )
        )
        while not reader_stop.is_set():
            if abort.cancel_event.is_set() or adapter_cancel.is_set() or time.monotonic() >= abort.deadline_monotonic:
                return
            try:
                chunk = next(chunks)
            except StopIteration:
                _reader_queue_put(messages, ("eof", None), abort, reader_stop)
                return
            except Exception:
                _reader_queue_put(messages, ("error", None), abort, reader_stop)
                return
            if type(chunk) not in {bytes, bytearray, memoryview}:
                _reader_queue_put(messages, ("error", None), abort, reader_stop)
                return
            chunk_bytes = memoryview(chunk).nbytes
            if chunk_bytes < 1:
                _reader_queue_put(messages, ("error", None), abort, reader_stop)
                return
            if chunk_bytes > MAX_ARCHIVE_STREAM_CHUNK_BYTES or chunk_bytes > max_archive_bytes:
                _reader_queue_put(messages, ("resource_limit", None), abort, reader_stop)
                return
            if not _reader_queue_put(messages, ("chunk", bytes(chunk)), abort, reader_stop):
                return
    except Exception:
        _reader_queue_put(messages, ("error", None), abort, reader_stop)


def _reader_queue_put(
    messages: queue.Queue[tuple[str, bytes | None]],
    message: tuple[str, bytes | None],
    abort: AbortContext,
    reader_stop: threading.Event,
) -> bool:
    """Bound queue publication without an unbounded reader-thread wait."""

    while not reader_stop.is_set():
        remaining = abort.deadline_monotonic - time.monotonic()
        if remaining <= 0 or abort.cancel_event.is_set():
            return False
        try:
            messages.put(message, timeout=min(READER_QUEUE_POLL_SECONDS, remaining))
            return True
        except queue.Full:
            continue
    return False


def _remove_regular_temp_file(path: Path) -> None:
    try:
        path_stat = os.lstat(path)
        if _is_link_or_reparse(path_stat) or not stat_module.S_ISREG(path_stat.st_mode):
            raise OSError("temporary archive is not regular")
        path.unlink()
    except OSError as error:
        raise MaterialIntakeError(
            MATERIAL_CODES["ARCHIVE_UNSAFE"],
            "archive.staging_file",
            "The owned temporary archive must be removed before promotion.",
        ) from error


def _inspect_zip(
    zip_source: zipfile.ZipFile,
    source: Mapping[str, Any],
    abort: AbortContext,
) -> ArchiveInspection:
    limits = source["limits"]
    infos = zip_source.infolist()
    if not infos or len(infos) > limits["max_entries"]:
        raise MaterialIntakeError(
            MATERIAL_CODES["RESOURCE_LIMIT_EXCEEDED"],
            "archive.entries",
            "Use an archive within the registry entry-count budget.",
        )
    safe_entries: list[SafeZipEntry] = []
    seen_casefold: dict[str, str] = {}
    seen_nfc: dict[str, str] = {}
    compressed_total = 0
    unpacked_total = 0
    allowed_extensions = set(source["allowed_extensions"])
    for info in infos:
        _check_abort(abort)
        # ``zipfile`` retains the central-directory spelling in
        # ``orig_filename`` but truncates ``filename`` at NUL.  Never inspect
        # the truncated value: an embedded NUL is an unsafe archive pathname,
        # not a harmless alias for the prefix before it.
        raw_name = getattr(info, "orig_filename", info.filename)
        if raw_name != info.filename:
            _archive_path_error("archive.path")
        name = raw_name
        _validate_archive_entry_name(name, limits)
        nfc_name = unicodedata.normalize("NFC", name)
        casefold_name = nfc_name.casefold()
        if nfc_name in seen_nfc and seen_nfc[nfc_name] != name:
            raise MaterialIntakeError(
                MATERIAL_CODES["ARCHIVE_UNSAFE"],
                "archive.unicode_normalization_collision",
                "Use one NFC-normalized archive path for each entry.",
            )
        if casefold_name in seen_casefold:
            raise MaterialIntakeError(
                MATERIAL_CODES["ARCHIVE_UNSAFE"],
                "archive.casefold_collision",
                "Remove duplicate or case-colliding archive entries.",
            )
        seen_casefold[casefold_name] = name
        seen_nfc[nfc_name] = name
        if info.is_dir():
            raise MaterialIntakeError(
                MATERIAL_CODES["ARCHIVE_UNSAFE"],
                "archive.directory_entry",
                "Archive directory entries are forbidden; directories are derived from safe regular files.",
            )
        _validate_zip_info_type(info)
        if info.flag_bits & 0x1:
            raise MaterialIntakeError(
                MATERIAL_CODES["ARCHIVE_UNSAFE"],
                "archive.encryption",
                "Encrypted ZIP entries are not accepted for offline verification.",
            )
        if info.compress_type not in {zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED}:
            raise MaterialIntakeError(
                MATERIAL_CODES["ARCHIVE_UNSAFE"],
                "archive.compression",
                "Only stored or deflated ZIP entries are accepted in the first intake version.",
            )
        suffix = _suffix(name)
        if suffix in _SCRIPT_OR_EXECUTABLE_SUFFIXES:
            raise MaterialIntakeError(
                MATERIAL_CODES["ARCHIVE_UNSAFE"],
                "archive.executable_entry",
                "Executables, scripts, installers, and DLLs are forbidden in material archives.",
            )
        if name.casefold().endswith(_NESTED_ARCHIVE_SUFFIXES):
            raise MaterialIntakeError(
                MATERIAL_CODES["ARCHIVE_UNSAFE"],
                "archive.nested_archive",
                "Nested archives are forbidden in the first intake version.",
            )
        if suffix not in allowed_extensions:
            raise MaterialIntakeError(
                MATERIAL_CODES["FORMAT_UNSUPPORTED"],
                "archive.extension",
                "Add an explicitly reviewed extension to the registry before intake.",
            )
        if info.file_size > limits["max_file_bytes"]:
            raise MaterialIntakeError(
                MATERIAL_CODES["RESOURCE_LIMIT_EXCEEDED"],
                "archive.file_size",
                "Keep every archive entry within the registry file-byte budget.",
            )
        compressed_total += info.compress_size
        unpacked_total += info.file_size
        if compressed_total > limits["max_archive_bytes"] or unpacked_total > limits["max_unpacked_bytes"]:
            raise MaterialIntakeError(
                MATERIAL_CODES["RESOURCE_LIMIT_EXCEEDED"],
                "archive.total_size",
                "Keep compressed and unpacked archive totals within registry budgets.",
            )
        if info.file_size > 0 and info.file_size / max(1, info.compress_size) > limits["max_compression_ratio"]:
            raise MaterialIntakeError(
                MATERIAL_CODES["RESOURCE_LIMIT_EXCEEDED"],
                "archive.compression_ratio",
                "Use an archive below the registry compression-ratio budget.",
            )
        safe_entries.append(SafeZipEntry(info=info, relative_path=name, suffix=suffix))
    safe_entries.sort(key=lambda item: item.relative_path)
    _check_abort(abort)
    return ArchiveInspection(tuple(safe_entries), compressed_total, unpacked_total)


def _validate_archive_entry_name(name: str, limits: Mapping[str, Any]) -> None:
    if not isinstance(name, str) or not name:
        _archive_path_error("archive.path")
    if (
        "\\" in name
        or ":" in name
        or name.startswith("/")
        or name.startswith("//")
        or re.match(r"^[A-Za-z]:", name)
        or any(ord(character) < 32 or 127 <= ord(character) <= 159 for character in name)
    ):
        _archive_path_error("archive.path")
    if _utf16_length(name) > limits["max_path_chars"]:
        raise MaterialIntakeError(
            MATERIAL_CODES["RESOURCE_LIMIT_EXCEEDED"],
            "archive.path_length",
            "Use archive paths within the registry Windows path-length budget.",
        )
    parts = name.split("/")
    if not parts or any(not component or component in {".", ".."} for component in parts):
        _archive_path_error("archive.path")
    if len(parts) > limits["max_depth"]:
        raise MaterialIntakeError(
            MATERIAL_CODES["RESOURCE_LIMIT_EXCEEDED"],
            "archive.depth",
            "Use archive paths within the registry depth budget.",
        )
    for component in parts:
        _validate_single_component(component, "archive.path")


def _validate_zip_info_type(info: zipfile.ZipInfo) -> None:
    unix_mode = info.external_attr >> 16
    entry_type = stat_module.S_IFMT(unix_mode)
    if entry_type == stat_module.S_IFLNK:
        raise MaterialIntakeError(
            MATERIAL_CODES["ARCHIVE_UNSAFE"],
            "archive.link_entry",
            "Symbolic links and metadata link entries are forbidden.",
        )
    if entry_type not in {0, stat_module.S_IFREG}:
        raise MaterialIntakeError(
            MATERIAL_CODES["ARCHIVE_UNSAFE"],
            "archive.special_entry",
            "Only regular ZIP file entries are accepted.",
        )


def _assert_source_layout(
    entries: tuple[SafeZipEntry, ...],
    source: Mapping[str, Any],
    abort: AbortContext,
) -> None:
    _check_abort(abort)
    expected_root = source["source_layout"]["expected_root_directory"]
    if expected_root is None:
        raise MaterialIntakeError(
            MATERIAL_CODES["ARCHIVE_UNSAFE"],
            "source_layout.expected_root_directory",
            "Pin the expected archive root layout in the registry before promotion.",
        )
    for entry in entries:
        _check_abort(abort)
        parts = entry.relative_path.split("/")
        if len(parts) < 2 or parts[0] != expected_root:
            raise MaterialIntakeError(
                MATERIAL_CODES["ARCHIVE_UNSAFE"],
                "source_layout.root",
                "Archive entries must use exactly the pinned source root directory.",
            )


def _extract_verified_entries(
    zip_source: zipfile.ZipFile,
    entries: tuple[SafeZipEntry, ...],
    staging: Path,
    source: Mapping[str, Any],
    abort: AbortContext,
) -> dict[str, dict[str, Any]]:
    records: dict[str, dict[str, Any]] = {}
    for entry in entries:
        _check_abort(abort)
        target = _safe_staging_target(staging, entry.relative_path)
        _make_safe_parent_directories(staging, entry.relative_path)
        digest = hashlib.sha256()
        total = 0
        prefix = bytearray()
        try:
            descriptor = os.open(
                target,
                os.O_WRONLY | os.O_CREAT | os.O_EXCL | getattr(os, "O_BINARY", 0) | getattr(os, "O_NOFOLLOW", 0),
                0o600,
            )
        except FileExistsError as error:
            raise MaterialIntakeError(
                MATERIAL_CODES["ARCHIVE_UNSAFE"],
                "extraction.preexisting_target",
                "A staging target must be newly created and never reused.",
            ) from error
        try:
            with os.fdopen(descriptor, "wb") as output, zip_source.open(entry.info, "r") as input_stream:
                while True:
                    _check_abort(abort)
                    chunk = input_stream.read(128 * 1024)
                    if not chunk:
                        break
                    total += len(chunk)
                    if total > entry.info.file_size or total > source["limits"]["max_file_bytes"]:
                        raise MaterialIntakeError(
                            MATERIAL_CODES["RESOURCE_LIMIT_EXCEEDED"],
                            "extraction.file_size",
                            "Stop when the declared file-byte budget is exceeded.",
                        )
                    if len(prefix) < len(LFS_POINTER_PREFIX):
                        prefix.extend(chunk[: len(LFS_POINTER_PREFIX) - len(prefix)])
                    digest.update(chunk)
                    output.write(chunk)
                    _check_abort(abort)
        except zipfile.BadZipFile as error:
            raise MaterialIntakeError(
                MATERIAL_CODES["ARCHIVE_UNSAFE"],
                "archive.crc",
                "ZIP entry integrity checks must pass before extraction.",
            ) from error
        if total != entry.info.file_size:
            raise MaterialIntakeError(
                MATERIAL_CODES["ARCHIVE_UNSAFE"],
                "extraction.declared_size",
                "ZIP entry bytes must match the inspected metadata.",
            )
        if bytes(prefix).startswith(LFS_POINTER_PREFIX):
            raise MaterialIntakeError(
                MATERIAL_CODES["ARCHIVE_UNSAFE"],
                "archive.git_lfs_pointer",
                "Git LFS pointer files cannot stand in for source or sample bytes.",
            )
        records[entry.relative_path] = {
            "relative_path": entry.relative_path,
            "bytes": total,
            "sha256": digest.hexdigest(),
            "file_type": _file_type(entry.relative_path, source),
            "origin": "archive",
        }
    if len(records) != len(entries):
        raise MaterialIntakeError(
            MATERIAL_CODES["ARCHIVE_UNSAFE"],
            "extraction.file_manifest",
            "Every inspected entry must appear exactly once in the source manifest.",
        )
    _check_abort(abort)
    return records


def _build_artifacts(
    *,
    source: Mapping[str, Any],
    source_id: str,
    archive_sha256: str,
    archive_bytes: int,
    obtained_at: str,
    operator_kind: str,
    records: Mapping[str, Mapping[str, Any]],
    inspected: ArchiveInspection,
    staging: Path,
    abort: AbortContext,
) -> tuple[dict[str, Any], str]:
    _check_abort(abort)
    layout = source["source_layout"]
    license_path = layout["license_archive_path"]
    license_sha256 = layout["license_text_sha256"]
    if license_path is None or license_sha256 is None:
        raise MaterialIntakeError(
            MATERIAL_CODES["LICENSE_UNRESOLVED"],
            "source_layout.license",
            "Pin a local license path and text SHA-256 before promotion.",
        )
    license_record = records.get(license_path)
    if license_record is None or license_record["bytes"] <= 0:
        raise MaterialIntakeError(
            MATERIAL_CODES["LICENSE_UNRESOLVED"],
            "license_archive_path",
            "The pinned local license snapshot must exist as a non-empty regular file.",
        )
    if license_record["sha256"] != license_sha256:
        raise MaterialIntakeError(
            MATERIAL_CODES["LICENSE_HASH_MISMATCH"],
            "license_text_sha256",
            "The local license snapshot must match the SHA-256 pinned in the registry.",
        )
    try:
        _read_bounded_utf8(
            staging / license_path,
            license_record["bytes"],
            abort,
            expected_bytes=license_record["bytes"],
        )
    except (OSError, UnicodeDecodeError) as error:
        raise MaterialIntakeError(
            MATERIAL_CODES["LICENSE_UNRESOLVED"],
            "license_archive_path",
            "The license snapshot must be readable UTF-8 text.",
        ) from error

    sfz_facts, media_headers, orphan_sample_count = _inspect_sfz_and_media(staging, records, source, abort)
    _check_abort(abort)
    registry_entry_sha256 = sha256_canonical(source, abort)
    expected_root = source["source_layout"]["expected_root_directory"]
    if expected_root is None:
        raise MaterialIntakeError(
            MATERIAL_CODES["ARCHIVE_UNSAFE"],
            "source_layout.expected_root_directory",
            "Pin the expected archive root layout before generating legal artifacts.",
        )
    notice_path = f"{expected_root}/{NOTICE_FILE_NAME}"
    if notice_path in records:
        raise MaterialIntakeError(
            MATERIAL_CODES["ARCHIVE_UNSAFE"],
            "notice.path",
            "The reserved generated NOTICE path must not exist in the source archive.",
        )
    notice_bytes = _render_notice(source, abort)
    _write_generated_notice(staging, notice_path, notice_bytes, abort)
    material_records: dict[str, dict[str, Any]] = {}
    for path, record in records.items():
        _check_abort(abort)
        material_records[path] = dict(record)
    material_records[notice_path] = {
        "relative_path": notice_path,
        "bytes": len(notice_bytes),
        "sha256": sha256_bytes(notice_bytes),
        "file_type": "notice",
        "origin": "generated_notice",
    }
    files = []
    for path in sorted(material_records):
        _check_abort(abort)
        files.append(material_records[path])
    notice = {
        "relative_path": notice_path,
        "sha256": sha256_bytes(notice_bytes),
        "bytes": len(notice_bytes),
        "draft_only": True,
    }
    file_manifest = {
        "schema_version": 1,
        "source_id": source_id,
        "registry_entry_sha256": registry_entry_sha256,
        "archive_sha256": archive_sha256,
        "files": files,
        "status": "inspection_only",
    }
    acquisition_url = source["acquisition_urls"][0]["url"]
    acquisition_receipt = {
        "schema_version": 1,
        "source_id": source_id,
        "version": source["version"],
        "commit_sha": source["commit_sha"],
        "registry_entry_sha256": registry_entry_sha256,
        "archive_format": "zip",
        "archive_sha256": archive_sha256,
        "archive_bytes": archive_bytes,
        "acquisition_url": acquisition_url,
        "obtained_at": obtained_at,
        "operator_kind": operator_kind,
        "status": "inspection_only",
    }
    license_receipt = {
        "schema_version": 1,
        "source_id": source_id,
        "registry_entry_sha256": registry_entry_sha256,
        "license_id": source["declared_sample_license"],
        "code_mapping_license_id": source["declared_code_mapping_license"],
        "license_archive_path": license_path,
        "license_text_sha256": license_record["sha256"],
        "license_url": source["license_url"],
        "redistribution_profile": source["redistribution_profile"],
        "is_cc0": source["redistribution_profile"] == "cc0",
        "is_cc_by": source["redistribution_profile"] == "cc_by",
        "obligations": source["obligations"],
        "attribution": source["attribution"],
        "notice": notice,
        "status": "inspection_only",
    }
    file_manifest_sha256 = sha256_canonical(file_manifest, abort)
    source_preimage = {
        "source_id": source_id,
        "registry_entry_sha256": registry_entry_sha256,
        "version": source["version"],
        "commit_sha": source["commit_sha"],
        "archive_sha256": archive_sha256,
        "license_text_sha256": license_record["sha256"],
        "files": files,
    }
    canonical_source_sha256 = sha256_canonical(source_preimage, abort)
    rights_record_id = f"material-rights-{canonical_source_sha256[:32]}"
    rights_record = {
        "schema_version": 1,
        "rights_record_id": rights_record_id,
        "source_id": source_id,
        "registry_entry_sha256": registry_entry_sha256,
        "acquisition_receipt_sha256": sha256_canonical(acquisition_receipt, abort),
        "license_receipt_sha256": sha256_canonical(license_receipt, abort),
        "file_manifest_sha256": file_manifest_sha256,
        "notice_sha256": notice["sha256"],
        "covered_file_sha256": sorted({record["sha256"] for record in files}),
        "allowed_uses": ["internal_evaluation", "commercial_use_declared", "modification_declared", "redistribution_declared"],
        "redistribution_profile": source["redistribution_profile"],
        "legal_status": "mechanical_receipt_not_legal_approval",
        "blocked_reason": "manual_legal_and_audio_review_required",
        "status": "inspection_only",
    }
    catalog = {
        "schema_version": 1,
        "source_id": source_id,
        "registry_entry_sha256": registry_entry_sha256,
        "rights_record_id": rights_record_id,
        "rights_record_sha256": sha256_canonical(rights_record, abort),
        "notice_sha256": notice["sha256"],
        "entries": [
            {
                "patch_id": f"material-patch-{sha256_canonical({'source_id': source_id, 'sfz_path': fact.sfz_path}, abort)[:24]}",
                "display_name": Path(fact.sfz_path).stem,
                "sfz_path": fact.sfz_path,
                "source_id": source_id,
                "rights_record_id": rights_record_id,
                "candidate_roles": source["candidate_roles"],
                "candidate_styles": source["candidate_styles"],
                "readiness": "inspection_only",
                "non_claims": source["non_claims"],
            }
            for fact in sfz_facts
        ],
        "status": "inspection_only",
    }
    inspection_report = {
        "schema_version": 1,
        "source_id": source_id,
        "registry_entry_sha256": registry_entry_sha256,
        "archive": {
            "format": "zip",
            "entry_count": len(inspected.entries),
            "compressed_bytes": inspected.compressed_bytes,
            "unpacked_bytes": inspected.unpacked_bytes,
            "sha256": archive_sha256,
        },
        "path_safety": {
            "all_entries_regular": True,
            "casefold_collision_count": 0,
            "unicode_normalization_collision_count": 0,
            "nested_archive_count": 0,
            "lfs_pointer_count": 0,
        },
        "license": {
            "archive_path": license_path,
            "text_sha256": license_record["sha256"],
            "resolved": True,
        },
        "notice": notice,
        "sfz": {
            "sfz_count": len(sfz_facts),
            "unique_sample_count": len({sample for fact in sfz_facts for sample in fact.samples}),
            "missing_sample_count": 0,
            "orphan_sample_count": orphan_sample_count,
            "patches": [fact.as_report() for fact in sfz_facts],
        },
        "media": {
            "sample_headers": media_headers,
            "unsupported_sample_count": 0,
        },
        "compatibility": "unverified",
        "status": "inspection_only",
    }
    sbom_lock = {
        "schema_version": 1,
        "source_id": source_id,
        "version": source["version"],
        "commit_sha": source["commit_sha"],
        "registry_entry_sha256": registry_entry_sha256,
        "archive_sha256": archive_sha256,
        "acquisition_receipt_sha256": sha256_canonical(acquisition_receipt, abort),
        "license_receipt_sha256": sha256_canonical(license_receipt, abort),
        "file_manifest_sha256": file_manifest_sha256,
        "rights_record_sha256": sha256_canonical(rights_record, abort),
        "catalog_sha256": sha256_canonical(catalog, abort),
        "inspection_report_sha256": sha256_canonical(inspection_report, abort),
        "notice_sha256": notice["sha256"],
        "canonical_source_sha256": canonical_source_sha256,
        "tool": {
            "name": TOOL_NAME,
            "version": TOOL_VERSION,
            "network_used": False,
            "archive_execution": False,
            "model_inference": False,
        },
        "status": "inspection_only",
    }
    _check_abort(abort)
    return {
        "material-acquisition-receipt.v1.json": acquisition_receipt,
        "material-license-receipt.v1.json": license_receipt,
        "material-source-file-manifest.v1.json": file_manifest,
        "material-rights-record.v1.json": rights_record,
        "material-catalog.v1.json": catalog,
        "material-inspection-report.v1.json": inspection_report,
        LOCK_FILE_NAME: sbom_lock,
    }, canonical_source_sha256


def _render_notice(source: Mapping[str, Any], abort: AbortContext) -> bytes:
    _check_abort(abort)
    attribution = source["attribution"]

    def value(field: str) -> str:
        raw = attribution[field]
        return raw if isinstance(raw, str) else "Not supplied (attribution not complete)"

    lines = [
        "Timbre Material NOTICE Draft v1",
        "Status: inspection_only; machine-generated draft; final legal review required.",
        f"Work/package title: {value('work_title')}",
        f"Creator/rights holder: {value('creator')}",
        f"Canonical source URI: {value('canonical_source_uri')}",
        f"License: {value('license_id')}",
        f"License URI: {value('license_uri')}",
        f"Copyright/attribution notice: {value('copyright_notice')}",
        f"Required attribution text: {value('attribution_text')}",
        f"Modification notice required: {'yes' if attribution['modification_notice_required'] else 'no'}",
        f"Actual modification notice: {value('actual_modification_notice')}",
        "No additional legal approval or audio/runtime readiness is implied.",
    ]
    payload = ("\n".join(lines) + "\n").encode("utf-8")
    _check_abort(abort)
    return payload


def _write_generated_notice(staging: Path, relative_path: str, payload: bytes, abort: AbortContext) -> None:
    _check_abort(abort)
    target = _safe_staging_target(staging, relative_path)
    _make_safe_parent_directories(staging, relative_path)
    try:
        descriptor = os.open(
            target,
            os.O_WRONLY | os.O_CREAT | os.O_EXCL | getattr(os, "O_BINARY", 0) | getattr(os, "O_NOFOLLOW", 0),
            0o600,
        )
        with os.fdopen(descriptor, "wb") as output:
            output.write(payload)
        _check_abort(abort)
    except OSError as error:
        raise MaterialIntakeError(
            MATERIAL_CODES["ARCHIVE_UNSAFE"],
            "notice.path",
            "The generated NOTICE must use a newly created regular file in owned staging.",
        ) from error


def _write_artifacts(staging: Path, artifacts: Mapping[str, Any], abort: AbortContext) -> None:
    _check_abort(abort)
    directory = staging / ARTIFACT_DIRECTORY
    directory.mkdir(mode=0o700)
    _check_abort(abort)
    for name in sorted(artifacts):
        _check_abort(abort)
        target = directory / name
        encoder = json.JSONEncoder(ensure_ascii=False, sort_keys=True, indent=2)
        with target.open("x", encoding="utf-8", newline="\n") as stream:
            for fragment in encoder.iterencode(artifacts[name]):
                _check_abort(abort)
                stream.write(fragment)
            stream.write("\n")
        _check_abort(abort)


def _validate_artifact_closure(
    artifacts: Mapping[str, Any],
    source_root: Path,
    source: Mapping[str, Any],
    abort: AbortContext,
) -> None:
    """Validate every hash/reference/file edge before the atomic rename."""

    _check_abort(abort)
    acquisition = artifacts["material-acquisition-receipt.v1.json"]
    license_receipt = artifacts["material-license-receipt.v1.json"]
    manifest = artifacts["material-source-file-manifest.v1.json"]
    rights = artifacts["material-rights-record.v1.json"]
    catalog = artifacts["material-catalog.v1.json"]
    inspection = artifacts["material-inspection-report.v1.json"]
    lock = artifacts[LOCK_FILE_NAME]
    registry_hash = sha256_canonical(source, abort)
    documents = (acquisition, license_receipt, manifest, rights, catalog, inspection, lock)
    _check_abort(abort)
    if any(document["registry_entry_sha256"] != registry_hash for document in documents):
        raise ContractValidationError("$.registry_entry_sha256", "artifact registry hashes do not close")
    if (
        acquisition["source_id"] != source["source_id"]
        or acquisition["version"] != source["version"]
        or acquisition["commit_sha"] != source["commit_sha"]
        or acquisition["acquisition_url"] != source["acquisition_urls"][0]["url"]
        or license_receipt["license_id"] != source["declared_sample_license"]
        or license_receipt["code_mapping_license_id"] != source["declared_code_mapping_license"]
        or license_receipt["license_url"] != source["license_url"]
        or license_receipt["redistribution_profile"] != source["redistribution_profile"]
        or license_receipt["is_cc0"] != (source["redistribution_profile"] == "cc0")
        or license_receipt["is_cc_by"] != (source["redistribution_profile"] == "cc_by")
        or license_receipt["obligations"] != source["obligations"]
        or license_receipt["attribution"] != source["attribution"]
        or rights["redistribution_profile"] != source["redistribution_profile"]
        or rights["allowed_uses"] != [
            "internal_evaluation",
            "commercial_use_declared",
            "modification_declared",
            "redistribution_declared",
        ]
        or rights["blocked_reason"] != "manual_legal_and_audio_review_required"
        or lock["version"] != source["version"]
        or lock["commit_sha"] != source["commit_sha"]
    ):
        raise ContractValidationError("$", "artifact source and legal metadata differ from the current registry")
    for entry in catalog["entries"]:
        _check_abort(abort)
        if (
            entry["source_id"] != source["source_id"]
            or entry["rights_record_id"] != rights["rights_record_id"]
            or entry["candidate_roles"] != source["candidate_roles"]
            or entry["candidate_styles"] != source["candidate_styles"]
            or entry["non_claims"] != source["non_claims"]
        ):
            raise ContractValidationError("$.catalog.entries", "catalog metadata differs from the current registry")

    expected_hashes = {
        "acquisition_receipt_sha256": sha256_canonical(acquisition, abort),
        "license_receipt_sha256": sha256_canonical(license_receipt, abort),
        "file_manifest_sha256": sha256_canonical(manifest, abort),
        "rights_record_sha256": sha256_canonical(rights, abort),
        "catalog_sha256": sha256_canonical(catalog, abort),
        "inspection_report_sha256": sha256_canonical(inspection, abort),
    }
    if any(lock[field] != digest for field, digest in expected_hashes.items()):
        raise ContractValidationError("$.lock", "SBOM artifact hashes do not close")
    if rights["acquisition_receipt_sha256"] != expected_hashes["acquisition_receipt_sha256"]:
        raise ContractValidationError("$.rights", "acquisition receipt hash does not close")
    if rights["license_receipt_sha256"] != expected_hashes["license_receipt_sha256"]:
        raise ContractValidationError("$.rights", "license receipt hash does not close")
    if rights["file_manifest_sha256"] != expected_hashes["file_manifest_sha256"]:
        raise ContractValidationError("$.rights", "file manifest hash does not close")
    if catalog["rights_record_sha256"] != expected_hashes["rights_record_sha256"]:
        raise ContractValidationError("$.catalog", "rights record hash does not close")
    if catalog["rights_record_id"] != rights["rights_record_id"]:
        raise ContractValidationError("$.catalog", "rights record identity does not close")
    if (
        acquisition["archive_sha256"] != source["expected_archive_sha256"]
        or manifest["archive_sha256"] != acquisition["archive_sha256"]
        or inspection["archive"]["sha256"] != acquisition["archive_sha256"]
        or lock["archive_sha256"] != acquisition["archive_sha256"]
        or (
            source["expected_archive_bytes"] is not None
            and acquisition["archive_bytes"] != source["expected_archive_bytes"]
        )
        or license_receipt["license_archive_path"] != source["source_layout"]["license_archive_path"]
        or license_receipt["license_text_sha256"] != source["source_layout"]["license_text_sha256"]
        or inspection["license"]["archive_path"] != license_receipt["license_archive_path"]
        or inspection["license"]["text_sha256"] != license_receipt["license_text_sha256"]
    ):
        raise ContractValidationError("$", "archive and license evidence do not close")

    notice = license_receipt["notice"]
    if (
        notice != inspection["notice"]
        or notice["sha256"] != rights["notice_sha256"]
        or notice["sha256"] != catalog["notice_sha256"]
        or notice["sha256"] != lock["notice_sha256"]
    ):
        raise ContractValidationError("$.notice", "NOTICE metadata does not close")

    declared_paths: set[str] = set()
    declared_hashes: set[str] = set()
    notice_records = []
    for record in manifest["files"]:
        _check_abort(abort)
        relative_path = record["relative_path"]
        if relative_path in declared_paths:
            raise ContractValidationError("$.manifest.files", "duplicate relative path")
        try:
            _validate_relative_reference(relative_path, "artifact.file")
        except MaterialIntakeError as error:
            raise ContractValidationError("$.manifest.files", "unsafe relative path") from error
        target = source_root.joinpath(*relative_path.split("/"))
        try:
            target_stat = os.lstat(target)
        except OSError as error:
            raise ContractValidationError("$.manifest.files", "declared file is missing") from error
        if _is_link_or_reparse(target_stat) or not stat_module.S_ISREG(target_stat.st_mode):
            raise ContractValidationError("$.manifest.files", "declared file is not regular")
        if target_stat.st_size != record["bytes"] or _sha256_file(target, abort) != record["sha256"]:
            raise ContractValidationError("$.manifest.files", "declared file bytes/hash mismatch")
        declared_paths.add(relative_path)
        declared_hashes.add(record["sha256"])
        if record["origin"] == "generated_notice":
            notice_records.append(record)
    if len(notice_records) != 1:
        raise ContractValidationError("$.manifest.files", "exactly one generated NOTICE is required")
    if (
        notice_records[0]["file_type"] != "notice"
        or notice_records[0]["relative_path"] != notice["relative_path"]
        or notice_records[0]["sha256"] != notice["sha256"]
        or notice_records[0]["bytes"] != notice["bytes"]
    ):
        raise ContractValidationError("$.notice", "NOTICE file manifest record mismatch")
    if set(_list_source_files(source_root, abort)) != declared_paths:
        raise ContractValidationError("$.manifest.files", "source tree contains missing or extra files")
    if set(rights["covered_file_sha256"]) != declared_hashes:
        raise ContractValidationError("$.rights.covered_file_sha256", "rights coverage is incomplete")

    manifest_sfz_paths = {
        record["relative_path"] for record in manifest["files"] if record["file_type"] == "sfz"
    }
    catalog_sfz_paths = {entry["sfz_path"] for entry in catalog["entries"]}
    inspection_sfz_paths = {patch["sfz_path"] for patch in inspection["sfz"]["patches"]}
    if (
        len(catalog_sfz_paths) != len(catalog["entries"])
        or len(inspection_sfz_paths) != len(inspection["sfz"]["patches"])
        or catalog_sfz_paths != inspection_sfz_paths
        or not catalog_sfz_paths.issubset(manifest_sfz_paths)
    ):
        raise ContractValidationError("$.catalog.entries", "catalog and inspection SFZ roots do not close")
    for entry in catalog["entries"]:
        _check_abort(abort)
        expected_patch_id = f"material-patch-{sha256_canonical({'source_id': source['source_id'], 'sfz_path': entry['sfz_path']}, abort)[:24]}"
        if entry["patch_id"] != expected_patch_id or entry["display_name"] != Path(entry["sfz_path"]).stem:
            raise ContractValidationError("$.catalog.entries", "catalog patch identity does not close")

    manifest_sample_paths = {
        record["relative_path"] for record in manifest["files"] if record["file_type"] == "sample"
    }
    header_paths = [header["relative_path"] for header in inspection["media"]["sample_headers"]]
    if len(header_paths) != len(set(header_paths)) or set(header_paths) != manifest_sample_paths:
        raise ContractValidationError("$.inspection.media", "every sample header must close exactly once")
    referenced_headers = sum(
        1 for header in inspection["media"]["sample_headers"] if header["reference_state"] == "referenced"
    )
    orphan_headers = len(header_paths) - referenced_headers
    if (
        inspection["sfz"]["sfz_count"] != len(inspection["sfz"]["patches"])
        or inspection["sfz"]["unique_sample_count"] != referenced_headers
        or inspection["sfz"]["orphan_sample_count"] != orphan_headers
    ):
        raise ContractValidationError("$.inspection.sfz", "SFZ and sample counts do not close")

    source_preimage = {
        "source_id": source["source_id"],
        "registry_entry_sha256": registry_hash,
        "version": source["version"],
        "commit_sha": source["commit_sha"],
        "archive_sha256": acquisition["archive_sha256"],
        "license_text_sha256": license_receipt["license_text_sha256"],
        "files": manifest["files"],
    }
    canonical_source_sha256 = sha256_canonical(source_preimage, abort)
    _check_abort(abort)
    if canonical_source_sha256 != lock["canonical_source_sha256"]:
        raise ContractValidationError("$.canonical_source_sha256", "canonical source identity does not close")
    if rights["rights_record_id"] != f"material-rights-{canonical_source_sha256[:32]}":
        raise ContractValidationError("$.rights.rights_record_id", "rights record identity does not close")


def _inspect_sfz_and_media(
    staging: Path,
    records: Mapping[str, Mapping[str, Any]],
    source: Mapping[str, Any],
    abort: AbortContext,
) -> tuple[list[SfzPatchFacts], list[dict[str, Any]], int]:
    _check_abort(abort)
    sfz_paths = sorted(path for path, record in records.items() if record["file_type"] == "sfz")
    if not sfz_paths:
        raise MaterialIntakeError(
            MATERIAL_CODES["SFZ_REFERENCE_INVALID"],
            "sfz",
            "A material source must include at least one safe SFZ patch.",
        )
    file_paths = set(records)
    casefold_paths = {unicodedata.normalize("NFC", path).casefold(): path for path in file_paths}
    include_targets: set[str] = set()
    all_results: dict[str, SfzPatchFacts] = {}
    for sfz_path in sfz_paths:
        _check_abort(abort)
        result = _parse_sfz_patch(
            staging=staging,
            sfz_path=sfz_path,
            file_paths=file_paths,
            casefold_paths=casefold_paths,
            source=source,
            abort=abort,
        )
        all_results[sfz_path] = result
        include_targets.update(result.include_targets)
    root_patches = [path for path in sfz_paths if path not in include_targets]
    if not root_patches:
        raise MaterialIntakeError(
            MATERIAL_CODES["SFZ_REFERENCE_INVALID"],
            "sfz.include_cycle",
            "At least one non-included SFZ patch root is required.",
        )
    facts = [all_results[path] for path in root_patches]
    all_referenced_samples = {sample for fact in facts for sample in fact.samples}
    if not all_referenced_samples:
        raise MaterialIntakeError(
            MATERIAL_CODES["SFZ_REFERENCE_INVALID"],
            "sfz.sample",
            "Each root patch must resolve at least one local sample reference.",
        )
    all_samples = {path for path, record in records.items() if record["file_type"] == "sample"}
    media_headers = []
    for sample in sorted(all_samples):
        _check_abort(abort)
        header = _probe_media_header(staging / sample, sample, records[sample], source, abort)
        header["reference_state"] = "referenced" if sample in all_referenced_samples else "orphan"
        media_headers.append(header)
    return facts, media_headers, len(all_samples - all_referenced_samples)


def _parse_sfz_patch(
    *,
    staging: Path,
    sfz_path: str,
    file_paths: set[str],
    casefold_paths: Mapping[str, str],
    source: Mapping[str, Any],
    abort: AbortContext,
) -> SfzPatchFacts:
    _check_abort(abort)
    facts = SfzPatchFacts(sfz_path=sfz_path, samples=set(), include_targets=set())
    macros: dict[str, str] = {}
    active: set[str] = set()
    include_count = 0
    limits = source["limits"]

    def parse_file(current_path: str, depth: int) -> None:
        nonlocal include_count
        _check_abort(abort)
        if depth > limits["max_sfz_include_depth"]:
            raise MaterialIntakeError(
                MATERIAL_CODES["SFZ_REFERENCE_INVALID"],
                "sfz.include_depth",
                "Keep SFZ include nesting within the registry budget.",
            )
        if current_path in active:
            raise MaterialIntakeError(
                MATERIAL_CODES["SFZ_REFERENCE_INVALID"],
                "sfz.include_cycle",
                "Remove recursive SFZ includes.",
            )
        active.add(current_path)
        try:
            try:
                _check_abort(abort)
                text = _read_bounded_utf8(
                    staging / current_path,
                    limits["max_file_bytes"],
                    abort,
                )
                _check_abort(abort)
            except (OSError, UnicodeDecodeError) as error:
                raise MaterialIntakeError(
                    MATERIAL_CODES["SFZ_REFERENCE_INVALID"],
                    "sfz.text",
                    "SFZ files must be readable UTF-8 text for restricted inspection.",
                ) from error
            default_path = ""
            current_section: str | None = None
            for raw_line in text.splitlines():
                _check_abort(abort)
                line = raw_line.split("//", 1)[0].strip()
                if not line:
                    continue
                include_match = _INCLUDE_RE.fullmatch(line)
                if include_match:
                    include_count += 1
                    if include_count > limits["max_sfz_include_count"]:
                        raise MaterialIntakeError(
                            MATERIAL_CODES["SFZ_REFERENCE_INVALID"],
                            "sfz.include_count",
                            "Keep SFZ include count within the registry budget.",
                        )
                    include_value = _expand_static_macros(include_match.group(1), macros)
                    include_path = _resolve_sfz_reference(current_path, "", include_value, "sfz.include")
                    if _suffix(include_path) != ".sfz":
                        raise MaterialIntakeError(
                            MATERIAL_CODES["SFZ_REFERENCE_INVALID"],
                            "sfz.include_extension",
                            "Only local .sfz include files are supported.",
                        )
                    _assert_existing_sfz(include_path, file_paths, casefold_paths)
                    facts.include_targets.add(include_path)
                    _check_abort(abort)
                    parse_file(include_path, depth + 1)
                    continue
                define_match = _DEFINE_RE.fullmatch(line)
                if define_match:
                    macro_value = define_match.group(2) if define_match.group(2) is not None else define_match.group(3)
                    if macro_value is None:
                        raise MaterialIntakeError(
                            MATERIAL_CODES["SFZ_REFERENCE_INVALID"],
                            "sfz.macro",
                            "Only static single-token SFZ macros are supported.",
                        )
                    _validate_relative_reference(_expand_static_macros(macro_value, macros), "sfz.macro")
                    macros[define_match.group(1)] = _expand_static_macros(macro_value, macros)
                    continue
                if line.startswith("#"):
                    raise MaterialIntakeError(
                        MATERIAL_CODES["SFZ_REFERENCE_INVALID"],
                        "sfz.preprocessor",
                        "Only restricted #include and #define directives are supported.",
                    )
                current_section, headers, opcodes = _tokenize_sfz_statement(line, current_section, abort)
                facts.region_count += sum(1 for header in headers if header == "region")
                for key, raw_value, section in opcodes:
                    _check_abort(abort)
                    value = _expand_static_macros(raw_value, macros)
                    if "$" in value:
                        _sfz_syntax_error("sfz.dynamic_value")
                    if key == "default_path":
                        if section != "control":
                            _sfz_syntax_error("sfz.default_path_section")
                        default_path = value.rstrip("/")
                        _validate_relative_reference(default_path, "sfz.default_path", allow_empty=True)
                        continue
                    if key == "sample":
                        if section != "region":
                            _sfz_syntax_error("sfz.sample_section")
                        sample_path = _resolve_sfz_reference(current_path, default_path, value, "sfz.sample")
                        _assert_existing_sample(sample_path, file_paths, casefold_paths)
                        facts.samples.add(sample_path)
                        facts.sample_reference_count += 1
                        continue
                    if section != "region":
                        _sfz_syntax_error("sfz.opcode_section")
                    if key in _SFZ_KEY_OPCODES:
                        facts.key_values.append(_parse_sfz_integer(value, 0, 127, "sfz.key"))
                        facts.key_opcode_count += 1
                    elif key in _SFZ_VELOCITY_OPCODES:
                        facts.velocity_values.append(_parse_sfz_integer(value, 0, 127, "sfz.velocity"))
                        facts.velocity_opcode_count += 1
                    elif key in {"seq_length", "seq_position"}:
                        _parse_sfz_integer(value, 1, 128, f"sfz.{key}")
                        facts.round_robin_opcode_count += 1
                    elif key in {"lorand", "hirand"}:
                        _parse_sfz_probability(value, f"sfz.{key}")
                        facts.round_robin_opcode_count += 1
                    else:
                        _sfz_syntax_error("sfz.opcode")
        finally:
            active.remove(current_path)

    parse_file(sfz_path, 0)
    _check_abort(abort)
    return facts


def _tokenize_sfz_statement(
    line: str,
    current_section: str | None,
    abort: AbortContext,
) -> tuple[str | None, list[str], list[tuple[str, str, str]]]:
    """Tokenize the entire supported SFZ statement with no ignored residue."""

    position = 0
    headers: list[str] = []
    opcodes: list[tuple[str, str, str]] = []
    while position < len(line):
        _check_abort(abort)
        while position < len(line) and line[position].isspace():
            position += 1
        if position >= len(line):
            break
        header = _SFZ_HEADER_RE.match(line, position)
        if header is not None:
            section = header.group("section").casefold()
            if section not in _SFZ_ALLOWED_SECTIONS:
                _sfz_syntax_error("sfz.section")
            current_section = section
            headers.append(section)
            position = header.end()
            continue
        opcode = _SFZ_OPCODE_RE.match(line, position)
        if opcode is None or current_section is None:
            _sfz_syntax_error("sfz.syntax")
        key = opcode.group("key").casefold()
        if key not in _SFZ_ALLOWED_OPCODES:
            _sfz_syntax_error("sfz.opcode")
        raw_value = opcode.group("quoted") if opcode.group("quoted") is not None else opcode.group("bare")
        if raw_value is None or not raw_value:
            _sfz_syntax_error("sfz.value")
        opcodes.append((key, raw_value, current_section))
        position = opcode.end()
    return current_section, headers, opcodes


def _parse_sfz_integer(value: str, minimum: int, maximum: int, field: str) -> int:
    if re.fullmatch(r"(?:0|[1-9][0-9]{0,2})", value) is None:
        _sfz_syntax_error(field)
    parsed = int(value)
    if parsed < minimum or parsed > maximum:
        _sfz_syntax_error(field)
    return parsed


def _parse_sfz_probability(value: str, field: str) -> float:
    if re.fullmatch(r"(?:0(?:\.[0-9]+)?|1(?:\.0+)?)", value) is None:
        _sfz_syntax_error(field)
    parsed = float(value)
    if parsed < 0.0 or parsed > 1.0:
        _sfz_syntax_error(field)
    return parsed


def _sfz_syntax_error(field: str) -> None:
    raise MaterialIntakeError(
        MATERIAL_CODES["SFZ_REFERENCE_INVALID"],
        field,
        "Use only the documented static SFZ v1 section/opcode/value allowlist; compatibility remains unverified.",
    )


def _expand_static_macros(value: str, macros: Mapping[str, str]) -> str:
    current = value
    for _ in range(16):
        found = _MACRO_RE.findall(current)
        if not found:
            return current
        for macro in found:
            if macro not in macros:
                raise MaterialIntakeError(
                    MATERIAL_CODES["SFZ_REFERENCE_INVALID"],
                    "sfz.macro",
                    "Use only declared static SFZ macros; unresolved macros are blocked.",
                )
            current = current.replace(macro, macros[macro])
    raise MaterialIntakeError(
        MATERIAL_CODES["SFZ_REFERENCE_INVALID"],
        "sfz.macro",
        "Macro expansion exceeded the bounded static substitution limit.",
    )


def _resolve_sfz_reference(current_path: str, default_path: str, value: str, field: str) -> str:
    _validate_relative_reference(value, field)
    if default_path:
        _validate_relative_reference(default_path, "sfz.default_path")
    parent = current_path.split("/")[:-1]
    parts = parent + ([part for part in default_path.split("/") if part] if default_path else []) + value.split("/")
    for part in parts:
        _validate_single_component(part, field)
    return "/".join(parts)


def _assert_existing_sfz(path: str, file_paths: set[str], casefold_paths: Mapping[str, str]) -> None:
    if path in file_paths:
        return
    if unicodedata.normalize("NFC", path).casefold() in casefold_paths:
        raise MaterialIntakeError(
            MATERIAL_CODES["SFZ_REFERENCE_INVALID"],
            "sfz.include_case",
            "Use exact case-sensitive SFZ include paths; Windows case aliases are blocked.",
        )
    raise MaterialIntakeError(
        MATERIAL_CODES["SFZ_REFERENCE_INVALID"],
        "sfz.include_missing",
        "Every SFZ include must resolve to a local regular file in the pack.",
    )


def _assert_existing_sample(path: str, file_paths: set[str], casefold_paths: Mapping[str, str]) -> None:
    if path in file_paths:
        if _suffix(path) not in _AUDIO_SUFFIX_TO_CONTAINER:
            raise MaterialIntakeError(
                MATERIAL_CODES["FORMAT_UNSUPPORTED"],
                "sfz.sample_extension",
                "Sample references must use an explicitly supported audio container.",
            )
        return
    if unicodedata.normalize("NFC", path).casefold() in casefold_paths:
        raise MaterialIntakeError(
            MATERIAL_CODES["SFZ_REFERENCE_INVALID"],
            "sfz.sample_case",
            "Use exact case-sensitive sample paths; Windows case aliases are blocked.",
        )
    raise MaterialIntakeError(
        MATERIAL_CODES["SAMPLE_MISSING"],
        "sfz.sample_missing",
        "Every SFZ sample reference must resolve to an existing regular file in the pack.",
    )


def _probe_media_header(
    path: Path,
    relative_path: str,
    record: Mapping[str, Any],
    source: Mapping[str, Any],
    abort: AbortContext,
) -> dict[str, Any]:
    _check_abort(abort)
    expected_container = _AUDIO_SUFFIX_TO_CONTAINER.get(_suffix(relative_path))
    if expected_container is None or expected_container not in source["allowed_header_families"]:
        raise MaterialIntakeError(
            MATERIAL_CODES["FORMAT_UNSUPPORTED"],
            "sample.format",
            "Use a sample format allowed by the source registry.",
        )
    try:
        path_stat = os.lstat(path)
        if _is_link_or_reparse(path_stat) or not stat_module.S_ISREG(path_stat.st_mode):
            raise OSError("sample is not regular")
        with path.open("rb") as stream:
            return _probe_wav_stream(stream, record["bytes"], relative_path, abort)
    except OSError as error:
        raise MaterialIntakeError(
            MATERIAL_CODES["SAMPLE_MISSING"],
            "sample.path",
            "Referenced sample files must remain regular readable files in staging.",
        ) from error
    raise AssertionError("unreachable WAV-only media contract")


def _probe_wav_stream(stream, file_bytes: int, relative_path: str, abort: AbortContext) -> dict[str, Any]:
    _check_abort(abort)
    header = stream.read(12)
    _check_abort(abort)
    if len(header) != 12 or header[8:12] != b"WAVE" or header[:4] not in {b"RIFF", b"RF64"}:
        _unsupported_media(relative_path)
    container = header[:4]
    declared_32 = int.from_bytes(header[4:8], "little")
    if container == b"RIFF":
        if declared_32 + 8 != file_bytes:
            _unsupported_media(relative_path)
    elif declared_32 != 0xFFFFFFFF:
        _unsupported_media(relative_path)

    position = 12
    format_values: tuple[int, int, int] | None = None
    saw_data = False
    rf64_riff_size: int | None = None
    rf64_data_size: int | None = None
    while position < file_bytes:
        _check_abort(abort)
        if position + 8 > file_bytes:
            _unsupported_media(relative_path)
        stream.seek(position)
        chunk_header = stream.read(8)
        _check_abort(abort)
        if len(chunk_header) != 8:
            _unsupported_media(relative_path)
        chunk_id = chunk_header[:4]
        declared_chunk_size = int.from_bytes(chunk_header[4:8], "little")
        effective_size = declared_chunk_size
        chunk_start = position + 8

        if chunk_id == b"ds64":
            if container != b"RF64" or position != 12 or declared_chunk_size != 28 or rf64_riff_size is not None:
                _unsupported_media(relative_path)
            if chunk_start + 28 > file_bytes:
                _unsupported_media(relative_path)
            stream.seek(chunk_start)
            ds64 = stream.read(28)
            _check_abort(abort)
            if len(ds64) != 28:
                _unsupported_media(relative_path)
            rf64_riff_size = int.from_bytes(ds64[0:8], "little")
            rf64_data_size = int.from_bytes(ds64[8:16], "little")
            table_length = int.from_bytes(ds64[24:28], "little")
            if rf64_riff_size + 8 != file_bytes or rf64_data_size <= 0 or table_length != 0:
                _unsupported_media(relative_path)
        elif declared_chunk_size == 0xFFFFFFFF:
            if container != b"RF64" or chunk_id != b"data" or rf64_data_size is None:
                _unsupported_media(relative_path)
            effective_size = rf64_data_size

        chunk_end = chunk_start + effective_size
        padded_end = chunk_end + (effective_size & 1)
        if chunk_end < chunk_start or padded_end > file_bytes:
            _unsupported_media(relative_path)

        if chunk_id == b"fmt ":
            if format_values is not None or effective_size != 16:
                _unsupported_media(relative_path)
            stream.seek(chunk_start)
            fmt = stream.read(16)
            _check_abort(abort)
            if len(fmt) != 16:
                _unsupported_media(relative_path)
            audio_format = int.from_bytes(fmt[0:2], "little")
            channels = int.from_bytes(fmt[2:4], "little")
            sample_rate = int.from_bytes(fmt[4:8], "little")
            byte_rate = int.from_bytes(fmt[8:12], "little")
            block_align = int.from_bytes(fmt[12:14], "little")
            bits = int.from_bytes(fmt[14:16], "little")
            if (
                audio_format != 1
                or channels < 1
                or channels > 32
                or sample_rate < 1
                or sample_rate > 768000
                or bits not in {8, 16, 24, 32}
                or block_align < 1
                or byte_rate != sample_rate * block_align
                or block_align != channels * (bits // 8)
            ):
                _unsupported_media(relative_path)
            format_values = (sample_rate, channels, block_align)
        elif chunk_id == b"data":
            if container == b"RF64" and declared_chunk_size != 0xFFFFFFFF:
                _unsupported_media(relative_path)
            if saw_data or format_values is None or effective_size <= 0 or effective_size % format_values[2] != 0:
                _unsupported_media(relative_path)
            saw_data = True
        position = padded_end

    if position != file_bytes or format_values is None or not saw_data:
        _unsupported_media(relative_path)
    if container == b"RF64" and rf64_riff_size is None:
        _unsupported_media(relative_path)
    _check_abort(abort)
    return {
        "relative_path": relative_path,
        "container": "wav",
        "sample_rate_hz": format_values[0],
        "channels": format_values[1],
    }


def _unsupported_media(relative_path: str) -> None:
    raise MaterialIntakeError(
        MATERIAL_CODES["FORMAT_UNSUPPORTED"],
        "sample.header",
        "Sample bytes must contain a valid basic header matching the allowed extension.",
    )


def _assert_existing_registry_compatibility(
    vendor_root: Path,
    source: Mapping[str, Any],
    abort: AbortContext,
) -> None:
    """Reject a changed registry/legal contract before reading another archive."""

    _check_abort(abort)
    destination = vendor_root / source["source_id"] / source["version"]
    if not os.path.lexists(destination):
        return
    try:
        _assert_regular_directory(destination, "promotion.destination")
        _check_abort(abort)
        lock = _read_regular_json(destination / ARTIFACT_DIRECTORY / LOCK_FILE_NAME, abort)
    except MaterialIntakeError as error:
        if error.code in {MATERIAL_CODES["INTAKE_TIMEOUT"], MATERIAL_CODES["INTAKE_CANCELLED"]}:
            raise
        raise MaterialIntakeError(
            MATERIAL_CODES["PROMOTION_CONFLICT"],
            "promotion.current_registry_identity",
            "An existing target requires an intact lock bound to the current registry entry.",
        ) from error
    except (OSError, UnicodeDecodeError, json.JSONDecodeError) as error:
        raise MaterialIntakeError(
            MATERIAL_CODES["PROMOTION_CONFLICT"],
            "promotion.current_registry_identity",
            "An existing target requires an intact lock bound to the current registry entry.",
        ) from error
    if lock.get("registry_entry_sha256") != sha256_canonical(source, abort):
        _promotion_conflict("promotion.current_registry_identity")
    _check_abort(abort)


def _promote_or_detect_exact_retry(
    *,
    vendor_root: Path,
    source: Mapping[str, Any],
    staging: Path,
    canonical_source_sha256: str,
    registry_entry_sha256: str,
    abort: AbortContext,
) -> dict[str, Any]:
    _check_abort(abort)
    source_directory = vendor_root / source["source_id"]
    _make_safe_directory(source_directory)
    _check_abort(abort)
    destination = source_directory / source["version"]
    target_relative = f"{source['source_id']}/{source['version']}"
    if os.path.lexists(destination):
        return _existing_promotion_result(
            destination,
            source,
            canonical_source_sha256,
            registry_entry_sha256,
            target_relative,
            staging,
            abort,
        )
    try:
        _check_abort(abort)
        os.rename(staging, destination)
        # Successful same-volume rename is the irreversible commit point.
        # Cancellation/deadline observed after this call cannot turn a fully
        # promoted target into an error result.
    except FileExistsError:
        return _existing_promotion_result(
            destination,
            source,
            canonical_source_sha256,
            registry_entry_sha256,
            target_relative,
            staging,
            abort,
        )
    except OSError as error:
        if os.path.lexists(destination):
            return _existing_promotion_result(
                destination,
                source,
                canonical_source_sha256,
                registry_entry_sha256,
                target_relative,
                staging,
                abort,
            )
        raise MaterialIntakeError(
            MATERIAL_CODES["PROMOTION_CONFLICT"],
            "promotion.rename",
            "Promote only with an atomic same-volume rename to an unused source target.",
        ) from error
    return {
        "promoted": True,
        "idempotent": False,
        "target_relative": target_relative,
        "cleanup_required": False,
        "retained_staging_relative": None,
    }


def _existing_promotion_result(
    destination: Path,
    source: Mapping[str, Any],
    canonical_source_sha256: str,
    registry_entry_sha256: str,
    target_relative: str,
    staging: Path,
    abort: AbortContext,
) -> dict[str, Any]:
    _check_abort(abort)
    try:
        _assert_regular_directory(destination, "promotion.destination")
        _verify_existing_target(destination, source, canonical_source_sha256, registry_entry_sha256, abort)
    except (OSError, UnicodeDecodeError, json.JSONDecodeError) as error:
        raise MaterialIntakeError(
            MATERIAL_CODES["PROMOTION_CONFLICT"],
            "promotion.destination",
            "An existing target without a verified intake lock is a stable conflict.",
        ) from error
    retained = _retained_owned_staging_relative(
        staging,
        source["source_id"],
        _staging_nonce(staging.name, source["source_id"]),
    )
    if retained is None:
        _promotion_conflict("promotion.staging_owner")
    _check_abort(abort)
    return {
        "promoted": False,
        "idempotent": True,
        "target_relative": target_relative,
        "cleanup_required": True,
        "retained_staging_relative": retained,
    }


def _verify_existing_target(
    destination: Path,
    source: Mapping[str, Any],
    expected_canonical_source_sha256: str,
    expected_registry_entry_sha256: str,
    abort: AbortContext,
) -> None:
    """Revalidate an existing target before treating a retry as idempotent.

    A lock by itself is not enough: all source files, closure records, and the
    generated artifact set must still agree. A manual edit or an extra payload
    therefore becomes a stable promotion conflict instead of a silent no-op.
    """

    _check_abort(abort)
    artifact_names = {
        "material-acquisition-receipt.v1.json",
        "material-license-receipt.v1.json",
        "material-source-file-manifest.v1.json",
        "material-rights-record.v1.json",
        "material-catalog.v1.json",
        "material-inspection-report.v1.json",
        LOCK_FILE_NAME,
    }
    artifact_root = destination / ARTIFACT_DIRECTORY
    _assert_regular_directory(artifact_root, "promotion.artifacts")
    actual_artifact_names = _regular_file_names(artifact_root, abort)
    if actual_artifact_names != artifact_names:
        _promotion_conflict("promotion.artifact_set")
    artifacts = {}
    for name in artifact_names:
        _check_abort(abort)
        artifacts[name] = _read_regular_json(artifact_root / name, abort)
    try:
        _check_abort(abort)
        validate_artifact_bundle(artifacts, checkpoint=abort.check)
        _check_abort(abort)
        _validate_artifact_closure(artifacts, destination, source, abort)
    except ContractValidationError as error:
        raise MaterialIntakeError(
            MATERIAL_CODES["PROMOTION_CONFLICT"],
            "promotion.artifact_closure",
            "Existing targets are idempotent only when strict artifacts and legal closure still verify.",
        ) from error
    lock = artifacts[LOCK_FILE_NAME]
    if (
        lock["source_id"] != source["source_id"]
        or lock["canonical_source_sha256"] != expected_canonical_source_sha256
        or lock["registry_entry_sha256"] != expected_registry_entry_sha256
    ):
        _promotion_conflict("promotion.current_registry_identity")


def _regular_file_names(directory: Path, abort: AbortContext) -> set[str]:
    names: set[str] = set()
    for child in directory.iterdir():
        _check_abort(abort)
        child_stat = os.lstat(child)
        if _is_link_or_reparse(child_stat) or not stat_module.S_ISREG(child_stat.st_mode):
            _promotion_conflict("promotion.artifact_entry")
        names.add(child.name)
    return names


def _read_regular_json(path: Path, abort: AbortContext) -> dict[str, Any]:
    _check_abort(abort)
    path_stat = os.lstat(path)
    if _is_link_or_reparse(path_stat) or not stat_module.S_ISREG(path_stat.st_mode):
        _promotion_conflict("promotion.artifact_entry")
    try:
        value = _strict_json_loads(_read_bounded_utf8(path, MAX_ARTIFACT_JSON_BYTES, abort))
        _check_abort(abort)
    except (UnicodeDecodeError, ValueError):
        _promotion_conflict("promotion.artifact_json")
    if not isinstance(value, dict):
        _promotion_conflict("promotion.artifact_json")
    return value


def _read_bounded_utf8(
    path: Path,
    max_bytes: int,
    abort: AbortContext,
    *,
    expected_bytes: int | None = None,
) -> str:
    """Read one regular UTF-8 file in checked chunks under the core deadline."""

    _check_abort(abort)
    path_stat = os.lstat(path)
    if (
        _is_link_or_reparse(path_stat)
        or not stat_module.S_ISREG(path_stat.st_mode)
        or path_stat.st_size > max_bytes
        or (expected_bytes is not None and path_stat.st_size != expected_bytes)
    ):
        raise OSError("bounded UTF-8 input is not an expected regular file")
    decoder = codecs.getincrementaldecoder("utf-8")("strict")
    fragments: list[str] = []
    total = 0
    with path.open("rb") as stream:
        while True:
            _check_abort(abort)
            chunk = stream.read(128 * 1024)
            _check_abort(abort)
            if not chunk:
                break
            total += len(chunk)
            if total > max_bytes:
                raise OSError("bounded UTF-8 input exceeded its byte limit")
            fragments.append(decoder.decode(chunk, final=False))
        fragments.append(decoder.decode(b"", final=True))
    if expected_bytes is not None and total != expected_bytes:
        raise OSError("bounded UTF-8 input changed size while being read")
    text = "".join(fragments)
    _check_abort(abort)
    return text


def _list_source_files(destination: Path, abort: AbortContext) -> list[str]:
    paths: list[str] = []
    for current, directories, files in os.walk(destination, followlinks=False):
        _check_abort(abort)
        current_path = Path(current)
        relative_current = current_path.relative_to(destination).as_posix()
        if relative_current == ARTIFACT_DIRECTORY:
            directories[:] = []
            continue
        for directory in list(directories):
            _check_abort(abort)
            child = current_path / directory
            if _is_link_or_reparse(os.lstat(child)):
                _promotion_conflict("promotion.source_link")
        for filename in files:
            _check_abort(abort)
            child = current_path / filename
            relative = child.relative_to(destination).as_posix()
            if relative == STAGING_MARKER_NAME:
                continue
            child_stat = os.lstat(child)
            if _is_link_or_reparse(child_stat) or not stat_module.S_ISREG(child_stat.st_mode):
                _promotion_conflict("promotion.source_entry")
            paths.append(relative)
    return sorted(paths)


def _validate_existing_relative_path(value: str) -> None:
    try:
        _validate_relative_reference(value, "promotion.file_manifest")
    except MaterialIntakeError:
        _promotion_conflict("promotion.file_manifest_path")


def _sha256_file(path: Path, abort: AbortContext) -> str:
    _check_abort(abort)
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(128 * 1024), b""):
            _check_abort(abort)
            digest.update(chunk)
    _check_abort(abort)
    return digest.hexdigest()


def _promotion_conflict(field: str) -> None:
    raise MaterialIntakeError(
        MATERIAL_CODES["PROMOTION_CONFLICT"],
        field,
        "Existing targets are idempotent only when every locked file and rights closure still verifies.",
    )


def _managed_workspace_root() -> Path:
    module_path = Path(__file__).absolute()
    root = module_path.parents[3]
    expected_module = root / "tools" / "music" / "material_intake" / "intake.py"
    try:
        for parent in reversed((root, *root.parents)):
            _assert_regular_directory(parent, "workspace.root")
        for source_parent in (
            root / "tools",
            root / "tools" / "music",
            root / "tools" / "music" / "material_intake",
        ):
            _assert_regular_directory(source_parent, "workspace.source_parent")
        module_stat = os.lstat(module_path)
        if _is_link_or_reparse(module_stat) or not stat_module.S_ISREG(module_stat.st_mode):
            raise OSError("intake module is not a regular file")
        if module_path.resolve(strict=True) != expected_module.resolve(strict=True):
            raise OSError("intake module is outside the expected workspace layout")
    except OSError as error:
        raise MaterialIntakeError(
            MATERIAL_CODES["ARCHIVE_UNSAFE"],
            "workspace.root",
            "Material intake must run from the managed source-development workspace without reparse parents.",
        ) from error
    return root


def _managed_vendor_root_path() -> Path:
    root = _managed_workspace_root()
    workers_root = root / "workers"
    instrument_render_root = workers_root / "instrument-render"
    vendor_root = instrument_render_root / "vendor"
    if vendor_root.parent != instrument_render_root:
        raise MaterialIntakeError(
            MATERIAL_CODES["ARCHIVE_UNSAFE"],
            "vendor_root",
            "The production vendor root must be the fixed managed workspace location.",
        )
    _assert_regular_directory(workers_root, "vendor_root.parent")
    _assert_regular_directory(instrument_render_root, "vendor_root.parent")
    if os.path.lexists(vendor_root):
        _assert_regular_directory(vendor_root, "vendor_root")
    return vendor_root


def _prepare_private_vendor_root(value: Path) -> Path:
    """Private core hook; only test support may inject a non-production root."""

    if not isinstance(value, Path):
        raise MaterialIntakeError(
            MATERIAL_CODES["ARCHIVE_UNSAFE"],
            "vendor_root",
            "The private intake core requires an internally derived Path.",
        )
    root = value.absolute()
    _make_safe_directory(root)
    return root


def _create_staging_directory(vendor_root: Path, source_id: str, nonce: str) -> Path:
    staging_root = vendor_root / ".material-intake-staging"
    _make_safe_directory(staging_root)
    staging = staging_root / f"{source_id}--{nonce}"
    staging.mkdir(mode=0o700)
    marker = {"schema_version": 1, "source_id": source_id, "nonce": nonce, "owner": TOOL_NAME}
    with (staging / STAGING_MARKER_NAME).open("x", encoding="utf-8", newline="\n") as stream:
        stream.write(json.dumps(marker, ensure_ascii=False, sort_keys=True))
        stream.write("\n")
    return staging


def _safe_staging_target(staging: Path, relative_path: str) -> Path:
    target = staging.joinpath(*relative_path.split("/"))
    try:
        target.relative_to(staging)
    except ValueError as error:
        raise MaterialIntakeError(
            MATERIAL_CODES["ARCHIVE_UNSAFE"],
            "extraction.path",
            "Archive extraction must remain inside its newly created staging root.",
        ) from error
    return target


def _make_safe_parent_directories(staging: Path, relative_path: str) -> None:
    current = staging
    for part in relative_path.split("/")[:-1]:
        current = current / part
        _make_safe_directory(current)


def _make_safe_directory(path: Path) -> None:
    try:
        absolute = path.absolute()
        anchor = Path(absolute.anchor)
        _assert_regular_directory(anchor, "filesystem.directory")
        current = anchor
        for component in absolute.parts[1:]:
            current = current / component
            try:
                os.mkdir(current, mode=0o700)
            except FileExistsError:
                pass
            _assert_regular_directory(current, "filesystem.directory")
    except OSError as error:
        raise MaterialIntakeError(
            MATERIAL_CODES["ARCHIVE_UNSAFE"],
            "filesystem.directory",
            "Trusted intake directories must be real non-reparse directories.",
        ) from error


def _assert_regular_directory(path: Path, field: str) -> None:
    path_stat = os.lstat(path)
    if _is_link_or_reparse(path_stat) or not stat_module.S_ISDIR(path_stat.st_mode):
        raise MaterialIntakeError(
            MATERIAL_CODES["ARCHIVE_UNSAFE"],
            field,
            "Symbolic links, reparse points, and non-directory targets are forbidden.",
        )


def _is_link_or_reparse(path_stat: os.stat_result) -> bool:
    return stat_module.S_ISLNK(path_stat.st_mode) or bool(getattr(path_stat, "st_file_attributes", 0) & 0x0400)


def _tree_is_strict_regular(root: Path) -> bool:
    try:
        root_stat = os.lstat(root)
        if _is_link_or_reparse(root_stat) or not stat_module.S_ISDIR(root_stat.st_mode):
            return False
        for current, directories, files in os.walk(root, followlinks=False):
            current_path = Path(current)
            for name in directories:
                child_stat = os.lstat(current_path / name)
                if _is_link_or_reparse(child_stat) or not stat_module.S_ISDIR(child_stat.st_mode):
                    return False
            for name in files:
                child_stat = os.lstat(current_path / name)
                if _is_link_or_reparse(child_stat) or not stat_module.S_ISREG(child_stat.st_mode):
                    return False
        return True
    except OSError:
        return False


def _verify_owned_staging_marker(
    staging: Path,
    *,
    known_source_ids: set[str],
    expected_source_id: str | None = None,
    expected_nonce: str | None = None,
) -> tuple[str, str] | None:
    """Return marker identity only when ownership and the full tree are exact."""

    if not _tree_is_strict_regular(staging):
        return None
    try:
        marker_path = staging / STAGING_MARKER_NAME
        marker_stat = os.lstat(marker_path)
        if _is_link_or_reparse(marker_stat) or not stat_module.S_ISREG(marker_stat.st_mode):
            return None
        marker = _strict_json_loads(marker_path.read_text(encoding="utf-8"))
        if not isinstance(marker, dict):
            return None
        source_id = marker.get("source_id")
        nonce = marker.get("nonce")
        if not isinstance(source_id, str) or source_id not in known_source_ids:
            return None
        if not isinstance(nonce, str) or re.fullmatch(r"[a-f0-9]{32}", nonce) is None:
            return None
        expected = {"schema_version": 1, "source_id": source_id, "nonce": nonce, "owner": TOOL_NAME}
        if marker != expected or staging.name != f"{source_id}--{nonce}":
            return None
        if expected_source_id is not None and source_id != expected_source_id:
            return None
        if expected_nonce is not None and nonce != expected_nonce:
            return None
        return source_id, nonce
    except (OSError, UnicodeDecodeError, ValueError):
        return None


def _retained_owned_staging_relative(staging: Path, source_id: str, nonce: str) -> str | None:
    """Report the exact marker created by this attempt without tree traversal."""

    if re.fullmatch(r"[a-f0-9]{32}", nonce) is None or staging.name != f"{source_id}--{nonce}":
        return None
    try:
        staging_stat = os.lstat(staging)
        if _is_link_or_reparse(staging_stat) or not stat_module.S_ISDIR(staging_stat.st_mode):
            return None
        marker_path = staging / STAGING_MARKER_NAME
        marker_stat = os.lstat(marker_path)
        if _is_link_or_reparse(marker_stat) or not stat_module.S_ISREG(marker_stat.st_mode):
            return None
        marker = _strict_json_loads(marker_path.read_text(encoding="utf-8"))
        expected = {"schema_version": 1, "source_id": source_id, "nonce": nonce, "owner": TOOL_NAME}
        if marker != expected:
            return None
        return f".material-intake-staging/{staging.name}"
    except (OSError, UnicodeDecodeError, ValueError):
        return None


def _write_diagnostic(
    vendor_root: Path,
    source_id: str,
    nonce: str,
    error: MaterialIntakeError,
    retained_staging_relative: str | None,
) -> None:
    try:
        root = vendor_root / ".material-intake-diagnostics"
        _make_safe_directory(root)
        target = root / f"{source_id}--{nonce}.json"
        payload: dict[str, Any] = error.public_metadata(source_id)
        payload["cleanup_required"] = retained_staging_relative is not None
        payload["retained_staging_relative"] = retained_staging_relative
        with target.open("x", encoding="utf-8", newline="\n") as stream:
            stream.write(json.dumps(payload, ensure_ascii=False, sort_keys=True, indent=2))
            stream.write("\n")
    except (OSError, MaterialIntakeError):
        return


def _staging_nonce(name: str, source_id: str) -> str:
    prefix = f"{source_id}--"
    if not name.startswith(prefix):
        return ""
    return name[len(prefix):]


def _remaining_seconds(abort: AbortContext) -> float:
    _check_abort(abort)
    return max(0.0, abort.deadline_monotonic - time.monotonic())


def _check_abort(abort: AbortContext) -> None:
    if time.monotonic() >= abort.deadline_monotonic:
        raise MaterialIntakeError(
            MATERIAL_CODES["INTAKE_TIMEOUT"],
            "intake.timeout",
            "The intake time budget elapsed; marker-owned staging is retained for explicit cleanup.",
        )
    if abort.cancel_event.is_set():
        raise MaterialIntakeError(
            MATERIAL_CODES["INTAKE_CANCELLED"],
            "intake.cancel",
            "The caller cancelled intake; marker-owned staging is retained for explicit cleanup.",
        )
    if time.monotonic() >= abort.deadline_monotonic:
        raise MaterialIntakeError(
            MATERIAL_CODES["INTAKE_TIMEOUT"],
            "intake.timeout",
            "The intake time budget elapsed; marker-owned staging is retained for explicit cleanup.",
        )


def _file_type(relative_path: str, source: Mapping[str, Any]) -> str:
    if relative_path == source["source_layout"]["license_archive_path"]:
        return "license"
    suffix = _suffix(relative_path)
    if suffix == ".sfz":
        return "sfz"
    if suffix in _AUDIO_SUFFIX_TO_CONTAINER:
        return "sample"
    if suffix == ".json":
        return "metadata"
    return "document"


def _range_fact(values: list[int], explicit_opcode_count: int) -> dict[str, int | None]:
    return {
        "min": min(values) if values else None,
        "max": max(values) if values else None,
        "explicit_opcode_count": explicit_opcode_count,
    }


def _suffix(value: str) -> str:
    name = value.rsplit("/", 1)[-1]
    return "." + name.rsplit(".", 1)[1].casefold() if "." in name else ""


def _require_mapping(value: Any, field: str) -> None:
    if not isinstance(value, Mapping):
        _registry_error(field)


def _require_exact_keys(value: Mapping[str, Any], expected: set[str], field: str) -> None:
    if set(value) != expected:
        _registry_error(field)


def _valid_identifier(value: Any) -> bool:
    return isinstance(value, str) and re.fullmatch(r"[a-z0-9][a-z0-9._-]{0,95}", value) is not None


def _valid_sha256(value: Any) -> bool:
    return isinstance(value, str) and re.fullmatch(r"[a-f0-9]{64}", value) is not None


def _is_json_integer(value: Any) -> bool:
    return type(value) is int or (type(value) is float and math.isfinite(value) and value.is_integer())


def _validate_https_url(value: Any, field: str):
    if not isinstance(value, str) or len(value) > 2048:
        _registry_error(field)
    parsed = urlparse(value)
    if parsed.scheme != "https" or not parsed.hostname or parsed.username or parsed.password:
        _registry_error(field)
    return parsed


def _validate_relative_path(value: Any, field: str) -> None:
    if not isinstance(value, str) or not value:
        _registry_error(field)
    _validate_relative_reference(value, field)


def _validate_relative_reference(value: str, field: str, allow_empty: bool = False) -> None:
    if not isinstance(value, str) or (not value and not allow_empty):
        _sfz_path_error(field)
    if (
        "\\" in value
        or ":" in value
        or value.startswith("/")
        or re.match(r"^[A-Za-z]:", value)
        or any(ord(character) < 32 or 127 <= ord(character) <= 159 for character in value)
    ):
        _sfz_path_error(field)
    if not value:
        return
    parts = [part for part in value.split("/") if part]
    if len(parts) != len(value.split("/")) or any(part in {".", ".."} for part in parts):
        _sfz_path_error(field)
    for part in parts:
        try:
            _validate_single_component(part, field)
        except MaterialIntakeError as error:
            raise MaterialIntakeError(error.code, field, error.guidance) from error


def _validate_single_component(component: Any, field: str) -> None:
    if (
        not isinstance(component, str)
        or not component
        or component in {".", ".."}
        or component.endswith((".", " "))
        or any(ord(character) < 32 or 127 <= ord(character) <= 159 for character in component)
        or ":" in component
        or "\\" in component
    ):
        _archive_path_error(field)
    stem = component.split(".", 1)[0].casefold()
    if stem in _WINDOWS_RESERVED or (len(stem) == 4 and stem[:3] in {"com", "lpt"} and stem[3] in "123456789"):
        _archive_path_error(field)


def _archive_path_error(field: str) -> None:
    raise MaterialIntakeError(
        MATERIAL_CODES["ARCHIVE_UNSAFE"],
        field,
        "Use safe relative POSIX paths without traversal, Windows devices, ADS, controls, or link targets.",
    )


def _sfz_path_error(field: str) -> None:
    raise MaterialIntakeError(
        MATERIAL_CODES["SFZ_REFERENCE_INVALID"],
        field,
        "Use a safe pack-relative SFZ reference without traversal, absolute paths, macros left unresolved, or Windows aliases.",
    )


def _utf16_length(value: str) -> int:
    return len(value.encode("utf-16-le")) // 2
