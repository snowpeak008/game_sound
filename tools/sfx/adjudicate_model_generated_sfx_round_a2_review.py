from __future__ import annotations

import argparse
from datetime import datetime, timezone
import importlib.util
import json
from pathlib import Path
from typing import Any

from jsonschema import Draft202012Validator


ROOT = Path(__file__).resolve().parents[2]
DEFAULT_REVIEW = ROOT / "outputs/sfx-batch85/round-a2-manual-replay-review-v1"
DEFAULT_EXECUTION = ROOT / "outputs/sfx-batch85/round-a2-sa3-medium-v1/execution-manifest.json"
A1_ADJUDICATION = ROOT / "outputs/sfx-batch84/round-a1-manual-replay-review-v3/control/post-review-adjudication.json"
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
    "batch85_a1_adjudication_helpers",
    ROOT / "tools/sfx/adjudicate_model_generated_sfx_round_a1_review.py",
)
SERVER = load_module(
    "batch85_a2_review_server",
    ROOT / "tools/sfx/serve_model_generated_sfx_round_a2_manual_replay_review.py",
)
BASE = SERVER.MANUAL.BASE


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--review-root", type=Path, default=DEFAULT_REVIEW)
    parser.add_argument("--execution-manifest", type=Path, default=DEFAULT_EXECUTION)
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
    return datetime.now(timezone.utc).isoformat(timespec="milliseconds").replace("+00:00", "Z")


