import hashlib
import json
from pathlib import Path

import pytest
from jsonschema import Draft202012Validator


ROOT = Path(__file__).resolve().parents[2]
OUTPUT = ROOT / "outputs/sfx-batch82/model-generated-sfx-phase-c-v1"
SCHEMAS = {
    "provider": ROOT / "schemas/sfx/model-generated-sfx-provider-projection.v1.schema.json",
    "codec_plan": ROOT / "schemas/sfx/model-generated-sfx-codec-gate-plan.v1.schema.json",
    "codec_review": ROOT / "schemas/sfx/model-generated-sfx-codec-human-review.v1.schema.json",
    "holdout": ROOT / "schemas/sfx/model-generated-sfx-holdout-lifecycle.v1.schema.json",
    "readiness": ROOT / "schemas/sfx/model-generated-sfx-phase-c-readiness.v1.schema.json",
}
FILES = {
    "provider": OUTPUT / "provider-projection.json",
    "codec_plan": OUTPUT / "codec-gate-plan.json",
    "holdout": OUTPUT / "holdout-lifecycle.json",
    "readiness": OUTPUT / "phase-c-readiness.json",
}


def strict_load(path: Path):
    raw = path.read_bytes()
    text = raw.decode("utf-8", errors="strict")
    assert not text.startswith("\ufeff")

    def reject_duplicates(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                raise ValueError(f"duplicate JSON key: {key}")
            result[key] = value
        return result

    return json.loads(
        text,
        object_pairs_hook=reject_duplicates,
        parse_constant=lambda value: (_ for _ in ()).throw(
            ValueError(f"non-finite JSON value: {value}")
        ),
    )


def raw_sha(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def derive_seed(seed_salt: str, benchmark_id: str, trial_index: int) -> int:
    digest = hashlib.sha256(
        f"{seed_salt}\n{benchmark_id}\n{trial_index}".encode("utf-8")
    ).hexdigest()
    return int(digest[:16], 16) % 2_147_483_647 + 1


def compile_prompt(item: dict) -> str:
    spec = item["soundDesignSpec"]
    source = spec["sourceObject"].replace("_", " ")
    return (
        f"TrackType: SFX, {source}. {spec['motion']} "
        f"{spec['profileEnvelope']['perspective']} "
        f"{spec['profileEnvelope']['dynamics']}"
    )


@pytest.mark.parametrize("schema_path", SCHEMAS.values())
def test_batch82_schemas_are_strict_draft_2020_12(schema_path):
    schema = strict_load(schema_path)
    Draft202012Validator.check_schema(schema)
    assert schema["$schema"] == "https://json-schema.org/draft/2020-12/schema"
    assert schema["additionalProperties"] is False


@pytest.mark.parametrize(
    ("document_name", "schema_name"),
    [
        ("provider", "provider"),
        ("codec_plan", "codec_plan"),
        ("holdout", "holdout"),
        ("readiness", "readiness"),
    ],
)
def test_batch82_checked_in_documents_validate(document_name, schema_name):
    schema = strict_load(SCHEMAS[schema_name])
    document = strict_load(FILES[document_name])
    errors = sorted(Draft202012Validator(schema).iter_errors(document), key=lambda error: list(error.path))
    assert errors == []


def test_batch82_provider_projection_closes_prompts_and_all_seed_slots():
    projection = strict_load(FILES["provider"])
    suite = strict_load(
        ROOT / "schemas/sfx/qualification/model-generated-sfx-round-ab-benchmark-suite.v1.json"
    )
    assert [provider["providerId"] for provider in projection["providers"]] == [
        "sa3_medium_post_trained",
        "sa3_small_sfx_post_trained",
    ]
    assert len(projection["compiledPrompts"]) == 16
    assert len(projection["seedMappings"]) == 80
    prompt_keys = []
    seed_keys = []
    for provider in projection["providers"]:
        for item in suite["items"]:
            key = (provider["providerId"], item["benchmarkId"])
            prompt_keys.append(key)
            row = next(
                row
                for row in projection["compiledPrompts"]
                if (row["providerId"], row["benchmarkId"]) == key
            )
            expected_prompt = compile_prompt(item)
            assert row["prompt"] == expected_prompt
            assert row["promptUtf8Sha256"] == hashlib.sha256(
                expected_prompt.encode("utf-8")
            ).hexdigest()
            assert row["soundDesignSpecSha256"] == item["soundDesignSpecSha256"]
            assert row["durationSeconds"] == item["soundDesignSpec"]["durationMs"]["target"] / 1000
            assert row["negativePrompt"] == ""
            for trial_index in range(1, 6):
                seed_key = (*key, trial_index)
                seed_keys.append(seed_key)
                seed_row = next(
                    row
                    for row in projection["seedMappings"]
                    if (row["providerId"], row["benchmarkId"], row["trialIndex"])
                    == seed_key
                )
                assert seed_row["seed"] == derive_seed(
                    provider["seedSalt"], item["benchmarkId"], trial_index
                )
    assert len(prompt_keys) == len(set(prompt_keys)) == 16
    assert len(seed_keys) == len(set(seed_keys)) == 80


def test_batch82_readiness_authority_hashes_recompute_from_disk():
    readiness = strict_load(FILES["readiness"])
    for authority in readiness["authorities"].values():
        path = ROOT / authority["path"]
        assert path.is_file()
        assert raw_sha(path) == authority["rawSha256"]


def test_batch82_existing_sa3_assets_are_read_only_core_weight_evidence():
    projection = strict_load(FILES["provider"])
    dossier = strict_load(
        ROOT / "outputs/sfx-batch80/model-generated-sfx-phase-a-v1/phase-a-dossier.json"
    )
    inventory = {entry["modelId"]: entry for entry in dossier["modelInventory"]}
    for model_id in ("sa3_medium_post_trained", "sa3_small_sfx_post_trained"):
        entry = inventory[model_id]
        assert entry["physicalState"] == "verified_present"
        assert entry["identity"]["closureLevel"] == "core_weights_only"
        root = Path(entry["observedPath"])
        assert root.is_dir()
        for artifact in entry["identity"]["artifacts"]:
            path = root / artifact["path"]
            assert path.is_file()
            assert path.stat().st_size == artifact["bytes"]
    for model_id in ("sa3_medium_base", "sa3_small_sfx_base"):
        entry = inventory[model_id]
        assert entry["physicalState"] == "missing"
        assert entry["identity"]["closureLevel"] == "none"
        assert entry["runnableAssetsPresent"] is False
    for provider in projection["providers"]:
        capability = provider["capabilityEvidence"]
        official_source = Path(capability["officialModelSourcePath"])
        assert official_source.is_file()
        assert raw_sha(official_source) == capability["officialModelSourceRawSha256"]
        local_worker = ROOT / capability["localWorkerPath"]
        assert local_worker.is_file()
        assert raw_sha(local_worker) == capability["localWorkerRawSha256"]


def test_batch82_worker_gap_is_evidence_backed_and_does_not_relabel_delivery_as_native():
    worker = (ROOT / "workers/sfx/worker.py").read_text(encoding="utf-8")
    assert "source_sample_rate = int(wrapper.model.sample_rate)" in worker
    assert "waveform = audio_functional.resample(waveform, source_sample_rate, 48_000)" in worker
    assert worker.index("waveform = audio_functional.resample") < worker.index("raw_waveform = waveform")
    readiness = strict_load(FILES["readiness"])
    gap = readiness["deliveryIdentityGap"]
    assert gap["modelNativeSampleRateHz"] == 44_100
    assert gap["currentWorkerPersistsModelNativeRaw"] is False
    assert gap["currentWorkerPersistsResampled48000AsRaw"] is True
    assert gap["existingHistoricalOutputsCanBeUpgradedWithoutRerender"] is False


def test_batch82_codec_and_holdout_denominators_are_frozen_without_fake_data():
    codec = strict_load(FILES["codec_plan"])
    assert codec["selectionAlgorithm"] == {
        "algorithmId": "codec_validation_family_round_robin_v1",
        "sourceSplit": "validation",
        "sealedHoldoutAllowed": False,
        "taskCount": 4,
        "familiesPerTask": 2,
        "pairCount": 8,
        "familyReuseAllowed": False,
        "selectionBeforeListening": True,
        "sourceAndReconstructionOrder": "deterministic_balanced_blind_order_from_plan_sha",
    }
    assert all(candidate["selectedPairs"] == [] for candidate in codec["candidateScopes"])
    holdout = strict_load(FILES["holdout"])
    assert holdout["state"] == "planned_uncommitted"
    assert holdout["custody"]["developmentAgentHasHiddenAccess"] is False
    assert [entry["holdoutType"] for entry in holdout["holdouts"]] == [
        "datasetFamilyHoldout",
        "qualificationSpecHoldout",
    ]
    for entry in holdout["holdouts"]:
        assert entry["slotCountPerDomain"] == 24
        assert entry["commitments"] is None
        assert entry["reveal"] is None
        assert entry["retirement"] is None


def test_batch82_has_no_generated_audio_training_adapter_or_human_response():
    names = {path.name for path in OUTPUT.iterdir()}
    assert names == {
        "provider-projection.json",
        "codec-gate-plan.json",
        "holdout-lifecycle.json",
        "phase-c-readiness.json",
    }
    assert not any(path.suffix.lower() in {".wav", ".mp3", ".flac", ".safetensors"} for path in OUTPUT.rglob("*"))
    readiness = strict_load(FILES["readiness"])
    assert readiness["authority"] == {
        "generationAuthorized": False,
        "trainingAuthorized": False,
        "qualificationGranted": False,
        "productionReachable": False,
        "productionReady": False,
    }
    assert readiness["externalStateBoundary"]["requiresUserAuthorization"] is True


def test_batch82_strict_decoder_rejects_duplicate_keys_and_non_finite_values(tmp_path):
    duplicate = tmp_path / "duplicate.json"
    duplicate.write_text('{"a": 1, "a": 2}', encoding="utf-8")
    with pytest.raises(ValueError, match="duplicate JSON key"):
        strict_load(duplicate)
    nonfinite = tmp_path / "nonfinite.json"
    nonfinite.write_text('{"a": NaN}', encoding="utf-8")
    with pytest.raises(ValueError, match="non-finite JSON value"):
        strict_load(nonfinite)
