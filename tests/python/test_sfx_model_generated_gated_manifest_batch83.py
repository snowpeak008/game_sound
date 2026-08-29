from __future__ import annotations

from copy import deepcopy
from hashlib import sha256
import importlib.util
import json
from pathlib import Path

from jsonschema import Draft202012Validator
import pytest


ROOT = Path(__file__).resolve().parents[2]
SCHEMA_PATH = ROOT / "schemas/sfx/model-generated-sfx-gated-repository-manifest.v1.schema.json"
INTAKE_SCHEMA_PATH = (
    ROOT / "schemas/sfx/model-generated-sfx-gated-intake-enumeration.v1.schema.json"
)
OUTPUT_ROOT = ROOT / "outputs/sfx-batch83/gated-manifest-enumeration-v1"
MEDIUM_PATH = OUTPUT_ROOT / "stable-audio-3-medium-base.manifest.json"
SMALL_PATH = OUTPUT_ROOT / "stable-audio-3-small-sfx-base.manifest.json"
INTAKE_PATH = OUTPUT_ROOT / "intake-enumeration.json"

EXPECTED_PATHS = (
    ".gitattributes",
    "LICENSE.md",
    "LICENSE_GEMMA.md",
    "NOTICE",
    "README.md",
    "Stable_Audio_3.0_Thumbnail_1x1.png",
    "model.safetensors",
    "model_config.json",
    "svd_bases.pt",
    "t5gemma-b-b-ul2/.gitattributes",
    "t5gemma-b-b-ul2/README.md",
    "t5gemma-b-b-ul2/config.json",
    "t5gemma-b-b-ul2/generation_config.json",
    "t5gemma-b-b-ul2/model.safetensors",
    "t5gemma-b-b-ul2/special_tokens_map.json",
    "t5gemma-b-b-ul2/tokenizer.json",
    "t5gemma-b-b-ul2/tokenizer.model",
    "t5gemma-b-b-ul2/tokenizer_config.json",
)

EXPECTED_REPOSITORIES = {
    "stabilityai/stable-audio-3-medium-base": {
        "revision": "b32993f73c3bdc3864043a72d8032606bba737c8",
        "url": "https://huggingface.co/stabilityai/stable-audio-3-medium-base",
        "manifestSha256": "8086e91a19a7301fd62cdb0ff2d88d8eab4c5149d5497bab2eb96a0259e853d8",
        "repositoryContentBytes": 14287669242,
        "lfsContentBytes": 14287562319,
        "inlineContentBytes": 106923,
        "gitObjectBytesAfter": 48041,
        "model": (9222116660, "c443fcc4d491475064cd0ff3eb92459b1e5f5060e86d96d016f048e528e24195"),
        "svd": (3842356410, "d62c8d3855998fea824fb651885d220f216d2d6a86d14b19224f806ddb125692"),
    },
    "stabilityai/stable-audio-3-small-sfx-base": {
        "revision": "cc5ddb990e30daa68336ac61c140c37c7033ab7c",
        "url": "https://huggingface.co/stabilityai/stable-audio-3-small-sfx-base",
        "manifestSha256": "52926d94acd219126df0b141bcdc05d91ffc5dfd19937e0d4fe2b75a0170f32a",
        "repositoryContentBytes": 4763959688,
        "lfsContentBytes": 4763852312,
        "inlineContentBytes": 107376,
        "gitObjectBytesAfter": 48157,
        "model": (2270384940, "0c7cddb22cd7bf5e8169c6731a9eb7690c27ef5b53e8a4f9b4b2aaf8afcdaea2"),
        "svd": (1270378123, "c1b9644f7dc1c02f9589ea3b4289e5abc80573c5f0f2aec271196eeca0b9af67"),
    },
}


def strict_pairs(pairs: list[tuple[str, object]]) -> dict[str, object]:
    result: dict[str, object] = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON key: {key}")
        result[key] = value
    return result


def strict_json(path: Path) -> dict:
    text = path.read_bytes().decode("utf-8", errors="strict")
    assert not text.startswith("\ufeff")
    return json.loads(
        text,
        object_pairs_hook=strict_pairs,
        parse_constant=lambda value: (_ for _ in ()).throw(
            ValueError(f"non-finite value: {value}")
        ),
    )


def raw_sha(path: Path) -> str:
    return sha256(path.read_bytes()).hexdigest()


