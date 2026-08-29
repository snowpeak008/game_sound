"""Offline tests for the closed Wave 01B archive subset inspector.

All ZIPs in this file are tiny, self-made fixtures in a system temporary
directory.  The test module never opens a real quarantine archive or the
retained Wave 01A partial.
"""

from __future__ import annotations

import copy
from concurrent.futures import ThreadPoolExecutor
import hashlib
import inspect
import io
import json
import stat as stat_module
import struct
import tempfile
import unittest
from unittest import mock
import warnings
import zipfile
from pathlib import Path
from typing import Any, Mapping

import tools.music.material_intake.archive_subset_wave01b as wave01b
from tools.music.material_intake import intake as intake_core


def make_wav() -> bytes:
    data = b"\x00\x00\x01\x00"
    fmt = struct.pack("<HHIIHH", 1, 1, 44100, 88200, 2, 16)
    return (
        b"RIFF"
        + struct.pack("<I", 36 + len(data))
        + b"WAVEfmt "
        + struct.pack("<I", len(fmt))
        + fmt
        + b"data"
        + struct.pack("<I", len(data))
        + data
    )


def make_zip(
    entries: Mapping[str, bytes] | None = None,
    *,
    directory_infos: list[zipfile.ZipInfo] | None = None,
    include_default: bool = True,
) -> bytes:
    values = {
        "Tiny/LICENSE.txt": b"Creative Commons CC0 public domain dedication fixture text.\n",
        "Tiny/main.sfz": b"<region> sample=Samples/Kick.wav lokey=36 hikey=36\n",
        "Tiny/Samples/Kick.wav": make_wav(),
    } if include_default else {}
    values.update(entries or {})
    output = io.BytesIO()
    with zipfile.ZipFile(output, "w", zipfile.ZIP_DEFLATED) as archive:
        for info in directory_infos or []:
            archive.writestr(info, b"")
        for name, payload in values.items():
            archive.writestr(name, payload)
    return output.getvalue()


def make_zip_members(members: list[tuple[str | zipfile.ZipInfo, bytes]]) -> bytes:
    """Build a tiny ZIP while preserving duplicate names and raw member order."""

    output = io.BytesIO()
    with warnings.catch_warnings():
        warnings.simplefilter("ignore", UserWarning)
        with zipfile.ZipFile(output, "w", zipfile.ZIP_DEFLATED) as archive:
            for member, payload in members:
                archive.writestr(member, payload)
    return output.getvalue()


def default_members() -> list[tuple[str | zipfile.ZipInfo, bytes]]:
    return [
        ("Tiny/LICENSE.txt", b"Creative Commons CC0 public domain dedication fixture text.\n"),
        ("Tiny/main.sfz", b"<region> sample=Samples/Kick.wav lokey=36 hikey=36\n"),
        ("Tiny/Samples/Kick.wav", make_wav()),
    ]


def reidentify(proposal: dict[str, Any]) -> None:
    identity = hashlib.sha256(wave01b._proposal_identity(proposal)).hexdigest()[:16]
    proposal["proposal_id"] = (
        f"wave01b.{proposal['source']['source_id']}."
        f"{proposal['source']['archive_sha256'][:16]}.{identity}"
    )


def unix_directory(path: str) -> zipfile.ZipInfo:
    info = zipfile.ZipInfo(path)
    info.create_system = 3
    info.external_attr = (stat_module.S_IFDIR | 0o755) << 16
    return info


def dos_directory(path: str) -> zipfile.ZipInfo:
    info = zipfile.ZipInfo(path)
    info.create_system = 0
    info.external_attr = 0x10
    return info


def symlink_directory(path: str) -> zipfile.ZipInfo:
    info = zipfile.ZipInfo(path)
    info.create_system = 3
    info.external_attr = ((stat_module.S_IFLNK | 0o777) << 16) | 0x10
    return info


def special_directory(path: str) -> zipfile.ZipInfo:
    info = zipfile.ZipInfo(path)
    info.create_system = 3
    info.external_attr = ((stat_module.S_IFIFO | 0o644) << 16) | 0x10
    return info


def reparse_directory(path: str) -> zipfile.ZipInfo:
    info = zipfile.ZipInfo(path)
    info.create_system = 0
    info.external_attr = 0x10 | 0x400
    return info


def symlink_regular(path: str) -> zipfile.ZipInfo:
    info = zipfile.ZipInfo(path)
    info.create_system = 3
    info.external_attr = (stat_module.S_IFLNK | 0o777) << 16
    return info


def patch_last_central_member(
    archive: bytes,
    *,
    flag_bits: int | None = None,
    crc: int | None = None,
    compressed_bytes: int | None = None,
    unpacked_bytes: int | None = None,
) -> bytes:
    """Patch only the last tiny fixture central record; local data is untouched."""

    output = bytearray(archive)
    offset = output.rfind(b"PK\x01\x02")
    if offset < 0:
        raise AssertionError("tiny ZIP has no central record")
    if flag_bits is not None:
        struct.pack_into("<H", output, offset + 8, flag_bits)
    if crc is not None:
        struct.pack_into("<I", output, offset + 16, crc)
    if compressed_bytes is not None:
        struct.pack_into("<I", output, offset + 20, compressed_bytes)
    if unpacked_bytes is not None:
        struct.pack_into("<I", output, offset + 24, unpacked_bytes)
    return bytes(output)


class Wave01BFixture:
    def __init__(self, temporary: Path, archive: bytes) -> None:
        self.temporary = temporary
        self.archive_path = temporary / "fixture.zip"
        self.archive_path.write_bytes(archive)
        self.proposal_root = temporary / "proposals"
        self.proposal_root.mkdir()
        controlled_readme = Path(
            "workers/instrument-render/intake/wave-01b-subset-proposals/README.md"
        ).read_bytes()
        (self.proposal_root / "README.md").write_bytes(controlled_readme)
        self.old_proposal_path = temporary / "virtuosity-drums--aaaaaaaaaaaaaaaa--bbbbbbbbbbbbbbbb.v1.json"
        historical = json.loads(
            Path(
                "workers/instrument-render/intake/wave-01-proposals/"
                "virtuosity-drums--c6c5d0fe11a394e9--3a88edaa85a944ac.v1.json"
            ).read_text(encoding="utf-8")
        )
        historical["proposal_id"] = "wave01.virtuosity-drums.aaaaaaaaaaaaaaaa"
        historical["archive"]["sha256"] = hashlib.sha256(archive).hexdigest()
        historical["archive"]["bytes"] = len(archive)
        historical["archive"]["quarantine_locator"] = f"virtuosity-drums/{historical['archive']['sha256']}.zip"
        self.old_proposal_path.write_text(
            json.dumps(historical, ensure_ascii=False, sort_keys=True, separators=(",", ":")),
            encoding="utf-8",
        )
        self.partial_path = temporary / "retained.partial"
        self.partial_path.write_bytes(b"never-open-this-partial")
        self.manifest = copy.deepcopy(wave01b.load_wave01b_manifest())
        item = self.manifest["sources"][0]
        item["source_id"] = "virtuosity-drums"
        item["archive_sha256"] = hashlib.sha256(archive).hexdigest()
        item["archive_bytes"] = len(archive)
        item["wave01a_proposal_file"] = self.old_proposal_path.name
        item["wave01a_proposal_sha256"] = hashlib.sha256(self.old_proposal_path.read_bytes()).hexdigest()
        self.manifest["sources"] = [item] + self.manifest["sources"][1:]
        self.registry = copy.deepcopy(intake_core.load_registry())

    def inspect(
        self,
        *,
        manifest: Mapping[str, Any] | None = None,
        registry: Mapping[str, Any] | None = None,
        inspector_version: str | None = None,
    ) -> dict[str, Any]:
        return wave01b._inspect_wave01b_for_test(
            source_id="virtuosity-drums",
            archive_path=self.archive_path,
            proposal_root=self.proposal_root,
            old_proposal_path=self.old_proposal_path,
            partial_path=self.partial_path,
            manifest_override=manifest or self.manifest,
            registry_override=registry or self.registry,
            inspector_version=inspector_version,
        )

    def proposal(self, result: Mapping[str, Any]) -> dict[str, Any]:
        return json.loads((self.proposal_root / result["proposal_relative"]).read_text(encoding="utf-8"))


