from __future__ import annotations

from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path

from jsonschema import Draft202012Validator
import pytest


ROOT = Path(__file__).resolve().parents[2]
FIXTURE = ROOT / "tests/fixtures/sfx/model-generated-sfx-phase-b-review-v1"

CONTRACTS = (
    ("model-generated-sfx-attempt-ledger.v1.schema.json", "attempt-succeeded.json"),
    ("model-generated-sfx-inference-start-record.v1.schema.json", "inference-start-record.json"),
    ("model-generated-sfx-result.v1.schema.json", "result-technical.json"),
    ("model-generated-sfx-training-run.v1.schema.json", "training-run-planned.json"),
    ("model-generated-sfx-adapter-manifest.v1.schema.json", "adapter-manifest-planned.json"),
    ("model-generated-sfx-level-match-receipt.v1.schema.json", "level-match-receipt.json"),
    ("model-generated-sfx-review-public-envelope.v1.schema.json", "public-listener-envelope.json"),
    ("model-generated-sfx-review-sealed-control.v1.schema.json", "sealed-pre-review-control.json"),
    ("model-generated-sfx-review-outer-package.v1.schema.json", "outer-review-package.json"),
    ("model-generated-sfx-review-human-response.v1.schema.json", "human-response.json"),
    ("model-generated-sfx-review-post-reveal.v1.schema.json", "post-review-reveal.json"),
)

PUBLIC_SECRET_KEYS = {
    "modelId",
    "modelIdentity",
    "adapterId",
    "adapterSha256",
    "prompt",
    "promptSha256",
    "seed",
    "path",
    "outputPath",
    "runtimeId",
    "runtimeSha256",
    "datasetId",
    "datasetSha256",
    "trainingRunId",
    "machineScore",
    "machineReceiptSha256",
}


def strict_pairs(pairs: list[tuple[str, object]]) -> dict[str, object]:
    result: dict[str, object] = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON key: {key}")
        result[key] = value
    return result


def strict_bytes(raw: bytes) -> dict:
    text = raw.decode("utf-8", errors="strict")
    assert not text.startswith("\ufeff")
    return json.loads(
        text,
        object_pairs_hook=strict_pairs,
        parse_constant=lambda value: (_ for _ in ()).throw(ValueError(f"non-finite value: {value}")),
    )


def strict_json(path: Path) -> dict:
    return strict_bytes(path.read_bytes())


def canonical_sha(value: object) -> str:
    payload = json.dumps(
        value,
        ensure_ascii=False,
        sort_keys=True,
        separators=(",", ":"),
    ).encode("utf-8")
    return sha256(payload).hexdigest()


def raw_sha(path: Path) -> str:
    return sha256(path.read_bytes()).hexdigest()


@pytest.mark.parametrize(("schema_name", "fixture_name"), CONTRACTS)
def test_batch81_schemas_are_strict_and_accept_frozen_fixtures(
    schema_name: str, fixture_name: str
) -> None:
    schema = strict_json(ROOT / "schemas/sfx" / schema_name)
    instance = strict_json(FIXTURE / fixture_name)
    Draft202012Validator.check_schema(schema)
    errors = sorted(
        Draft202012Validator(schema).iter_errors(instance),
        key=lambda error: list(error.path),
    )
    assert not errors, [(list(error.path), error.message) for error in errors]


@pytest.mark.parametrize(("schema_name", "fixture_name"), CONTRACTS)
def test_batch81_schemas_reject_unknown_top_level_fields(
    schema_name: str, fixture_name: str
) -> None:
    schema = strict_json(ROOT / "schemas/sfx" / schema_name)
    instance = strict_json(FIXTURE / fixture_name)
    instance["unexpectedBatch81Field"] = True
    errors = list(Draft202012Validator(schema).iter_errors(instance))
    assert any(error.validator == "additionalProperties" for error in errors)


def test_batch81_strict_decoder_rejects_duplicate_keys_and_non_finite_values() -> None:
    with pytest.raises(ValueError, match="duplicate JSON key"):
        strict_bytes(b'{"contract":"a","contract":"b"}')
    with pytest.raises(ValueError, match="non-finite value"):
        strict_bytes(b'{"value":NaN}')


