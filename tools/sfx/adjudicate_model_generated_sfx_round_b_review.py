from __future__ import annotations

import argparse
from datetime import datetime, timezone
import importlib.util
import json
from pathlib import Path
from typing import Any

from jsonschema import Draft202012Validator


ROOT = Path(__file__).resolve().parents[2]
DEFAULT_REVIEW = ROOT / "outputs/sfx-batch86/round-b-manual-replay-review-v1"
DEFAULT_EXECUTION = (
    ROOT / "outputs/sfx-batch86/round-b-combined-execution-v1/execution-manifest.json"
)
ROUND_A2_ADJUDICATION = (
    ROOT
    / "outputs/sfx-batch85/round-a2-manual-replay-review-v1/control/post-review-adjudication.json"
)
TASKS = {
    "ui_system_interaction": ("select", "dismiss", "confirm", "error"),
    "game_magic_skill": (
        "charge_release_impact",
        "launch_travel_impact",
        "activation_sustain_collapse",
        "summon_materialize_decay",
    ),
}


def load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot import {path}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


A1 = load_module(
    "batch86_a1_adjudication_helpers",
    ROOT / "tools/sfx/adjudicate_model_generated_sfx_round_a1_review.py",
)
SERVER = load_module(
    "batch86_round_b_review_server",
    ROOT / "tools/sfx/serve_model_generated_sfx_round_b_manual_replay_review.py",
)
BASE = SERVER.MANUAL.BASE


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--review-root", type=Path, default=DEFAULT_REVIEW)
    parser.add_argument("--execution-manifest", type=Path, default=DEFAULT_EXECUTION)
    parser.add_argument("--output-root", type=Path)
    return parser.parse_args()


def validator(name: str) -> Draft202012Validator:
    schema = BASE.strict_bytes((ROOT / "schemas/sfx" / name).read_bytes())
    Draft202012Validator.check_schema(schema)
    return Draft202012Validator(schema)


def validate(name: str, check: Draft202012Validator, value: Any) -> None:
    errors = sorted(check.iter_errors(value), key=lambda error: list(error.path))
    if errors:
        raise ValueError(
            f"{name} schema validation failed: "
            + "; ".join(f"{list(error.path)} {error.message}" for error in errors)
        )


def now_utc() -> str:
    return (
        datetime.now(timezone.utc)
        .isoformat(timespec="milliseconds")
        .replace("+00:00", "Z")
    )


def task_disposition(pass_count: int) -> str:
    if pass_count == 0:
        return "stop_zero_of_three"
    if pass_count < 2:
        return "below_two_of_three"
    return "meets_two_of_three"


def scope_disposition(task_results: list[dict[str, Any]]) -> tuple[str, bool]:
    if any(row["humanHighQualityPassCount"] == 0 for row in task_results):
        return "do_not_advance_round_b_zero_of_three", False
    if not all(row["humanHighQualityPassCount"] >= 2 for row in task_results):
        return "do_not_advance_round_b_below_two_of_three", False
    return "provisional_adapter_candidate_pending_codec_gate", True