class MaterialAcquisitionWave01BTests(unittest.TestCase):
    def test_closed_public_api_has_only_source_id_and_exact_six_frozen_inputs(self):
        self.assertEqual(tuple(inspect.signature(wave01b.inspect_wave01b_source).parameters), ("source_id",))
        self.assertEqual(tuple(inspect.signature(wave01b.inspect_wave01b_all).parameters), ())
        self.assertFalse(hasattr(wave01b, "validate_subset_proposal"))
        manifest = wave01b.load_wave01b_manifest()
        self.assertEqual(
            tuple(item["source_id"] for item in manifest["sources"]),
            wave01b.WAVE01B_SOURCE_IDS,
        )
        self.assertEqual(len(manifest["sources"]), 6)
        for invalid in ("VIRTUOSITY-DRUMS", "virtuosity-drums/../x", "unknown", "", None):
            with self.assertRaises(wave01b.MaterialArchiveSubsetError) as caught:
                wave01b._resolve_wave01b_source(invalid)  # type: ignore[arg-type]
            self.assertEqual(caught.exception.code, wave01b.SUBSET_CODES["SOURCE_NOT_ALLOWLISTED"])

    def test_repair03_red_non_include_preprocessor_preserves_logical_and_physical_line_state(self):
        text = (
            "#define $A /* macro comment starts\n"
            "sample=Samples/Fake.flac\n"
            "*/\n"
            "#define $B \\\n"
            "sample=Samples/Fake.flac\n"
            "// bare-CR line comment\r"
            "<region> sample=Samples/Real.flac\r"
        )
        tokens, blockers = wave01b._lex_raw_sfz_evidence_tokens(
            "Tiny/main.sfz",
            text,
            wave01b._RawSfzLexerBudget(),
            mock.Mock(check=mock.Mock()),
        )
        self.assertEqual(
            [(item.kind, item.source_line, item.value) for item in tokens],
            [("sample", 7, "Samples/Real.flac")],
        )
        self.assertEqual(blockers, [])

    def test_repair03_preprocessor_uses_one_state_stream_for_lf_crlf_and_bare_cr(self):
        physical_lines = [
            "#define $S /* same-line */ sample=Samples/Fake.flac",
            "#define $C /* cross-line",
            "sample=Samples/Fake.flac",
            "*/ sample=Samples/AfterComment.flac",
            "#define $ONE \\",
            "sample=Samples/Fake.flac",
            "#define $MANY \\",
            "ignored \\",
            '#include "fake.sfz"',
            "#define $LINE_COMMENT // ignored \\",
            "sample=Samples/Fake.flac",
            "#define $BLOCK_COMMENT /* ignored \\",
            "*/ sample=Samples/Fake.flac",
            r'#define $Q "escaped \" and \\"',
            '#include "leaf.sfz"',
            "// physical line comment",
            "<region> sample=Samples/Real.flac",
        ]
        for label, newline in (("lf", "\n"), ("crlf", "\r\n"), ("bare-cr", "\r")):
            with self.subTest(label=label):
                text = newline.join(physical_lines) + newline
                budget = wave01b._RawSfzLexerBudget()
                tokens, blockers = wave01b._lex_raw_sfz_evidence_tokens(
                    "Tiny/main.sfz",
                    text,
                    budget,
                    mock.Mock(check=mock.Mock()),
                )
                self.assertEqual(wave01b._sfz_physical_lines(text), physical_lines)
                self.assertEqual(
                    [(item.kind, item.source_line, item.value) for item in tokens],
                    [
                        ("sample", 4, "Samples/AfterComment.flac"),
                        ("include", 15, "leaf.sfz"),
                        ("sample", 17, "Samples/Real.flac"),
                    ],
                )
                self.assertEqual(blockers, [])
                self.assertEqual(budget.logical_directives, 8)
                self.assertEqual(budget.directive_continuations, 5)

    def test_repair03_preprocessor_ambiguous_quote_escape_and_continuation_fail_closed(self):
        cases = [
            (
                "continuation-trailing-space",
                "#define $X \\ \nsample=Samples/Real.flac\n",
                "sfz.raw_lexer_directive_continuation",
            ),
            (
                "continuation-at-eof",
                "#define $X \\",
                "sfz.raw_lexer_directive_continuation",
            ),
            (
                "continuation-uncertain-escape",
                "#define $X \\q\nsample=Samples/Real.flac\n",
                "sfz.raw_lexer_directive_continuation",
            ),
            (
                "line-comment-continuation-trailing-space",
                "#define $X // ignored \\ \nsample=Samples/Real.flac\n",
                "sfz.raw_lexer_directive_continuation",
            ),
            (
                "block-comment-continuation-trailing-space",
                "#define $X /* ignored \\ \n*/ sample=Samples/Real.flac\n",
                "sfz.raw_lexer_directive_continuation",
            ),
            (
                "include-continuation",
                '#include \\\n"leaf.sfz"\n',
                "sfz.raw_include_syntax",
            ),
            (
                "macro-unterminated-quote",
                '#define $X "unterminated\nsample=Samples/Real.flac\n',
                "sfz.raw_lexer_unterminated_quote",
            ),
            (
                "macro-illegal-escape",
                '#define $X "bad\\q"\nsample=Samples/Real.flac\n',
                "sfz.raw_lexer_illegal_escape",
            ),
        ]
        for label, text, expected_field in cases:
            with self.subTest(label=label):
                tokens, blockers = wave01b._lex_raw_sfz_evidence_tokens(
                    "Tiny/main.sfz",
                    text,
                    wave01b._RawSfzLexerBudget(),
                    mock.Mock(check=mock.Mock()),
                )
                self.assertEqual(tokens, [])
                self.assertEqual({item["field"] for item in blockers}, {expected_field})

    def test_repair03_red_missing_readme_prevents_fresh_or_existing_directory_publication(self):
        archive = make_zip()
        for label, create_directory in (("fresh", False), ("existing-missing-readme", True)):
            with self.subTest(label=label), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(Path(temporary), archive)
                (fixture.proposal_root / "README.md").unlink()
                if not create_directory:
                    fixture.proposal_root.rmdir()
                with self.assertRaises(wave01b.MaterialArchiveSubsetError) as caught:
                    fixture.inspect()
                self.assertEqual(caught.exception.code, wave01b.SUBSET_CODES["PROPOSAL_CONFLICT"])
                self.assertEqual(caught.exception.field, "proposal.readme")
                self.assertEqual(list(fixture.proposal_root.glob("*.v1.json")), [])
                self.assertEqual(list(fixture.proposal_root.glob("*.tmp")), [])
                self.assertFalse((fixture.proposal_root / "README.md").exists())

    def test_valid_unix_and_dos_directory_metadata_is_read_only_and_subset_is_canonical(self):
        archive = make_zip(directory_infos=[unix_directory("Tiny/Samples/"), dos_directory("Tiny/GUI/")])
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            before_archive = fixture.archive_path.read_bytes()
            result = fixture.inspect()
            self.assertEqual(result["status"], "requires_independent_review")
            self.assertFalse(result["proposal_idempotent"])
            self.assertTrue(result["partial_metadata_unchanged"])
            proposal = json.loads((fixture.proposal_root / result["proposal_relative"]).read_text(encoding="utf-8"))
            wave01b._validate_subset_proposal(proposal)
            self.assertEqual([item["relative_path"] for item in proposal["validated_directory_metadata"]], ["Tiny/GUI/", "Tiny/Samples/"])
            self.assertEqual({item["metadata_kind"] for item in proposal["validated_directory_metadata"]}, {"unix_directory", "dos_directory"})
            self.assertIsNotNone(proposal["canonical_runtime_subset"])
            self.assertEqual(fixture.archive_path.read_bytes(), before_archive)
            retry = fixture.inspect()
            self.assertTrue(retry["proposal_idempotent"])
            self.assertEqual(result["proposal_relative"], retry["proposal_relative"])

    def test_repair01_fifty_concurrent_tiny_inspections_publish_once_and_then_idempotently(self):
        archive = make_zip()
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            with ThreadPoolExecutor(max_workers=50) as executor:
                results = list(executor.map(lambda _: fixture.inspect(), range(50)))
            self.assertEqual(sum(not item["proposal_idempotent"] for item in results), 1)
            self.assertEqual(sum(item["proposal_idempotent"] for item in results), 49)
            self.assertEqual({item["proposal_relative"] for item in results}, {results[0]["proposal_relative"]})
            self.assertEqual({item["status"] for item in results}, {"requires_independent_review"})
            self.assertTrue(all(item["partial_metadata_unchanged"] for item in results))
            self.assertEqual(len(list(fixture.proposal_root.glob("*.v1.json"))), 1)

    def test_repair01_exact_readme_is_preserved_but_other_output_entries_remain_closed(self):
        archive = make_zip()
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            readme = fixture.proposal_root / "README.md"
            controlled = readme.read_bytes()
            self.assertEqual(len(controlled), wave01b.PROPOSAL_README_BYTES)
            self.assertEqual(hashlib.sha256(controlled).hexdigest(), wave01b.PROPOSAL_README_SHA256)
            result = fixture.inspect()
            self.assertFalse(result["proposal_idempotent"])
            self.assertEqual(readme.read_bytes(), controlled)
            (fixture.proposal_root / "unexpected.txt").write_text("closed", encoding="utf-8")
            with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                fixture.inspect()
        for label, output_name, is_directory in [
            ("wrong-case-readme", "readme.md", False),
            ("second-directory", "unexpected", True),
        ]:
            with self.subTest(label=label), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(Path(temporary), archive)
                output = fixture.proposal_root / output_name
                if is_directory:
                    output.mkdir()
                else:
                    output.write_text("not the protected exact README", encoding="utf-8")
                with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                    fixture.inspect()
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            (fixture.proposal_root / "README.md").write_bytes(b"modified-controlled-readme")
            with self.assertRaises(wave01b.MaterialArchiveSubsetError) as caught:
                fixture.inspect()
            self.assertEqual(caught.exception.field, "proposal.readme")
            self.assertEqual(list(fixture.proposal_root.glob("*.v1.json")), [])
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary) / "proposals"
            root.mkdir()
            protected = root / "README.md"
            protected.write_bytes(
                Path("workers/instrument-render/intake/wave-01b-subset-proposals/README.md").read_bytes()
            )
            rejection = wave01b.MaterialArchiveSubsetError(
                wave01b.SUBSET_CODES["QUARANTINE_UNSAFE"],
                "proposal.directory",
                "simulated link/reparse/special rejection",
            )
            with mock.patch.object(wave01b, "_assert_safe_regular_file", side_effect=rejection) as guarded:
                with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                    wave01b._safe_proposal_files(root)
            guarded.assert_called_once_with(protected, "proposal.directory")

    def test_root_layout_records_single_flat_and_multi_component_without_promoting_multi_root_to_blocker(self):
        cases = [
            (
                "single-directory",
                make_zip(),
                "single_directory_root",
                "Tiny",
                [
                    {"name": "Tiny", "kind": "directory_prefix"},
                ],
            ),
            (
                "flat",
                make_zip(
                    {
                        "LICENSE.txt": b"Creative Commons CC0 public domain dedication fixture text.\n",
                        "main.sfz": b"<region> sample=Kick.wav lokey=36 hikey=36\n",
                        "Kick.wav": make_wav(),
                    },
                    include_default=False,
                ),
                "flat_root",
                None,
                [
                    {"name": "Kick.wav", "kind": "file"},
                    {"name": "LICENSE.txt", "kind": "file"},
                    {"name": "main.sfz", "kind": "file"},
                ],
            ),
            (
                "multi-component",
                make_zip(
                    {
                        "LICENSE.txt": b"Creative Commons CC0 public domain dedication fixture text.\n",
                        "main.sfz": b"<region> sample=Samples/Kick.wav lokey=36 hikey=36\n",
                        "Samples/Kick.wav": make_wav(),
                    },
                    include_default=False,
                ),
                "multi_component_root",
                None,
                [
                    {"name": "LICENSE.txt", "kind": "file"},
                    {"name": "Samples", "kind": "directory_prefix"},
                    {"name": "main.sfz", "kind": "file"},
                ],
            ),
        ]
        for label, archive, layout_kind, root_directory, components in cases:
            with self.subTest(label=label), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(Path(temporary), archive)
                result = fixture.inspect()
                self.assertEqual(result["status"], "requires_independent_review")
                proposal = json.loads((fixture.proposal_root / result["proposal_relative"]).read_text(encoding="utf-8"))
                self.assertEqual(proposal["root_layout"]["layout_kind"], layout_kind)
                self.assertEqual(proposal["root_layout"]["root_directory"], root_directory)
                self.assertEqual(proposal["root_layout"]["components"], components)
                self.assertEqual(proposal["root_layout"]["canonical_sha256"], intake_core.sha256_canonical({
                    "layout_schema_version": "archive-root-layout-v1",
                    "layout_kind": layout_kind,
                    "root_directory": root_directory,
                    "top_level_components": [item["name"] for item in components],
                    "components": components,
                }))
                self.assertNotIn("archive.root_layout", {item["field"] for item in proposal["forbidden_blockers"]})

    def test_root_layout_rejects_unsafe_top_level_case_nfc_and_file_directory_collisions(self):
        archive = make_zip(directory_infos=[unix_directory("Root/"), unix_directory("root/")])
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            result = fixture.inspect()
            self.assertEqual(result["status"], "blocked_archive")
        archive = make_zip(directory_infos=[unix_directory("Caf\u00e9/"), unix_directory("Cafe\u0301/")])
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            result = fixture.inspect()
            self.assertEqual(result["status"], "blocked_archive")
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(
                Path(temporary),
                make_zip(
                    {"Top": b"file", "Top/metadata.txt": b"metadata"},
                    include_default=False,
                ),
            )
            result = fixture.inspect()
            self.assertEqual(result["status"], "blocked_archive")
            proposal = fixture.proposal(result)
            self.assertEqual(proposal["root_layout"]["layout_kind"], "multi_component_root")
            self.assertEqual(
                proposal["root_layout"]["components"],
                [{"name": "Top", "kind": "mixed"}],
            )

        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), make_zip({"../unsafe.txt": b"unsafe"}))
            with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                fixture.inspect()
            self.assertEqual(list(fixture.proposal_root.glob("*.v1.json")), [])
            self.assertTrue((fixture.proposal_root / "README.md").is_file())

    def test_directory_metadata_nonzero_body_symlink_and_collisions_block_archive(self):
        cases: list[tuple[str, bytes]] = []
        output = io.BytesIO()
        with zipfile.ZipFile(output, "w", zipfile.ZIP_DEFLATED) as archive:
            archive.writestr("Tiny/Broken/", b"not-metadata")
            archive.writestr("Tiny/LICENSE.txt", b"Creative Commons CC0 public domain dedication fixture text.\n")
            archive.writestr("Tiny/main.sfz", b"<region> sample=Samples/Kick.wav\n")
            archive.writestr("Tiny/Samples/Kick.wav", make_wav())
        cases.append(("nonzero-body", output.getvalue()))
        cases.append(("symlink", make_zip(directory_infos=[symlink_directory("Tiny/link/")])))
        cases.append(("file-directory", make_zip({"Tiny/Samples": b"file"}, directory_infos=[unix_directory("Tiny/Samples/")])))
        cases.append(("case-collision", make_zip(directory_infos=[unix_directory("Tiny/Foo/"), unix_directory("Tiny/foo/")])))
        cases.append(("nfc-collision", make_zip(directory_infos=[unix_directory("Tiny/Caf\u00e9/"), unix_directory("Tiny/Cafe\u0301/")])))
        for label, archive in cases:
            with self.subTest(label=label), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(Path(temporary), archive)
                result = fixture.inspect()
                self.assertEqual(result["status"], "blocked_archive")
                proposal = json.loads((fixture.proposal_root / result["proposal_relative"]).read_text(encoding="utf-8"))
                self.assertGreaterEqual(len(proposal["forbidden_blockers"]), 1)
                self.assertIsNone(proposal["canonical_runtime_subset"])

    def test_ancillary_is_hashed_but_never_runtime_and_flac_reference_remains_blocked(self):
        archive = make_zip(
            {
                "Tiny/GUI/interface.xml": b"<gui />",
                "Tiny/GUI/surface.png": b"not-parsed-png",
                "Tiny/manual.pdf": b"%PDF-not-parsed",
                "Tiny/Kontakt/patch.nki": b"not-parsed-kontakt",
                "Tiny/main.sfz": b"<region> sample=Samples/Bass.flac\n",
                "Tiny/Samples/Bass.flac": b"fLaC-not-decoded",
            }
        )
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            result = fixture.inspect()
            self.assertEqual(result["status"], "blocked_runtime_dependency")
            proposal = json.loads((fixture.proposal_root / result["proposal_relative"]).read_text(encoding="utf-8"))
            self.assertEqual([item["relative_path"] for item in proposal["excluded_ancillary"]["xml"]], ["Tiny/GUI/interface.xml"])
            self.assertEqual([item["relative_path"] for item in proposal["excluded_ancillary"]["png"]], ["Tiny/GUI/surface.png"])
            self.assertEqual([item["relative_path"] for item in proposal["excluded_ancillary"]["pdf"]], ["Tiny/manual.pdf"])
            self.assertEqual([item["relative_path"] for item in proposal["excluded_ancillary"]["kontakt"]], ["Tiny/Kontakt/patch.nki"])
            dependency = next(item for item in proposal["unsupported_runtime_dependencies"] if item["relative_path"] == "Tiny/Samples/Bass.flac")
            self.assertEqual(dependency["kind"], "flac")
            self.assertEqual(dependency["referenced_by"], ["Tiny/main.sfz"])
            self.assertIsNone(proposal["canonical_runtime_subset"])

    def test_repair01_reviewer_p1_raw_flac_relation_survives_earlier_parser_blocker(self):
        child = (
            b"<master> label_cc1=invalid-for-restricted-parser\n"
            b"<region> sample=Samples/Bass.flac\n"
        )
        archive = make_zip(
            {
                "Tiny/main.sfz": b'#include "child.sfz"\n',
                "Tiny/child.sfz": child,
                "Tiny/Samples/Bass.flac": b"fLaC-evidence-only-not-decoded",
            }
        )
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            result = fixture.inspect()
            proposal = json.loads((fixture.proposal_root / result["proposal_relative"]).read_text(encoding="utf-8"))
            dependency = next(
                item
                for item in proposal["unsupported_runtime_dependencies"]
                if item["relative_path"] == "Tiny/Samples/Bass.flac"
            )
            self.assertEqual(result["status"], "blocked_sfz_closure")
            self.assertEqual(dependency["referenced_by"], ["Tiny/child.sfz"])
            self.assertEqual(
                dependency["reference_evidence"],
                [
                    {
                        "source_sfz": "Tiny/child.sfz",
                        "source_entry_sha256": hashlib.sha256(child).hexdigest(),
                        "source_line": 2,
                        "target_path": "Tiny/Samples/Bass.flac",
                        "verification": "raw_unverified_non_wav",
                        "requested": "Samples/Bass.flac",
                        "context_root_sfzs": ["Tiny/child.sfz", "Tiny/main.sfz"],
                    }
                ],
            )
            self.assertEqual(
                proposal["sfz_closure"]["non_wav_evidence"],
                {
                    "parser_verified_count": 0,
                    "raw_unverified_count": 1,
                    "total_count": 1,
                    "canonical_sha256": intake_core.sha256_canonical(dependency["reference_evidence"]),
                },
            )
            self.assertTrue(any(item["field"] == "sfz.section" for item in proposal["sfz_closure"]["blockers"]))
            self.assertIsNone(proposal["canonical_runtime_subset"])

    def test_repair01_virtuosity_root_context_static_flac_relation(self):
        leaf = (
            b"<master> label_cc1=invalid-for-restricted-parser\n"
            b"<region> sample=../Samples/kickmic/kick.flac\n"
        )
        archive = make_zip(
            {
                "LICENSE.txt": b"Creative Commons CC0 public domain dedication fixture text.\n",
                "Programs/01-basic-kit.sfz": b'#include "mappings/kickmic_basic.sfz"\n',
                "Programs/mappings/kickmic_basic.sfz": b'#include "mappings/kickmic/kick_map.sfz"\n',
                "Programs/mappings/kickmic/kick_map.sfz": leaf,
                "Samples/kickmic/kick.flac": b"fLaC-real-virtuosity-path-shape",
            },
            include_default=False,
        )
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            result = fixture.inspect()
            proposal = fixture.proposal(result)
            dependency = proposal["unsupported_runtime_dependencies"][0]
            self.assertEqual(result["status"], "blocked_sfz_closure")
            self.assertEqual(dependency["relative_path"], "Samples/kickmic/kick.flac")
            self.assertEqual(
                dependency["reference_evidence"],
                [
                    {
                        "source_sfz": "Programs/mappings/kickmic/kick_map.sfz",
                        "source_entry_sha256": hashlib.sha256(leaf).hexdigest(),
                        "source_line": 2,
                        "target_path": "Samples/kickmic/kick.flac",
                        "verification": "raw_unverified_non_wav",
                        "requested": "../Samples/kickmic/kick.flac",
                        "context_root_sfzs": ["Programs/01-basic-kit.sfz"],
                    }
                ],
            )
            self.assertEqual(dependency["referenced_by"], ["Programs/mappings/kickmic/kick_map.sfz"])
            self.assertEqual(proposal["sfz_closure"]["non_wav_evidence"]["total_count"], 1)
            self.assertEqual(
                proposal["sfz_closure"]["static_include_contexts"],
                [
                    {
                        "context_root_sfz": "Programs/01-basic-kit.sfz",
                        "fixed_base": "Programs",
                        "reachable_sfzs": [
                            "Programs/01-basic-kit.sfz",
                            "Programs/mappings/kickmic/kick_map.sfz",
                            "Programs/mappings/kickmic_basic.sfz",
                        ],
                        "include_edges": [
                            {
                                "source_sfz": "Programs/01-basic-kit.sfz",
                                "source_line": 1,
                                "requested": "mappings/kickmic_basic.sfz",
                                "target_sfz": "Programs/mappings/kickmic_basic.sfz",
                            },
                            {
                                "source_sfz": "Programs/mappings/kickmic_basic.sfz",
                                "source_line": 1,
                                "requested": "mappings/kickmic/kick_map.sfz",
                                "target_sfz": "Programs/mappings/kickmic/kick_map.sfz",
                            },
                        ],
                    }
                ],
            )
            self.assertIsNone(proposal["canonical_runtime_subset"])

    def test_repair01_two_static_roots_same_target_merge_without_relation_multiplication(self):
        leaf = (
            b"<master> label_cc1=invalid\n"
            b"<region> sample=../Samples/Bass.flac\n"
        )
        archive = make_zip(
            {
                "LICENSE.txt": b"Creative Commons CC0 public domain dedication fixture text.\n",
                "Programs/root-a.sfz": b'#include "maps/leaf.sfz"\n',
                "Programs/root-b.sfz": b'#include "maps/leaf.sfz"\n',
                "Programs/maps/leaf.sfz": leaf,
                "Samples/Bass.flac": b"fLaC-one-lexical-fact",
            },
            include_default=False,
        )
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            proposal = fixture.proposal(fixture.inspect())
            dependency = proposal["unsupported_runtime_dependencies"][0]
            self.assertEqual(len(dependency["reference_evidence"]), 1)
            self.assertEqual(
                dependency["reference_evidence"][0]["context_root_sfzs"],
                ["Programs/root-a.sfz", "Programs/root-b.sfz"],
            )
            self.assertEqual(
                [item["context_root_sfz"] for item in proposal["sfz_closure"]["static_include_contexts"]],
                ["Programs/root-a.sfz", "Programs/root-b.sfz"],
            )
            self.assertEqual(proposal["sfz_closure"]["non_wav_evidence"]["total_count"], 1)

    def test_repair01_two_static_roots_different_targets_are_ambiguous_and_never_evidence(self):
        leaf = (
            b"<master> label_cc1=invalid\n"
            b"<region> sample=Samples/Bass.flac\n"
        )
        archive = make_zip(
            {
                "LICENSE.txt": b"Creative Commons CC0 public domain dedication fixture text.\n",
                "A/root.sfz": b'#include "../Shared/leaf.sfz"\n',
                "B/root.sfz": b'#include "../Shared/leaf.sfz"\n',
                "Shared/leaf.sfz": leaf,
                "A/Samples/Bass.flac": b"fLaC-target-a",
                "B/Samples/Bass.flac": b"fLaC-target-b",
            },
            include_default=False,
        )
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            proposal = fixture.proposal(fixture.inspect())
            self.assertEqual(proposal["sfz_closure"]["raw_non_wav_reference_evidence"], [])
            self.assertEqual(proposal["sfz_closure"]["static_include_contexts"], [])
            self.assertIn(
                "sfz.raw_context_ambiguous_target",
                {item["field"] for item in proposal["sfz_closure"]["blockers"]},
            )
            for dependency in proposal["unsupported_runtime_dependencies"]:
                self.assertEqual(dependency["reference_evidence"], [])
                self.assertEqual(dependency["referenced_by"], [])

    def test_repair01_candidate_root_depth_does_not_change_fixed_base_proof(self):
        cases = [
            (
                "shallow",
                "Programs/root.sfz",
                "Programs/maps/leaf.sfz",
                "Samples/Bass.flac",
                "maps/leaf.sfz",
                "../Samples/Bass.flac",
            ),
            (
                "deep",
                "Library/Deep/Programs/root.sfz",
                "Library/Deep/Programs/maps/leaf.sfz",
                "Library/Deep/Samples/Bass.flac",
                "maps/leaf.sfz",
                "../Samples/Bass.flac",
            ),
        ]
        for label, root, leaf_path, target, include_value, sample_value in cases:
            leaf = (
                "<master> label_cc1=invalid\n"
                f"<region> sample={sample_value}\n"
            ).encode("utf-8")
            archive = make_zip(
                {
                    "LICENSE.txt": b"Creative Commons CC0 public domain dedication fixture text.\n",
                    root: f'#include "{include_value}"\n'.encode("utf-8"),
                    leaf_path: leaf,
                    target: b"fLaC-depth-independent",
                },
                include_default=False,
            )
            with self.subTest(label=label), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(Path(temporary), archive)
                proposal = fixture.proposal(fixture.inspect())
                evidence = proposal["unsupported_runtime_dependencies"][0]["reference_evidence"][0]
                self.assertEqual(evidence["target_path"], target)
                self.assertEqual(evidence["context_root_sfzs"], [root])

    def test_repair01_nested_include_never_rebases_to_leaf_parent(self):
        archive = make_zip(
            {
                "LICENSE.txt": b"Creative Commons CC0 public domain dedication fixture text.\n",
                "Root/root.sfz": b'#include "maps/aggregate.sfz"\n',
                "Root/maps/aggregate.sfz": b'#include "leaf/leaf.sfz"\n',
                "Root/maps/leaf/leaf.sfz": (
                    b"<master> label_cc1=invalid\n"
                    b"<region> sample=../../Samples/Bass.flac\n"
                ),
                "Root/Samples/Bass.flac": b"fLaC-leaf-self-only",
            },
            include_default=False,
        )
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            proposal = fixture.proposal(fixture.inspect())
            evidence = proposal["unsupported_runtime_dependencies"][0]["reference_evidence"][0]
            self.assertEqual(evidence["context_root_sfzs"], ["Root/maps/leaf/leaf.sfz"])
            self.assertNotIn("Root/root.sfz", evidence["context_root_sfzs"])
            self.assertIn(
                "sfz.raw_include_missing",
                {item["field"] for item in proposal["sfz_closure"]["blockers"]},
            )

    def test_repair01_parser_verified_flac_deduplicates_same_line_and_retains_distinct_lines(self):
        sfz = (
            b"<region> sample=Samples/Bass.flac sample=Samples/Bass.flac\n"
            b"<region> sample=Samples/Bass.flac\n"
        )
        archive = make_zip(
            {
                "Tiny/main.sfz": sfz,
                "Tiny/Samples/Bass.flac": b"fLaC-parser-verified-not-decoded",
            }
        )
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            result = fixture.inspect()
            proposal = fixture.proposal(result)
            dependency = next(
                item for item in proposal["unsupported_runtime_dependencies"]
                if item["relative_path"] == "Tiny/Samples/Bass.flac"
            )
            self.assertEqual(result["status"], "blocked_runtime_dependency")
            self.assertEqual(proposal["sfz_closure"]["status"], "complete")
            self.assertEqual(proposal["sfz_closure"]["raw_non_wav_reference_evidence"], [])
            self.assertEqual(
                [(item["source_line"], item["verification"]) for item in dependency["reference_evidence"]],
                [(1, "parser_verified_non_wav"), (2, "parser_verified_non_wav")],
            )
            self.assertEqual(dependency["referenced_by"], ["Tiny/main.sfz"])
            self.assertEqual(
                proposal["sfz_closure"]["non_wav_evidence"]["parser_verified_count"],
                2,
            )
            self.assertIsNone(proposal["canonical_runtime_subset"])

    def test_repair01_parser_missing_before_target_still_gets_fixed_base_raw_evidence(self):
        archive = make_zip(
            {
                "LICENSE.txt": b"Creative Commons CC0 public domain dedication fixture text.\n",
                "Programs/root.sfz": b'#include "maps/leaf.sfz"\n',
                "Programs/maps/leaf.sfz": b"<region> sample=Samples/Bass.flac\n",
                "Programs/Samples/Bass.flac": b"fLaC-parser-missing-but-static-context-proven",
            },
            include_default=False,
        )
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            proposal = fixture.proposal(fixture.inspect())
            dependency = proposal["unsupported_runtime_dependencies"][0]
            self.assertEqual(
                dependency["reference_evidence"],
                [
                    {
                        "source_sfz": "Programs/maps/leaf.sfz",
                        "source_entry_sha256": hashlib.sha256(
                            b"<region> sample=Samples/Bass.flac\n"
                        ).hexdigest(),
                        "source_line": 1,
                        "target_path": "Programs/Samples/Bass.flac",
                        "verification": "raw_unverified_non_wav",
                        "requested": "Samples/Bass.flac",
                        "context_root_sfzs": ["Programs/root.sfz"],
                    }
                ],
            )
            self.assertEqual(
                proposal["sfz_closure"]["raw_non_wav_reference_evidence"],
                dependency["reference_evidence"],
            )
            self.assertEqual(proposal["sfz_closure"]["non_wav_evidence"]["raw_unverified_count"], 1)

    def test_repair01_static_include_rejects_dynamic_uri_absolute_backslash_escape_case_nfc_and_missing(self):
        composed = "Caf\u00e9.sfz"
        decomposed = "Cafe\u0301.sfz"
        cases = [
            ("macro", "$LEAF", "maps/leaf.sfz", "sfz.raw_include_dynamic"),
            ("uri", "https://example.test/leaf.sfz", "maps/leaf.sfz", "sfz.raw_include_dynamic"),
            ("absolute", "/Root/maps/leaf.sfz", "maps/leaf.sfz", "sfz.raw_include_dynamic"),
            ("backslash", "maps\\leaf.sfz", "maps/leaf.sfz", "sfz.raw_include_illegal_escape"),
            ("escape", "../../leaf.sfz", "maps/leaf.sfz", "sfz.raw_include_escape"),
            ("case", "maps/LEAF.sfz", "maps/leaf.sfz", "sfz.raw_include_case"),
            ("nfc", f"maps/{decomposed}", f"maps/{composed}", "sfz.raw_include_nfc"),
            ("missing", "maps/missing.sfz", "maps/leaf.sfz", "sfz.raw_include_missing"),
        ]
        for label, requested, actual, expected_field in cases:
            archive = make_zip(
                {
                    "LICENSE.txt": b"Creative Commons CC0 public domain dedication fixture text.\n",
                    "Root/root.sfz": f'#include "{requested}"\n'.encode("utf-8"),
                    f"Root/{actual}": b"<region> lokey=1\n",
                },
                include_default=False,
            )
            with self.subTest(label=label), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(Path(temporary), archive)
                proposal = fixture.proposal(fixture.inspect())
                fields = {item["field"] for item in proposal["sfz_closure"]["blockers"]}
                self.assertIn(expected_field, fields)
                self.assertEqual(proposal["sfz_closure"]["raw_non_wav_reference_evidence"], [])
                self.assertEqual(proposal["sfz_closure"]["static_include_contexts"], [])

    def test_repair01_static_include_cycle_terminates_every_affected_context(self):
        archive = make_zip(
            {
                "LICENSE.txt": b"Creative Commons CC0 public domain dedication fixture text.\n",
                "Root/a.sfz": b'#include "b.sfz"\n',
                "Root/b.sfz": b'#include "a.sfz"\n',
            },
            include_default=False,
        )
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            proposal = fixture.proposal(fixture.inspect())
            cycle_paths = {
                item["relative_path"]
                for item in proposal["sfz_closure"]["blockers"]
                if item["field"] == "sfz.raw_include_cycle"
            }
            self.assertEqual(cycle_paths, {"Root/a.sfz", "Root/b.sfz"})
            self.assertEqual(proposal["sfz_closure"]["static_include_contexts"], [])

    def test_repair01_static_include_graph_bounds_accept_exact_and_reject_max_plus_one(self):
        root_text = b'#include "leaf.sfz"\n'
        leaf_text = b"<region> lokey=1\n"
        archive = make_zip(
            {
                "LICENSE.txt": b"Creative Commons CC0 public domain dedication fixture text.\n",
                "Root/root.sfz": root_text,
                "Root/leaf.sfz": leaf_text,
            },
            include_default=False,
        )
        bounds = [
            ("MAX_STATIC_INCLUDE_ROOTS", 2),
            ("MAX_STATIC_INCLUDE_GRAPH_NODES", 3),
            ("MAX_STATIC_INCLUDE_GRAPH_BYTES", len(root_text) + (2 * len(leaf_text))),
            ("MAX_STATIC_INCLUDE_GRAPH_LINES", 3),
            ("MAX_STATIC_INCLUDE_GRAPH_TOKENS", 1),
            ("MAX_STATIC_INCLUDE_GRAPH_EDGES", 1),
        ]
        for attribute, exact in bounds:
            with self.subTest(bound=attribute, case="exact"), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(Path(temporary), archive)
                with mock.patch.object(wave01b, attribute, exact):
                    fixture.inspect()
            with self.subTest(bound=attribute, case="max-plus-one"), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(Path(temporary), archive)
                with mock.patch.object(wave01b, attribute, exact - 1):
                    with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                        fixture.inspect()
                self.assertEqual(list(fixture.proposal_root.glob("*.v1.json")), [])
                self.assertTrue((fixture.proposal_root / "README.md").is_file())

        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            with mock.patch.object(wave01b, "MAX_STATIC_INCLUDE_DEPTH", 1):
                proposal = fixture.proposal(fixture.inspect())
            self.assertNotIn(
                "sfz.raw_include_depth",
                {item["field"] for item in proposal["sfz_closure"]["blockers"]},
            )
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            with mock.patch.object(wave01b, "MAX_STATIC_INCLUDE_DEPTH", 0):
                proposal = fixture.proposal(fixture.inspect())
            self.assertIn(
                "sfz.raw_include_depth",
                {item["field"] for item in proposal["sfz_closure"]["blockers"]},
            )

    def test_repair01_static_context_roots_per_token_accept_exact_and_reject_max_plus_one(self):
        archive = make_zip(
            {
                "LICENSE.txt": b"Creative Commons CC0 public domain dedication fixture text.\n",
                "Programs/root-a.sfz": b'#include "maps/leaf.sfz"\n',
                "Programs/root-b.sfz": b'#include "maps/leaf.sfz"\n',
                "Programs/maps/leaf.sfz": (
                    b"<master> label_cc1=invalid\n"
                    b"<region> sample=../Samples/Bass.flac\n"
                ),
                "Samples/Bass.flac": b"fLaC-root-context-bound",
            },
            include_default=False,
        )
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            with mock.patch.object(wave01b, "MAX_STATIC_CONTEXT_ROOTS_PER_TOKEN", 3):
                proposal = fixture.proposal(fixture.inspect())
            self.assertEqual(
                proposal["sfz_closure"]["raw_non_wav_reference_evidence"][0]["context_root_sfzs"],
                ["Programs/root-a.sfz", "Programs/root-b.sfz"],
            )
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            with mock.patch.object(wave01b, "MAX_STATIC_CONTEXT_ROOTS_PER_TOKEN", 2):
                with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                    fixture.inspect()
            self.assertEqual(list(fixture.proposal_root.glob("*.v1.json")), [])
            self.assertTrue((fixture.proposal_root / "README.md").is_file())

    def test_repair01_raw_scanner_stays_evidence_only_after_invalid_opcode_or_section(self):
        cases = {
            "opcode": (
                b"<region> label_cc1=invalid-for-restricted-parser\n"
                b"<region> sample=Samples/Bass.flac\n"
            ),
            "section": (
                b"<master> lokey=1\n"
                b"<region> sample=Samples/Bass.flac\n"
            ),
        }
        for label, sfz in cases.items():
            with self.subTest(label=label), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(
                    Path(temporary),
                    make_zip(
                        {
                            "Tiny/main.sfz": sfz,
                            "Tiny/Samples/Bass.flac": b"fLaC-raw-evidence-only",
                        }
                    ),
                )
                result = fixture.inspect()
                proposal = fixture.proposal(result)
                dependency = next(
                    item for item in proposal["unsupported_runtime_dependencies"]
                    if item["relative_path"] == "Tiny/Samples/Bass.flac"
                )
                self.assertEqual(result["status"], "blocked_sfz_closure")
                self.assertEqual(proposal["sfz_closure"]["references"], [])
                self.assertEqual(len(dependency["reference_evidence"]), 1)
                self.assertEqual(
                    dependency["reference_evidence"][0]["verification"],
                    "raw_unverified_non_wav",
                )
                self.assertEqual(
                    proposal["sfz_closure"]["raw_non_wav_reference_evidence"],
                    dependency["reference_evidence"],
                )
                self.assertIsNone(proposal["canonical_runtime_subset"])

    def test_repair01_raw_scanner_excludes_dynamic_unsafe_ambiguous_and_missing_targets(self):
        composed = "Caf\u00e9.flac"
        decomposed = "Cafe\u0301.flac"
        cases = [
            ("macro", "$sample", "sfz.raw_sample_dynamic"),
            ("uri", "https://example.test/Bass.flac", "sfz.raw_sample_dynamic"),
            ("absolute", "/Tiny/Samples/Bass.flac", "sfz.raw_sample_dynamic"),
            ("drive", "C:/Samples/Bass.flac", "sfz.raw_sample_dynamic"),
            ("unc", "//server/share/Bass.flac", "sfz.raw_sample_dynamic"),
            ("backslash", "Samples\\Bass.flac", "sfz.raw_sample_dynamic"),
            ("escape", "../../Bass.flac", "sfz.raw_sample_escape"),
            ("case", "samples/Bass.flac", "sfz.raw_non_wav_case"),
            ("nfc", f"Samples/{decomposed}", "sfz.raw_non_wav_nfc"),
            ("missing", "Samples/Missing.flac", "sfz.raw_non_wav_missing"),
        ]
        for label, target, expected_field in cases:
            sfz = (
                "<master> label_cc1=invalid-for-restricted-parser\n"
                f"<region> sample={target}\n"
            ).encode("utf-8")
            with self.subTest(label=label), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(
                    Path(temporary),
                    make_zip(
                        {
                            "Tiny/main.sfz": sfz,
                            "Tiny/Samples/Bass.flac": b"fLaC-exact-target",
                            f"Tiny/Samples/{composed}": b"fLaC-nfc-target",
                        }
                    ),
                )
                result = fixture.inspect()
                proposal = fixture.proposal(result)
                fields = {item["field"] for item in proposal["sfz_closure"]["blockers"]}
                self.assertIn(expected_field, fields)
                self.assertEqual(proposal["sfz_closure"]["raw_non_wav_reference_evidence"], [])
                for dependency in proposal["unsupported_runtime_dependencies"]:
                    self.assertEqual(dependency["reference_evidence"], [])
                    self.assertEqual(dependency["referenced_by"], [])
                self.assertEqual(result["status"], "blocked_sfz_closure")

    def test_repair01_parser_expanded_static_macro_is_not_duplicated_by_raw_layer(self):
        archive = make_zip(
            {
                "Tiny/main.sfz": (
                    b"#define $BASS Samples/Bass.flac\n"
                    b"<region> sample=$BASS\n"
                ),
                "Tiny/Samples/Bass.flac": b"fLaC-static-macro",
            }
        )
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            result = fixture.inspect()
            proposal = fixture.proposal(result)
            dependency = next(
                item for item in proposal["unsupported_runtime_dependencies"]
                if item["relative_path"] == "Tiny/Samples/Bass.flac"
            )
            self.assertEqual(result["status"], "blocked_runtime_dependency")
            self.assertEqual(proposal["sfz_closure"]["raw_non_wav_reference_evidence"], [])
            self.assertEqual(len(dependency["reference_evidence"]), 1)
            self.assertEqual(
                dependency["reference_evidence"][0]["verification"],
                "parser_verified_non_wav",
            )
            self.assertNotIn(
                "sfz.raw_sample_dynamic",
                {item["field"] for item in proposal["sfz_closure"]["blockers"]},
            )

    def test_repair01_orphan_flac_has_empty_evidence_and_referenced_by(self):
        archive = make_zip({"Tiny/Samples/Orphan.flac": b"fLaC-orphan"})
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            proposal = fixture.proposal(fixture.inspect())
            dependency = next(
                item for item in proposal["unsupported_runtime_dependencies"]
                if item["relative_path"] == "Tiny/Samples/Orphan.flac"
            )
            self.assertEqual(dependency["reference_evidence"], [])
            self.assertEqual(dependency["referenced_by"], [])
            self.assertEqual(
                proposal["sfz_closure"]["non_wav_evidence"],
                {
                    "parser_verified_count": 0,
                    "raw_unverified_count": 0,
                    "total_count": 0,
                    "canonical_sha256": intake_core.sha256_canonical([]),
                },
            )

    def test_repair01_non_wav_evidence_semantic_mutations_fail_after_reidentity(self):
        sfz = (
            b"<master> label_cc1=invalid-for-restricted-parser\n"
            b"<region> sample=Samples/Bass.flac\n"
        )
        archive = make_zip(
            {
                "Tiny/main.sfz": sfz,
                "Tiny/Samples/Bass.flac": b"fLaC-semantic-mutations",
            }
        )
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            proposal = fixture.proposal(fixture.inspect())

            def dependency(value: dict[str, Any]) -> dict[str, Any]:
                return next(
                    item for item in value["unsupported_runtime_dependencies"]
                    if item["relative_path"] == "Tiny/Samples/Bass.flac"
                )

            mutations = []

            def deleted(value: dict[str, Any]) -> None:
                dependency(value)["reference_evidence"] = []
                dependency(value)["referenced_by"] = []

            mutations.append(("deleted", deleted))

            def forged(value: dict[str, Any]) -> None:
                item = copy.deepcopy(dependency(value)["reference_evidence"][0])
                item["source_line"] += 1
                dependency(value)["reference_evidence"].append(item)

            mutations.append(("forged", forged))
            mutations.extend(
                [
                    ("wrong-line", lambda value: dependency(value)["reference_evidence"][0].__setitem__("source_line", 99)),
                    ("wrong-source-hash", lambda value: dependency(value)["reference_evidence"][0].__setitem__("source_entry_sha256", "f" * 64)),
                    ("wrong-verification", lambda value: dependency(value)["reference_evidence"][0].__setitem__("verification", "parser_verified_non_wav")),
                    ("wrong-referenced-by", lambda value: dependency(value).__setitem__("referenced_by", [])),
                    ("raw-view-deleted", lambda value: value["sfz_closure"].__setitem__("raw_non_wav_reference_evidence", [])),
                ]
            )
            for label, mutate in mutations:
                candidate = copy.deepcopy(proposal)
                mutate(candidate)
                reidentify(candidate)
                with self.subTest(label=label), self.assertRaises(wave01b.MaterialArchiveSubsetError):
                    wave01b._validate_subset_proposal(candidate)

    def test_repair01_static_context_semantic_mutations_fail_and_reinspection_recomputes_graph(self):
        leaf_text = (
            b"<master> label_cc1=invalid-for-restricted-parser\n"
            b"<region> sample=../Samples/Bass.flac\n"
        )
        archive = make_zip(
            {
                "LICENSE.txt": b"Creative Commons CC0 public domain dedication fixture text.\n",
                "Programs/root.sfz": b'#include "maps/leaf.sfz"\n',
                "Programs/maps/leaf.sfz": leaf_text,
                "Samples/Bass.flac": b"fLaC-static-context-semantic-closure",
            },
            include_default=False,
        )
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            result = fixture.inspect()
            proposal_path = fixture.proposal_root / result["proposal_relative"]
            proposal = fixture.proposal(result)

            def dependency_evidence(value: dict[str, Any]) -> dict[str, Any]:
                return value["unsupported_runtime_dependencies"][0]["reference_evidence"][0]

            def raw_evidence(value: dict[str, Any]) -> dict[str, Any]:
                return value["sfz_closure"]["raw_non_wav_reference_evidence"][0]

            mutations: list[tuple[str, Any]] = [
                (
                    "wrong-fixed-base",
                    lambda value: value["sfz_closure"]["static_include_contexts"][0].__setitem__(
                        "fixed_base", "Programs/maps"
                    ),
                ),
                (
                    "leaf-removed",
                    lambda value: value["sfz_closure"]["static_include_contexts"][0].__setitem__(
                        "reachable_sfzs", ["Programs/root.sfz"]
                    ),
                ),
                (
                    "edge-deleted",
                    lambda value: value["sfz_closure"]["static_include_contexts"][0].__setitem__(
                        "include_edges", []
                    ),
                ),
                (
                    "edge-target-forged",
                    lambda value: value["sfz_closure"]["static_include_contexts"][0]["include_edges"][0].__setitem__(
                        "target_sfz", "Programs/root.sfz"
                    ),
                ),
                (
                    "edge-literal-forged",
                    lambda value: value["sfz_closure"]["static_include_contexts"][0]["include_edges"][0].__setitem__(
                        "requested", "maps/other.sfz"
                    ),
                ),
            ]

            def forge_context_root(value: dict[str, Any]) -> None:
                dependency_evidence(value)["context_root_sfzs"] = ["Programs/maps/leaf.sfz"]
                raw_evidence(value)["context_root_sfzs"] = ["Programs/maps/leaf.sfz"]

            mutations.append(("evidence-context-root-forged", forge_context_root))

            def duplicate_context_root(value: dict[str, Any]) -> None:
                roots = ["Programs/root.sfz", "Programs/root.sfz"]
                dependency_evidence(value)["context_root_sfzs"] = roots
                raw_evidence(value)["context_root_sfzs"] = list(roots)

            mutations.append(("evidence-context-root-duplicated", duplicate_context_root))
            mutations.append(
                (
                    "context-proof-deleted",
                    lambda value: value["sfz_closure"].__setitem__("static_include_contexts", []),
                )
            )
            for label, mutate in mutations:
                candidate = copy.deepcopy(proposal)
                mutate(candidate)
                reidentify(candidate)
                with self.subTest(label=label), self.assertRaises(wave01b.MaterialArchiveSubsetError):
                    wave01b._validate_subset_proposal(candidate)

            forged_on_disk = copy.deepcopy(proposal)
            forged_on_disk["sfz_closure"]["static_include_contexts"][0]["include_edges"][0]["source_line"] = 99
            reidentify(forged_on_disk)
            proposal_path.write_bytes(intake_core.canonical_json_bytes(forged_on_disk))
            with self.assertRaises(wave01b.MaterialArchiveSubsetError) as caught:
                fixture.inspect()
            self.assertEqual(caught.exception.code, wave01b.SUBSET_CODES["PROPOSAL_CONFLICT"])

    def test_repair01_raw_scanner_and_proposal_budgets_accept_exact_and_reject_max_plus_one(self):
        sfz = (
            b"<master> label_cc1=invalid\n"
            b"<region> sample=Samples/Bass.flac\n"
            b"<region> sample=Samples/Bass.flac\n"
        )
        archive = make_zip(
            {
                "Tiny/main.sfz": sfz,
                "Tiny/Samples/Bass.flac": b"fLaC-bounded-evidence",
            }
        )
        bounds = [
            ("MAX_RAW_SFZ_TOTAL_TEXT_BYTES", len(sfz)),
            ("MAX_RAW_SFZ_TOTAL_LINES", 3),
            ("MAX_RAW_SFZ_LINE_CHARS", max(len(line) for line in wave01b._sfz_physical_lines(sfz.decode("utf-8")))),
            ("MAX_RAW_SFZ_LINE_BYTES", max(len(line.encode("utf-8")) for line in wave01b._sfz_physical_lines(sfz.decode("utf-8")))),
            ("MAX_RAW_SFZ_OPCODE_TOKENS", 3),
            ("MAX_NON_WAV_REFERENCE_EVIDENCE_PER_DEPENDENCY", 2),
            ("MAX_NON_WAV_REFERENCE_EVIDENCE", 2),
        ]
        for attribute, exact in bounds:
            with self.subTest(bound=attribute, case="exact"), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(Path(temporary), archive)
                with mock.patch.object(wave01b, attribute, exact):
                    proposal = fixture.proposal(fixture.inspect())
                self.assertEqual(proposal["sfz_closure"]["non_wav_evidence"]["total_count"], 2)
            with self.subTest(bound=attribute, case="max-plus-one"), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(Path(temporary), archive)
                with mock.patch.object(wave01b, attribute, exact - 1):
                    with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                        fixture.inspect()
                self.assertEqual(list(fixture.proposal_root.glob("*.v1.json")), [])
                self.assertTrue((fixture.proposal_root / "README.md").is_file())

        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            proposal = fixture.proposal(fixture.inspect())
            canonical_size = len(intake_core.canonical_json_bytes(proposal))
            exact_root = Path(temporary) / "proposal-size-exact"
            overflow_root = Path(temporary) / "proposal-size-max-plus-one"
            controlled_readme = Path(
                "workers/instrument-render/intake/wave-01b-subset-proposals/README.md"
            ).read_bytes()
            for root in (exact_root, overflow_root):
                root.mkdir()
                (root / "README.md").write_bytes(controlled_readme)
            with mock.patch.object(wave01b, "MAX_PROPOSAL_BYTES", canonical_size):
                written, idempotent = wave01b._write_subset_proposal(exact_root, proposal)
            self.assertFalse(idempotent)
            self.assertEqual(written.stat().st_size, canonical_size)
            with mock.patch.object(wave01b, "MAX_PROPOSAL_BYTES", canonical_size - 1):
                with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                    wave01b._write_subset_proposal(overflow_root, proposal)

    def test_repair01_reviewer_p2_pre_record_rejection_preserves_raw_central_facts(self):
        archive = make_zip(
            {
                "Tiny/Dupe.txt": b"first-safe-central-member",
                "Tiny/dupe.txt": b"second-colliding-central-member",
            }
        )
        with zipfile.ZipFile(io.BytesIO(archive), "r") as fixture_zip:
            infos = fixture_zip.infolist()
            expected_compressed = sum(item.compress_size for item in infos)
            expected_unpacked = sum(item.file_size for item in infos)
            expected_depth = max(len(item.filename.rstrip("/").split("/")) for item in infos)
            rejected_index = next(index for index, item in enumerate(infos) if item.filename == "Tiny/dupe.txt")
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            result = fixture.inspect()
            proposal = json.loads((fixture.proposal_root / result["proposal_relative"]).read_text(encoding="utf-8"))
            central = proposal["central_directory"]
            self.assertEqual(result["status"], "blocked_archive")
            self.assertEqual(central["entry_count"], len(infos))
            self.assertEqual(central["directory_entry_count"], 0)
            self.assertEqual(central["non_directory_entry_count"], len(infos))
            self.assertEqual(central["accepted_directory_entry_count"], 0)
            self.assertEqual(central["accepted_non_directory_entry_count"], len(proposal["entry_classifications"]))
            self.assertEqual(central["rejected_entry_count"], 1)
            self.assertEqual(central["compressed_bytes"], expected_compressed)
            self.assertEqual(central["unpacked_bytes"], expected_unpacked)
            self.assertEqual(central["max_depth"], expected_depth)
            self.assertEqual(
                central["rejected_entries"],
                [
                    {
                        "central_index": rejected_index,
                        "entry_kind": "non_directory",
                        "relative_path": "Tiny/dupe.txt",
                        "compressed_bytes": infos[rejected_index].compress_size,
                        "unpacked_bytes": infos[rejected_index].file_size,
                        "depth": 2,
                        "blockers": [
                            {
                                "code": "MATERIAL_WAVE01B_ARCHIVE_UNSAFE",
                                "field": "archive.path_collision",
                                "relative_path": "Tiny/dupe.txt",
                            }
                        ],
                    }
                ],
            )
            self.assertEqual(
                central["entry_count"],
                central["accepted_directory_entry_count"]
                + central["accepted_non_directory_entry_count"]
                + central["rejected_entry_count"],
            )
            self.assertIsNone(proposal["canonical_runtime_subset"])

    def test_repair01_central_collision_matrix_preserves_raw_accepted_rejected_partition(self):
        collision_cases = [
            (
                "exact-regular",
                make_zip_members(default_members() + [("Tiny/Dupe.txt", b"one"), ("Tiny/Dupe.txt", b"two-longer")]),
                "non_directory",
            ),
            (
                "case-regular",
                make_zip_members(default_members() + [("Tiny/Dupe.txt", b"one"), ("Tiny/dupe.txt", b"two-longer")]),
                "non_directory",
            ),
            (
                "nfc-regular",
                make_zip_members(default_members() + [("Tiny/Caf\u00e9.txt", b"one"), ("Tiny/Cafe\u0301.txt", b"two-longer")]),
                "non_directory",
            ),
            (
                "file-directory",
                make_zip_members(default_members() + [("Tiny/Collision", b"file"), (unix_directory("Tiny/Collision/"), b"")]),
                "directory",
            ),
            (
                "duplicate-directory",
                make_zip_members(default_members() + [(unix_directory("Tiny/Dupe/"), b""), (unix_directory("Tiny/Dupe/"), b"")]),
                "directory",
            ),
            (
                "case-directory",
                make_zip_members(default_members() + [(unix_directory("Tiny/Dupe/"), b""), (unix_directory("Tiny/dupe/"), b"")]),
                "directory",
            ),
        ]
        for label, archive, rejected_kind in collision_cases:
            with zipfile.ZipFile(io.BytesIO(archive), "r") as raw_zip:
                infos = raw_zip.infolist()
                expected_compressed = sum(item.compress_size for item in infos)
                expected_unpacked = sum(item.file_size for item in infos)
                expected_depth = max(len(item.filename.rstrip("/").split("/")) for item in infos)
            with self.subTest(label=label), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(Path(temporary), archive)
                result = fixture.inspect()
                proposal = fixture.proposal(result)
                central = proposal["central_directory"]
                rejected = central["rejected_entries"]
                self.assertEqual(result["status"], "blocked_archive")
                self.assertEqual(central["entry_count"], len(infos))
                self.assertEqual(
                    central["entry_count"],
                    central["directory_entry_count"] + central["non_directory_entry_count"],
                )
                self.assertEqual(central["accepted_directory_entry_count"], len(proposal["validated_directory_metadata"]))
                self.assertEqual(central["accepted_non_directory_entry_count"], len(proposal["entry_classifications"]))
                self.assertEqual(central["rejected_entry_count"], 1)
                self.assertEqual(len(rejected), 1)
                self.assertEqual(rejected[0]["entry_kind"], rejected_kind)
                self.assertEqual(rejected[0]["blockers"][0]["field"], "archive.path_collision")
                self.assertEqual(central["compressed_bytes"], expected_compressed)
                self.assertEqual(central["unpacked_bytes"], expected_unpacked)
                self.assertEqual(central["max_depth"], expected_depth)
                accepted_indices = {
                    item["central_index"] for item in proposal["entry_classifications"]
                } | {
                    item["central_index"] for item in proposal["validated_directory_metadata"]
                }
                rejected_indices = {item["central_index"] for item in rejected}
                self.assertEqual(accepted_indices | rejected_indices, set(range(len(infos))))
                self.assertFalse(accepted_indices & rejected_indices)

    def test_repair01_invalid_directory_metadata_matrix_is_rejected_without_losing_raw_facts(self):
        valid_directory_archive = make_zip_members(default_members() + [(unix_directory("Tiny/Broken/"), b"")])
        nonzero_body_archive = make_zip_members(default_members() + [(unix_directory("Tiny/Broken/"), b"body")])
        cases = [
            ("nonzero-body", nonzero_body_archive, "archive.directory_metadata"),
            ("compressed", patch_last_central_member(valid_directory_archive, compressed_bytes=1), "archive.directory_metadata"),
            ("unpacked", patch_last_central_member(valid_directory_archive, unpacked_bytes=1), "archive.directory_metadata"),
            ("crc", patch_last_central_member(valid_directory_archive, crc=1), "archive.directory_metadata"),
            ("symlink", make_zip_members(default_members() + [(symlink_directory("Tiny/Broken/"), b"")]), "archive.link_entry"),
            ("reparse", make_zip_members(default_members() + [(reparse_directory("Tiny/Broken/"), b"")]), "archive.reparse_entry"),
            ("special", make_zip_members(default_members() + [(special_directory("Tiny/Broken/"), b"")]), "archive.special_entry"),
            ("flag", patch_last_central_member(valid_directory_archive, flag_bits=1), "archive.directory_metadata"),
        ]
        for label, archive, expected_field in cases:
            with zipfile.ZipFile(io.BytesIO(archive), "r") as raw_zip:
                infos = raw_zip.infolist()
                raw_directory = sum(item.is_dir() for item in infos)
                expected_compressed = sum(item.compress_size for item in infos)
                expected_unpacked = sum(item.file_size for item in infos)
                expected_depth = max(len(item.filename.rstrip("/").split("/")) for item in infos)
            with self.subTest(label=label), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(Path(temporary), archive)
                result = fixture.inspect()
                proposal = fixture.proposal(result)
                central = proposal["central_directory"]
                self.assertEqual(result["status"], "blocked_archive")
                self.assertEqual(central["directory_entry_count"], raw_directory)
                self.assertEqual(central["accepted_directory_entry_count"], 0)
                self.assertEqual(central["accepted_non_directory_entry_count"], len(proposal["entry_classifications"]))
                self.assertEqual(central["rejected_entry_count"], 1)
                self.assertEqual(central["rejected_entries"][0]["entry_kind"], "directory")
                self.assertEqual(central["rejected_entries"][0]["blockers"][0]["field"], expected_field)
                self.assertEqual(central["compressed_bytes"], expected_compressed)
                self.assertEqual(central["unpacked_bytes"], expected_unpacked)
                self.assertEqual(central["max_depth"], expected_depth)
                self.assertIn(
                    central["rejected_entries"][0]["blockers"][0],
                    proposal["forbidden_blockers"],
                )

    def test_repair01_regular_symlink_is_accepted_non_directory_forbidden_control(self):
        archive = make_zip_members(default_members() + [(symlink_regular("Tiny/link.bin"), b"target")])
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            result = fixture.inspect()
            proposal = fixture.proposal(result)
            central = proposal["central_directory"]
            link = next(item for item in proposal["entry_classifications"] if item["relative_path"] == "Tiny/link.bin")
            self.assertEqual(result["status"], "blocked_archive")
            self.assertEqual(link["category"], "forbidden")
            self.assertEqual(central["rejected_entry_count"], 0)
            self.assertEqual(central["accepted_non_directory_entry_count"], central["non_directory_entry_count"])
            self.assertIn(
                "archive.link_entry",
                {item["field"] for item in proposal["forbidden_blockers"]},
            )

    def test_repair01_central_semantic_mutations_fail_after_reidentity(self):
        archive = make_zip_members(default_members() + [("Tiny/Dupe.txt", b"one"), ("Tiny/dupe.txt", b"two")])
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            proposal = fixture.proposal(fixture.inspect())

            def deleted(value: dict[str, Any]) -> None:
                value["central_directory"]["rejected_entries"] = []
                value["central_directory"]["rejected_entry_count"] = 0

            def forged(value: dict[str, Any]) -> None:
                item = copy.deepcopy(value["central_directory"]["rejected_entries"][0])
                item["central_index"] = 0
                value["central_directory"]["rejected_entries"].append(item)
                value["central_directory"]["rejected_entries"].sort(key=lambda entry: entry["central_index"])
                value["central_directory"]["rejected_entry_count"] += 1

            mutations = [
                ("delete", deleted),
                ("forge", forged),
                ("duplicate-index", lambda value: value["central_directory"]["rejected_entries"].append(copy.deepcopy(value["central_directory"]["rejected_entries"][0]))),
                ("raw-count-plus-one", lambda value: value["central_directory"].__setitem__("entry_count", value["central_directory"]["entry_count"] + 1)),
                ("accepted-count-minus-one", lambda value: value["central_directory"].__setitem__("accepted_non_directory_entry_count", value["central_directory"]["accepted_non_directory_entry_count"] - 1)),
                ("compressed-bytes", lambda value: value["central_directory"].__setitem__("compressed_bytes", value["central_directory"]["compressed_bytes"] + 1)),
                ("unpacked-bytes", lambda value: value["central_directory"].__setitem__("unpacked_bytes", value["central_directory"]["unpacked_bytes"] + 1)),
                ("max-depth", lambda value: value["central_directory"].__setitem__("max_depth", value["central_directory"]["max_depth"] + 1)),
            ]
            for label, mutate in mutations:
                candidate = copy.deepcopy(proposal)
                mutate(candidate)
                reidentify(candidate)
                with self.subTest(label=label), self.assertRaises(wave01b.MaterialArchiveSubsetError):
                    wave01b._validate_subset_proposal(candidate)

    def test_closed_gui_and_swirly_resources_picture_sidecars_are_raw_ancillary_only(self):
        archive = make_zip(
            {
                "Tiny/GUI/knob.png": b"not-decoded-gui-png",
                "Resources/pictures/panel.png": b"not-decoded-resource-png",
                "Resources/pictures/panel.txt": b"alpha=1\r\nanimation=0\n",
                "Resources/pictures/unpaired.txt": b"resize=stretch\n",
            }
        )
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            result = fixture.inspect()
            self.assertEqual(result["status"], "requires_independent_review")
            proposal = json.loads((fixture.proposal_root / result["proposal_relative"]).read_text(encoding="utf-8"))
            self.assertEqual(
                [item["relative_path"] for item in proposal["excluded_ancillary"]["png"]],
                ["Resources/pictures/panel.png", "Tiny/GUI/knob.png"],
            )
            self.assertEqual(
                [item["relative_path"] for item in proposal["excluded_ancillary"]["gui_sidecar_txt"]],
                ["Resources/pictures/panel.txt", "Resources/pictures/unpaired.txt"],
            )
            self.assertEqual(proposal["excluded_ancillary"]["unpaired_gui_sidecar_count"], 1)
            self.assertFalse(any(item["relative_path"].startswith("Resources/pictures/") for item in proposal["runtime_candidates"]))
            self.assertEqual(
                sum(1 for item in proposal["entry_classifications"] if item["category"] == "excluded_ancillary"),
                sum(len(proposal["excluded_ancillary"][family]) for family in ("xml", "png", "pdf", "kontakt", "gui_sidecar_txt")),
            )
            unordered = copy.deepcopy(proposal)
            unordered["excluded_ancillary"]["gui_sidecar_txt"].reverse()
            with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                wave01b._validate_subset_proposal(unordered)
            duplicate = copy.deepcopy(proposal)
            duplicate["excluded_ancillary"]["gui_sidecar_txt"].append(copy.deepcopy(duplicate["excluded_ancillary"]["gui_sidecar_txt"][0]))
            with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                wave01b._validate_subset_proposal(duplicate)
            too_many = copy.deepcopy(proposal)
            too_many["excluded_ancillary"]["unpaired_gui_sidecar_count"] = 100001
            with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                wave01b._validate_subset_proposal(too_many)
        paired_archive = make_zip(
            {
                "Resources/pictures/panel.png": b"not-decoded-resource-png",
                "Resources/pictures/panel.txt": b"alpha=1\n",
            }
        )
        with tempfile.TemporaryDirectory() as temporary:
            paired_fixture = Wave01BFixture(Path(temporary), paired_archive)
            paired_result = paired_fixture.inspect()
            paired_proposal = json.loads((paired_fixture.proposal_root / paired_result["proposal_relative"]).read_text(encoding="utf-8"))
            self.assertEqual(paired_proposal["excluded_ancillary"]["unpaired_gui_sidecar_count"], 0)

    def test_swirly_picture_sidecar_closed_rejections_and_changelog_remains_legal(self):
        invalid_cases = [
            ("other-png", {"Other/x.png": b"not-gui"}, "blocked_archive"),
            ("url", {"Resources/pictures/x.txt": b"url=https://example.test/asset\n"}, "blocked_archive"),
            ("absolute", {"Resources/pictures/x.txt": b"path=C:\\unsafe\\asset\n"}, "blocked_archive"),
            ("script", {"Resources/pictures/x.txt": b"#! /bin/sh\n"}, "blocked_archive"),
            ("lfs", {"Resources/pictures/x.txt": intake_core.LFS_POINTER_PREFIX + b"\n"}, "blocked_archive"),
            ("nonutf8", {"Resources/pictures/x.txt": b"\xff"}, "blocked_archive"),
            ("nul", {"Resources/pictures/x.txt": b"x\x00"}, "blocked_archive"),
            ("oversize", {"Resources/pictures/x.txt": b"x" * 4097}, "blocked_archive"),
            ("legal-token", {"Resources/pictures/license.txt": b"alpha=1\n"}, "blocked_license"),
            ("nested", {"Resources/pictures/nested/x.txt": b"alpha=1\n"}, "blocked_license"),
        ]
        for label, entries, expected_status in invalid_cases:
            with self.subTest(label=label), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(Path(temporary), make_zip(entries))
                result = fixture.inspect()
                self.assertEqual(result["status"], expected_status)
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), make_zip({"changelog.txt": b"License changed in this release.\n"}))
            result = fixture.inspect()
            self.assertEqual(result["status"], "blocked_license")
            proposal = json.loads((fixture.proposal_root / result["proposal_relative"]).read_text(encoding="utf-8"))
            changelog = next(item for item in proposal["entry_classifications"] if item["relative_path"] == "changelog.txt")
            self.assertEqual(changelog["category"], "legal_metadata")
            self.assertIn("unreviewed_legal_metadata", proposal["license_evidence"]["blockers"])

    def test_sfz_cannot_reference_swirly_picture_sidecar_or_include_it_in_subset(self):
        archive = make_zip(
            {
                "LICENSE.txt": b"Creative Commons CC0 public domain dedication fixture text.\n",
                "main.sfz": b"<region> sample=Resources/pictures/panel.txt\n",
                "Resources/pictures/panel.txt": b"alpha=1\n",
            },
            include_default=False,
        )
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            result = fixture.inspect()
            self.assertEqual(result["status"], "blocked_sfz_closure")
            proposal = json.loads((fixture.proposal_root / result["proposal_relative"]).read_text(encoding="utf-8"))
            self.assertEqual(proposal["sfz_closure"]["references"][0]["state"], "excluded_ancillary")
            self.assertEqual(proposal["sfz_closure"]["references"][0]["target_runtime_format"], None)
            self.assertIsNone(proposal["canonical_runtime_subset"])

    def test_sfz_references_to_ancillary_dynamic_and_unknown_archive_entries_fail_closed(self):
        cases = [
            ("ancillary-reference", make_zip({"Tiny/main.sfz": b"<region> sample=GUI/interface.xml\n", "Tiny/GUI/interface.xml": b"<gui />"}), "blocked_sfz_closure"),
            ("dynamic", make_zip({"Tiny/main.sfz": b"<region> seq_length=$unresolved sample=Samples/Kick.wav\n"}), "blocked_sfz_closure"),
            ("unknown-entry", make_zip({"Tiny/unknown.weird": b"blocked"}), "blocked_archive"),
        ]
        for label, archive, expected in cases:
            with self.subTest(label=label), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(Path(temporary), archive)
                result = fixture.inspect()
                self.assertEqual(result["status"], expected)

    def test_strict_wav_and_license_contracts_include_orphans_and_fail_closed(self):
        bad_wav = b"RIFF" + struct.pack("<I", 100) + b"WAVEbroken"
        cases = [
            ("bad-wav-orphan", make_zip({"Tiny/Samples/Orphan.wav": bad_wav}), "blocked_archive"),
            ("no-license", make_zip({"Tiny/LICENSE.txt": b""}), "blocked_license"),
            ("nonutf-license", make_zip({"Tiny/LICENSE.txt": b"\xff\xfe"}), "blocked_license"),
            ("readme-restriction", make_zip({"Tiny/README.txt": b"Commercial redistribution is prohibited."}), "blocked_license"),
        ]
        for label, archive, expected in cases:
            with self.subTest(label=label), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(Path(temporary), archive)
                result = fixture.inspect()
                self.assertEqual(result["status"], expected)

    def test_wrong_physical_archive_identity_is_rejected_before_zip_open_and_partial_is_never_opened(self):
        archive = make_zip()
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            manifest = copy.deepcopy(fixture.manifest)
            manifest["sources"][0]["archive_bytes"] += 1
            historical = json.loads(fixture.old_proposal_path.read_text(encoding="utf-8"))
            historical["archive"]["bytes"] += 1
            fixture.old_proposal_path.write_text(
                json.dumps(historical, ensure_ascii=False, sort_keys=True, separators=(",", ":")),
                encoding="utf-8",
            )
            manifest["sources"][0]["wave01a_proposal_sha256"] = hashlib.sha256(
                fixture.old_proposal_path.read_bytes()
            ).hexdigest()
            with self.assertRaises(wave01b.MaterialArchiveSubsetError) as caught:
                fixture.inspect(manifest=manifest)
            self.assertEqual(caught.exception.code, wave01b.SUBSET_CODES["ARCHIVE_MISMATCH"])
            self.assertEqual(list(fixture.proposal_root.glob("*.v1.json")), [])
            self.assertTrue((fixture.proposal_root / "README.md").is_file())
            self.assertEqual(fixture.partial_path.read_bytes(), b"never-open-this-partial")

    def test_repair02_p1_raw_lexer_ignores_comments_scripts_macros_and_non_opcode_boundaries(self):
        sfz = (
            b"<master> label_cc1=invalid-for-restricted-parser\n"
            b"/* sample=Samples/Fake.flac */\n"
            b"/* block comment starts\n"
            b"sample=Samples/Fake.flac\n"
            b"*/\n"
            b"<script>\n"
            b"sample=Samples/Fake.flac\n"
            b"</script>\n"
            b"#define $X sample=Samples/Fake.flac\n"
            b"$sample=Samples/Fake.flac\n"
            b"presample=Samples/Fake.flac sample_suffix=Samples/Fake.flac\n"
            b"label=\"ordinary sample=Samples/Fake.flac\"\n"
            b"// sample=Samples/Fake.flac\n"
            b"<region> sample=Samples/Real.flac\n"
        )
        archive = make_zip(
            {
                "Tiny/main.sfz": sfz,
                "Tiny/Samples/Fake.flac": b"fLaC-fake-lexical-token",
                "Tiny/Samples/Real.flac": b"fLaC-real-lexical-token",
            }
        )
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            proposal = fixture.proposal(fixture.inspect())
            raw = proposal["sfz_closure"]["raw_non_wav_reference_evidence"]
            self.assertEqual(
                [(item["source_line"], item["requested"], item["target_path"]) for item in raw],
                [(14, "Samples/Real.flac", "Tiny/Samples/Real.flac")],
            )
            fake = next(
                item for item in proposal["unsupported_runtime_dependencies"]
                if item["relative_path"] == "Tiny/Samples/Fake.flac"
            )
            self.assertEqual(fake["reference_evidence"], [])
            self.assertEqual(fake["referenced_by"], [])

    def test_repair02_raw_lexer_shares_include_context_and_sample_token_stream(self):
        root = (
            b"<master> label_cc1=invalid-for-restricted-parser\n"
            b"/* #include \"missing-comment.sfz\" */\n"
            b"<script>\n"
            b"#include \"missing-script.sfz\"\n"
            b"sample=Samples/Fake.flac\n"
            b"</script>\n"
            b"#define $FAKE sample=Samples/Fake.flac\n"
            b"#include \"leaf.sfz\"\n"
        )
        leaf = (
            b"<master> label_cc1=invalid-for-restricted-parser\n"
            b"/**/sample=Samples/First.flac /* sample=Samples/Fake.flac */ sample=Samples/Second.flac\n"
            b"<script> sample=Samples/Fake.flac </script>sample=Samples/Third.flac\n"
            b"label=\"escaped \\\" sample=Samples/Fake.flac\" sample=Samples/Fourth.flac\n"
            b"$sample=Samples/Fake.flac foo.sample=Samples/Fake.flac sample_suffix=Samples/Fake.flac nonsense>sample=Samples/Fake.flac <region>sample=Samples/Fifth.flac\n"
        )
        entries = {
            "Tiny/root.sfz": root,
            "Tiny/leaf.sfz": leaf,
            "Tiny/Samples/Fake.flac": b"fLaC-fake",
            **{
                f"Tiny/Samples/{name}.flac": f"fLaC-{name}".encode("ascii")
                for name in ("First", "Second", "Third", "Fourth", "Fifth")
            },
        }
        archive = make_zip(entries)
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            proposal = fixture.proposal(fixture.inspect())
            raw = proposal["sfz_closure"]["raw_non_wav_reference_evidence"]
            self.assertEqual(
                [(item["source_sfz"], item["source_line"], item["requested"]) for item in raw],
                [
                    ("Tiny/leaf.sfz", 5, "Samples/Fifth.flac"),
                    ("Tiny/leaf.sfz", 2, "Samples/First.flac"),
                    ("Tiny/leaf.sfz", 4, "Samples/Fourth.flac"),
                    ("Tiny/leaf.sfz", 2, "Samples/Second.flac"),
                    ("Tiny/leaf.sfz", 3, "Samples/Third.flac"),
                ],
            )
            contexts = proposal["sfz_closure"]["static_include_contexts"]
            self.assertEqual(
                {
                    (edge["source_sfz"], edge["requested"], edge["target_sfz"])
                    for context in contexts
                    for edge in context["include_edges"]
                },
                {("Tiny/root.sfz", "leaf.sfz", "Tiny/leaf.sfz")},
            )
            fields = {item["field"] for item in proposal["sfz_closure"]["blockers"]}
            self.assertNotIn("sfz.raw_include_missing", fields)
            fake = next(
                item for item in proposal["unsupported_runtime_dependencies"]
                if item["relative_path"] == "Tiny/Samples/Fake.flac"
            )
            self.assertEqual(fake["reference_evidence"], [])

    def test_repair02_raw_lexer_ambiguous_terminal_states_fail_closed(self):
        cases = [
            ("nested-comment", b"/* outer /* nested */ sample=Samples/Real.flac\n", "sfz.raw_lexer_comment_depth"),
            ("unterminated-comment", b"/* sample=Samples/Real.flac\n", "sfz.raw_lexer_unterminated_block_comment"),
            ("unterminated-script", b"<script> sample=Samples/Real.flac\n", "sfz.raw_lexer_unterminated_script"),
            ("unterminated-quote", b'label="sample=Samples/Real.flac\n', "sfz.raw_lexer_unterminated_quote"),
            ("illegal-escape", b'label="bad\\q" sample=Samples/Real.flac\n', "sfz.raw_lexer_illegal_escape"),
        ]
        for label, suffix, expected_field in cases:
            sfz = b"<master> label_cc1=invalid-for-restricted-parser\n" + suffix
            archive = make_zip(
                {
                    "Tiny/main.sfz": sfz,
                    "Tiny/Samples/Real.flac": b"fLaC-never-guessed",
                }
            )
            with self.subTest(label=label), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(Path(temporary), archive)
                proposal = fixture.proposal(fixture.inspect())
                fields = {item["field"] for item in proposal["sfz_closure"]["blockers"]}
                self.assertIn(expected_field, fields)
                self.assertEqual(proposal["sfz_closure"]["raw_non_wav_reference_evidence"], [])
                dependency = next(
                    item for item in proposal["unsupported_runtime_dependencies"]
                    if item["relative_path"] == "Tiny/Samples/Real.flac"
                )
                self.assertEqual(dependency["reference_evidence"], [])

    def test_repair02_raw_lexer_new_resource_budgets_accept_exact_and_reject_max_plus_one(self):
        text = (
            '#define $X \\\nignored\n'
            '#include "leaf.sfz"\n'
            'label="escaped \\\" quote" /* comment */ // line comment\n'
            '<script>ignored sample=x</script> sample=Samples/Real.flac\n'
        )
        baseline = wave01b._RawSfzLexerBudget()
        tokens, blockers = wave01b._lex_raw_sfz_evidence_tokens(
            "Tiny/main.sfz", text, baseline, mock.Mock(check=mock.Mock())
        )
        self.assertEqual([(item.kind, item.value) for item in tokens], [("include", "leaf.sfz"), ("sample", "Samples/Real.flac")])
        self.assertEqual(blockers, [])
        cases = [
            ("MAX_RAW_SFZ_STATE_TRANSITIONS", baseline.state_transitions, "sfz.raw_lexer_state_transitions"),
            ("MAX_RAW_SFZ_COMMENT_CHARS", baseline.comment_chars, "sfz.raw_lexer_comment_chars"),
            ("MAX_RAW_SFZ_SCRIPT_CHARS", baseline.script_chars, "sfz.raw_lexer_script_chars"),
            ("MAX_RAW_SFZ_QUOTED_CHARS", baseline.quoted_chars, "sfz.raw_lexer_quoted_chars"),
            ("MAX_RAW_SFZ_LOGICAL_DIRECTIVES", baseline.logical_directives, "sfz.raw_lexer_logical_directives"),
            ("MAX_RAW_SFZ_DIRECTIVE_CONTINUATIONS", baseline.directive_continuations, "sfz.raw_lexer_directive_continuations"),
            ("MAX_RAW_SFZ_DIRECTIVE_BYTES", baseline.directive_bytes, "sfz.raw_lexer_directive_bytes"),
        ]
        for constant, exact, expected_field in cases:
            self.assertGreater(exact, 0)
            with self.subTest(constant=constant, boundary="exact"), mock.patch.object(wave01b, constant, exact):
                _, exact_blockers = wave01b._lex_raw_sfz_evidence_tokens(
                    "Tiny/main.sfz", text, wave01b._RawSfzLexerBudget(), mock.Mock(check=mock.Mock())
                )
                self.assertEqual(exact_blockers, [])
            with self.subTest(constant=constant, boundary="max-plus-one"), mock.patch.object(wave01b, constant, exact - 1):
                with self.assertRaises(wave01b.MaterialArchiveSubsetError) as caught:
                    wave01b._lex_raw_sfz_evidence_tokens(
                        "Tiny/main.sfz", text, wave01b._RawSfzLexerBudget(), mock.Mock(check=mock.Mock())
                    )
                self.assertEqual(caught.exception.field, expected_field)
        with mock.patch.object(wave01b, "MAX_RAW_SFZ_BLOCK_COMMENT_DEPTH", 1):
            _, blockers = wave01b._lex_raw_sfz_evidence_tokens(
                "Tiny/main.sfz", "/* outer /* nested */", wave01b._RawSfzLexerBudget(), mock.Mock(check=mock.Mock())
            )
        self.assertEqual({item["field"] for item in blockers}, {"sfz.raw_lexer_comment_depth"})

    def test_repair02_p1_parser_relation_matrix_rejects_coordinated_erasure(self):
        archive = make_zip(
            {
                "Tiny/main.sfz": b"<region> sample=Samples/Bass.flac\n",
                "Tiny/Samples/Bass.flac": b"fLaC-parser-relation-matrix",
            }
        )
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            proposal = fixture.proposal(fixture.inspect())

            downgraded = copy.deepcopy(proposal)
            reference = next(
                item for item in downgraded["sfz_closure"]["references"]
                if item["reference_kind"] == "sample"
            )
            reference["state"] = "invalid"
            reference["parser_verification"] = "blocked"
            dependency = downgraded["unsupported_runtime_dependencies"][0]
            dependency["reference_evidence"] = []
            dependency["referenced_by"] = []
            downgraded["sfz_closure"]["non_wav_evidence"] = wave01b._summarize_non_wav_evidence(
                downgraded["unsupported_runtime_dependencies"]
            )
            reidentify(downgraded)
            with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                wave01b._validate_subset_proposal(downgraded)

            erased = copy.deepcopy(proposal)
            erased["sfz_closure"]["references"] = []
            erased_dependency = erased["unsupported_runtime_dependencies"][0]
            erased_dependency["reference_evidence"] = []
            erased_dependency["referenced_by"] = []
            erased["sfz_closure"]["non_wav_evidence"] = wave01b._summarize_non_wav_evidence(
                erased["unsupported_runtime_dependencies"]
            )
            self.assertEqual(erased["sfz_closure"]["patches"][0]["sample_reference_count"], 1)
            self.assertEqual(erased["sfz_closure"]["patches"][0]["sample_paths"], ["Tiny/Samples/Bass.flac"])
            reidentify(erased)
            with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                wave01b._validate_subset_proposal(erased)

    def test_repair02_parser_relation_matrix_controls_and_cross_forgery(self):
        controls = [
            (
                "wav",
                make_zip(),
                "sample",
                ("runtime_candidate", "wav", "resolved", "validated_wav"),
            ),
            (
                "flac",
                make_zip({"Tiny/main.sfz": b"<region> sample=Samples/Bass.flac\n", "Tiny/Samples/Bass.flac": b"fLaC-control"}),
                "sample",
                ("unsupported_runtime_dependency", "flac", "unsupported_runtime_dependency", "unsupported_runtime_dependency"),
            ),
            (
                "ancillary",
                make_zip({"Tiny/main.sfz": b"<region> sample=GUI/panel.xml\n", "Tiny/GUI/panel.xml": b"<gui />"}),
                "sample",
                ("excluded_ancillary", None, "excluded_ancillary", "excluded_ancillary"),
            ),
            (
                "missing",
                make_zip({"Tiny/main.sfz": b"<region> sample=Samples/Missing.wav\n"}),
                "sample",
                (None, None, "missing", "missing"),
            ),
            (
                "include",
                make_zip({"Tiny/main.sfz": b'#include "leaf.sfz"\n', "Tiny/leaf.sfz": b"<region> sample=Samples/Kick.wav\n"}),
                "include",
                ("runtime_candidate", "sfz", "resolved", "not_applicable"),
            ),
        ]
        for label, archive, reference_kind, expected in controls:
            with self.subTest(label=label), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(Path(temporary), archive)
                proposal = fixture.proposal(fixture.inspect())
                reference = next(
                    item for item in proposal["sfz_closure"]["references"]
                    if item["reference_kind"] == reference_kind
                )
                self.assertEqual(
                    (
                        reference["target_category"],
                        reference["target_runtime_format"],
                        reference["state"],
                        reference["parser_verification"],
                    ),
                    expected,
                )

        composed = "Caf\u00e9.wav"
        decomposed = "Cafe\u0301.wav"
        blocked_controls = [
            (
                "sample-extension",
                make_zip({"Tiny/main.sfz": b"<region> sample=Notes.txt\n", "Tiny/Notes.txt": b"not audio"}),
                "sample",
                "invalid",
                "blocked",
                "sfz.sample_extension",
            ),
            (
                "include-extension",
                make_zip({"Tiny/main.sfz": b'#include "GUI/panel.xml"\n', "Tiny/GUI/panel.xml": b"<gui />"}),
                "include",
                "invalid",
                "blocked",
                "sfz.include_extension",
            ),
            (
                "sample-case",
                make_zip({"Tiny/main.sfz": b"<region> sample=Samples/kick.wav\n"}),
                "sample",
                "missing",
                "missing",
                "sfz.sample_case",
            ),
            (
                "sample-nfc-alias",
                make_zip(
                    {
                        "Tiny/main.sfz": f"<region> sample=Samples/{decomposed}\n".encode("utf-8"),
                        f"Tiny/Samples/{composed}": make_wav(),
                    }
                ),
                "sample",
                "missing",
                "missing",
                "sfz.sample_case",
            ),
        ]
        for label, archive, reference_kind, state, verification, blocker_field in blocked_controls:
            with self.subTest(label=label), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(Path(temporary), archive)
                proposal = fixture.proposal(fixture.inspect())
                reference = next(
                    item for item in proposal["sfz_closure"]["references"]
                    if item["reference_kind"] == reference_kind
                )
                self.assertEqual((reference["state"], reference["parser_verification"]), (state, verification))
                self.assertIn(
                    blocker_field,
                    {item["field"] for item in proposal["sfz_closure"]["blockers"]},
                )

        archive = make_zip({"Tiny/main.sfz": b"<region> sample=Samples/Bass.flac\n", "Tiny/Samples/Bass.flac": b"fLaC-forgery"})
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            proposal = fixture.proposal(fixture.inspect())
            forged = copy.deepcopy(proposal)
            reference = forged["sfz_closure"]["references"][0]
            reference["target_category"] = "runtime_candidate"
            reference["target_runtime_format"] = "wav"
            reference["state"] = "resolved"
            reference["parser_verification"] = "validated_wav"
            reidentify(forged)
            with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                wave01b._validate_subset_proposal(forged)

        archive = make_zip()
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            proposal = fixture.proposal(fixture.inspect())
            crossed = copy.deepcopy(proposal)
            reference = crossed["sfz_closure"]["references"][0]
            reference["reference_kind"] = "include"
            reference["state"] = "invalid"
            reference["parser_verification"] = "blocked"
            patch = crossed["sfz_closure"]["patches"][0]
            patch["sample_reference_count"] = 0
            patch["sample_paths"] = []
            reidentify(crossed)
            with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                wave01b._validate_subset_proposal(crossed)

    def test_repair02_p2_raw_root_layout_includes_safe_rejected_components(self):
        rejected_directory = unix_directory("Other/Broken/")
        archive = make_zip_members(
            default_members()
            + [(rejected_directory, b"non-empty-directory-body")]
        )
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            proposal = fixture.proposal(fixture.inspect())
            rejected = proposal["central_directory"]["rejected_entries"]
            self.assertEqual(rejected[0]["relative_path"], "Other/Broken")
            self.assertEqual(proposal["root_layout"]["layout_kind"], "multi_component_root")
            self.assertEqual(
                proposal["root_layout"]["components"],
                [
                    {"name": "Other", "kind": "directory_prefix"},
                    {"name": "Tiny", "kind": "directory_prefix"},
                ],
            )
            accepted_only = copy.deepcopy(proposal)
            root_preimage = {
                "layout_schema_version": "archive-root-layout-v1",
                "layout_kind": "single_directory_root",
                "root_directory": "Tiny",
                "top_level_components": ["Tiny"],
                "components": [{"name": "Tiny", "kind": "directory_prefix"}],
            }
            accepted_only["root_layout"] = {
                **root_preimage,
                "canonical_sha256": intake_core.sha256_canonical(root_preimage),
            }
            reidentify(accepted_only)
            with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                wave01b._validate_subset_proposal(accepted_only)

        mixed_archive = make_zip_members(
            [
                ("Top", b"safe rejected file"),
                (unix_directory("Top/Broken/"), b"non-empty-directory-body"),
            ]
        )
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), mixed_archive)
            proposal = fixture.proposal(fixture.inspect())
            self.assertEqual(
                proposal["root_layout"]["components"],
                [{"name": "Top", "kind": "mixed"}],
            )
            self.assertEqual(proposal["root_layout"]["layout_kind"], "multi_component_root")

    def test_repair02_p2_status_and_next_step_must_equal_canonical_priority(self):
        archive = make_zip(
            {
                "Tiny/main.sfz": b"<region> sample=Samples/Bass.flac\n",
                "Tiny/Samples/Bass.flac": b"fLaC-status-priority",
                "Tiny/forbidden.exe": b"MZ-not-executable",
            }
        )
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            proposal = fixture.proposal(fixture.inspect())
            self.assertEqual(proposal["status"], "blocked_archive")
            downgraded = copy.deepcopy(proposal)
            downgraded["status"] = "blocked_runtime_dependency"
            downgraded["next_step"] = "flac_parser_required"
            reidentify(downgraded)
            with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                wave01b._validate_subset_proposal(downgraded)

    def test_repair02_canonical_status_priority_all_single_and_combined_cases(self):
        cases = [
            ("review", make_zip(), "requires_independent_review", "independent_review"),
            (
                "runtime",
                make_zip({"Tiny/main.sfz": b"<region> sample=Samples/Bass.flac\n", "Tiny/Samples/Bass.flac": b"fLaC-runtime"}),
                "blocked_runtime_dependency",
                "flac_parser_required",
            ),
            (
                "sfz-over-runtime",
                make_zip({"Tiny/main.sfz": b"<master> label_cc1=bad\n<region> sample=Samples/Bass.flac\n", "Tiny/Samples/Bass.flac": b"fLaC-sfz"}),
                "blocked_sfz_closure",
                "sfz_contract_required",
            ),
            (
                "license-over-sfz-runtime",
                make_zip({"Tiny/LICENSE.txt": b"", "Tiny/main.sfz": b"<master> label_cc1=bad\n<region> sample=Samples/Bass.flac\n", "Tiny/Samples/Bass.flac": b"fLaC-license"}),
                "blocked_license",
                "license_review_required",
            ),
            (
                "archive-over-all",
                make_zip({"Tiny/LICENSE.txt": b"", "Tiny/main.sfz": b"<master> label_cc1=bad\n<region> sample=Samples/Bass.flac\n", "Tiny/Samples/Bass.flac": b"fLaC-archive", "Tiny/blocked.exe": b"MZ"}),
                "blocked_archive",
                "remain_blocked",
            ),
        ]
        alternate_pairs = {
            "requires_independent_review": ("blocked_archive", "remain_blocked"),
            "blocked_runtime_dependency": ("blocked_sfz_closure", "sfz_contract_required"),
            "blocked_sfz_closure": ("blocked_runtime_dependency", "flac_parser_required"),
            "blocked_license": ("blocked_sfz_closure", "sfz_contract_required"),
            "blocked_archive": ("blocked_license", "license_review_required"),
        }
        for label, archive, expected_status, expected_next in cases:
            with self.subTest(label=label), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(Path(temporary), archive)
                proposal = fixture.proposal(fixture.inspect())
                self.assertEqual((proposal["status"], proposal["next_step"]), (expected_status, expected_next))
                mutated = copy.deepcopy(proposal)
                mutated["status"], mutated["next_step"] = alternate_pairs[expected_status]
                mutated["canonical_runtime_subset"] = None
                reidentify(mutated)
                with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                    wave01b._validate_subset_proposal(mutated)
                if expected_status == "blocked_runtime_dependency":
                    next_only = copy.deepcopy(proposal)
                    next_only["next_step"] = "sfz_contract_required"
                    reidentify(next_only)
                    with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                        wave01b._validate_subset_proposal(next_only)
                if label == "license-over-sfz-runtime":
                    coordinated = copy.deepcopy(proposal)
                    coordinated["license_evidence"]["status"] = "requires_independent_review"
                    coordinated["status"] = "blocked_sfz_closure"
                    coordinated["next_step"] = "sfz_contract_required"
                    reidentify(coordinated)
                    with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                        wave01b._validate_subset_proposal(coordinated)
                if label == "archive-over-all":
                    coordinated = copy.deepcopy(proposal)
                    coordinated["forbidden_blockers"] = []
                    coordinated["status"] = "blocked_license"
                    coordinated["next_step"] = "license_review_required"
                    reidentify(coordinated)
                    with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                        wave01b._validate_subset_proposal(coordinated)

    def test_repair02_p2_idempotence_waits_for_complete_closed_directory_scan(self):
        archive = make_zip()
        for extra_name in (
            "virtuosity-drums--ffffffffffffffff--ffffffffffffffff.v1.json",
            "zzzz-unknown-source--ffffffffffffffff--ffffffffffffffff.v1.json",
        ):
            with self.subTest(extra_name=extra_name), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(Path(temporary), archive)
                first = fixture.inspect()
                (fixture.proposal_root / extra_name).write_bytes(b"{}")
                with self.assertRaises(wave01b.MaterialArchiveSubsetError) as caught:
                    fixture.inspect()
                self.assertEqual(caught.exception.code, wave01b.SUBSET_CODES["PROPOSAL_CONFLICT"])
                self.assertTrue((fixture.proposal_root / first["proposal_relative"]).is_file())

    def test_repair02_managed_directory_rejects_every_closed_name_and_type_variant(self):
        archive = make_zip()
        variants = [
            "same-source-before",
            "same-source-after",
            "known-source-content-mismatch",
            "case-variant",
            "owned-stage",
            "foreign-file",
        ]
        for variant in variants:
            with self.subTest(variant=variant), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(Path(temporary), archive)
                first = fixture.inspect()
                expected = fixture.proposal_root / first["proposal_relative"]
                raw = expected.read_bytes()
                source, archive_prefix, _ = expected.name.removesuffix(".v1.json").split("--")
                if variant == "same-source-before":
                    extra = fixture.proposal_root / f"{source}--{archive_prefix}--{'0' * 16}.v1.json"
                elif variant == "same-source-after":
                    extra = fixture.proposal_root / f"{source}--{archive_prefix}--{'f' * 16}.v1.json"
                elif variant == "known-source-content-mismatch":
                    extra = fixture.proposal_root / f"swirly-drums--{archive_prefix}--{'e' * 16}.v1.json"
                elif variant == "case-variant":
                    extra = fixture.proposal_root / "README.MD"
                elif variant == "owned-stage":
                    extra = fixture.proposal_root / f".{expected.name}.owned-{'a' * 32}.tmp"
                else:
                    extra = fixture.proposal_root / "foreign.txt"
                extra.write_bytes(raw)
                with self.assertRaises(wave01b.MaterialArchiveSubsetError) as caught:
                    fixture.inspect()
                self.assertEqual(caught.exception.code, wave01b.SUBSET_CODES["PROPOSAL_CONFLICT"])
                self.assertEqual(expected.read_bytes(), raw)

    def test_repair02_precommit_directory_rescan_blocks_late_foreign_entry(self):
        archive = make_zip()
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            real_fsync = wave01b.os.fsync
            injected = False

            def inject_after_stage_sync(descriptor: int) -> None:
                nonlocal injected
                real_fsync(descriptor)
                if not injected:
                    injected = True
                    (fixture.proposal_root / "late-foreign.txt").write_bytes(b"late conflict")

            with mock.patch.object(wave01b.os, "fsync", side_effect=inject_after_stage_sync):
                with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                    fixture.inspect()
            self.assertEqual(list(fixture.proposal_root.glob("*.v1.json")), [])
            self.assertEqual(list(fixture.proposal_root.glob("*.tmp")), [])

    def test_repair03_readme_is_required_for_idempotence_and_every_precommit_scan(self):
        archive = make_zip()
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            first = fixture.inspect()
            final_path = fixture.proposal_root / first["proposal_relative"]
            canonical = final_path.read_bytes()
            (fixture.proposal_root / "README.md").unlink()
            with self.assertRaises(wave01b.MaterialArchiveSubsetError) as caught:
                fixture.inspect()
            self.assertEqual(caught.exception.field, "proposal.readme")
            self.assertEqual(final_path.read_bytes(), canonical)

        for action in ("delete", "replace"):
            with self.subTest(action=action), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(Path(temporary), archive)
                real_fsync = wave01b.os.fsync
                injected = False

                def mutate_readme_after_stage_sync(descriptor: int) -> None:
                    nonlocal injected
                    real_fsync(descriptor)
                    if injected:
                        return
                    injected = True
                    readme = fixture.proposal_root / "README.md"
                    if action == "delete":
                        readme.unlink()
                    else:
                        readme.write_bytes(b"foreign-readme-replacement")

                with mock.patch.object(wave01b.os, "fsync", side_effect=mutate_readme_after_stage_sync):
                    with self.assertRaises(wave01b.MaterialArchiveSubsetError) as caught:
                        fixture.inspect()
                self.assertEqual(caught.exception.field, "proposal.readme")
                self.assertEqual(list(fixture.proposal_root.glob("*.v1.json")), [])
                self.assertEqual(list(fixture.proposal_root.glob("*.tmp")), [])

    def test_repair03_postcommit_readme_race_preserves_canonical_final_and_reports_closed_directory_error(self):
        archive = make_zip()
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            real_link = wave01b.os.link

            def commit_then_remove_readme(source: str | Path, target: str | Path, **kwargs: Any) -> None:
                real_link(source, target, **kwargs)
                (fixture.proposal_root / "README.md").unlink()

            with mock.patch.object(wave01b.os, "link", side_effect=commit_then_remove_readme):
                with self.assertRaises(wave01b.MaterialArchiveSubsetError) as caught:
                    fixture.inspect()
            self.assertEqual(caught.exception.field, "proposal.readme")
            finals = list(fixture.proposal_root.glob("*.v1.json"))
            self.assertEqual(len(finals), 1)
            wave01b._validate_subset_proposal(json.loads(finals[0].read_text(encoding="utf-8")))
            self.assertEqual(list(fixture.proposal_root.glob("*.tmp")), [])

    def test_repair02_p2_short_write_never_leaves_final_named_damage_and_retry_succeeds(self):
        archive = make_zip()
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            real_write = wave01b.os.write
            calls = 0

            def fail_after_seventeen(descriptor: int, payload: bytes) -> int:
                nonlocal calls
                calls += 1
                if calls == 1:
                    return real_write(descriptor, payload[:17])
                raise OSError("injected mid-write failure")

            with mock.patch.object(wave01b.os, "write", side_effect=fail_after_seventeen):
                with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                    fixture.inspect()
            self.assertEqual(list(fixture.proposal_root.glob("*.v1.json")), [])
            result = fixture.inspect()
            proposal_path = fixture.proposal_root / result["proposal_relative"]
            self.assertTrue(proposal_path.is_file())
            self.assertGreater(proposal_path.stat().st_size, 17)

    def test_repair02_publication_fault_matrix_is_owned_atomic_and_retryable(self):
        archive = make_zip()
        fault_factories = {
            "zero-write": lambda: mock.patch.object(wave01b.os, "write", return_value=0),
            "fsync": lambda: mock.patch.object(wave01b.os, "fsync", side_effect=OSError("injected fsync")),
            "readback": lambda: mock.patch.object(wave01b, "_read_owned_descriptor", return_value=b"not-canonical"),
            "link": lambda: mock.patch.object(wave01b.os, "link", side_effect=OSError("injected link")),
        }
        for label, factory in fault_factories.items():
            with self.subTest(label=label), tempfile.TemporaryDirectory() as temporary:
                fixture = Wave01BFixture(Path(temporary), archive)
                with factory():
                    with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                        fixture.inspect()
                self.assertEqual(list(fixture.proposal_root.glob("*.v1.json")), [])
                self.assertEqual(list(fixture.proposal_root.glob("*.tmp")), [])
                result = fixture.inspect()
                self.assertFalse(result["proposal_idempotent"])

        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            real_delete = wave01b._delete_owned_stage
            delete_calls = 0

            def fail_stage_close_once(descriptor: int, path: Path, identity: tuple[int, int]) -> None:
                nonlocal delete_calls
                delete_calls += 1
                if delete_calls == 1:
                    raise OSError("injected stage close failure")
                real_delete(descriptor, path, identity)

            with mock.patch.object(wave01b, "_delete_owned_stage", side_effect=fail_stage_close_once):
                with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                    fixture.inspect()
            finals = list(fixture.proposal_root.glob("*.v1.json"))
            self.assertEqual(len(finals), 1)
            wave01b._validate_subset_proposal(json.loads(finals[0].read_text(encoding="utf-8")))
            self.assertEqual(list(fixture.proposal_root.glob("*.tmp")), [])
            retry = fixture.inspect()
            self.assertTrue(retry["proposal_idempotent"])

    def test_repair02_publication_preserves_concurrent_canonical_and_foreign_winners(self):
        archive = make_zip()
        with tempfile.TemporaryDirectory() as preparation:
            prepared = Wave01BFixture(Path(preparation), archive)
            prepared_result = prepared.inspect()
            canonical = (prepared.proposal_root / prepared_result["proposal_relative"]).read_bytes()
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)

            def canonical_winner(_: str | Path, target: str | Path, **__: Any) -> None:
                Path(target).write_bytes(canonical)
                raise FileExistsError("injected canonical winner")

            with mock.patch.object(wave01b.os, "link", side_effect=canonical_winner):
                result = fixture.inspect()
            self.assertTrue(result["proposal_idempotent"])
            self.assertEqual(len(list(fixture.proposal_root.glob("*.v1.json"))), 1)
            self.assertEqual(list(fixture.proposal_root.glob("*.tmp")), [])

        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)

            def foreign_winner(_: str | Path, target: str | Path, **__: Any) -> None:
                Path(target).write_bytes(b"{}")
                raise FileExistsError("injected foreign winner")

            with mock.patch.object(wave01b.os, "link", side_effect=foreign_winner):
                with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                    fixture.inspect()
            finals = list(fixture.proposal_root.glob("*.v1.json"))
            self.assertEqual(len(finals), 1)
            self.assertEqual(finals[0].read_bytes(), b"{}")
            self.assertEqual(list(fixture.proposal_root.glob("*.tmp")), [])

    def test_repair02_precommit_partial_mutation_prevents_publication(self):
        archive = make_zip()
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            real_fsync = wave01b.os.fsync
            changed = False

            def mutate_partial_after_sync(descriptor: int) -> None:
                nonlocal changed
                real_fsync(descriptor)
                if not changed:
                    changed = True
                    fixture.partial_path.write_bytes(b"changed-retained-partial-metadata")

            with mock.patch.object(wave01b.os, "fsync", side_effect=mutate_partial_after_sync):
                with self.assertRaises(wave01b.MaterialArchiveSubsetError) as caught:
                    fixture.inspect()
            self.assertEqual(caught.exception.field, "quarantine.retained_partial")
            self.assertEqual(list(fixture.proposal_root.glob("*.v1.json")), [])
            self.assertEqual(list(fixture.proposal_root.glob("*.tmp")), [])

    def test_repair02_unknown_stage_identity_is_never_path_blind_deleted(self):
        archive = make_zip()
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            real_assert = wave01b._assert_owned_path_identity
            checks = 0

            def lose_identity(path: Path, descriptor: int, identity: tuple[int, int], field: str) -> None:
                nonlocal checks
                checks += 1
                if checks >= 2:
                    raise wave01b.MaterialArchiveSubsetError(
                        wave01b.SUBSET_CODES["PROPOSAL_CONFLICT"],
                        field,
                        "injected stage identity ambiguity",
                    )
                real_assert(path, descriptor, identity, field)

            with mock.patch.object(wave01b, "_assert_owned_path_identity", side_effect=lose_identity):
                with self.assertRaises(wave01b.MaterialArchiveSubsetError) as caught:
                    fixture.inspect()
            self.assertEqual(caught.exception.code, wave01b.SUBSET_CODES["PROPOSAL_CLEANUP"])
            self.assertEqual(list(fixture.proposal_root.glob("*.v1.json")), [])
            self.assertEqual(len(list(fixture.proposal_root.glob("*.tmp"))), 1)

    def test_repair02_base_exception_cleans_owned_stage_before_propagation(self):
        archive = make_zip()
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            with mock.patch.object(wave01b.os, "write", side_effect=KeyboardInterrupt("injected cancellation")):
                with self.assertRaises(KeyboardInterrupt):
                    fixture.inspect()
            self.assertEqual(list(fixture.proposal_root.glob("*.v1.json")), [])
            self.assertEqual(list(fixture.proposal_root.glob("*.tmp")), [])
            retry = fixture.inspect()
            self.assertFalse(retry["proposal_idempotent"])

    def test_schema_semantics_reject_unknown_fields_wrong_subset_status_and_category_closure(self):
        archive = make_zip()
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            result = fixture.inspect()
            proposal = json.loads((fixture.proposal_root / result["proposal_relative"]).read_text(encoding="utf-8"))
            broken = copy.deepcopy(proposal)
            broken["unexpected"] = True
            with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                wave01b._validate_subset_proposal(broken)
            broken = copy.deepcopy(proposal)
            broken["status"] = "blocked_archive"
            with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                wave01b._validate_subset_proposal(broken)
            broken = copy.deepcopy(proposal)
            broken["entry_classifications"].pop()
            with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                wave01b._validate_subset_proposal(broken)
            self.assertNotIn("gui_sidecar_txt", proposal["excluded_ancillary"])
            self.assertNotIn("unpaired_gui_sidecar_count", proposal["excluded_ancillary"])
            empty_sidecars = copy.deepcopy(proposal)
            empty_sidecars["excluded_ancillary"]["gui_sidecar_txt"] = []
            empty_sidecars["excluded_ancillary"]["unpaired_gui_sidecar_count"] = 0
            with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                wave01b._validate_subset_proposal(empty_sidecars)
            only_sidecars = copy.deepcopy(proposal)
            only_sidecars["excluded_ancillary"]["gui_sidecar_txt"] = [{"relative_path": "Resources/pictures/x.txt", "bytes": 1, "sha256": "a" * 64}]
            with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                wave01b._validate_subset_proposal(only_sidecars)
            only_count = copy.deepcopy(proposal)
            only_count["excluded_ancillary"]["unpaired_gui_sidecar_count"] = 0
            with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                wave01b._validate_subset_proposal(only_count)

    def test_registry_manifest_and_inspector_identity_changes_conflict_without_overwrite(self):
        archive = make_zip()
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Wave01BFixture(Path(temporary), archive)
            first = fixture.inspect()
            original = (fixture.proposal_root / first["proposal_relative"]).read_bytes()
            changed_registry = copy.deepcopy(fixture.registry)
            changed_registry["sources"][0]["candidate_styles"] = ["rock"]
            with self.assertRaises(wave01b.MaterialArchiveSubsetError) as caught:
                fixture.inspect(registry=changed_registry)
            self.assertEqual(caught.exception.code, wave01b.SUBSET_CODES["PROPOSAL_CONFLICT"])
            with self.assertRaises(wave01b.MaterialArchiveSubsetError):
                fixture.inspect(inspector_version="wave01b-safe-archive-inspector-v2")
            self.assertEqual((fixture.proposal_root / first["proposal_relative"]).read_bytes(), original)


if __name__ == "__main__":  # pragma: no cover
    unittest.main()
