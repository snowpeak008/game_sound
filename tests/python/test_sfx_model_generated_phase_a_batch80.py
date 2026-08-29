from __future__ import annotations

from hashlib import sha256
import json
from pathlib import Path

from jsonschema import Draft202012Validator
import pytest


ROOT = Path(__file__).resolve().parents[2]

PAIRS = (
    (
        "schemas/sfx/model-generated-sfx-ui-domain-plan.v1.schema.json",
        "schemas/sfx/qualification/model-generated-sfx-ui-domain-plan.v1.json",
    ),
    (
        "schemas/sfx/model-generated-sfx-magic-domain-plan.v1.schema.json",
        "schemas/sfx/qualification/model-generated-sfx-magic-domain-plan.v1.json",
    ),
    (
        "schemas/sfx/model-generated-sfx-benchmark-suite.v1.schema.json",
        "schemas/sfx/qualification/model-generated-sfx-round-ab-benchmark-suite.v1.json",
    ),
    (
        "schemas/sfx/model-generated-sfx-phase-a-dossier.v1.schema.json",
        "outputs/sfx-batch80/model-generated-sfx-phase-a-v1/phase-a-dossier.json",
    ),
)

EXPECTED_OBSERVATION_IDS = frozenset(
    {
        "small6b_ui",
        "small6b_impact",
        "small6b_foley",
        "small6b_forest_ambience",
        "small6b_machine_room",
        "small6c_automatic_search",
        "medium20_ceramic_mug",
        "medium20_electric_arc",
        "medium20_pine_wind",
        "medium20_can_crush",
        "moss12_magic",
        "moss12_ui",
        "moss12_ambience",
        "dflow11_magic",
        "dflow11_ui",
        "dflow11_ambience",
        "dflow12_magic",
        "dflow12_ui",
        "dflow12_ambience",
        "dflow13_magic",
        "dflow13_ui",
        "dflow13_ambience",
        "flow13_magic",
        "flow13_ui",
        "flow13_ambience",
        "tango18_strict_foley",
        "tango18_footsteps",
        "tango18_wood_fire",
        "tango18_arcane_field",
        "batch71_chip_retro_root",
        "batch72_three_roots",
        "medium73_ui_exit",
        "medium74_ui_exit_simple",
        "medium75_ui_exit_ring",
        "medium76_ui_exit_withdraw",
        "medium77_ui_exit_slide",
        "medium78_ui_exit_natural",
        "medium79_official_hihat",
    }
)


def strict_pairs(pairs: list[tuple[str, object]]) -> dict[str, object]:
    result: dict[str, object] = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON key: {key}")
        result[key] = value
    return result


def strict_json(path: str) -> dict:
    raw = (ROOT / path).read_bytes()
    text = raw.decode("utf-8", errors="strict")
    assert not text.startswith("\ufeff")
    return json.loads(
        text,
        object_pairs_hook=strict_pairs,
        parse_constant=lambda value: (_ for _ in ()).throw(ValueError(f"non-finite value: {value}")),
    )


def raw_sha(path: str) -> str:
    return sha256((ROOT / path).read_bytes()).hexdigest()


@pytest.mark.parametrize(("schema_path", "instance_path"), PAIRS)
def test_batch80_strict_schema_instances(schema_path: str, instance_path: str) -> None:
    schema = strict_json(schema_path)
    instance = strict_json(instance_path)
    Draft202012Validator.check_schema(schema)
    errors = sorted(Draft202012Validator(schema).iter_errors(instance), key=lambda error: list(error.path))
    assert not errors, [(list(error.path), error.message) for error in errors]


def test_batch80_strict_decoder_rejects_duplicate_keys() -> None:
    with pytest.raises(ValueError, match="duplicate JSON key"):
        json.loads('{"contract":"a","contract":"b"}', object_pairs_hook=strict_pairs)


@pytest.mark.parametrize(("schema_path", "instance_path"), PAIRS)
def test_batch80_schemas_reject_unknown_top_level_fields(schema_path: str, instance_path: str) -> None:
    schema = strict_json(schema_path)
    instance = strict_json(instance_path)
    instance["unexpectedBatch80Field"] = True
    errors = list(Draft202012Validator(schema).iter_errors(instance))
    assert any(error.validator == "additionalProperties" for error in errors)