def main() -> int:
    arguments = parse_args()
    review_root = arguments.review_root.resolve()
    output_root = (
        arguments.output_root.resolve()
        if arguments.output_root is not None
        else review_root / "control"
    )
    execution_path = arguments.execution_manifest.resolve()
    authority = SERVER.RoundBAuthority(review_root)
    execution_raw = execution_path.read_bytes()
    execution = BASE.strict_bytes(execution_raw)
    delivery_path = review_root / "control/delivery-manifest.json"
    delivery_raw = delivery_path.read_bytes()
    delivery = BASE.strict_bytes(delivery_raw)
    a2_raw = ROUND_A2_ADJUDICATION.read_bytes()
    BASE.strict_bytes(a2_raw)

    if (
        execution.get("expectedSlotCount") != 24
        or execution.get("observedSlotCount") != 24
        or execution.get("technicalCompleteCount") != 23
        or execution.get("failedNonRetryableCount") != 1
        or execution.get("hiddenRetryObserved") is not False
        or len(execution.get("slots", [])) != 24
    ):
        raise ValueError("Round B execution denominator is not closed")
    expected_denominator = {
        "expectedSlotCount": 24,
        "technicalCompleteCount": 23,
        "failedNonRetryableCount": 1,
        "failedNonRetryableSlotIds": ["slot_round_b_medium_dismiss_t4"],
    }
    if delivery.get("fixedRoundDenominator") != expected_denominator:
        raise ValueError("Round B delivery denominator rebound")
    if delivery.get("executionManifestRawSha256") != BASE.sha(execution_raw):
        raise ValueError("Round B execution manifest rebound")
    if delivery.get("roundA2PostReviewAdjudicationRawSha256") != BASE.sha(a2_raw):
        raise ValueError("Round A2 adjudication rebound")

    validators = {
        "public": validator("model-generated-sfx-review-public-envelope.v3.schema.json"),
        "human": validator("model-generated-sfx-review-human-response.v3.schema.json"),
        "sealed": validator("model-generated-sfx-review-sealed-control.v1.schema.json"),
        "outer": validator("model-generated-sfx-review-outer-package.v1.schema.json"),
        "reveal": validator("model-generated-sfx-review-post-reveal.v1.schema.json"),
        "adjudication": validator("model-generated-sfx-round-b-adjudication.v1.schema.json"),
    }
    execution_slots = {row["slotId"]: row for row in execution["slots"]}
    if len(execution_slots) != 24:
        raise ValueError("Round B execution slot IDs are not unique")

    reveal_documents: list[tuple[Path, bytes]] = []
    scope_evidence = []
    candidates = []

    for label in ("ui", "magic"):
        record = authority.scopes[label]
        authority.assert_disk_unchanged(record)
        response_path = record["responsePath"]
        if not response_path.is_file():
            raise FileNotFoundError(f"missing Round B human response: {label}")
        response_raw = response_path.read_bytes()
        response = BASE.strict_bytes(response_raw)
        errors = authority.validate_response(label, response)
        if errors:
            raise ValueError(f"{label} response invalid: {'; '.join(errors)}")
        validate(f"{label} public", validators["public"], record["public"])
        validate(f"{label} human", validators["human"], response)
        validate(f"{label} sealed", validators["sealed"], record["sealed"])
        validate(f"{label} outer", validators["outer"], record["outer"])

        scoped_execution = [
            row for row in execution["slots"] if row["scopeId"] == record["scope"]
        ]
        if len(scoped_execution) != 12:
            raise ValueError(f"{label} execution denominator is not 12")
        if set(record["sealed"]["fixedDenominator"]["slotIds"]) != {
            row["slotId"] for row in scoped_execution
        }:
            raise ValueError(f"{label} sealed/execution denominator rebound")

        mappings = []
        outcomes = []
        reviewed_by_task: dict[str, list[dict[str, Any]]] = {
            task: [] for task in TASKS[record["scope"]]
        }
        for public, control, review in zip(
            record["public"]["items"],
            record["sealed"]["items"],
            response["itemReviews"],
            strict=True,
        ):
            slot = execution_slots.get(control["slotId"])
            if slot is None or (
                slot["status"] != "technical_complete"
                or slot["attemptId"] != control["attemptId"]
                or slot["deliveryFinalSha256"] != control["finalWavSha256"]
                or slot["resultRawSha256"] != control["resultSha256"]
                or slot["seed"] != control["seed"]
                or slot["scopeId"] != record["scope"]
                or slot["taskId"] != public["taskId"]
                or slot["providerId"] != "sa3_medium_post_trained"
            ):
                raise ValueError(
                    f"Round B revealed execution binding failed: {public['blindItemId']}"
                )
            derived = A1.derive_item(review, record["scope"])
            mappings.append(
                {
                    "blindItemId": public["blindItemId"],
                    "role": "unpaired",
                    "attemptId": control["attemptId"],
                    "modelIdentitySha256": control["modelIdentitySha256"],
                    "adapterSha256": None,
                }
            )
            outcomes.append(
                {
                    "blindItemId": public["blindItemId"],
                    "serverDerivedAllRequiredDomainFields": derived[
                        "serverDerivedAllRequiredDomainFields"
                    ],
                    "humanHighQualityPass": derived["humanHighQualityPass"],
                    "reasonCodes": derived["reasonCodes"],
                }
            )
            reviewed_by_task[public["taskId"]].append(
                {
                    "status": "technical_complete_human_reviewed",
                    "trialIndex": slot["trialIndex"],
                    "slotId": slot["slotId"],
                    "blindItemId": public["blindItemId"],
                    "servedWavSha256": public["servedWavSha256"],
                    "humanHighQualityPass": derived["humanHighQualityPass"],
                    "reasonCodes": derived["reasonCodes"],
                    "qualityTier": review["qualityTier"],
                    "decisionConfidence": review["decisionConfidence"],
                    "notes": review["notes"],
                }
            )

        failed_by_task: dict[str, list[dict[str, Any]]] = {
            task: [] for task in TASKS[record["scope"]]
        }
        for slot in scoped_execution:
            if slot["status"] == "failed_non_retryable":
                if (
                    slot.get("humanHighQualityPass") is not False
                    or slot.get("retryAllowed") is not False
                ):
                    raise ValueError(f"failed slot authority rebound: {slot['slotId']}")
                failed_by_task[slot["taskId"]].append(
                    {
                        "status": "failed_non_retryable",
                        "trialIndex": slot["trialIndex"],
                        "slotId": slot["slotId"],
                        "failureClass": slot["failureClass"],
                        "humanHighQualityPass": False,
                        "reasonCodes": ["failed_non_retryable"],
                        "retryAllowed": False,
                    }
                )

        task_results = []
        for task in TASKS[record["scope"]]:
            slot_results = sorted(
                [*reviewed_by_task[task], *failed_by_task[task]],
                key=lambda row: row["trialIndex"],
            )
            if [row["trialIndex"] for row in slot_results] != [3, 4, 5]:
                raise ValueError(f"{label}/{task} trial denominator rebound")
            pass_count = sum(row["humanHighQualityPass"] for row in slot_results)
            task_results.append(
                {
                    "taskId": task,
                    "fixedSlotCount": 3,
                    "reviewedSlotCount": len(reviewed_by_task[task]),
                    "failedNonRetryableCount": len(failed_by_task[task]),
                    "slotResults": slot_results,
                    "humanHighQualityPassCount": pass_count,
                    "roundBTaskDisposition": task_disposition(pass_count),
                }
            )

        disposition, codec_required = scope_disposition(task_results)
        candidate = {
            "providerId": "sa3_medium_post_trained",
            "scopeId": record["scope"],
            "fixedSlotCount": 12,
            "reviewedSlotCount": len(record["public"]["items"]),
            "failedNonRetryableCount": sum(
                row["status"] == "failed_non_retryable" for row in scoped_execution
            ),
            "taskResults": task_results,
            "roundBHumanHighQualityPassCount": sum(
                row["humanHighQualityPassCount"] for row in task_results
            ),
            "zeroPassTaskIds": [
                row["taskId"]
                for row in task_results
                if row["humanHighQualityPassCount"] == 0
            ],
            "allTasksMeetTwoOfThree": all(
                row["humanHighQualityPassCount"] >= 2 for row in task_results
            ),
            "roundBDisposition": disposition,
            "codecGateRequired": codec_required,
            "adapterTrainingAuthorized": False,
        }
        candidates.append(candidate)

        reveal = {
            "contract": "timbre_model_generated_sfx_review_post_reveal_v1",
            "revealReceiptId": f"post_review_reveal_batch86_{label}_round_b_v1",
            "reviewSessionId": record["public"]["reviewSessionId"],
            "outerPackageCanonicalSha256": BASE.sha(
                BASE.canonical_bytes(record["outer"])
            ),
            "humanResponseRawSha256": BASE.sha(response_raw),
            "humanResponseCanonicalSha256": BASE.sha(BASE.canonical_bytes(response)),
            "revealedControlRawSha256": BASE.sha(record["sealedRaw"]),
            "revealedControlCanonicalSha256": BASE.sha(
                BASE.canonical_bytes(record["sealed"])
            ),
            "sealedControlRawCommitmentSha256": BASE.sha(record["sealedRaw"]),
            "generatedAfterHumanResponse": True,
            "itemMappings": mappings,
            "derivedItemOutcomes": outcomes,
            "pairAdjudications": [],
            "authority": {
                "qualificationGranted": False,
                "productionReachable": False,
                "productionReady": False,
            },
        }
        validate(f"{label} reveal", validators["reveal"], reveal)
        reveal_raw = BASE.pretty_bytes(reveal)
        reveal_documents.append((output_root / label / "post-review-reveal.json", reveal_raw))
        scope_evidence.append(
            {
                "label": label,
                "scopeId": record["scope"],
                "reviewSessionId": record["public"]["reviewSessionId"],
                "reviewItemCount": len(record["public"]["items"]),
                "fixedSlotCount": 12,
                "publicEnvelopeRawSha256": BASE.sha(record["publicRaw"]),
                "outerPackageRawSha256": BASE.sha(record["outerRaw"]),
                "sealedControlRawSha256": BASE.sha(record["sealedRaw"]),
                "humanResponseRawSha256": BASE.sha(response_raw),
                "humanResponseCanonicalSha256": BASE.sha(
                    BASE.canonical_bytes(response)
                ),
                "postReviewRevealRawSha256": BASE.sha(reveal_raw),
            }
        )

    provisional = [
        row["scopeId"]
        for row in candidates
        if row["roundBDisposition"]
        == "provisional_adapter_candidate_pending_codec_gate"
    ]
    adjudication = {
        "contract": "timbre_model_generated_sfx_round_b_adjudication_v1",
        "adjudicationId": "model_generated_sfx_round_b_batch86_adjudication_v1",
        "adjudicatedAtUtc": now_utc(),
        "roundA2AdjudicationRawSha256": BASE.sha(a2_raw),
        "roundBExecutionManifestRawSha256": BASE.sha(execution_raw),
        "roundBDeliveryManifestRawSha256": BASE.sha(delivery_raw),
        "reviewProtocolId": "manual_single_play_replay_unbounded_v1",
        "scopeEvidence": scope_evidence,
        "scopedCandidates": candidates,
        "provisionalAdapterCandidateScopes": provisional,
        "authority": {
            "additionalRoundBGenerationAuthorized": False,
            "codecGateAuthorized": False,
            "baseCheckpointDownloadAuthorized": False,
            "trainingAuthorized": False,
            "qualificationGranted": False,
            "productionReachable": False,
            "productionReady": False,
        },
    }
    validate("Round B adjudication", validators["adjudication"], adjudication)
    adjudication_path = output_root / "post-review-adjudication.json"
    documents = [
        *reveal_documents,
        (adjudication_path, BASE.pretty_bytes(adjudication)),
    ]
    for path, _ in documents:
        if path.exists():
            raise FileExistsError(f"Round B post-review evidence is write-once: {path}")
    for path, raw in documents:
        BASE.write_response_once(path, raw)
    print(
        json.dumps(
            {
                "adjudicationPath": str(adjudication_path),
                "adjudicationRawSha256": BASE.sha(adjudication_path.read_bytes()),
                "scopes": [
                    {
                        "scopeId": row["scopeId"],
                        "passCount": row["roundBHumanHighQualityPassCount"],
                        "zeroPassTaskIds": row["zeroPassTaskIds"],
                        "disposition": row["roundBDisposition"],
                    }
                    for row in candidates
                ],
                "provisionalAdapterCandidateScopes": provisional,
            },
            ensure_ascii=False,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