def test_batch81_review_dag_raw_and_canonical_hashes_close_without_cycle() -> None:
    public_path = FIXTURE / "public-listener-envelope.json"
    control_path = FIXTURE / "sealed-pre-review-control.json"
    outer_path = FIXTURE / "outer-review-package.json"
    human_path = FIXTURE / "human-response.json"
    reveal_path = FIXTURE / "post-review-reveal.json"
    level_path = FIXTURE / "level-match-receipt.json"
    public = strict_json(public_path)
    control = strict_json(control_path)
    outer = strict_json(outer_path)
    human = strict_json(human_path)
    reveal = strict_json(reveal_path)
    level = strict_json(level_path)

    assert outer["publicEnvelopeCanonicalSha256"] == canonical_sha(public)
    assert outer["sealedControlCanonicalSha256"] == canonical_sha(control)
    assert outer["sealedControlRawCommitmentSha256"] == raw_sha(control_path)
    assert outer["reviewSessionNonceSha256"] == sha256(
        human["reviewSessionNonce"].encode("utf-8")
    ).hexdigest()
    assert human["outerPackageCanonicalSha256"] == canonical_sha(outer)
    assert human["publicEnvelopeCanonicalSha256"] == canonical_sha(public)
    assert human["sealedControlRawCommitmentSha256"] == raw_sha(control_path)
    assert reveal["outerPackageCanonicalSha256"] == canonical_sha(outer)
    assert reveal["humanResponseRawSha256"] == raw_sha(human_path)
    assert reveal["humanResponseCanonicalSha256"] == canonical_sha(human)
    assert reveal["revealedControlRawSha256"] == raw_sha(control_path)
    assert reveal["revealedControlCanonicalSha256"] == canonical_sha(control)
    assert reveal["sealedControlRawCommitmentSha256"] == raw_sha(control_path)
    assert control["containsHumanFields"] is False
    assert control["containsOuterPackageBinding"] is False
    assert reveal["generatedAfterHumanResponse"] is True
    assert public["orderPlanCommitmentSha256"] == control["balancePlan"]["planSha256"]

    level_hash = raw_sha(level_path)
    assert {pair["levelMatchTransformReceiptSha256"] for pair in public["pairs"]} == {level_hash}
    assert {pair["levelMatchTransformReceiptSha256"] for pair in control["pairs"]} == {level_hash}
    assert {pair["levelMatchTransformReceiptSha256"] for pair in human["pairDecisions"]} == {level_hash}

    public_items = {item["blindItemId"]: item for item in public["items"]}
    public_pair = public["pairs"][0]
    response_pair = human["pairDecisions"][0]
    assert level["left"]["inputWavSha256"] == public_items["blind_item_left"]["servedWavSha256"]
    assert level["right"]["inputWavSha256"] == public_items["blind_item_right"]["servedWavSha256"]
    assert level["left"]["outputWavSha256"] == public_pair["leftLevelMatchedWavSha256"]
    assert level["right"]["outputWavSha256"] == public_pair["rightLevelMatchedWavSha256"]
    assert response_pair["leftLevelMatchedWavSha256"] == public_pair["leftLevelMatchedWavSha256"]
    assert response_pair["rightLevelMatchedWavSha256"] == public_pair["rightLevelMatchedWavSha256"]


def test_batch81_public_envelope_contains_no_hidden_model_or_training_identity() -> None:
    public = strict_json(FIXTURE / "public-listener-envelope.json")

    def walk(value: object) -> None:
        if isinstance(value, dict):
            assert PUBLIC_SECRET_KEYS.isdisjoint(value)
            for child in value.values():
                walk(child)
        elif isinstance(value, list):
            for child in value:
                walk(child)

    walk(public)


def test_batch81_source_only_fixtures_never_grant_generation_training_or_production() -> None:
    forbidden_true_keys = {
        "generationAuthorized",
        "trainingAuthorized",
        "qualificationGranted",
        "productionReachable",
        "productionReady",
        "selfQualificationAllowed",
        "productionQualificationGranted",
    }

    def walk(value: object) -> None:
        if isinstance(value, dict):
            for key, child in value.items():
                if key in forbidden_true_keys:
                    assert child is False, key
                walk(child)
        elif isinstance(value, list):
            for child in value:
                walk(child)

    for _, fixture_name in CONTRACTS:
        walk(strict_json(FIXTURE / fixture_name))


def test_batch81_result_and_adapter_bind_attempt_and_training_identity() -> None:
    attempt = strict_json(FIXTURE / "attempt-succeeded.json")
    inference_start_path = FIXTURE / "inference-start-record.json"
    inference_start = strict_json(inference_start_path)
    result = strict_json(FIXTURE / "result-technical.json")
    training = strict_json(FIXTURE / "training-run-planned.json")
    adapter = strict_json(FIXTURE / "adapter-manifest-planned.json")
    assert result["attemptId"] == attempt["attemptId"]
    assert attempt["fsyncReceipt"]["writeAheadRecordRawSha256"] == raw_sha(inference_start_path)
    assert inference_start["attemptId"] == attempt["attemptId"]
    assert inference_start["requestClosureSha256"] == attempt["requestClosureSha256"]
    assert inference_start["runtimeClosureSha256"] == attempt["runtimeClosureSha256"]
    assert inference_start["seed"] == attempt["seed"]
    assert result["requestFingerprint"] == attempt["requestFingerprint"]
    assert result["requestClosureSha256"] == attempt["requestClosureSha256"]
    assert result["runtimeClosureSha256"] == attempt["runtimeClosureSha256"]
    assert result["seed"] == attempt["seed"]
    assert [stage["stage"] for stage in result["stages"]] == [
        "model_native_raw",
        "delivery_input_48000",
        "delivery_final",
    ]
    assert len({stage["sha256"] for stage in result["stages"]}) == 3

    assert adapter["trainingRunId"] == training["trainingRunId"]
    assert adapter["trainingRunSha256"] == canonical_sha(training)
    assert adapter["trainingParent"]["checkpointId"] == training["trainingParent"]["checkpointId"]
    assert adapter["inferenceHost"]["checkpointId"] == training["inferenceHost"]["checkpointId"]
    assert training["trainingParent"]["checkpointId"] != training["inferenceHost"]["checkpointId"]
    assert adapter["externalQualificationReceiptSha256"] is None


def test_batch81_nested_unknown_fields_are_rejected_fail_closed() -> None:
    schema = strict_json(
        ROOT / "schemas/sfx/model-generated-sfx-review-public-envelope.v1.schema.json"
    )
    instance = strict_json(FIXTURE / "public-listener-envelope.json")
    mutated = deepcopy(instance)
    mutated["items"][0]["hiddenModelName"] = "must_not_be_public"
    errors = list(Draft202012Validator(schema).iter_errors(mutated))
    assert any(error.validator == "additionalProperties" for error in errors)


def test_batch81_timestamp_schema_rejects_out_of_range_components() -> None:
    schema = strict_json(
        ROOT / "schemas/sfx/model-generated-sfx-review-human-response.v1.schema.json"
    )
    instance = strict_json(FIXTURE / "human-response.json")
    instance["reviewer"]["reviewedAtUtc"] = "2026-13-25T08:00:00.000Z"
    assert list(Draft202012Validator(schema).iter_errors(instance))