def test_batch80_dossier_evidence_and_no_action_boundaries() -> None:
    dossier = strict_json("outputs/sfx-batch80/model-generated-sfx-phase-a-v1/phase-a-dossier.json")
    assert raw_sha(dossier["sourcePlan"]["path"]) == dossier["sourcePlan"]["rawSha256"]
    for artifact in dossier["benchmarkArtifacts"]:
        assert raw_sha(artifact["path"]) == artifact["rawSha256"]
    assert dossier["operationCounters"] == {
        "downloadCount": 0,
        "modelInvocationCount": 0,
        "generatedAudioCount": 0,
        "trainingRunCount": 0,
        "productionMutationCount": 0,
    }
    assert set(dossier["authority"].values()) == {False}


def test_batch80_inventory_keeps_checkpoint_roles_and_physical_state_separate() -> None:
    dossier = strict_json("outputs/sfx-batch80/model-generated-sfx-phase-a-v1/phase-a-dossier.json")
    models = {entry["modelId"]: entry for entry in dossier["modelInventory"]}
    assert models["sa3_medium_post_trained"]["physicalState"] == "verified_present"
    assert models["sa3_small_sfx_post_trained"]["physicalState"] == "verified_present"
    assert models["sa3_medium_base"]["physicalState"] == "missing"
    assert models["sa3_small_sfx_base"]["physicalState"] == "missing"
    assert models["sa3_medium_base"]["identity"]["observedModelSha256"] is None
    assert models["sa3_small_sfx_base"]["identity"]["observedModelSha256"] is None
    assert models["sa3_medium_base"]["identity"]["textEncoderSha256"] is None
    assert models["sa3_small_sfx_base"]["identity"]["textEncoderSha256"] is None
    assert models["sa3_medium_post_trained"]["identity"]["closureLevel"] == "core_weights_only"
    assert models["sa3_medium_post_trained"]["identity"]["closureComplete"] is False
    assert models["sa3_small_sfx_post_trained"]["identity"]["closureLevel"] == "core_weights_only"
    assert models["sa3_small_sfx_post_trained"]["identity"]["closureComplete"] is False
    assert models["woosh_flow_public_v1_historical"]["physicalState"] == "removed"
    assert models["moss_soundeffect_v2_historical"]["physicalState"] == "incomplete_ref_only"
    assert models["moss_soundeffect_v2_historical"]["runnableAssetsPresent"] is False
    assert models["stable_audio_open_1_0"]["qualificationStatus"] == "missing"
    assert models["audioldm_s_full_v2"]["qualificationStatus"] == "missing"


def _json_pointer(value: object, pointer: str) -> object:
    current = value
    for token in pointer.lstrip("/").split("/"):
        decoded = token.replace("~1", "/").replace("~0", "~")
        if isinstance(current, list):
            current = current[int(decoded)]
        else:
            assert isinstance(current, dict)
            current = current[decoded]
    return current


def _common_human_labels(decision: dict[str, object]) -> dict[str, object]:
    return {
        "semanticIdentity": decision["semantic_identity"],
        "eventStructure": decision["event_structure"],
        "comfort": decision["timbre_comfort"],
        "productionUsable": decision["production_usable"],
    }


def _review_labels_by_wav(manifest_path: str, response_path: str) -> dict[str, dict[str, object]]:
    manifest = strict_json(manifest_path)
    response = strict_json(response_path)
    assert manifest["package_id"] == response["package_id"]
    labels: dict[str, dict[str, object]] = {}
    if "items" in manifest:
        decisions = {entry["token"]: entry for entry in response["decisions"]}
        for item in manifest["items"]:
            labels[item["audio_sha256"]] = _common_human_labels(decisions[item["token"]])
        return labels

    decisions = {entry["pair_id"]: entry for entry in response["decisions"]}
    for pair in manifest["pairs"]:
        decision = decisions[pair["pair_id"]]
        for variant in pair["variants"]:
            labels[variant["sha256"]] = _common_human_labels(decision["variants"][variant["side"]])
    return labels