def main() -> int:
    arguments = parse_args()
    review_root = arguments.review_root.resolve()
    execution_path = arguments.execution_manifest.resolve()
    authority = SERVER.RoundA2Authority(review_root)
    execution_raw = execution_path.read_bytes()
    execution = BASE.strict_bytes(execution_raw)
    delivery_path = review_root / "control/delivery-manifest.json"
    delivery_raw = delivery_path.read_bytes()
    delivery = BASE.strict_bytes(delivery_raw)
    a1_raw = A1_ADJUDICATION.read_bytes()
    a1 = BASE.strict_bytes(a1_raw)
    if execution.get("technicalCompleteCount") != 8 or execution.get("hiddenRetryObserved") is not False:
        raise ValueError("Round A2 execution denominator is not closed")
    if BASE.sha(a1_raw) != delivery["a1PostReviewAdjudicationRawSha256"]:
        raise ValueError("A1 adjudication rebound")

    validators = {
        "public": validator("model-generated-sfx-review-public-envelope.v3.schema.json"),
        "human": validator("model-generated-sfx-review-human-response.v3.schema.json"),
        "sealed": validator("model-generated-sfx-review-sealed-control.v1.schema.json"),
        "outer": validator("model-generated-sfx-review-outer-package.v1.schema.json"),
        "reveal": validator("model-generated-sfx-review-post-reveal.v1.schema.json"),
        "adjudication": validator("model-generated-sfx-round-a2-adjudication.v1.schema.json"),
    }
    execution_slots = {row["slotId"]: row for row in execution["slots"]}
    if len(execution_slots) != 8:
        raise ValueError("A2 execution slot denominator rebound")
    a1_scoped = {
        (row["providerId"], row["scopeId"]): row for row in a1["scopedCandidates"]
    }
    reveal_documents: list[tuple[Path, bytes]] = []
    scope_evidence = []
    candidates = []

    for label in ("ui", "magic"):
        record = authority.scopes[label]
        authority.assert_disk_unchanged(record)
        response_path = record["responsePath"]
        if not response_path.is_file():
            raise FileNotFoundError(f"missing A2 human response: {label}")
        response_raw = response_path.read_bytes()
        response = BASE.strict_bytes(response_raw)
        errors = authority.validate_response(label, response)
        if errors:
            raise ValueError(f"{label} response invalid: {'; '.join(errors)}")
        validate(f"{label} public", validators["public"], record["public"])
        validate(f"{label} human", validators["human"], response)
        validate(f"{label} sealed", validators["sealed"], record["sealed"])
        validate(f"{label} outer", validators["outer"], record["outer"])
        mappings = []
        outcomes = []
        a2_by_task = {}
        for public, control, review in zip(
            record["public"]["items"], record["sealed"]["items"], response["itemReviews"], strict=True
        ):
            slot = execution_slots.get(control["slotId"])
            if slot is None or (
                slot["attemptId"] != control["attemptId"]
                or slot["deliveryFinalSha256"] != control["finalWavSha256"]
                or slot["resultRawSha256"] != control["resultSha256"]
                or slot["seed"] != control["seed"]
                or slot["scopeId"] != record["scope"]
                or slot["taskId"] != public["taskId"]
                or slot["providerId"] != "sa3_medium_post_trained"
            ):
                raise ValueError(f"A2 revealed execution binding failed: {public['blindItemId']}")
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
                    "serverDerivedAllRequiredDomainFields": derived["serverDerivedAllRequiredDomainFields"],
                    "humanHighQualityPass": derived["humanHighQualityPass"],
                    "reasonCodes": derived["reasonCodes"],
                }
            )
            a2_by_task[public["taskId"]] = {
                "slotId": control["slotId"],
                "servedWavSha256": public["servedWavSha256"],
                "humanHighQualityPass": derived["humanHighQualityPass"],
                "reasonCodes": derived["reasonCodes"],
                "qualityTier": review["qualityTier"],
                "decisionConfidence": review["decisionConfidence"],
                "notes": review["notes"],
            }
        reveal = {
            "contract": "timbre_model_generated_sfx_review_post_reveal_v1",
            "revealReceiptId": f"post_review_reveal_batch85_{label}_manual_replay_v1",
            "reviewSessionId": record["public"]["reviewSessionId"],
            "outerPackageCanonicalSha256": BASE.sha(BASE.canonical_bytes(record["outer"])),
            "humanResponseRawSha256": BASE.sha(response_raw),
            "humanResponseCanonicalSha256": BASE.sha(BASE.canonical_bytes(response)),
            "revealedControlRawSha256": BASE.sha(record["sealedRaw"]),
            "revealedControlCanonicalSha256": BASE.sha(BASE.canonical_bytes(record["sealed"])),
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
        reveal_documents.append((review_root / f"control/{label}/post-review-reveal.json", reveal_raw))
        scope_evidence.append(
            {
                "label": label,
                "scopeId": record["scope"],
                "reviewSessionId": record["public"]["reviewSessionId"],
                "publicEnvelopeRawSha256": BASE.sha(record["publicRaw"]),
                "outerPackageRawSha256": BASE.sha(record["outerRaw"]),
                "sealedControlRawSha256": BASE.sha(record["sealedRaw"]),
                "humanResponseRawSha256": BASE.sha(response_raw),
                "humanResponseCanonicalSha256": BASE.sha(BASE.canonical_bytes(response)),
                "postReviewRevealRawSha256": BASE.sha(reveal_raw),
            }
        )

        a1_candidate = a1_scoped[("sa3_medium_post_trained", record["scope"])]
        a1_by_task = {item["taskId"]: item for item in a1_candidate["itemResults"]}
        item_results = []
        conflicts = []
        for task in TASKS[record["scope"]]:
            a1_item, a2_item = a1_by_task[task], a2_by_task[task]
            conflict = a1_item["humanHighQualityPass"] != a2_item["humanHighQualityPass"]
            if conflict:
                conflicts.append(task)
            item_results.append(
                {
                    "taskId": task,
                    "a1SlotId": a1_item["slotId"],
                    "a2SlotId": a2_item["slotId"],
                    "a1ServedWavSha256": a1_item["servedWavSha256"],
                    "a2ServedWavSha256": a2_item["servedWavSha256"],
                    "a1HumanHighQualityPass": a1_item["humanHighQualityPass"],
                    "a2HumanHighQualityPass": a2_item["humanHighQualityPass"],
                    "crossSeedConflict": conflict,
                    "roundATaskPassCount": int(a1_item["humanHighQualityPass"]) + int(a2_item["humanHighQualityPass"]),
                    "a1QualityTier": a1_item["qualityTier"],
                    "a2QualityTier": a2_item["qualityTier"],
                    "a1DecisionConfidence": a1_item["decisionConfidence"],
                    "a2DecisionConfidence": a2_item["decisionConfidence"],
                    "a1Notes": a1_item["notes"],
                    "a2Notes": a2_item["notes"],
                    "a2ReasonCodes": a2_item["reasonCodes"],
                }
            )
        score = sum(item["roundATaskPassCount"] for item in item_results)
        candidates.append(
            {
                "providerId": "sa3_medium_post_trained",
                "scopeId": record["scope"],
                "roundAItemResults": item_results,
                "roundAHumanHighQualityPassCount": score,
                "crossSeedConflictTasks": conflicts,
                "survivorCount": 1,
                "cutoffScore": score,
                "roundBDisposition": "advance_to_round_b",
                "selectionReason": (
                    "cross_seed_conflict_and_score_at_or_above_cutoff"
                    if conflicts
                    else "score_at_or_above_cutoff"
                ),
            }
        )

    provider_scopes = [
        {"providerId": row["providerId"], "scopeId": row["scopeId"]} for row in candidates
    ]
    adjudication = {
        "contract": "timbre_model_generated_sfx_round_a2_adjudication_v1",
        "adjudicationId": "model_generated_sfx_round_a2_batch85_adjudication_v1",
        "adjudicatedAtUtc": now_utc(),
        "a1AdjudicationRawSha256": BASE.sha(a1_raw),
        "a2ExecutionManifestRawSha256": BASE.sha(execution_raw),
        "a2DeliveryManifestRawSha256": BASE.sha(delivery_raw),
        "reviewProtocolId": "manual_single_play_replay_unbounded_v1",
        "scopeEvidence": scope_evidence,
        "scopedCandidates": candidates,
        "roundBProviderScopes": provider_scopes,
        "authority": {
            "roundBGenerationLimitedToListedProviderScopes": True,
            "trainingAuthorized": False,
            "qualificationGranted": False,
            "productionReachable": False,
            "productionReady": False,
        },
    }
    validate("A2 adjudication", validators["adjudication"], adjudication)
    adjudication_path = review_root / "control/post-review-adjudication.json"
    documents = [*reveal_documents, (adjudication_path, BASE.pretty_bytes(adjudication))]
    for path, _ in documents:
        if path.exists():
            raise FileExistsError(f"A2 post-review evidence is write-once: {path}")
    for path, raw in documents:
        BASE.write_response_once(path, raw)
    print(
        json.dumps(
            {
                "adjudicationPath": str(adjudication_path),
                "adjudicationRawSha256": BASE.sha(adjudication_path.read_bytes()),
                "roundBProviderScopes": provider_scopes,
                "roundAScores": [
                    {"scopeId": row["scopeId"], "score": row["roundAHumanHighQualityPassCount"], "conflicts": row["crossSeedConflictTasks"]}
                    for row in candidates
                ],
            },
            ensure_ascii=False,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
