"""Targeted no-network tests for Batch 4A material intake.

All archives are generated in memory from tiny self-made SFZ text and WAV
headers. No third-party material is downloaded, copied, or rendered.
"""

from __future__ import annotations

import copy
import hashlib
import inspect
import io
import json
import os
import queue
import stat
import struct
import tarfile
import tempfile
import threading
import time
import unittest
import uuid
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from unittest import mock

import tools.music.material_intake.intake as intake_module
import tools.music.material_intake as intake_package
import tools.music.material_intake.schema_contract as schema_contract_module

from tools.music.material_intake.intake import (
    ARTIFACT_DIRECTORY,
    LOCK_FILE_NAME,
    MATERIAL_CODES,
    STAGING_MARKER_NAME,
    MaterialIntakeError,
    intake_source,
    validate_registry,
)
from tools.music.material_intake._test_support import (
    _MemoryArchiveStreamAdapter,
    _intake_for_test,
    _recover_for_test,
)


FIXED_OBTAINED_AT = "2026-08-10T00:00:00Z"
LICENSE_TEXT = b"Fixture-only CC0 license snapshot. No external material.\n"
PREFIX_ITEMS_MATRIX_PATH = Path("tests/fixtures/contracts/material-prefix-items-matrix.v1.json")


def make_wav(sample_rate: int = 44100) -> bytes:
    data = b"\x00\x00\x01\x00"
    fmt = struct.pack("<HHIIHH", 1, 1, sample_rate, sample_rate * 2, 2, 16)
    return b"RIFF" + struct.pack("<I", 36 + len(data)) + b"WAVEfmt " + struct.pack("<I", len(fmt)) + fmt + b"data" + struct.pack("<I", len(data)) + data