def test_batch80_model_closures_bind_evidence_and_runtime_artifact_arrays() -> None:
    dossier = strict_json("outputs/sfx-batch80/model-generated-sfx-phase-a-v1/phase-a-dossier.json")
    models = {entry["modelId"]: entry for entry in dossier["modelInventory"]}
    for model in models.values():
        identity = model["identity"]
        evidence = identity["closureEvidence"]
        if evidence is None:
            assert identity["closureLevel"] == "none"
            assert identity["artifacts"] == []
            continue
        assert raw_sha(evidence["path"]) == evidence["rawSha256"]
        assert identity["artifacts"]
        assert len({item["role"] for item in identity["artifacts"]}) == len(identity["artifacts"])
        if identity["closureComplete"]:
            assert identity["mechanicallyCarriesArtifacts"] is True
            manifest = strict_json(evidence["path"])
            manifest_artifacts = [
                {
                    "path": item.get("path", item.get("relativePath")),
                    "bytes": item["bytes"],
                    "sha256": item["sha256"],
                }
                for item in _json_pointer(manifest, identity["artifactArrayPointer"])
            ]
            expected = [
                {"path": item["path"], "bytes": item["bytes"], "sha256": item["sha256"]}
                for item in identity["artifacts"]
            ]
            assert manifest_artifacts == expected

    medium = models["sa3_medium_post_trained"]["identity"]
    medium_evidence = strict_json(medium["closureEvidence"]["path"])
    assert medium_evidence["model_sha256"] == medium["artifacts"][0]["sha256"]
    assert medium_evidence["t5_sha256"] == medium["artifacts"][1]["sha256"]
    small = models["sa3_small_sfx_post_trained"]["identity"]
    small_evidence = strict_json(small["closureEvidence"]["path"])
    assert small_evidence["model"]["model_sha256"] == small["artifacts"][0]["sha256"]
    assert small_evidence["model"]["t5_sha256"] == small["artifacts"][1]["sha256"]


def test_batch80_download_decisions_cover_inventory_without_mixing_archive_and_runtime_artifacts() -> None:
    dossier = strict_json("outputs/sfx-batch80/model-generated-sfx-phase-a-v1/phase-a-dossier.json")
    models = {entry["modelId"]: entry for entry in dossier["modelInventory"]}
    decisions = {entry["candidateId"]: entry for entry in dossier["downloadDecisions"]}
    assert decisions.keys() == models.keys()
    for model_id, model in models.items():
        artifacts = model["identity"]["artifacts"]
        expected_bytes = sum(item["bytes"] for item in artifacts) if artifacts else None
        assert decisions[model_id]["runtimeArtifactBytes"] == expected_bytes
    assert decisions["woosh_flow_public_v1_historical"]["downloadArchiveBytes"] == 1253883744
    assert all(
        entry["downloadArchiveBytes"] is None
        for model_id, entry in decisions.items()
        if model_id != "woosh_flow_public_v1_historical"
    )


def test_batch80_history_does_not_invent_current_human_passes() -> None:
    dossier = strict_json("outputs/sfx-batch80/model-generated-sfx-phase-a-v1/phase-a-dossier.json")
    observations = dossier["historicalObservations"]
    observation_ids = [entry["observationId"] for entry in observations]
    assert len(observations) == 38
    assert len(set(observation_ids)) == 38
    assert set(observation_ids) == EXPECTED_OBSERVATION_IDS
    assert all(entry["currentHighQualityPass"] is False for entry in observations)
    assert all(entry["qualificationGranted"] is False for entry in observations)
    assert any(entry["reviewState"] == "human_reject_report_attested" for entry in observations)
    assert any(entry["reviewState"] == "human_legacy_pass" for entry in observations)
    assert any(entry["reviewState"] == "human_legacy_mixed" for entry in observations)
    assert any(entry["reviewState"] == "unadjudicated" for entry in observations)
    for entry in observations:
        assert raw_sha(entry["evidence"]["path"]) == entry["evidence"]["rawSha256"]
        assert entry["trainingLabelEligible"] is False
        for artifact in entry["artifactBindings"]:
            assert raw_sha(artifact["path"]) == artifact["rawSha256"]
        if entry["responsePresent"]:
            assert entry["responseEvidence"] is not None
            assert raw_sha(entry["responseEvidence"]["path"]) == entry["responseEvidence"]["rawSha256"]
        else:
            assert entry["responseEvidence"] is None