def load_tool_module():
    path = ROOT / "tools/sfx/enumerate_hf_git_lfs_manifest.py"
    spec = importlib.util.spec_from_file_location("batch83_enumerator", path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


@pytest.mark.parametrize("manifest_path", (MEDIUM_PATH, SMALL_PATH))
def test_batch83_repository_manifests_strict_schema(manifest_path: Path) -> None:
    schema = strict_json(SCHEMA_PATH)
    manifest = strict_json(manifest_path)
    Draft202012Validator.check_schema(schema)
    errors = sorted(
        Draft202012Validator(schema).iter_errors(manifest), key=lambda error: list(error.path)
    )
    assert not errors, [(list(error.path), error.message) for error in errors]


def test_batch83_intake_manifest_strict_schema() -> None:
    schema = strict_json(INTAKE_SCHEMA_PATH)
    intake = strict_json(INTAKE_PATH)
    Draft202012Validator.check_schema(schema)
    errors = sorted(
        Draft202012Validator(schema).iter_errors(intake), key=lambda error: list(error.path)
    )
    assert not errors, [(list(error.path), error.message) for error in errors]


def test_batch83_exact_repository_files_and_lfs_identities() -> None:
    for path in (MEDIUM_PATH, SMALL_PATH):
        manifest = strict_json(path)
        expected = EXPECTED_REPOSITORIES[manifest["repositoryId"]]
        assert manifest["remoteUrl"] == expected["url"]
        assert manifest["revision"] == expected["revision"]
        assert raw_sha(path) == expected["manifestSha256"]
        assert tuple(item["path"] for item in manifest["files"]) == EXPECTED_PATHS
        assert [item["order"] for item in manifest["files"]] == list(range(1, 19))
        assert len({item["path"] for item in manifest["files"]}) == 18

        by_path = {item["path"]: item for item in manifest["files"]}
        assert (by_path["model.safetensors"]["contentBytes"], by_path["model.safetensors"]["contentSha256"]) == expected["model"]
        assert (by_path["svd_bases.pt"]["contentBytes"], by_path["svd_bases.pt"]["contentSha256"]) == expected["svd"]
        for item in manifest["files"]:
            if item["storageKind"] == "git_lfs_pointer_v1":
                assert item["lfsPointer"] == {
                    "version": "https://git-lfs.github.com/spec/v1",
                    "oid": item["contentSha256"],
                    "size": item["contentBytes"],
                }
            else:
                assert item["lfsPointer"] is None
                assert item["contentSha256"] == item["gitBlobRawSha256"]
                assert item["contentBytes"] == item["gitBlobBytes"]

        totals = manifest["totals"]
        assert totals["fileCount"] == len(manifest["files"]) == 18
        assert totals["lfsFileCount"] == 6
        assert totals["gitBlobFileCount"] == 12
        assert totals["repositoryContentBytes"] == sum(
            item["contentBytes"] for item in manifest["files"]
        ) == expected["repositoryContentBytes"]
        assert totals["lfsContentBytes"] == sum(
            item["contentBytes"]
            for item in manifest["files"]
            if item["storageKind"] == "git_lfs_pointer_v1"
        ) == expected["lfsContentBytes"]
        assert totals["inlineContentBytes"] == expected["inlineContentBytes"]
        assert manifest["metadataAccess"]["gitObjectBytesAfter"] == expected["gitObjectBytesAfter"]
        assert manifest["metadataAccess"]["lfsObjectFileCountAfter"] == 0
        assert manifest["metadataAccess"]["weightContentDownloaded"] is False


def test_batch83_cross_repository_identity_is_independently_derived() -> None:
    medium = strict_json(MEDIUM_PATH)
    small = strict_json(SMALL_PATH)
    intake = strict_json(INTAKE_PATH)
    aggregate = intake["crossRepositoryIdentity"]

    medium_by_path = {item["path"]: item for item in medium["files"]}
    small_by_path = {item["path"]: item for item in small["files"]}
    shared = [
        item
        for path, item in medium_by_path.items()
        if item["contentSha256"] == small_by_path[path]["contentSha256"]
        and item["contentBytes"] == small_by_path[path]["contentBytes"]
    ]
    shared_projection = [
        {
            "path": item["path"],
            "contentSha256": item["contentSha256"],
            "contentBytes": item["contentBytes"],
            "storageKind": item["storageKind"],
        }
        for item in shared
    ]
    assert aggregate["sharedFiles"] == shared_projection
    assert aggregate["sharedExactFileCount"] == len(shared) == 14
    assert aggregate["sharedExactContentBytes"] == sum(
        item["contentBytes"] for item in shared
    ) == 1223183090

    combined = [*medium["files"], *small["files"]]
    unique = {
        (item["contentSha256"], item["contentBytes"]): item for item in combined
    }
    raw_sum = medium["totals"]["repositoryContentBytes"] + small["totals"]["repositoryContentBytes"]
    unique_bytes = sum(item["contentBytes"] for item in unique.values())
    assert aggregate["rawRepositoryContentBytes"] == raw_sum == 19051628930
    assert aggregate["uniqueContentIdentityCount"] == len(unique) == 22
    assert aggregate["uniqueContentBytes"] == unique_bytes == 17828445840
    assert aggregate["deduplicationSavingsBytes"] == raw_sum - unique_bytes == 1223183090


def test_batch83_intake_binds_raw_manifests_and_has_no_download_authority() -> None:
    intake = strict_json(INTAKE_PATH)
    paths = {item["repositoryId"]: item for item in intake["repositories"]}
    for repository_id, expected in EXPECTED_REPOSITORIES.items():
        item = paths[repository_id]
        manifest_path = ROOT / item["manifestPath"]
        manifest = strict_json(manifest_path)
        assert raw_sha(manifest_path) == item["manifestRawSha256"] == expected["manifestSha256"]
        assert manifest["repositoryId"] == repository_id
        assert manifest["revision"] == item["revision"]
        for field in (
            "fileCount",
            "lfsFileCount",
            "gitBlobFileCount",
            "repositoryContentBytes",
            "lfsContentBytes",
            "inlineContentBytes",
        ):
            assert manifest["totals"][field] == item[field]
        assert manifest["metadataAccess"]["gitObjectBytesAfter"] == item["gitObjectBytesAfter"]

    assert intake["authority"] == {
        "metadataEnumerationAuthorized": True,
        "gatedTermsAcceptancePerformed": False,
        "weightDownloadAuthorized": False,
        "weightDownloadPerformed": False,
        "inferenceAuthorized": False,
        "trainingAuthorized": False,
        "qualificationGranted": False,
        "productionReachable": False,
    }
    assert intake["localAccessEvidence"]["lfsObjectFileCountAfterEnumeration"] == 0
    assert intake["localAccessEvidence"]["batchOutputWeightFileCount"] == 0


def test_batch83_output_contains_only_json_metadata() -> None:
    files = sorted(path.relative_to(OUTPUT_ROOT).as_posix() for path in OUTPUT_ROOT.rglob("*") if path.is_file())
    assert files == [
        "intake-enumeration.json",
        "stable-audio-3-medium-base.manifest.json",
        "stable-audio-3-small-sfx-base.manifest.json",
    ]
    assert not any(path.suffix.lower() in {".safetensors", ".pt", ".bin", ".wav"} for path in OUTPUT_ROOT.rglob("*"))


def test_batch83_enumerator_parses_only_exact_lfs_pointer_contract() -> None:
    tool = load_tool_module()
    raw = (
        b"version https://git-lfs.github.com/spec/v1\n"
        b"oid sha256:9b05ea5a4f211d023832f706fb2c0e83e4fc721b6da35ab69ceb0b55eb7800d3\n"
        b"size 1183022944\n"
    )
    match = tool.LFS_POINTER.fullmatch(raw)
    assert match is not None
    assert match.group(1).decode("ascii") == "9b05ea5a4f211d023832f706fb2c0e83e4fc721b6da35ab69ceb0b55eb7800d3"
    assert int(match.group(2)) == 1183022944
    assert tool.LFS_POINTER.fullmatch(raw + b"unexpected\n") is None
    assert tool.git_blob_sha1(b"hello") == "b6fc4c620b67d95f953a5c1c1230aaab5db5a1b0"


def test_batch83_schemas_fail_closed_on_rebind_and_authority_escalation() -> None:
    repo_schema = strict_json(SCHEMA_PATH)
    medium = strict_json(MEDIUM_PATH)
    mutated_repo = deepcopy(medium)
    mutated_repo["metadataAccess"]["weightContentDownloaded"] = True
    assert list(Draft202012Validator(repo_schema).iter_errors(mutated_repo))

    intake_schema = strict_json(INTAKE_SCHEMA_PATH)
    intake = strict_json(INTAKE_PATH)
    mutated_intake = deepcopy(intake)
    mutated_intake["repositories"][0]["revision"] = "0" * 40
    assert list(Draft202012Validator(intake_schema).iter_errors(mutated_intake))
    mutated_intake = deepcopy(intake)
    mutated_intake["authority"]["weightDownloadAuthorized"] = True
    assert list(Draft202012Validator(intake_schema).iter_errors(mutated_intake))
    mutated_intake = deepcopy(intake)
    mutated_intake["unexpectedBatch83Field"] = True
    assert list(Draft202012Validator(intake_schema).iter_errors(mutated_intake))


def test_batch83_strict_decoder_rejects_duplicate_and_non_finite_values() -> None:
    with pytest.raises(ValueError, match="duplicate JSON key"):
        json.loads('{"contract":"a","contract":"b"}', object_pairs_hook=strict_pairs)
    with pytest.raises(ValueError, match="non-finite value"):
        json.loads(
            '{"value":NaN}',
            object_pairs_hook=strict_pairs,
            parse_constant=lambda value: (_ for _ in ()).throw(
                ValueError(f"non-finite value: {value}")
            ),
        )