def make_rf64_wav(sample_rate: int = 44100) -> bytes:
    data = b"\x00\x00\x01\x00"
    fmt = struct.pack("<HHIIHH", 1, 1, sample_rate, sample_rate * 2, 2, 16)
    ds64_payload = struct.pack("<QQQI", 0, len(data), len(data) // 2, 0)
    body = b"WAVEds64" + struct.pack("<I", len(ds64_payload)) + ds64_payload
    body += b"fmt " + struct.pack("<I", len(fmt)) + fmt
    body += b"data" + struct.pack("<I", 0xFFFFFFFF) + data
    result = b"RF64" + struct.pack("<I", 0xFFFFFFFF) + body
    riff_size = len(result) - 8
    return result[:20] + struct.pack("<Q", riff_size) + result[28:]


def valid_entries(*, main_sfz: str | None = None, license_text: bytes = LICENSE_TEXT) -> dict[str, bytes]:
    return {
        "fixture/LICENSE.txt": license_text,
        "fixture/main.sfz": (main_sfz or "#define $kick Kick.wav\n<control> default_path=Samples/\n#include \"includes/common.sfz\"\n<region> sample=$kick lokey=36 hikey=36 lovel=1 hivel=127 seq_length=2\n").encode("utf-8"),
        "fixture/includes/common.sfz": b"<region> sample=Samples/Snare.wav lokey=38 hikey=38\n",
        "fixture/Samples/Kick.wav": make_wav(),
        "fixture/includes/Samples/Snare.wav": make_wav(),
        "fixture/Samples/Orphan.wav": make_wav(),
    }


def make_zip(entries: dict[str, bytes], compression: int = zipfile.ZIP_DEFLATED, infos: dict[str, zipfile.ZipInfo] | None = None) -> bytes:
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w", compression=compression) as archive:
        for name, payload in entries.items():
            info = (infos or {}).get(name)
            if info is None:
                archive.writestr(name, payload)
            else:
                info.compress_type = compression
                archive.writestr(info, payload)
    return buffer.getvalue()


def make_registry(archive: bytes, *, license_text: bytes = LICENSE_TEXT, mutate=None) -> dict:
    source = {
        "source_id": "fixture-sfz-pack",
        "display_name": "Self-made fixture SFZ pack",
        "status": "candidate_only",
        "acquisition_state": "not_acquired",
        "readiness": "inspection_only",
        "archive_format": "zip",
        "official_project_url": "https://fixtures.local/materials/fixture-sfz-pack",
        "license_url": "https://fixtures.local/licenses/fixture-cc0",
        "acquisition_urls": [{"url": "https://fixtures.local/materials/fixture-sfz-pack.zip", "host": "fixtures.local", "path_prefix": "/materials/"}],
        "version": "fixture-1.0",
        "release_tag": "fixture-1.0",
        "commit_sha": "abcdef0",
        "expected_archive_sha256": hashlib.sha256(archive).hexdigest(),
        "expected_archive_bytes": len(archive),
        "declared_sample_license": "CC0-1.0",
        "declared_code_mapping_license": "CC0-1.0",
        "redistribution_profile": "cc0",
        "obligations": {"attribution": False, "license_link": False, "modification_notice": False, "no_additional_restrictions": False},
        "attribution": {
            "required": False,
            "complete": False,
            "work_title": None,
            "creator": None,
            "canonical_source_uri": None,
            "license_id": None,
            "license_uri": None,
            "copyright_notice": None,
            "attribution_text": None,
            "modification_notice_required": False,
            "actual_modification_notice": None,
        },
        "acquisition_policy": {"enabled": True, "requires_login": False, "requires_payment": False, "requires_clickthrough": False, "requires_manual_terms": False},
        "source_layout": {
            "expected_root_directory": "fixture",
            "license_archive_path": "fixture/LICENSE.txt",
            "license_text_sha256": hashlib.sha256(license_text).hexdigest(),
        },
        "limits": {
            "max_archive_bytes": 100000,
            "max_unpacked_bytes": 100000,
            "max_entries": 64,
            "max_depth": 8,
            "max_path_chars": 240,
            "max_file_bytes": 50000,
            "max_compression_ratio": 1000,
            "max_sfz_include_depth": 4,
            "max_sfz_include_count": 16,
        },
        "allowed_extensions": [".sfz", ".wav", ".txt"],
        "allowed_header_families": ["wav"],
        "candidate_roles": ["rhythm"],
        "candidate_styles": ["fixture"],
        "non_claims": ["Self-made test fixture only; no listening, legal, or runtime readiness claim."],
        "sfz_compatibility": "unverified",
    }
    if mutate:
        mutate(source)
    return {"schema_version": 1, "registry_id": "batch4a-fixture-v1", "sources": [source]}


def make_cc_by_registry(archive: bytes, *, mutate=None) -> dict:
    def apply(source: dict) -> None:
        source.update(redistribution_profile="cc_by", declared_sample_license="CC-BY-4.0")
        source["obligations"].update(
            attribution=True,
            license_link=True,
            modification_notice=True,
            no_additional_restrictions=True,
        )
        source["attribution"].update(
            required=True,
            complete=True,
            work_title="Self-made fixture SFZ pack",
            creator="Timbre test fixture authors",
            canonical_source_uri=source["official_project_url"],
            license_id="CC-BY-4.0",
            license_uri=source["license_url"],
            copyright_notice="Copyright Timbre test fixture authors",
            attribution_text="Self-made fixture SFZ pack by Timbre test fixture authors",
            modification_notice_required=True,
            actual_modification_notice="No source audio modification; deterministic NOTICE metadata added.",
        )
        if mutate is not None:
            mutate(source)

    return make_registry(archive, mutate=apply)


def read_artifact(vendor_root: Path, filename: str) -> dict:
    return json.loads((vendor_root / "fixture-sfz-pack" / "fixture-1.0" / ARTIFACT_DIRECTORY / filename).read_text(encoding="utf-8"))


def expect_code(test_case: unittest.TestCase, code: str, operation) -> None:
    with test_case.assertRaises(MaterialIntakeError) as caught:
        operation()
    test_case.assertEqual(caught.exception.code, code)
    test_case.assertNotIn(str(Path.cwd()), str(caught.exception.public_metadata("fixture-sfz-pack")))


class MaterialIntakeBatch4ATests(unittest.TestCase):
    def invoke(self, archive: bytes, *, registry: dict | None = None, vendor_root: Path, adapter=None, **kwargs):
        return _intake_for_test(
            registry=registry or make_registry(archive),
            source_id="fixture-sfz-pack",
            adapter=adapter or _MemoryArchiveStreamAdapter({"fixture-sfz-pack": archive}),
            vendor_root=vendor_root,
            obtained_at=FIXED_OBTAINED_AT,
            **kwargs,
        )

    def test_valid_tiny_zip_is_inspection_only_and_closes_receipts_rights_catalog_and_lock(self):
        archive = make_zip(valid_entries())
        with tempfile.TemporaryDirectory() as temp:
            vendor_root = Path(temp) / "vendor"
            result = self.invoke(archive, vendor_root=vendor_root)
            self.assertTrue(result["promotion"]["promoted"])
            self.assertFalse(result["boundaries"]["ready"])
            self.assertEqual(result["status"], "inspection_only")
            self.assertEqual(result["compatibility"]["code"], MATERIAL_CODES["COMPATIBILITY_UNVERIFIED"])
            receipt = read_artifact(vendor_root, "material-acquisition-receipt.v1.json")
            rights = read_artifact(vendor_root, "material-rights-record.v1.json")
            license_receipt = read_artifact(vendor_root, "material-license-receipt.v1.json")
            catalog = read_artifact(vendor_root, "material-catalog.v1.json")
            inspection = read_artifact(vendor_root, "material-inspection-report.v1.json")
            manifest = read_artifact(vendor_root, "material-source-file-manifest.v1.json")
            self.assertEqual(receipt["operator_kind"], "local_fixture")
            self.assertEqual(license_receipt["code_mapping_license_id"], "CC0-1.0")
            self.assertEqual(catalog["status"], "inspection_only")
            self.assertEqual(len(catalog["entries"]), 1)
            self.assertEqual(inspection["sfz"]["unique_sample_count"], 2)
            self.assertEqual(inspection["sfz"]["orphan_sample_count"], 1)
            self.assertEqual(set(rights["covered_file_sha256"]), {item["sha256"] for item in manifest["files"]})
            self.assertEqual(read_artifact(vendor_root, LOCK_FILE_NAME)["canonical_source_sha256"], result["canonical_source_sha256"])
            staging_root = vendor_root / ".material-intake-staging"
            self.assertEqual(list(staging_root.iterdir()) if staging_root.exists() else [], [])

    def test_local_fake_adapter_reaches_same_real_zip_inspector(self):
        archive = make_zip(valid_entries())
        with tempfile.TemporaryDirectory() as temp:
            result = _intake_for_test(
                registry=make_registry(archive),
                source_id="fixture-sfz-pack",
                adapter=_MemoryArchiveStreamAdapter({"fixture-sfz-pack": archive}, chunk_size=13),
                vendor_root=Path(temp) / "vendor",
                obtained_at=FIXED_OBTAINED_AT,
            )
            self.assertEqual(result["status"], "inspection_only")
            self.assertEqual(result["promotion"]["target_relative"], "fixture-sfz-pack/fixture-1.0")

    def test_unknown_disabled_gated_and_unpinned_sources_fail_before_archive_processing(self):
        archive = make_zip(valid_entries())
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / "vendor"
            expect_code(
                self,
                MATERIAL_CODES["SOURCE_NOT_ALLOWLISTED"],
                lambda: _intake_for_test(
                    registry=make_registry(archive),
                    source_id="not-in-registry",
                    adapter=_MemoryArchiveStreamAdapter({"not-in-registry": archive}),
                    vendor_root=root,
                    obtained_at=FIXED_OBTAINED_AT,
                ),
            )
            disabled = make_registry(archive, mutate=lambda source: source["acquisition_policy"].update(enabled=False))
            expect_code(self, MATERIAL_CODES["ACQUISITION_NOT_AUTHORIZED"], lambda: self.invoke(archive, registry=disabled, vendor_root=root))
            for field in ("requires_login", "requires_payment", "requires_clickthrough", "requires_manual_terms"):
                gated = make_registry(archive, mutate=lambda source, field=field: source["acquisition_policy"].update({field: True}))
                expect_code(self, MATERIAL_CODES["ACQUISITION_NOT_AUTHORIZED"], lambda gated=gated: self.invoke(archive, registry=gated, vendor_root=root))
            unpinned = make_registry(archive, mutate=lambda source: source.update(expected_archive_sha256=None))
            expect_code(self, MATERIAL_CODES["ARCHIVE_HASH_UNPINNED"], lambda: self.invoke(archive, registry=unpinned, vendor_root=root))

    def test_zip_path_link_collision_and_nested_archive_rejections_use_real_zip_metadata(self):
        bad_entries = [
            {"../escape.sfz": b"<region> sample=x.wav\n"},
            {"C:/drive.sfz": b"<region> sample=x.wav\n"},
            {"fixture/CON.txt": b"bad\n"},
            {"fixture/name:stream.wav": make_wav()},
            {"fixture/main.sfz": b"<region> sample=x.wav\n", "fixture/dup.wav": make_wav(), "fixture/DUP.wav": make_wav()},
            {"fixture/main.sfz": b"<region> sample=x.wav\n", "fixture/\u00e9.wav": make_wav(), "fixture/e\u0301.wav": make_wav()},
            {"fixture/nested.zip": b"not executed"},
        ]
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / "vendor"
            for entries in bad_entries:
                archive = make_zip(entries)
                expect_code(self, MATERIAL_CODES["ARCHIVE_UNSAFE"], lambda archive=archive: self.invoke(archive, vendor_root=root))
            # Patch both ZIP filename occurrences at the byte level so the
            # standard-library reader sees an actual central-directory NUL
            # name rather than a Python writer-normalized test string.
            nul_archive = make_zip({"fixture/nul_.sfz": b"<region> sample=x.wav\n"})
            nul_archive = nul_archive.replace(b"fixture/nul_.sfz", b"fixture/nul\x00.sfz")
            expect_code(self, MATERIAL_CODES["ARCHIVE_UNSAFE"], lambda: self.invoke(nul_archive, vendor_root=root))
            link_info = zipfile.ZipInfo("fixture/link.sfz")
            link_info.external_attr = (stat.S_IFLNK | 0o777) << 16
            link_archive = make_zip({"fixture/link.sfz": b"target"}, infos={"fixture/link.sfz": link_info})
            expect_code(self, MATERIAL_CODES["ARCHIVE_UNSAFE"], lambda: self.invoke(link_archive, vendor_root=root))

    def test_tar_is_rejected_and_archive_budget_and_hash_tamper_fail_closed(self):
        archive = make_zip(valid_entries())
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / "vendor"
            tar_buffer = io.BytesIO()
            with tarfile.open(fileobj=tar_buffer, mode="w") as archive_file:
                record = tarfile.TarInfo("fixture/main.sfz")
                payload = b"<region> sample=x.wav\n"
                record.size = len(payload)
                archive_file.addfile(record, io.BytesIO(payload))
            tar_bytes = tar_buffer.getvalue()
            expect_code(self, MATERIAL_CODES["ARCHIVE_UNSAFE"], lambda: self.invoke(tar_bytes, registry=make_registry(tar_bytes), vendor_root=root))
            too_small = make_registry(archive, mutate=lambda source: source["limits"].update(max_archive_bytes=1))
            expect_code(self, MATERIAL_CODES["RESOURCE_LIMIT_EXCEEDED"], lambda: self.invoke(archive, registry=too_small, vendor_root=root))
            entry_boundary = make_registry(archive, mutate=lambda source: source["limits"].update(max_entries=len(valid_entries())))
            self.invoke(archive, registry=entry_boundary, vendor_root=Path(temp) / "entry-boundary")
            entry_over = make_registry(archive, mutate=lambda source: source["limits"].update(max_entries=len(valid_entries()) - 1))
            expect_code(self, MATERIAL_CODES["RESOURCE_LIMIT_EXCEEDED"], lambda: self.invoke(archive, registry=entry_over, vendor_root=Path(temp) / "entry-over"))
            ratio_entries = valid_entries()
            ratio_entries["fixture/notes.txt"] = b"x" * 8192
            ratio_archive = make_zip(ratio_entries)
            ratio_registry = make_registry(ratio_archive, mutate=lambda source: source["limits"].update(max_compression_ratio=10))
            expect_code(self, MATERIAL_CODES["RESOURCE_LIMIT_EXCEEDED"], lambda: self.invoke(ratio_archive, registry=ratio_registry, vendor_root=Path(temp) / "ratio"))
            tampered = archive + b"x"
            expect_code(self, MATERIAL_CODES["SOURCE_HASH_MISMATCH"], lambda: self.invoke(tampered, registry=make_registry(archive), vendor_root=root))

    def test_sfz_missing_escape_cycle_depth_unknown_macro_and_case_mismatch_are_blocked(self):
        variants = []
        missing = valid_entries(main_sfz="<region> sample=Samples/Missing.wav\n")
        variants.append((make_zip(missing), MATERIAL_CODES["SAMPLE_MISSING"], None))
        escape = valid_entries(main_sfz="<region> sample=../outside.wav\n")
        variants.append((make_zip(escape), MATERIAL_CODES["SFZ_REFERENCE_INVALID"], None))
        cycle = valid_entries(main_sfz="#include \"cycle.sfz\"\n")
        cycle["fixture/cycle.sfz"] = b"#include \"main.sfz\"\n"
        variants.append((make_zip(cycle), MATERIAL_CODES["SFZ_REFERENCE_INVALID"], None))
        macro = valid_entries(main_sfz="<region> sample=$missing.wav\n")
        variants.append((make_zip(macro), MATERIAL_CODES["SFZ_REFERENCE_INVALID"], None))
        case = valid_entries(main_sfz="<region> sample=Samples/Kick.wav\n")
        case["fixture/Samples/kick.wav"] = case.pop("fixture/Samples/Kick.wav")
        variants.append((make_zip(case), MATERIAL_CODES["SFZ_REFERENCE_INVALID"], None))
        depth = valid_entries(main_sfz="#include \"includes/common.sfz\"\n")
        variants.append((make_zip(depth), MATERIAL_CODES["SFZ_REFERENCE_INVALID"], lambda source: source["limits"].update(max_sfz_include_depth=0)))
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / "vendor"
            for archive, expected, mutate in variants:
                registry = make_registry(archive, mutate=mutate)
                expect_code(self, expected, lambda archive=archive, registry=registry: self.invoke(archive, registry=registry, vendor_root=root))

    def test_license_lfs_and_media_header_closure_reject_tampering(self):
        missing_license_entries = valid_entries()
        missing_license_entries.pop("fixture/LICENSE.txt")
        missing_license = make_zip(missing_license_entries)
        lfs_entries = valid_entries()
        lfs_entries["fixture/Samples/Kick.wav"] = b"version https://git-lfs.github.com/spec/v1\noid sha256:deadbeef\n"
        lfs_archive = make_zip(lfs_entries)
        malformed_entries = valid_entries()
        malformed_entries["fixture/Samples/Kick.wav"] = b"not a wav"
        malformed_archive = make_zip(malformed_entries)
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / "vendor"
            expect_code(self, MATERIAL_CODES["LICENSE_UNRESOLVED"], lambda: self.invoke(missing_license, vendor_root=root))
            expect_code(self, MATERIAL_CODES["ARCHIVE_UNSAFE"], lambda: self.invoke(lfs_archive, vendor_root=root))
            expect_code(self, MATERIAL_CODES["FORMAT_UNSUPPORTED"], lambda: self.invoke(malformed_archive, vendor_root=root))
            license_tampered = make_registry(make_zip(valid_entries(license_text=b"different")))
            license_tampered["sources"][0]["source_layout"]["license_text_sha256"] = "0" * 64
            source_archive = make_zip(valid_entries(license_text=b"different"))
            expect_code(self, MATERIAL_CODES["LICENSE_HASH_MISMATCH"], lambda: self.invoke(source_archive, registry=license_tampered, vendor_root=root))

    def test_receipt_catalog_and_lock_are_deterministic_without_absolute_paths(self):
        archive = make_zip(valid_entries())
        with tempfile.TemporaryDirectory() as left, tempfile.TemporaryDirectory() as right:
            left_root = Path(left) / "vendor"
            right_root = Path(right) / "vendor"
            self.invoke(archive, vendor_root=left_root)
            self.invoke(archive, vendor_root=right_root)
            for name in [
                "material-acquisition-receipt.v1.json",
                "material-license-receipt.v1.json",
                "material-source-file-manifest.v1.json",
                "material-rights-record.v1.json",
                "material-catalog.v1.json",
                "material-inspection-report.v1.json",
                LOCK_FILE_NAME,
            ]:
                left_text = (left_root / "fixture-sfz-pack" / "fixture-1.0" / ARTIFACT_DIRECTORY / name).read_text(encoding="utf-8")
                right_text = (right_root / "fixture-sfz-pack" / "fixture-1.0" / ARTIFACT_DIRECTORY / name).read_text(encoding="utf-8")
                self.assertEqual(left_text, right_text)
                self.assertNotIn(left, left_text)
                self.assertNotIn(right, right_text)

    def test_exact_retry_is_idempotent_different_content_conflicts_and_cancel_retains_own_staging(self):
        archive = make_zip(valid_entries())
        changed_entries = valid_entries(main_sfz="#define $kick Kick.wav\n<control> default_path=Samples/\n<region> sample=$kick lokey=40 hikey=40\n")
        changed_archive = make_zip(changed_entries)
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / "vendor"
            first = self.invoke(archive, vendor_root=root)
            retry = self.invoke(archive, vendor_root=root)
            self.assertTrue(first["promotion"]["promoted"])
            self.assertTrue(retry["promotion"]["idempotent"])
            expect_code(self, MATERIAL_CODES["PROMOTION_CONFLICT"], lambda: self.invoke(changed_archive, vendor_root=root))
            rights_path = root / "fixture-sfz-pack" / "fixture-1.0" / ARTIFACT_DIRECTORY / "material-rights-record.v1.json"
            tampered_rights = json.loads(rights_path.read_text(encoding="utf-8"))
            tampered_rights["covered_file_sha256"] = []
            rights_path.write_text(json.dumps(tampered_rights), encoding="utf-8")
            expect_code(self, MATERIAL_CODES["PROMOTION_CONFLICT"], lambda: self.invoke(archive, vendor_root=root))
            extra_root = Path(temp) / "extra-vendor"
            self.invoke(archive, vendor_root=extra_root)
            (extra_root / "fixture-sfz-pack" / "fixture-1.0" / "fixture" / "unlisted.txt").write_text("unexpected", encoding="utf-8")
            expect_code(self, MATERIAL_CODES["PROMOTION_CONFLICT"], lambda: self.invoke(archive, vendor_root=extra_root))
            caller_cancel_event = threading.Event()

            class CancellingAdapter:
                def iter_archive_chunks(self, source_id, *, deadline_monotonic, cancel_event: threading.Event):
                    yield archive[:17]
                    caller_cancel_event.set()
                    yield archive[17:]

            cancelled_root = Path(temp) / "cancelled-vendor"
            expect_code(
                self,
                MATERIAL_CODES["INTAKE_CANCELLED"],
                lambda: self.invoke(
                    archive,
                    vendor_root=cancelled_root,
                    adapter=CancellingAdapter(),
                    cancel_event=caller_cancel_event,
                ),
            )
            staging_root = cancelled_root / ".material-intake-staging"
            retained = list(staging_root.iterdir())
            self.assertEqual(len(retained), 1)
            self.assertTrue((retained[0] / STAGING_MARKER_NAME).is_file())

    def test_owned_recovery_and_fifty_parallel_same_source_attempts_are_safe(self):
        archive = make_zip(valid_entries())
        registry = make_registry(archive)
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / "vendor"
            staging = root / ".material-intake-staging"
            nonce = "a" * 32
            owned = staging / f"fixture-sfz-pack--{nonce}"
            owned.mkdir(parents=True)
            (owned / STAGING_MARKER_NAME).write_text(json.dumps({"schema_version": 1, "source_id": "fixture-sfz-pack", "nonce": nonce, "owner": "timbre-material-intake"}), encoding="utf-8")
            unknown = staging / ("unknown-source--" + "b" * 32)
            unknown.mkdir()
            (unknown / STAGING_MARKER_NAME).write_text(json.dumps({"schema_version": 1, "source_id": "unknown-source", "nonce": "b" * 32, "owner": "timbre-material-intake"}), encoding="utf-8")
            recovered = _recover_for_test(registry=registry, vendor_root=root)
            self.assertEqual(recovered["removed"], [])
            self.assertIn(owned.name, recovered["retained_owned"])
            self.assertIn(unknown.name, recovered["retained_unknown"])
            with ThreadPoolExecutor(max_workers=16) as executor:
                futures = [executor.submit(self.invoke, archive, registry=registry, vendor_root=root) for _ in range(50)]
                results = [future.result() for future in futures]
            self.assertEqual(sum(1 for result in results if result["promotion"]["promoted"]), 1)
            self.assertEqual(sum(1 for result in results if result["promotion"]["idempotent"]), 49)
            retry_results = [result for result in results if result["promotion"]["idempotent"]]
            self.assertTrue(all(result["promotion"]["cleanup_required"] for result in retry_results))
            self.assertTrue(all(not Path(result["promotion"]["retained_staging_relative"]).is_absolute() for result in retry_results))
            post_recovery = _recover_for_test(registry=registry, vendor_root=root)
            self.assertEqual(post_recovery["removed"], [])
            self.assertEqual(len(post_recovery["retained_owned"]), 50)
            self.assertEqual(post_recovery["retained_unknown"], [unknown.name])

    def test_windows_symlink_rejection_is_explicit_or_skipped_and_metadata_link_test_is_not_skipped(self):
        archive = make_zip(valid_entries())
        with tempfile.TemporaryDirectory() as temp:
            external = Path(temp) / "external"
            external.mkdir()
            link_root = Path(temp) / "link-vendor"
            try:
                os.symlink(external, link_root, target_is_directory=True)
            except OSError as error:
                self.skipTest(f"filesystem symlink privilege unavailable: {error.__class__.__name__}")
            expect_code(self, MATERIAL_CODES["ARCHIVE_UNSAFE"], lambda: self.invoke(archive, vendor_root=link_root))

    def test_no_network_or_shell_surface_and_no_arbitrary_url_or_output_argument(self):
        source = Path("tools/music/material_intake/intake.py").read_text(encoding="utf-8")
        for forbidden in ["urllib.request", "http.client", "requests", "socket", "subprocess", "os.system", "shell=True", "Expand-Archive"]:
            self.assertNotIn(forbidden, source)
        parameters = inspect.signature(intake_source).parameters
        self.assertNotIn("url", parameters)
        self.assertNotIn("headers", parameters)
        self.assertNotIn("proxy", parameters)
        self.assertNotIn("output_path", parameters)


class MaterialIntakeRepairReproductionTests(unittest.TestCase):
    """Independent-review reproductions, written before the repair."""

    def invoke(self, archive: bytes, *, registry: dict | None = None, vendor_root: Path, adapter=None, **kwargs):
        return _intake_for_test(
            registry=registry or make_registry(archive),
            source_id="fixture-sfz-pack",
            adapter=adapter or _MemoryArchiveStreamAdapter({"fixture-sfz-pack": archive}),
            vendor_root=vendor_root,
            obtained_at=FIXED_OBTAINED_AT,
            **kwargs,
        )

    def test_repair_marker_requires_exact_owner_schema_and_keys(self):
        archive = make_zip(valid_entries())
        registry = make_registry(archive)
        malformed = [
            {"schema_version": 1, "source_id": "fixture-sfz-pack", "nonce": "a" * 32, "owner": "foreign-tool"},
            {"schema_version": 2, "source_id": "fixture-sfz-pack", "nonce": "b" * 32, "owner": "timbre-material-intake"},
            {"schema_version": 1, "source_id": "fixture-sfz-pack", "nonce": "c" * 32, "owner": "timbre-material-intake", "extra": True},
            {"schema_version": 1, "source_id": "fixture-sfz-pack", "nonce": "d" * 32},
        ]
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / "vendor"
            staging = root / ".material-intake-staging"
            for marker in malformed:
                child = staging / f"fixture-sfz-pack--{marker['nonce']}"
                child.mkdir(parents=True)
                (child / STAGING_MARKER_NAME).write_text(json.dumps(marker), encoding="utf-8")
            recovered = _recover_for_test(registry=registry, vendor_root=root)
            self.assertEqual(recovered["removed"], [])
            self.assertEqual(
                set(recovered["retained_unknown"]),
                {f"fixture-sfz-pack--{marker['nonce']}" for marker in malformed},
            )
            self.assertTrue(all((staging / f"fixture-sfz-pack--{marker['nonce']}").exists() for marker in malformed))

            mismatch_nonce = "e" * 32
            mismatch = staging / f"fixture-sfz-pack--{'f' * 32}"
            mismatch.mkdir()
            (mismatch / STAGING_MARKER_NAME).write_text(
                json.dumps({"schema_version": 1, "source_id": "fixture-sfz-pack", "nonce": mismatch_nonce, "owner": "timbre-material-intake"}),
                encoding="utf-8",
            )
            malformed_json = staging / f"fixture-sfz-pack--{'1' * 32}"
            malformed_json.mkdir()
            (malformed_json / STAGING_MARKER_NAME).write_text("{not-json", encoding="utf-8")
            duplicate_nonce = "4" * 32
            duplicate_keys = staging / f"fixture-sfz-pack--{duplicate_nonce}"
            duplicate_keys.mkdir()
            (duplicate_keys / STAGING_MARKER_NAME).write_text(
                '{"schema_version":1,"source_id":"fixture-sfz-pack","nonce":"'
                + duplicate_nonce
                + '","owner":"foreign-tool","owner":"timbre-material-intake"}',
                encoding="utf-8",
            )
            recovered = _recover_for_test(registry=registry, vendor_root=root)
            self.assertEqual(recovered["removed"], [])
            self.assertIn(mismatch.name, recovered["retained_unknown"])
            self.assertIn(malformed_json.name, recovered["retained_unknown"])
            self.assertIn(duplicate_keys.name, recovered["retained_unknown"])
            self.assertTrue(mismatch.exists())
            self.assertTrue(malformed_json.exists())
            self.assertTrue(duplicate_keys.exists())

    def test_repair_recovery_retains_marker_symlink_or_explicitly_skips(self):
        archive = make_zip(valid_entries())
        registry = make_registry(archive)
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / "vendor"
            staging = root / ".material-intake-staging"
            nonce = "2" * 32
            child = staging / f"fixture-sfz-pack--{nonce}"
            child.mkdir(parents=True)
            external_marker = Path(temp) / "external-marker.json"
            external_marker.write_text(
                json.dumps({"schema_version": 1, "source_id": "fixture-sfz-pack", "nonce": nonce, "owner": "timbre-material-intake"}),
                encoding="utf-8",
            )
            try:
                os.symlink(external_marker, child / STAGING_MARKER_NAME)
            except OSError as error:
                self.skipTest(f"marker symlink privilege unavailable: {error.__class__.__name__}")
            recovered = _recover_for_test(registry=registry, vendor_root=root)
            self.assertIn(child.name, recovered["retained_unknown"])
            self.assertTrue(child.exists())
            self.assertTrue(external_marker.exists())

    def test_repair_recovery_retains_directory_symlink_or_explicitly_skips(self):
        archive = make_zip(valid_entries())
        registry = make_registry(archive)
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / "vendor"
            staging = root / ".material-intake-staging"
            staging.mkdir(parents=True)
            nonce = "3" * 32
            external = Path(temp) / "external-owned-looking"
            external.mkdir()
            (external / STAGING_MARKER_NAME).write_text(
                json.dumps({"schema_version": 1, "source_id": "fixture-sfz-pack", "nonce": nonce, "owner": "timbre-material-intake"}),
                encoding="utf-8",
            )
            child = staging / f"fixture-sfz-pack--{nonce}"
            try:
                os.symlink(external, child, target_is_directory=True)
            except OSError as error:
                self.skipTest(f"directory symlink privilege unavailable: {error.__class__.__name__}")
            recovered = _recover_for_test(registry=registry, vendor_root=root)
            self.assertIn(child.name, recovered["retained_unknown"])
            self.assertTrue(os.path.lexists(child))
            self.assertTrue(external.exists())

    def test_repair_public_api_exposes_no_raw_bytes_or_output_root(self):
        public = inspect.signature(intake_source).parameters
        self.assertNotIn("archive_bytes", public)
        self.assertNotIn("trusted_vendor_root", public)
        self.assertNotIn("registry", public)
        self.assertNotIn("registry_path", public)
        self.assertNotIn("archive_path", public)
        self.assertNotIn("url", public)
        self.assertNotIn("headers", public)
        self.assertNotIn("credentials", public)
        self.assertNotIn("proxy", public)
        self.assertNotIn("command", public)
        self.assertNotIn("deadline_monotonic", public)
        self.assertFalse({"intake_zip_bytes", "intake_local_fixture", "ArchiveByteAdapter"} & set(intake_package.__all__))
        expected_root = Path(intake_module.__file__).absolute().parents[3] / "workers" / "instrument-render" / "vendor"
        self.assertEqual(intake_module._managed_vendor_root_path(), expected_root)
        with self.assertRaises(TypeError):
            intake_source(
                source_id="fixture-sfz-pack",
                adapter=object(),
                obtained_at=FIXED_OBTAINED_AT,
                cancel_event=threading.Event(),
                trusted_vendor_root=Path(tempfile.gettempdir()),
            )

    def test_repair_registry_version_97_is_rejected_before_promotion(self):
        archive = make_zip(valid_entries())
        registry = make_registry(archive, mutate=lambda source: source.update(version="v" * 97))
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / "vendor"
            expect_code(self, MATERIAL_CODES["SOURCE_NOT_ALLOWLISTED"], lambda: self.invoke(archive, registry=registry, vendor_root=root))
            self.assertFalse((root / "fixture-sfz-pack").exists())

    def test_repair_registry_schema_boundary_matrix_matches_python(self):
        archive = make_zip(valid_entries())

        def candidate(mutate) -> dict:
            value = make_registry(archive)
            mutate(value["sources"][0])
            return value

        def assert_valid(label: str, mutate) -> None:
            with self.subTest(label=label, expected="valid"):
                validate_registry(candidate(mutate))

        def assert_invalid(label: str, mutate) -> None:
            with self.subTest(label=label, expected="invalid"):
                expect_code(self, MATERIAL_CODES["SOURCE_NOT_ALLOWLISTED"], lambda: validate_registry(candidate(mutate)))

        for field, maximum in {
            "display_name": 160,
            "version": 96,
            "declared_sample_license": 128,
            "declared_code_mapping_license": 128,
        }.items():
            assert_valid(f"{field}-min", lambda source, field=field: source.update({field: "v"}))
            assert_valid(f"{field}-max", lambda source, field=field, maximum=maximum: source.update({field: "v" * maximum}))
            assert_invalid(f"{field}-max-plus-one", lambda source, field=field, maximum=maximum: source.update({field: "v" * (maximum + 1)}))

        assert_valid("release-tag-empty", lambda source: source.update(release_tag=""))
        assert_valid("release-tag-max", lambda source: source.update(release_tag="r" * 96))
        assert_invalid("release-tag-max-plus-one", lambda source: source.update(release_tag="r" * 97))
        assert_invalid("version-path", lambda source: source.update(version="nested/version"))

        exact_url = "https://a/" + "p" * (2048 - len("https://a/"))
        assert_valid("url-max", lambda source: source.update(official_project_url=exact_url))
        assert_invalid("url-max-plus-one", lambda source: source.update(official_project_url=exact_url + "p"))
        for label, value in {
            "url-http": "http://fixtures.local/materials/source",
            "url-credential": "https://user:secret@fixtures.local/materials/source",
            "url-space": "https://fixtures.local/materials/bad path",
        }.items():
            assert_invalid(label, lambda source, value=value: source.update(official_project_url=value))

        acquisition_urls = [
            {"url": f"https://fixtures.local/materials/source-{index}.zip", "host": "fixtures.local", "path_prefix": "/materials/"}
            for index in range(5)
        ]
        assert_valid("acquisition-urls-max", lambda source: source.update(acquisition_urls=copy.deepcopy(acquisition_urls[:4])))
        assert_invalid("acquisition-urls-max-plus-one", lambda source: source.update(acquisition_urls=copy.deepcopy(acquisition_urls)))
        assert_invalid("acquisition-urls-min-minus-one", lambda source: source.update(acquisition_urls=[]))

        extensions = [".wav", ".sfz", ".txt", *[f".x{index}" for index in range(29)]]
        assert_valid("extensions-max", lambda source: source.update(allowed_extensions=extensions[:32]))
        assert_invalid("extensions-max-plus-one", lambda source: source.update(allowed_extensions=extensions + [".extra"]))
        assert_invalid("extensions-duplicate", lambda source: source.update(allowed_extensions=[".wav", ".sfz", ".wav"]))
        assert_invalid("header-family-enum", lambda source: source.update(allowed_header_families=["flac"]))

        for field in ("candidate_roles", "candidate_styles"):
            values = [f"v{index}" for index in range(13)]
            assert_valid(f"{field}-min", lambda source, field=field: source.update({field: ["v0"]}))
            assert_valid(f"{field}-max", lambda source, field=field, values=values: source.update({field: values[:12]}))
            assert_invalid(f"{field}-max-plus-one", lambda source, field=field, values=values: source.update({field: values}))
            assert_invalid(f"{field}-duplicate", lambda source, field=field: source.update({field: ["v0", "v0"]}))
        non_claims = [f"claim {index}" for index in range(13)]
        assert_valid("non-claims-max", lambda source: source.update(non_claims=non_claims[:12]))
        assert_invalid("non-claims-max-plus-one", lambda source: source.update(non_claims=non_claims))
        assert_invalid("non-claims-item-max-plus-one", lambda source: source.update(non_claims=["n" * 241]))

        limit_boundaries = {
            "max_archive_bytes": (1, 2147483647, 2147483648),
            "max_unpacked_bytes": (1, 4294967295, 4294967296),
            "max_entries": (1, 100000, 100001),
            "max_depth": (1, 64, 65),
            "max_path_chars": (16, 1024, 1025),
            "max_file_bytes": (1, 2147483647, 2147483648),
            "max_compression_ratio": (1, 10000, 10000.1),
            "max_sfz_include_depth": (0, 64, 65),
            "max_sfz_include_count": (0, 10000, 10001),
        }
        for field, (minimum, maximum, over) in limit_boundaries.items():
            assert_valid(f"{field}-min", lambda source, field=field, minimum=minimum: source["limits"].update({field: minimum}))
            assert_valid(f"{field}-max", lambda source, field=field, maximum=maximum: source["limits"].update({field: maximum}))
            assert_invalid(f"{field}-max-plus-one", lambda source, field=field, over=over: source["limits"].update({field: over}))
        assert_invalid("integer-wrong-type", lambda source: source["limits"].update(max_entries=True))
        assert_valid("json-number-integral", lambda source: source["limits"].update(max_entries=1.0))
        assert_valid("archive-bytes-min", lambda source: source.update(expected_archive_bytes=1))
        assert_valid("archive-bytes-max", lambda source: source.update(expected_archive_bytes=2147483647))
        assert_invalid("archive-bytes-max-plus-one", lambda source: source.update(expected_archive_bytes=2147483648))

        attribution_maxima = {
            "work_title": 160,
            "creator": 240,
            "copyright_notice": 500,
            "attribution_text": 1000,
            "actual_modification_notice": 1000,
        }
        for field, maximum in attribution_maxima.items():
            assert_valid(f"attribution-{field}-min", lambda source, field=field: source["attribution"].update({field: "a"}))
            assert_valid(f"attribution-{field}-max", lambda source, field=field, maximum=maximum: source["attribution"].update({field: "a" * maximum}))
            assert_invalid(f"attribution-{field}-empty", lambda source, field=field: source["attribution"].update({field: ""}))
            assert_invalid(f"attribution-{field}-max-plus-one", lambda source, field=field, maximum=maximum: source["attribution"].update({field: "a" * (maximum + 1)}))

        def set_matching_license_id(source: dict, value: str) -> None:
            source["declared_sample_license"] = value
            source["attribution"]["license_id"] = value

        assert_valid("attribution-license-id-min", lambda source: set_matching_license_id(source, "a"))
        assert_valid("attribution-license-id-max", lambda source: set_matching_license_id(source, "a" * 128))
        assert_invalid("attribution-license-id-empty", lambda source: source["attribution"].update(license_id=""))
        assert_invalid("attribution-license-id-max-plus-one", lambda source: source["attribution"].update(license_id="a" * 129))

        assert_invalid("wrong-enum", lambda source: source.update(redistribution_profile="public_domainish"))
        assert_invalid("notice-line-injection", lambda source: source["attribution"].update(attribution_text="valid\nInjected: false"))
        assert_invalid("unknown-key", lambda source: source.update(unexpected=True))
        assert_invalid("missing-required", lambda source: source.pop("version"))

    def test_repair_registry_schema_enforces_legal_profile_conditions(self):
        archive = make_zip(valid_entries())
        incomplete_cc_by = make_cc_by_registry(
            archive,
            mutate=lambda source: source["attribution"].update(complete=False, creator=None),
        )
        cc_by_bad_obligation = make_cc_by_registry(
            archive,
            mutate=lambda source: source["obligations"].update(attribution=False),
        )
        blocked_enabled = make_registry(
            archive,
            mutate=lambda source: source.update(redistribution_profile="blocked"),
        )
        for registry in (incomplete_cc_by, cc_by_bad_obligation, blocked_enabled):
            expect_code(self, MATERIAL_CODES["SOURCE_NOT_ALLOWLISTED"], lambda registry=registry: validate_registry(registry))

    def test_repair_artifact_schema_failure_blocks_promotion(self):
        archive = make_zip(valid_entries())
        original = intake_module._build_artifacts

        def malformed_artifacts(**kwargs):
            artifacts, digest = original(**kwargs)
            artifacts["material-acquisition-receipt.v1.json"]["unexpected"] = True
            return artifacts, digest

        with tempfile.TemporaryDirectory() as temp, mock.patch.object(intake_module, "_build_artifacts", side_effect=malformed_artifacts):
            root = Path(temp) / "vendor"
            with self.assertRaises(MaterialIntakeError):
                self.invoke(archive, vendor_root=root)
            self.assertFalse((root / "fixture-sfz-pack").exists())

    def test_repair_every_artifact_class_is_strictly_validated_before_promotion(self):
        archive = make_zip(valid_entries())
        original = intake_module._build_artifacts

        def duplicate_manifest_path(artifacts: dict) -> None:
            artifacts["material-source-file-manifest.v1.json"]["files"].append(
                copy.deepcopy(artifacts["material-source-file-manifest.v1.json"]["files"][0])
            )

        mutations = {
            "acquisition-max": lambda artifacts: artifacts["material-acquisition-receipt.v1.json"].update(version="v" * 97),
            "license-notice-bytes": lambda artifacts: artifacts["material-license-receipt.v1.json"]["notice"].update(bytes=1048577),
            "manifest-duplicate": duplicate_manifest_path,
            "rights-enum": lambda artifacts: artifacts["material-rights-record.v1.json"].update(legal_status="approved"),
            "catalog-min-items": lambda artifacts: artifacts["material-catalog.v1.json"].update(entries=[]),
            "inspection-enum": lambda artifacts: artifacts["material-inspection-report.v1.json"]["media"]["sample_headers"][0].update(reference_state="maybe"),
            "lock-additional-property": lambda artifacts: artifacts[LOCK_FILE_NAME].update(unexpected=True),
        }
        for label, mutate in mutations.items():
            def malformed_artifacts(*, mutate=mutate, **kwargs):
                artifacts, digest = original(**kwargs)
                mutate(artifacts)
                return artifacts, digest

            with self.subTest(label=label), tempfile.TemporaryDirectory() as temp, mock.patch.object(
                intake_module,
                "_build_artifacts",
                side_effect=malformed_artifacts,
            ):
                root = Path(temp) / "vendor"
                expect_code(self, MATERIAL_CODES["ARTIFACT_SCHEMA_INVALID"], lambda: self.invoke(archive, vendor_root=root))
                self.assertFalse((root / "fixture-sfz-pack").exists())
                staging = root / ".material-intake-staging"
                retained = list(staging.iterdir())
                self.assertEqual(len(retained), 1)
                self.assertTrue((retained[0] / STAGING_MARKER_NAME).is_file())

    def test_repair_registry_legal_change_conflicts_on_retry(self):
        archive = make_zip(valid_entries())
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / "vendor"
            self.invoke(archive, vendor_root=root)
            changed = make_registry(archive, mutate=lambda source: source.update(license_url="https://fixtures.local/licenses/changed"))

            class MustNotReadAdapter:
                calls = 0

                def iter_archive_chunks(self, source_id, *, deadline_monotonic, cancel_event):
                    self.calls += 1
                    yield archive

            adapter = MustNotReadAdapter()
            expect_code(
                self,
                MATERIAL_CODES["PROMOTION_CONFLICT"],
                lambda: self.invoke(archive, registry=changed, adapter=adapter, vendor_root=root),
            )
            self.assertEqual(adapter.calls, 0)

    def test_repair_retry_binds_all_current_registry_and_legal_dimensions(self):
        archive = make_zip(valid_entries())
        mutations = {
            "license-url": lambda: make_registry(archive, mutate=lambda source: source.update(license_url="https://fixtures.local/licenses/changed")),
            "attribution": lambda: make_registry(archive, mutate=lambda source: source["attribution"].update(work_title="Changed fixture title")),
            "limit": lambda: make_registry(archive, mutate=lambda source: source["limits"].update(max_entries=65)),
            "layout": lambda: make_registry(archive, mutate=lambda source: source["source_layout"].update(expected_root_directory="different-root")),
            "obligation-profile": lambda: make_cc_by_registry(archive),
        }
        for label, changed_registry in mutations.items():
            with self.subTest(label=label), tempfile.TemporaryDirectory() as temp:
                root = Path(temp) / "vendor"
                first = self.invoke(archive, vendor_root=root)
                exact = self.invoke(archive, vendor_root=root)
                self.assertTrue(first["promotion"]["promoted"])
                self.assertTrue(exact["promotion"]["idempotent"])
                expect_code(
                    self,
                    MATERIAL_CODES["PROMOTION_CONFLICT"],
                    lambda changed_registry=changed_registry: self.invoke(archive, registry=changed_registry(), vendor_root=root),
                )

    def test_repair_notice_missing_or_tampered_blocks_exact_retry(self):
        archive = make_zip(valid_entries())
        for label, mutate_notice in {
            "missing": lambda path: path.unlink(),
            "tampered": lambda path: path.write_bytes(path.read_bytes() + b"tampered\n"),
        }.items():
            with self.subTest(label=label), tempfile.TemporaryDirectory() as temp:
                root = Path(temp) / "vendor"
                self.invoke(archive, vendor_root=root)
                notice = root / "fixture-sfz-pack" / "fixture-1.0" / "fixture" / "NOTICE.timbre-generated.txt"
                mutate_notice(notice)
                expect_code(self, MATERIAL_CODES["PROMOTION_CONFLICT"], lambda: self.invoke(archive, vendor_root=root))

    def test_repair_unknown_dynamic_sfz_opcode_is_rejected(self):
        archive = make_zip(valid_entries(main_sfz="<region> sample=Samples/Kick.wav seq_length=$unresolved\n"))
        with tempfile.TemporaryDirectory() as temp:
            expect_code(self, MATERIAL_CODES["SFZ_REFERENCE_INVALID"], lambda: self.invoke(archive, vendor_root=Path(temp) / "vendor"))

    def test_repair_sfz_static_allowlist_rejects_unknown_expression_section_and_external_reference(self):
        variants = {
            "unknown-opcode": "<region> sample=Samples/Kick.wav cutoff=1200\n",
            "dynamic-non-sample": "<region> sample=Samples/Kick.wav lokey=$dynamic\n",
            "numeric-expression": "<region> sample=Samples/Kick.wav lokey=35+1\n",
            "unknown-section": "<global> sample=Samples/Kick.wav\n",
            "external-uri": "<region> sample=https://fixtures.local/Kick.wav\n",
            "script-extension": "#script \"unsafe.js\"\n<region> sample=Samples/Kick.wav\n",
            "unparsed-residue": "<region> sample=Samples/Kick.wav ???\n",
        }
        for label, sfz in variants.items():
            archive = make_zip(valid_entries(main_sfz=sfz))
            with self.subTest(label=label), tempfile.TemporaryDirectory() as temp:
                expect_code(
                    self,
                    MATERIAL_CODES["SFZ_REFERENCE_INVALID"],
                    lambda archive=archive: self.invoke(archive, vendor_root=Path(temp) / "vendor"),
                )

    def test_repair_all_samples_and_riff_tail_are_closed(self):
        orphan_entries = valid_entries()
        orphan_entries["fixture/Samples/Bad.wav"] = b"MZ" + b"\x00" * 64
        tail_entries = valid_entries()
        tail_entries["fixture/Samples/Kick.wav"] = make_wav() + b"MZ"
        with tempfile.TemporaryDirectory() as temp:
            expect_code(self, MATERIAL_CODES["FORMAT_UNSUPPORTED"], lambda: self.invoke(make_zip(orphan_entries), vendor_root=Path(temp) / "orphan"))
            expect_code(self, MATERIAL_CODES["FORMAT_UNSUPPORTED"], lambda: self.invoke(make_zip(tail_entries), vendor_root=Path(temp) / "tail"))

    def test_repair_wav_chunk_boundaries_rf64_and_orphan_state_are_closed(self):
        def wav_with_junk(*, include_padding: bool) -> bytes:
            data = b"\x00\x00\x01\x00"
            fmt = struct.pack("<HHIIHH", 1, 1, 44100, 88200, 2, 16)
            body = b"WAVEfmt " + struct.pack("<I", len(fmt)) + fmt
            body += b"JUNK" + struct.pack("<I", 1) + b"x" + (b"\x00" if include_padding else b"")
            body += b"data" + struct.pack("<I", len(data)) + data
            return b"RIFF" + struct.pack("<I", len(body)) + body

        truncated = make_wav()[:-1]
        overflow = bytearray(make_wav())
        overflow[40:44] = struct.pack("<I", 0xFFFFFF00)
        malformed_rf64 = bytearray(make_rf64_wav())
        data_offset = malformed_rf64.rfind(b"data")
        malformed_rf64[data_offset + 4:data_offset + 8] = struct.pack("<I", 4)
        invalid_samples = {
            "riff-truncated": truncated,
            "chunk-overflow": bytes(overflow),
            "odd-padding-missing": wav_with_junk(include_padding=False),
            "rf64-data-size-not-sentinel": bytes(malformed_rf64),
        }
        for label, payload in invalid_samples.items():
            entries = valid_entries()
            entries["fixture/Samples/Orphan.wav"] = payload
            archive = make_zip(entries)
            with self.subTest(label=label), tempfile.TemporaryDirectory() as temp:
                expect_code(
                    self,
                    MATERIAL_CODES["FORMAT_UNSUPPORTED"],
                    lambda archive=archive: self.invoke(archive, vendor_root=Path(temp) / "vendor"),
                )

        for label, payload in {
            "riff-odd-padding-present": wav_with_junk(include_padding=True),
            "rf64": make_rf64_wav(),
        }.items():
            entries = valid_entries()
            entries["fixture/Samples/Orphan.wav"] = payload
            archive = make_zip(entries)
            with self.subTest(label=label), tempfile.TemporaryDirectory() as temp:
                root = Path(temp) / "vendor"
                self.invoke(archive, vendor_root=root)
                inspection = read_artifact(root, "material-inspection-report.v1.json")
                by_path = {header["relative_path"]: header for header in inspection["media"]["sample_headers"]}
                self.assertEqual(len(by_path), 3)
                self.assertEqual(by_path["fixture/Samples/Orphan.wav"]["reference_state"], "orphan")
                self.assertEqual(inspection["sfz"]["orphan_sample_count"], 1)
                self.assertTrue(all(header["container"] == "wav" for header in by_path.values()))

    def test_repair_cc_by_generates_notice_closure(self):
        archive = make_zip(valid_entries())
        registry = make_cc_by_registry(archive)
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / "vendor"
            self.invoke(archive, registry=registry, vendor_root=root)
            target = root / "fixture-sfz-pack" / "fixture-1.0"
            notice = target / "fixture" / "NOTICE.timbre-generated.txt"
            self.assertTrue(notice.is_file())
            manifest = read_artifact(root, "material-source-file-manifest.v1.json")
            notice_record = next(entry for entry in manifest["files"] if entry["origin"] == "generated_notice")
            self.assertEqual(notice_record["relative_path"], notice.relative_to(target).as_posix())
            self.assertEqual(notice_record["sha256"], hashlib.sha256(notice.read_bytes()).hexdigest())
            license_receipt = read_artifact(root, "material-license-receipt.v1.json")
            rights = read_artifact(root, "material-rights-record.v1.json")
            catalog = read_artifact(root, "material-catalog.v1.json")
            lock = read_artifact(root, LOCK_FILE_NAME)
            self.assertEqual(license_receipt["notice"]["sha256"], notice_record["sha256"])
            self.assertIn(notice_record["sha256"], rights["covered_file_sha256"])
            self.assertEqual(catalog["notice_sha256"], notice_record["sha256"])
            self.assertEqual(lock["notice_sha256"], notice_record["sha256"])
            self.assertIn("Self-made fixture SFZ pack by Timbre test fixture authors", notice.read_text(encoding="utf-8"))

    def test_repair_cc0_notice_is_explicit_and_incomplete_cc_by_cannot_promote(self):
        archive = make_zip(valid_entries())
        incomplete = make_cc_by_registry(
            archive,
            mutate=lambda source: source["attribution"].update(complete=False, creator=None),
        )
        with tempfile.TemporaryDirectory() as temp:
            cc0_root = Path(temp) / "cc0"
            result = self.invoke(archive, vendor_root=cc0_root)
            self.assertTrue(result["promotion"]["promoted"])
            notice = cc0_root / "fixture-sfz-pack" / "fixture-1.0" / "fixture" / "NOTICE.timbre-generated.txt"
            notice_text = notice.read_text(encoding="utf-8")
            self.assertIn("Not supplied (attribution not complete)", notice_text)
            license_receipt = read_artifact(cc0_root, "material-license-receipt.v1.json")
            self.assertFalse(license_receipt["attribution"]["required"])
            self.assertTrue(license_receipt["notice"]["draft_only"])

            blocked_root = Path(temp) / "incomplete-cc-by"
            expect_code(
                self,
                MATERIAL_CODES["SOURCE_NOT_ALLOWLISTED"],
                lambda: self.invoke(archive, registry=incomplete, vendor_root=blocked_root),
            )
            self.assertFalse(blocked_root.exists())

    def test_repair_stream_contract_and_hard_deadline_are_public(self):
        self.assertTrue(hasattr(intake_module, "ArchiveStreamAdapter"))
        parameters = inspect.signature(intake_module.intake_source).parameters
        self.assertNotIn("archive_bytes", parameters)
        self.assertNotIn("deadline_monotonic", parameters)
        self.assertIn("cancel_event", parameters)
        self.assertNotIn("cancel_check", parameters)
        stream_parameters = inspect.signature(intake_module.ArchiveStreamAdapter.iter_archive_chunks).parameters
        self.assertIn("deadline_monotonic", stream_parameters)
        self.assertIn("cancel_event", stream_parameters)
        self.assertIs(stream_parameters["deadline_monotonic"].default, inspect.Parameter.empty)
        self.assertIs(stream_parameters["cancel_event"].default, inspect.Parameter.empty)
        self.assertGreater(intake_module.PRODUCTION_OVERALL_TIMEOUT_SECONDS, 0)
        self.assertLessEqual(intake_module.PRODUCTION_OVERALL_TIMEOUT_SECONDS, 300)

    def test_repair_stream_exact_bytes_timeout_cancel_and_reader_error_retain_owned_staging(self):
        archive = make_zip(valid_entries())

        exact_registry = make_registry(
            archive,
            mutate=lambda source: source["limits"].update(max_archive_bytes=len(archive)),
        )
        with tempfile.TemporaryDirectory() as temp:
            exact_root = Path(temp) / "exact"
            self.invoke(archive, registry=exact_registry, vendor_root=exact_root)

            over_root = Path(temp) / "over"
            over_registry = make_registry(
                archive,
                mutate=lambda source: source["limits"].update(max_archive_bytes=len(archive) - 1),
            )
            expect_code(
                self,
                MATERIAL_CODES["RESOURCE_LIMIT_EXCEEDED"],
                lambda: self.invoke(archive, registry=over_registry, vendor_root=over_root),
            )

            class FailingAdapter:
                def iter_archive_chunks(self, source_id, *, deadline_monotonic, cancel_event):
                    yield archive[:17]
                    raise RuntimeError("self-made reader failure")

            failing_root = Path(temp) / "failing"
            expect_code(
                self,
                MATERIAL_CODES["ARCHIVE_UNSAFE"],
                lambda: self.invoke(archive, adapter=FailingAdapter(), vendor_root=failing_root),
            )

            class EmptyChunkAdapter:
                def iter_archive_chunks(self, source_id, *, deadline_monotonic, cancel_event):
                    yield b""

            empty_root = Path(temp) / "empty"
            expect_code(
                self,
                MATERIAL_CODES["ARCHIVE_UNSAFE"],
                lambda: self.invoke(archive, adapter=EmptyChunkAdapter(), vendor_root=empty_root),
            )

            oversized = b"x" * (intake_module.MAX_ARCHIVE_STREAM_CHUNK_BYTES + 1)
            oversized_registry = make_registry(
                oversized,
                mutate=lambda source: source["limits"].update(max_archive_bytes=len(oversized)),
            )
            oversized_root = Path(temp) / "oversized-chunk"
            expect_code(
                self,
                MATERIAL_CODES["RESOURCE_LIMIT_EXCEEDED"],
                lambda: self.invoke(
                    oversized,
                    registry=oversized_registry,
                    adapter=_MemoryArchiveStreamAdapter({"fixture-sfz-pack": oversized}, chunk_size=len(oversized)),
                    vendor_root=oversized_root,
                ),
            )

            caller_cancel = threading.Event()

            class CancellingAdapter:
                def iter_archive_chunks(self, source_id, *, deadline_monotonic, cancel_event):
                    yield archive[:17]
                    caller_cancel.set()
                    yield archive[17:]

            cancel_root = Path(temp) / "cancel"
            expect_code(
                self,
                MATERIAL_CODES["INTAKE_CANCELLED"],
                lambda: self.invoke(
                    archive,
                    adapter=CancellingAdapter(),
                    vendor_root=cancel_root,
                    cancel_event=caller_cancel,
                ),
            )

            class PassiveAdapter:
                def iter_archive_chunks(self, source_id, *, deadline_monotonic, cancel_event):
                    yield archive[:17]
                    yield archive[17:]

            callback_root = Path(temp) / "callback-error"
            expect_code(
                self,
                MATERIAL_CODES["ACQUISITION_NOT_AUTHORIZED"],
                lambda: self.invoke(
                    archive,
                    adapter=PassiveAdapter(),
                    vendor_root=callback_root,
                    cancel_event=lambda: False,
                ),
            )

            queue_root = Path(temp) / "queue-fast"
            queue_result = self.invoke(
                archive,
                adapter=_MemoryArchiveStreamAdapter({"fixture-sfz-pack": archive}, chunk_size=1),
                vendor_root=queue_root,
            )
            self.assertTrue(queue_result["promotion"]["promoted"])

            for root in (
                over_root,
                failing_root,
                empty_root,
                oversized_root,
                cancel_root,
            ):
                staging = root / ".material-intake-staging"
                retained = list(staging.iterdir())
                self.assertEqual(len(retained), 1)
                self.assertTrue((retained[0] / STAGING_MARKER_NAME).is_file())
                self.assertFalse((root / "fixture-sfz-pack").exists())
            self.assertFalse(callback_root.exists())

    def test_repair_project_rights_bridge_contract_exists(self):
        self.assertTrue(Path("schemas/music/material-project-rights-bridge.v1.schema.json").is_file())

    def test_repair_formal_runner_fails_closed_on_zero_discovery(self):
        runner = Path("tools/music/material_intake/run_batch4a_tests.py").read_text(encoding="utf-8")
        self.assertIn("countTestCases()", runner)
        self.assertIn("if count < 1:", runner)
        self.assertIn("return 2", runner)


class MaterialIntakeRepair02ReproductionTests(unittest.TestCase):
    """Second independent-review reproductions, written before Repair-02."""

    def invoke(self, archive: bytes, *, registry: dict | None = None, vendor_root: Path, adapter=None, **kwargs):
        return _intake_for_test(
            registry=registry or make_registry(archive),
            source_id="fixture-sfz-pack",
            adapter=adapter or _MemoryArchiveStreamAdapter({"fixture-sfz-pack": archive}),
            vendor_root=vendor_root,
            obtained_at=FIXED_OBTAINED_AT,
            **kwargs,
        )

    def test_repair02_owned_staging_is_retained_and_production_has_no_recursive_delete(self):
        archive = make_zip(valid_entries())
        registry = make_registry(archive)
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / "vendor"
            staging_root = root / ".material-intake-staging"
            nonce = "9" * 32
            owned = staging_root / f"fixture-sfz-pack--{nonce}"
            owned.mkdir(parents=True)
            (owned / STAGING_MARKER_NAME).write_text(
                json.dumps(
                    {
                        "schema_version": 1,
                        "source_id": "fixture-sfz-pack",
                        "nonce": nonce,
                        "owner": "timbre-material-intake",
                    }
                ),
                encoding="utf-8",
            )
            recovered = _recover_for_test(registry=registry, vendor_root=root)
            self.assertEqual(recovered["removed"], [])
            self.assertEqual(recovered["retained_owned"], [owned.name])
            self.assertEqual(recovered["retained_unknown"], [])
            self.assertTrue(owned.is_dir())

        source = Path("tools/music/material_intake/intake.py").read_text(encoding="utf-8")
        for forbidden in ("shutil.rmtree", ".rmdir(", "os.removedirs"):
            self.assertNotIn(forbidden, source)

        invalid_archive = b"self-made bytes that are not a ZIP"
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / "vendor"
            expect_code(
                self,
                MATERIAL_CODES["ARCHIVE_UNSAFE"],
                lambda: self.invoke(invalid_archive, vendor_root=root),
            )
            self.assertFalse((root / "fixture-sfz-pack").exists())
            retained = list((root / ".material-intake-staging").iterdir())
            self.assertEqual(len(retained), 1)
            self.assertTrue((retained[0] / STAGING_MARKER_NAME).is_file())

    def test_repair02_blocking_adapter_obeys_core_deadline_and_cancel_is_event_only(self):
        public_parameters = inspect.signature(intake_source).parameters
        self.assertIn("cancel_event", public_parameters)
        self.assertNotIn("cancel_check", public_parameters)
        self.assertIs(public_parameters["cancel_event"].default, inspect.Parameter.empty)

        archive = make_zip(valid_entries())
        release = threading.Event()

        class BlockingAdapter:
            def iter_archive_chunks(self, source_id, *, deadline_monotonic, cancel_event):
                release.wait()
                yield archive

        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / "vendor"
            started = time.monotonic()
            try:
                expect_code(
                    self,
                    MATERIAL_CODES["INTAKE_TIMEOUT"],
                    lambda: self.invoke(
                        archive,
                        adapter=BlockingAdapter(),
                        vendor_root=root,
                        cancel_event=threading.Event(),
                        deadline_monotonic=time.monotonic() + 0.04,
                    ),
                )
            finally:
                release.set()
            elapsed = time.monotonic() - started
            self.assertLess(elapsed, 0.2)
            self.assertFalse((root / "fixture-sfz-pack").exists())
            retained = list((root / ".material-intake-staging").iterdir())
            self.assertEqual(len(retained), 1)
            self.assertTrue((retained[0] / STAGING_MARKER_NAME).is_file())

    def test_repair03_adapter_parameters_use_reader_handshake_and_wide_deadline(self):
        archive = make_zip(valid_entries())
        reader_entered = threading.Event()
        release_reader = threading.Event()
        received = {}

        class HandshakeAdapter:
            def iter_archive_chunks(self, source_id, *, deadline_monotonic, cancel_event):
                received.update(
                    source_id=source_id,
                    deadline_monotonic=deadline_monotonic,
                    cancel_event=cancel_event,
                    daemon=threading.current_thread().daemon,
                )
                reader_entered.set()
                release_reader.wait()
                yield archive

        with tempfile.TemporaryDirectory() as temp, ThreadPoolExecutor(max_workers=1) as executor:
            root = Path(temp) / "vendor"
            deadline = time.monotonic() + 2.0
            future = executor.submit(
                self.invoke,
                archive,
                adapter=HandshakeAdapter(),
                vendor_root=root,
                cancel_event=threading.Event(),
                deadline_monotonic=deadline,
            )
            try:
                self.assertTrue(reader_entered.wait(1.0))
                self.assertEqual(received["source_id"], "fixture-sfz-pack")
                self.assertEqual(received["deadline_monotonic"], deadline)
                self.assertIs(type(received["cancel_event"]), threading.Event)
                self.assertTrue(received["daemon"])
            finally:
                release_reader.set()
            result = future.result(timeout=2.0)
            self.assertTrue(result["promotion"]["promoted"])

    def test_repair02_full_reader_queue_put_is_deadline_bounded(self):
        messages = queue.Queue(maxsize=1)
        messages.put(("chunk", b"x"))
        abort = intake_module.AbortContext(
            deadline_monotonic=time.monotonic() + 0.03,
            cancel_event=threading.Event(),
        )
        started = time.monotonic()
        self.assertFalse(
            intake_module._reader_queue_put(
                messages,
                ("chunk", b"y"),
                abort,
                threading.Event(),
            )
        )
        self.assertLess(time.monotonic() - started, 0.15)

    def test_repair02_deadline_reaches_sfz_wav_hash_artifact_write_and_promotion(self):
        archive = make_zip(valid_entries())
        stages = (
            "_parse_sfz_patch",
            "_probe_wav_stream",
            "_sha256_file",
            "_write_artifacts",
            "_promote_or_detect_exact_retry",
        )

        for stage_name in stages:
            original = getattr(intake_module, stage_name)
            reached = threading.Event()

            def expire_at_stage(*args, __original=original, **kwargs):
                abort = kwargs.get("abort")
                if abort is None:
                    abort = next(value for value in reversed(args) if isinstance(value, intake_module.AbortContext))
                reached.set()
                deadline_wait = threading.Event()
                while True:
                    remaining = abort.deadline_monotonic - time.monotonic()
                    if remaining <= 0:
                        break
                    deadline_wait.wait(min(remaining, 0.01))
                return __original(*args, **kwargs)

            with self.subTest(stage=stage_name), tempfile.TemporaryDirectory() as temp, mock.patch.object(
                intake_module,
                stage_name,
                side_effect=expire_at_stage,
            ):
                root = Path(temp) / "vendor"
                expect_code(
                    self,
                    MATERIAL_CODES["INTAKE_TIMEOUT"],
                    lambda: self.invoke(
                        archive,
                        vendor_root=root,
                        cancel_event=threading.Event(),
                        deadline_monotonic=time.monotonic() + 0.1,
                    ),
                )
                self.assertTrue(reached.is_set(), f"deadline did not reach {stage_name}")
                self.assertFalse((root / "fixture-sfz-pack").exists())
                retained = list((root / ".material-intake-staging").iterdir())
                self.assertEqual(len(retained), 1)
                self.assertTrue((retained[0] / STAGING_MARKER_NAME).is_file())
                diagnostics = list((root / ".material-intake-diagnostics").glob("*.json"))
                self.assertEqual(len(diagnostics), 1)
                diagnostic = json.loads(diagnostics[0].read_text(encoding="utf-8"))
                self.assertTrue(diagnostic["cleanup_required"])
                self.assertFalse(Path(diagnostic["retained_staging_relative"]).is_absolute())

    def test_repair02_cancel_immediately_before_promotion_retains_staging(self):
        archive = make_zip(valid_entries())
        caller_cancel = threading.Event()
        original = intake_module._promote_or_detect_exact_retry

        def cancel_then_promote(**kwargs):
            caller_cancel.set()
            return original(**kwargs)

        with tempfile.TemporaryDirectory() as temp, mock.patch.object(
            intake_module,
            "_promote_or_detect_exact_retry",
            side_effect=cancel_then_promote,
        ):
            root = Path(temp) / "vendor"
            expect_code(
                self,
                MATERIAL_CODES["INTAKE_CANCELLED"],
                lambda: self.invoke(
                    archive,
                    vendor_root=root,
                    cancel_event=caller_cancel,
                ),
            )
            self.assertFalse((root / "fixture-sfz-pack" / "fixture-1.0").exists())
            retained = list((root / ".material-intake-staging").iterdir())
            self.assertEqual(len(retained), 1)
            self.assertTrue((retained[0] / STAGING_MARKER_NAME).is_file())

    def test_repair03_cancel_observed_after_rename_commit_returns_complete_success(self):
        archive = make_zip(valid_entries())
        caller_cancel = threading.Event()
        original_rename = intake_module.os.rename

        def rename_then_cancel(source, destination):
            original_rename(source, destination)
            caller_cancel.set()

        with tempfile.TemporaryDirectory() as temp, mock.patch.object(
            intake_module.os,
            "rename",
            side_effect=rename_then_cancel,
        ):
            root = Path(temp) / "vendor"
            result = self.invoke(
                archive,
                vendor_root=root,
                cancel_event=caller_cancel,
            )
            self.assertTrue(result["promotion"]["promoted"])
            self.assertFalse(result["promotion"]["idempotent"])
            target = root / "fixture-sfz-pack" / "fixture-1.0"
            self.assertTrue(target.is_dir())
            self.assertEqual(
                [child.name for child in (root / "fixture-sfz-pack").iterdir()],
                ["fixture-1.0"],
            )
            staging_root = root / ".material-intake-staging"
            self.assertEqual(list(staging_root.iterdir()), [])

            retry = self.invoke(
                archive,
                vendor_root=root,
                cancel_event=threading.Event(),
            )
            self.assertTrue(retry["promotion"]["idempotent"])
            self.assertEqual(
                read_artifact(root, LOCK_FILE_NAME)["canonical_source_sha256"],
                result["canonical_source_sha256"],
            )

    def test_repair02_bridge_uses_real_project_rights_field_and_semantic_derivation(self):
        schema_path = Path("schemas/music/material-project-rights-bridge.v1.schema.json")
        schema = json.loads(schema_path.read_text(encoding="utf-8"))
        project_contract = schema["properties"]["project_document"]
        self.assertEqual(project_contract["required"], ["asset_id", "rights_record_id"])
        self.assertIn("rights_record_id", project_contract["properties"])
        self.assertNotIn("rights_id", project_contract["properties"])
        self.assertTrue(hasattr(schema_contract_module, "validate_project_rights_bridge"))

        canonical_source_sha256 = "c" * 64
        rights_record_sha256 = "b" * 64
        asset_id = str(
            uuid.uuid5(
                schema_contract_module.PROJECT_ASSET_NAMESPACE_UUID,
                f"material-asset:{canonical_source_sha256}",
            )
        )
        project_rights_record_id = str(
            uuid.uuid5(
                schema_contract_module.PROJECT_RIGHTS_NAMESPACE_UUID,
                f"material-rights:{rights_record_sha256}",
            )
        )
        bridge = {
            "schema_version": 1,
            "mapping_version": "material-project-rights-bridge-v1",
            "mapping_status": "proposed_not_applied",
            "material": {
                "source_id": "fixture-sfz-pack",
                "rights_record_id": f"material-rights-{canonical_source_sha256[:32]}",
                "rights_record_sha256": rights_record_sha256,
                "canonical_source_sha256": canonical_source_sha256,
                "registry_entry_sha256": "d" * 64,
                "file_manifest_sha256": "e" * 64,
            },
            "project_document": {
                "asset_id": asset_id,
                "rights_record_id": project_rights_record_id,
            },
            "derivation": {
                "algorithm": "uuidv5-sha1-rfc4122",
                "asset_namespace_uuid": str(schema_contract_module.PROJECT_ASSET_NAMESPACE_UUID),
                "rights_namespace_uuid": str(schema_contract_module.PROJECT_RIGHTS_NAMESPACE_UUID),
                "asset_name_template": "material-asset:{canonical_source_sha256}",
                "rights_name_template": "material-rights:{rights_record_sha256}",
            },
            "fail_closed_on": [
                "material_hash_mismatch",
                "registry_hash_mismatch",
                "manifest_hash_mismatch",
                "invalid_project_uuid",
                "uuid_derivation_mismatch",
                "existing_mapping_conflict",
                "unsupported_project_schema",
                "non_atomic_project_write",
            ],
        }
        schema_contract_module.validate_project_rights_bridge(bridge, expected_material=bridge["material"])
        schema_contract_module.validate_named_schema(
            bridge,
            schema_contract_module.PROJECT_RIGHTS_BRIDGE_SCHEMA_FILE,
        )

        invalid_cases = []
        material_id_as_uuid = copy.deepcopy(bridge)
        material_id_as_uuid["project_document"]["rights_record_id"] = bridge["material"]["rights_record_id"]
        invalid_cases.append(material_id_as_uuid)
        swapped = copy.deepcopy(bridge)
        swapped["project_document"]["asset_id"], swapped["project_document"]["rights_record_id"] = (
            swapped["project_document"]["rights_record_id"],
            swapped["project_document"]["asset_id"],
        )
        invalid_cases.append(swapped)
        canonical_hash_tamper = copy.deepcopy(bridge)
        canonical_hash_tamper["material"]["canonical_source_sha256"] = "f" * 64
        invalid_cases.append(canonical_hash_tamper)
        rights_hash_tamper = copy.deepcopy(bridge)
        rights_hash_tamper["material"]["rights_record_sha256"] = "1" * 64
        invalid_cases.append(rights_hash_tamper)
        registry_hash_tamper = copy.deepcopy(bridge)
        registry_hash_tamper["material"]["registry_entry_sha256"] = "2" * 64
        invalid_cases.append(registry_hash_tamper)
        manifest_hash_tamper = copy.deepcopy(bridge)
        manifest_hash_tamper["material"]["file_manifest_sha256"] = "3" * 64
        invalid_cases.append(manifest_hash_tamper)
        derivation_tamper = copy.deepcopy(bridge)
        derivation_tamper["derivation"]["asset_name_template"] = "material-asset:{rights_record_sha256}"
        invalid_cases.append(derivation_tamper)
        unknown = copy.deepcopy(bridge)
        unknown["project_document"]["unknown"] = True
        invalid_cases.append(unknown)
        uuid_v4 = copy.deepcopy(bridge)
        uuid_v4["project_document"]["asset_id"] = "2ecfcb1a-cd64-4474-b38d-aee76a5689c4"
        invalid_cases.append(uuid_v4)
        for candidate in invalid_cases:
            with self.subTest(candidate=candidate):
                with self.assertRaises(schema_contract_module.ContractValidationError):
                    schema_contract_module.validate_project_rights_bridge(
                        candidate,
                        expected_material=bridge["material"],
                    )

    def test_repair03_prefix_items_malformed_and_remainder_matrix_matches_frozen_expectations(self):
        matrix = json.loads(PREFIX_ITEMS_MATRIX_PATH.read_text(encoding="utf-8"))
        schema = matrix["schema"]
        schema_contract_module._assert_supported_schema(schema, "$")

        observed: dict[str, bool] = {}
        for case in matrix["instances"]:
            try:
                schema_contract_module._validate(case["value"], schema, schema, "$", None)
            except schema_contract_module.ContractValidationError:
                observed[case["id"]] = False
            else:
                observed[case["id"]] = True
        self.assertEqual(
            observed,
            {case["id"]: case["valid"] for case in matrix["instances"]},
        )

        for case in matrix["malformed_schemas"]:
            with self.subTest(case=case["id"]), self.assertRaises(
                schema_contract_module.ContractValidationError
            ):
                schema_contract_module._assert_supported_schema(case["schema"], "$")


if __name__ == "__main__":
    unittest.main()
