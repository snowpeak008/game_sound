from __future__ import annotations

import hashlib
import importlib.util
import json
from pathlib import Path
import shutil
import wave

from jsonschema import Draft202012Validator, FormatChecker
import pytest


ROOT = Path(__file__).resolve().parents[2]
OUTPUT = ROOT / "outputs/sfx-batch88/sa3-medium-single-anchor-codec-diagnostic-v1"


def load_module(name: str, relative: str):
    path = ROOT / relative
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


RUNNER = load_module(
    "batch88_runner_test",
    "tools/sfx/run_sa3_medium_single_anchor_codec_diagnostic_batch88.py",
)
BUILDER = load_module(
    "batch88_builder_test",
    "tools/sfx/build_sa3_medium_single_anchor_codec_review_batch88.py",
)
SERVER = load_module(
    "batch88_server_test",
    "tools/sfx/serve_sa3_medium_single_anchor_codec_review_batch88.py",
)
ADJUDICATOR = load_module(
    "batch88_adjudicator_test",
    "tools/sfx/adjudicate_sa3_medium_single_anchor_codec_review_batch88.py",
)


def sha(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def strict(path: Path):
    return RUNNER.strict_json(path)


def valid_response(authority) -> dict:
    manifest = authority.manifest
    items = {item["role"]: item for item in manifest["artifacts"]}
    return {
        "contract": "timbre_model_generated_sfx_single_anchor_codec_human_review_v1",
        "reviewId": "human_sa3_codec_anchor_batch88_v1",
        "reviewPackageId": manifest["reviewPackageId"],
        "reviewPackageSha256": manifest["reviewPackageSha256"],
        "diagnosticManifestRawSha256": manifest["diagnosticManifestRawSha256"],
        "sourceAuthorityWavSha256": items["source_original"]["authorityWavSha256"],
        "resampleControlAuthorityWavSha256": items["resample_only_control"]["authorityWavSha256"],
        "codecReconstructionAuthorityWavSha256": items["codec_reconstruction"]["authorityWavSha256"],
        "sourceAuditionWavSha256": items["source_original"]["auditionWavSha256"],
        "resampleControlAuditionWavSha256": items["resample_only_control"]["auditionWavSha256"],
        "codecReconstructionAuditionWavSha256": items["codec_reconstruction"]["auditionWavSha256"],
        "resampleOnlyTransparent": True,
        "sourceIdentityPreserved": True,
        "temporalEnvelopePreserved": True,
        "materialPreserved": True,
        "noNewArtifact": True,
        "comfort": True,
        "qualityTier": "solid",
        "decisionConfidence": "high",
        "notes": "保持",
        "reviewerId": "human_reviewer",
        "reviewedAtUtc": "2026-08-26T05:00:00.000Z",
        "humanReviewComplete": True,
        "codecGateAuthorized": False,
        "trainingQualificationGranted": False,
        "productionQualificationGranted": False,
    }


def test_batch88_schemas_and_real_documents_are_strict() -> None:
    pack_schema = strict(
        ROOT / "schemas/sfx/model-generated-sfx-single-anchor-codec-review-pack.v1.schema.json"
    )
    response_schema = strict(
        ROOT / "schemas/sfx/model-generated-sfx-single-anchor-codec-human-review.v1.schema.json"
    )
    Draft202012Validator.check_schema(pack_schema)
    Draft202012Validator.check_schema(response_schema)
    pack = strict(OUTPUT / "review-manifest.json")
    assert list(
        Draft202012Validator(pack_schema, format_checker=FormatChecker()).iter_errors(pack)
    ) == []
    rebound = dict(pack)
    rebound["unexpected"] = True
    assert list(Draft202012Validator(pack_schema).iter_errors(rebound))


def test_batch88_diagnostic_binds_reviewed_anchor_model_codec_and_no_authority() -> None:
    diagnostic = BUILDER.validate_diagnostic(OUTPUT)
    assert diagnostic["reviewedAnchor"]["sourceWav"]["sha256"] == RUNNER.EXPECTED_SOURCE_SHA256
    assert diagnostic["reviewedAnchor"]["humanReview"]["quality_tier"] == "solid"
    assert diagnostic["reviewedAnchor"]["humanReview"]["decision_confidence"] == "high"
    assert diagnostic["modelIdentity"]["modelSha256"] == RUNNER.EXPECTED_MODEL_SHA256
    assert diagnostic["codecExecution"]["stochasticGeneration"] is False
    assert diagnostic["codecExecution"]["nativeUnpaddedFrameCount"] == 20_286
    assert diagnostic["codecExecution"]["nativePaddedFrameCount"] == 20_480
    assert diagnostic["codecExecution"]["latentShape"] == [1, 256, 5]
    assert diagnostic["magicScopeDisposition"] == {
        "status": "blocked_missing_human_positive_magic_reference",
        "audioGenerated": False,
        "forbiddenInference": "the_ui_anchor_round_trip_cannot_establish_magic_phase_preservation",
    }
    assert diagnostic["authority"] == RUNNER.AUTHORITY
    assert diagnostic["packageSha256"] == RUNNER.sha256_bytes(
        RUNNER.canonical_bytes(RUNNER.build_package_content(diagnostic))
    )


def test_batch88_review_pack_and_all_audio_hashes_close() -> None:
    pack = strict(OUTPUT / "review-manifest.json")
    assert pack["reviewPackageSha256"] == RUNNER.sha256_bytes(
        RUNNER.canonical_bytes(BUILDER.review_content(pack))
    )
    assert pack["reviewPackageId"] == f"sa3_codec_review_{pack['reviewPackageSha256'][:16]}"
    assert [row["role"] for row in pack["artifacts"]] == [
        "source_original",
        "resample_only_control",
        "codec_reconstruction",
    ]
    for row in pack["artifacts"]:
        assert sha(OUTPUT / row["auditionFile"]) == row["auditionWavSha256"]
    assert pack["playbackProtocol"] == {
        "protocolId": "manual_single_play_replay_unbounded_v1",
        "minimumCompletedPlayCountPerArtifact": 1,
        "manualReplayAllowed": True,
        "scheduledRepeatRequirement": False,
        "digitalGain": 1,
    }


def test_batch88_pcm16_derivatives_are_exact_arithmetic_shift() -> None:
    pack = strict(OUTPUT / "review-manifest.json")
    diagnostic = strict(OUTPUT / "diagnostic-manifest.json")
    authority_by_role = {
        "source_original": diagnostic["artifacts"]["sourceOriginal"]["path"],
        "resample_only_control": diagnostic["artifacts"]["resampleOnlyControl"]["path"],
        "codec_reconstruction": diagnostic["artifacts"]["codecReconstruction"]["path"],
    }
    for row in pack["artifacts"]:
        with wave.open(str(OUTPUT / authority_by_role[row["role"]]), "rb") as source:
            assert (source.getframerate(), source.getnchannels(), source.getsampwidth()) == (
                48_000,
                2,
                3,
            )
            pcm24 = source.readframes(source.getnframes())
        with wave.open(str(OUTPUT / row["auditionFile"]), "rb") as audition:
            assert (audition.getframerate(), audition.getnchannels(), audition.getsampwidth()) == (
                48_000,
                2,
                2,
            )
            pcm16 = audition.readframes(audition.getnframes())
        expected = bytearray()
        for offset in range(0, len(pcm24), 3):
            value = pcm24[offset] | pcm24[offset + 1] << 8 | pcm24[offset + 2] << 16
            if value & 0x800000:
                value -= 1 << 24
            expected.extend((value >> 8).to_bytes(2, "little", signed=True))
        assert pcm16 == bytes(expected)


def test_batch88_server_fails_closed_and_saves_original_notes_once(tmp_path: Path) -> None:
    copied = tmp_path / "review"
    shutil.copytree(OUTPUT, copied)
    response = copied / "human-response.json"
    if response.exists():
        response.unlink()
    authority = SERVER.ReviewAuthority(copied)
    value = valid_response(authority)
    bad = dict(value)
    bad["codecReconstructionAuthorityWavSha256"] = "0" * 64
    with pytest.raises(ValueError, match="binding rebound"):
        authority.validate_response(bad)
    negative = dict(value)
    negative["materialPreserved"] = False
    negative["qualityTier"] = "marginal"
    negative["notes"] = " "
    with pytest.raises(ValueError, match="concrete note"):
        authority.validate_response(negative)
    value["notes"] = "  原样保留，  "
    raw = json.dumps(value, ensure_ascii=False).encode("utf-8")
    saved_sha = authority.save_once(raw)
    assert saved_sha == sha(response)
    assert strict(response)["notes"] == "  原样保留，  "
    with pytest.raises(FileExistsError):
        authority.save_once(raw)


def test_batch88_page_exposes_manual_single_play_without_n_repeat_gate() -> None:
    page = (ROOT / "tools/sfx/sa3_medium_single_anchor_codec_review_batch88.html").read_text(
        encoding="utf-8"
    )
    assert "不要求播放 N 次" in page
    assert "window.played?.size===3" in page
    assert "scheduledRepeatRequirement" not in page
    assert "crypto.subtle.digest('SHA-256'" in page
    assert "textarea" in page and ".value" in page


def test_batch88_real_response_is_bound_but_formally_conflicted() -> None:
    response_path = OUTPUT / "human-response.json"
    assert sha(response_path) == "dd909f8103a8eb383b7a6923504a386404830e49898461c782c262966b6bf738"
    authority = SERVER.ReviewAuthority(OUTPUT)
    response = strict(response_path)
    authority.validate_response(response)
    adjudication = ADJUDICATOR.derive(response, sha(response_path))
    assert adjudication["humanFields"]["notes"] == "几乎与原声无变化"
    assert adjudication["derived"] == {
        "falseRequiredBooleanFields": [
            "resampleOnlyTransparent",
            "materialPreserved",
            "noNewArtifact",
        ],
        "tierAndConfidencePredicateSatisfied": True,
        "singleAnchorCodecHumanHighQualityPredicateSatisfied": False,
        "internalResponseConflict": True,
        "adjudicationState": "unresolved_internal_response_conflict",
        "clarificationRequired": True,
        "formalCodecGatePass": False,
        "formalCodecGatePairCount": 0,
        "trainingLabelAuthorized": False,
    }
    assert strict(OUTPUT / "post-review-adjudication.json") == adjudication


def test_batch88_append_only_clarification_resolves_conflict_without_granting_gate() -> None:
    response_path = OUTPUT / "human-response.json"
    prior_path = OUTPUT / "post-review-adjudication.json"
    clarification_path = OUTPUT / "human-clarification-01.json"
    final_path = OUTPUT / "post-clarification-adjudication.json"
    assert sha(response_path) == "dd909f8103a8eb383b7a6923504a386404830e49898461c782c262966b6bf738"
    assert sha(prior_path) == "3dbf69ab2463b1ac90824a618ded92c97a794f08273fe27aee5a000bd3d08c65"
    assert sha(clarification_path) == "d7715b59da7a548c9f5814eccafccdc021512b5dc4d19fb3d73b6816e8068712"
    assert sha(final_path) == "b5926ca4dbb13f3d0b8711f0d7eadc450770e8311d00c8b41a12ab82cc217d56"
    clarification = strict(clarification_path)
    assert clarification["sourceHumanResponseRawSha256"] == sha(response_path)
    assert clarification["sourcePostReviewAdjudicationRawSha256"] == sha(prior_path)
    assert clarification["humanRawText"] == (
        "三条几乎没有差别 ，没有新增污染，但是材料是否保留我无法判断，我不知道更改了什么"
    )
    assert clarification["clarifiedFields"] == {
        "resampleOnlyTransparent": True,
        "noNewArtifact": True,
        "materialPreserved": "uncertain",
    }
    final = strict(final_path)
    assert final["humanClarificationRawSha256"] == sha(clarification_path)
    assert final["sourceHumanResponseRawSha256"] == sha(response_path)
    assert final["sourcePostReviewAdjudicationRawSha256"] == sha(prior_path)
    assert final["derived"] == {
        "audibleDifferenceAssessment": "almost_no_difference",
        "materialPreservationAssessment": "uncertain",
        "singleAnchorCodecHumanHighQualityPredicateSatisfied": False,
        "formalCodecGatePass": False,
        "formalCodecGatePairCount": 0,
        "negativeCodecEvidence": False,
        "trainingLabelAuthorized": False,
        "adjudicationState": "inconclusive_material_preservation",
        "clarificationRequired": False,
        "codecCeilingDisposition": (
            "single_anchor_no_obvious_degradation_material_preservation_unresolved"
        ),
    }