def test_batch73_through_batch79_observation_snapshot_binds_generated_and_audition_bytes() -> None:
    dossier = strict_json("outputs/sfx-batch80/model-generated-sfx-phase-a-v1/phase-a-dossier.json")
    observations = {
        entry["batchId"]: entry
        for entry in dossier["historicalObservations"]
        if entry["batchId"] in {f"batch{batch}" for batch in range(73, 80)}
    }
    assert observations.keys() == {f"batch{batch}" for batch in range(73, 80)}
    for observation in observations.values():
        assert observation["reviewState"] == "unadjudicated"
        assert observation["responsePresent"] is False
        assert observation["responseEvidence"] is None
        paths = {entry["path"] for entry in observation["artifactBindings"]}
        assert any(path.endswith(".request.json") for path in paths)
        assert any(path.endswith(".result.json") for path in paths)
        assert any(path.endswith(".mastering.json") for path in paths)
        assert any(path.endswith(".raw.wav") for path in paths)
        assert any(path.endswith(".wav") and not path.endswith(".raw.wav") for path in paths)
        assert len(observation["candidateWavSha256s"]) == 1


def test_batch80_review_states_follow_normalized_direct_usable_counts() -> None:
    dossier = strict_json("outputs/sfx-batch80/model-generated-sfx-phase-a-v1/phase-a-dossier.json")
    observations = {entry["observationId"]: entry for entry in dossier["historicalObservations"]}
    for entry in observations.values():
        normalized = entry["normalizedDirectUsableCount"]
        state = entry["reviewState"]
        if state in {"technical_only", "unadjudicated", "missing"}:
            assert normalized is None
            continue
        assert isinstance(normalized, int)
        assert 0 <= normalized <= entry["sampleCount"]
        if state in {"human_reject", "human_reject_report_attested"}:
            assert normalized == 0
        elif state == "human_legacy_mixed":
            assert 0 < normalized < entry["sampleCount"]
        elif state == "human_legacy_pass":
            assert normalized == entry["sampleCount"]

        if entry["usableCountBasis"] in {
            "report_attested_human_usable",
            "legacy_direct_production_usable",
            "current_direct_production_usable",
        }:
            assert entry["usableCount"] == normalized

    assert observations["dflow11_ui"]["reviewState"] == "human_legacy_mixed"
    strict_foley = observations["tango18_strict_foley"]
    assert strict_foley["usableCount"] == 1
    assert strict_foley["usableCountBasis"] == "legacy_ambiguous_off_target_source_layer"
    assert strict_foley["normalizedDirectUsableCount"] == 0
    assert strict_foley["reviewState"] == "human_reject"
    for batch in (11, 12, 13):
        for domain in ("magic", "ui", "ambience"):
            entry = observations[f"dflow{batch}_{domain}"]
            assert entry["sameBytesHumanLabelConflict"] is True
            assert entry["trainingLabelEligible"] is False
            assert entry["candidateWavSha256s"]
    assert observations["dflow12_magic"]["candidateWavSha256s"] == observations["dflow13_magic"]["candidateWavSha256s"]
    assert observations["dflow12_ui"]["candidateWavSha256s"] == observations["dflow13_ui"]["candidateWavSha256s"]
    assert observations["dflow12_ambience"]["candidateWavSha256s"] == observations["dflow13_ambience"]["candidateWavSha256s"]
    assert observations["tango18_footsteps"]["domain"] == "foley"
    assert observations["tango18_wood_fire"]["domain"] == "ambience"
    assert observations["tango18_arcane_field"]["domain"] == "magic"
    assert "tango18_category_probe" not in observations


def test_batch80_dflow_same_byte_conflicts_are_derived_from_bound_reviews() -> None:
    dossier = strict_json("outputs/sfx-batch80/model-generated-sfx-phase-a-v1/phase-a-dossier.json")
    sources = {
        "batch11": (
            "outputs/sfx-batch11/woosh-dflow-basic-acceptance-review-v1/review-manifest.json",
            "outputs/sfx-batch11/woosh-dflow-basic-acceptance-review-v1/human-response.json",
        ),
        "batch12": (
            "outputs/sfx-batch12/provider-blind-direct-comparison-review-v1/review-manifest.json",
            "outputs/sfx-batch12/provider-blind-direct-comparison-review-v1/human-response.json",
        ),
        "batch13": (
            "outputs/sfx-batch13/model-blind-six-review-v1/review-manifest.json",
            "outputs/sfx-batch13/model-blind-six-review-v1/human-response.json",
        ),
    }
    labels_by_batch = {
        batch_id: _review_labels_by_wav(manifest_path, response_path)
        for batch_id, (manifest_path, response_path) in sources.items()
    }
    shared_wavs = set.intersection(*(set(labels) for labels in labels_by_batch.values()))
    assert len(shared_wavs) == 6
    fields = ("semanticIdentity", "eventStructure", "comfort", "productionUsable")
    derived_conflicts = {
        wav_sha: {
            field
            for field in fields
            if len({labels_by_batch[batch_id][wav_sha][field] for batch_id in sources}) > 1
        }
        for wav_sha in shared_wavs
    }
    derived_conflicts = {wav_sha: changed for wav_sha, changed in derived_conflicts.items() if changed}
    assert len(derived_conflicts) == 5

    conflicts = {entry["wavSha256"]: entry for entry in dossier["sameBytesLabelConflicts"]}
    assert conflicts.keys() == derived_conflicts.keys()
    for wav_sha, conflict in conflicts.items():
        assert set(conflict["conflictFields"]) == derived_conflicts[wav_sha]
        assert conflict["disposition"] == "exclude_from_calibration_preference_and_training"
        adjudications = {entry["batchId"]: entry for entry in conflict["adjudications"]}
        assert adjudications.keys() == sources.keys()
        for batch_id, adjudication in adjudications.items():
            manifest_evidence = adjudication["reviewManifest"]
            response_evidence = adjudication["responseEvidence"]
            assert raw_sha(manifest_evidence["path"]) == manifest_evidence["rawSha256"]
            assert raw_sha(response_evidence["path"]) == response_evidence["rawSha256"]
            assert (manifest_evidence["path"], response_evidence["path"]) == sources[batch_id]

            manifest = strict_json(manifest_evidence["path"])
            response = strict_json(response_evidence["path"])
            assert manifest["package_id"] == adjudication["packageId"]
            assert response["package_id"] == adjudication["packageId"]
            manifest_item = _json_pointer(manifest, adjudication["manifestLocator"])
            response_item = _json_pointer(response, adjudication["responseLocator"])
            assert isinstance(manifest_item, dict)
            assert isinstance(response_item, dict)
            assert manifest_item.get("audio_sha256", manifest_item.get("sha256")) == wav_sha
            assert _common_human_labels(response_item) == adjudication["labels"]
            assert adjudication["labels"] == labels_by_batch[batch_id][wav_sha]


def test_batch80_benchmark_has_no_prompt_model_seed_or_absolute_path() -> None:
    suite = strict_json("schemas/sfx/qualification/model-generated-sfx-round-ab-benchmark-suite.v1.json")
    forbidden_keys = {"prompt", "negativePrompt", "negative_prompt", "seed", "modelId", "modelIdentity", "providerId", "audioFile", "outputPath"}

    def walk(value: object) -> None:
        if isinstance(value, dict):
            assert forbidden_keys.isdisjoint(value)
            for child in value.values():
                walk(child)
        elif isinstance(value, list):
            for child in value:
                walk(child)
        elif isinstance(value, str):
            assert not (len(value) >= 3 and value[1:3] in {":\\", ":/"})

    walk(suite)


def test_batch80_catalog_semantics_are_not_aliased() -> None:
    suite = strict_json("schemas/sfx/qualification/model-generated-sfx-round-ab-benchmark-suite.v1.json")
    items = {item["taskId"]: item for item in suite["items"]}
    assert items["select"]["catalogBinding"]["slotId"] == "select"
    assert items["dismiss"]["catalogBinding"]["slotId"] == "dismiss"
    assert items["confirm"]["catalogBinding"]["slotId"] == "confirm_light"
    assert items["error"]["catalogBinding"] is None
    assert items["error"]["catalogGapCode"] == "pure_error_slot_absent"
    assert all(item["catalogBinding"] is None for item in suite["items"][4:])
    assert all(item["catalogGapCode"] == "non_system_skill_domain" for item in suite["items"][4:])
