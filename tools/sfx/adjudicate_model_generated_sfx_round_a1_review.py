from __future__ import annotations

import argparse
from datetime import datetime, timezone
import importlib.util
import json
from pathlib import Path
from typing import Any

from jsonschema import Draft202012Validator


ROOT = Path(__file__).resolve().parents[2]
DEFAULT_REVIEW = ROOT / "outputs/sfx-batch84/round-a1-manual-replay-review-v3"
DEFAULT_EXECUTION = ROOT / "outputs/sfx-batch84/round-a1-sa3-existing-v1/execution-manifest.json"
COMMON_FIELDS = (
    ("eventClarity", "event_clarity"),
    ("causalCoherence", "causal_coherence"),
    ("themeIdentityClear", "theme_identity_clear"),
    ("comfort", "comfort"),
    ("repetitionSuitable", "repetition_suitable"),
    ("productionUsable", "production_usable"),
)
DOMAIN_FIELDS = {
    "ui_system_interaction": (
        "uiEventLogicClear",
        "singleContinuousObject",
        "endingBoundaryClear",
        "repeatProtocolSuitable",
    ),
    "game_magic_skill": (
        "phaseOrderClear",
        "energyArcClear",
        "skillIdentityClear",
        "terminalTransitionCoherent",
    ),
}
TASKS = {
    "ui_system_interaction": ("select", "dismiss", "confirm", "error"),
    "game_magic_skill": (
        "charge_release_impact",
        "launch_travel_impact",
        "activation_sustain_collapse",
        "summon_materialize_decay",
    ),
}
PROVIDERS = ("sa3_medium_post_trained", "sa3_small_sfx_post_trained")


def load_server():
    path = ROOT / "tools/sfx/serve_model_generated_sfx_round_a1_manual_replay_review.py"
    spec = importlib.util.spec_from_file_location("batch84_manual_review", path)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot import Batch84 manual review authority")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


SERVER = load_server()


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--review-root", type=Path, default=DEFAULT_REVIEW)
    parser.add_argument("--execution-manifest", type=Path, default=DEFAULT_EXECUTION)
    return parser.parse_args()


def schema_validator(name: str) -> Draft202012Validator:
    schema = SERVER.BASE.strict_bytes((ROOT / "schemas/sfx" / name).read_bytes())
    Draft202012Validator.check_schema(schema)
    return Draft202012Validator(schema)


def validate(name: str, validator: Draft202012Validator, value: Any) -> None:
    errors = sorted(validator.iter_errors(value), key=lambda error: list(error.path))
    if errors:
        raise ValueError(
            f"{name} schema validation failed: "
            + "; ".join(f"{list(error.path)} {error.message}" for error in errors)
        )


def relative(path: Path) -> str:
    resolved = path.resolve()
    try:
        return resolved.relative_to(ROOT).as_posix()
    except ValueError:
        return resolved.as_posix()


def now_utc() -> str:
    return (
        datetime.now(timezone.utc)
        .isoformat(timespec="milliseconds")
        .replace("+00:00", "Z")
    )


def derive_item(review: dict[str, Any], scope_id: str) -> dict[str, Any]:
    reasons = [reason for field, reason in COMMON_FIELDS if review[field] is not True]
    all_domain = review["domainFields"]["kind"] == (
        "ui" if scope_id == "ui_system_interaction" else "magic"
    ) and all(review["domainFields"][field] is True for field in DOMAIN_FIELDS[scope_id])
    if not all_domain:
        reasons.append("required_domain_fields")
    if review["qualityTier"] not in {"solid", "exceptional"}:
        reasons.append("quality_tier")
    if review["decisionConfidence"] != "high":
        reasons.append("decision_confidence")
    playback = review["playbackEvidence"]
    if (
        playback["atLeastOnePlayCompleted"] is not True
        or playback["observedCompletedPlayCount"] < 1
    ):
        reasons.append("required_playback")
    systematic_wrong_class = (
        review["decisionConfidence"] == "high"
        and review["qualityTier"] == "reject"
        and review["eventClarity"] is False
        and review["themeIdentityClear"] is False
    )
    return {
        "serverDerivedAllRequiredDomainFields": all_domain,
        "humanHighQualityPass": not reasons,
        "reasonCodes": reasons,
        "systematicWrongClass": systematic_wrong_class,
        "unresolvedRuntimeOrNoSignal": False,
    }


def scope_disposition(items: list[dict[str, Any]]) -> dict[str, Any]:
    high_quality = sum(item["humanHighQualityPass"] for item in items)
    wrong_class = sum(item["systematicWrongClass"] for item in items)
    unresolved = sum(item["unresolvedRuntimeOrNoSignal"] for item in items)
    stopped = wrong_class >= 3 or unresolved >= 3
    if wrong_class >= 3 and unresolved >= 3:
        reason = "unresolved_and_systematic_wrong_class"
    elif wrong_class >= 3:
        reason = "systematic_wrong_class_3_of_4"
    elif unresolved >= 3:
        reason = "unresolved_runtime_or_no_signal_3_of_4"
    else:
        reason = None
    return {
        "humanHighQualityPassCount": high_quality,
        "systematicWrongClassCount": wrong_class,
        "unresolvedRuntimeOrNoSignalCount": unresolved,
        "a1Disposition": "stop_scope_after_a1" if stopped else "advance_to_a2",
        "stopReason": reason,
    }


def main() -> int:
    arguments = parse_args()
    review_root = arguments.review_root.resolve()
    execution_path = arguments.execution_manifest.resolve()
    authority = SERVER.ManualReplayAuthority(review_root)
    execution_raw = execution_path.read_bytes()
    execution = SERVER.BASE.strict_bytes(execution_raw)
    delivery_path = review_root / "control/delivery-manifest.json"
    delivery_raw = delivery_path.read_bytes()
    delivery = SERVER.BASE.strict_bytes(delivery_raw)
    if execution.get("technicalCompleteCount") != 16 or execution.get("hiddenRetryObserved") is not False:
        raise ValueError("Round A1 execution denominator is not closed")
    if delivery.get("reviewProtocolId") not in {None, "manual_single_play_replay_unbounded_v1"}:
        raise ValueError("delivery review protocol rebound")

    validators = {
        "public": schema_validator("model-generated-sfx-review-public-envelope.v3.schema.json"),
        "human": schema_validator("model-generated-sfx-review-human-response.v3.schema.json"),
        "sealed": schema_validator("model-generated-sfx-review-sealed-control.v1.schema.json"),
        "outer": schema_validator("model-generated-sfx-review-outer-package.v1.schema.json"),
        "reveal": schema_validator("model-generated-sfx-review-post-reveal.v1.schema.json"),
        "adjudication": schema_validator("model-generated-sfx-round-a1-adjudication.v1.schema.json"),
    }
    execution_slots = {slot["slotId"]: slot for slot in execution["slots"]}
    if len(execution_slots) != 16:
        raise ValueError("execution slot denominator rebound")

    reveal_documents: list[tuple[Path, bytes]] = []
    scope_evidence = []
    results_by_key: dict[tuple[str, str], list[dict[str, Any]]] = {
        (provider, scope): []
        for provider in PROVIDERS
        for scope in TASKS
    }
    model_identity_by_provider: dict[str, str] = {}

    for label in ("ui", "magic"):
        record = authority.scopes[label]
        authority.assert_disk_unchanged(record)
        response_path = record["responsePath"]
        if not response_path.is_file():
            raise FileNotFoundError(f"missing saved human response: {label}")
        response_raw = response_path.read_bytes()
        response = SERVER.BASE.strict_bytes(response_raw)
        response_errors = authority.validate_response(label, response)
        if response_errors:
            raise ValueError(f"{label} response invalid: {'; '.join(response_errors)}")
        validate(f"{label} public", validators["public"], record["public"])
        validate(f"{label} human", validators["human"], response)
        validate(f"{label} sealed", validators["sealed"], record["sealed"])
        validate(f"{label} outer", validators["outer"], record["outer"])
        mappings = []
        outcomes = []
        for public, control, review in zip(
            record["public"]["items"],
            record["sealed"]["items"],
            response["itemReviews"],
            strict=True,
        ):
            slot = execution_slots.get(control["slotId"])
            if slot is None:
                raise ValueError(f"unknown revealed slot: {control['slotId']}")
            if (
                slot["attemptId"] != control["attemptId"]
                or slot["deliveryFinalSha256"] != control["finalWavSha256"]
                or slot["resultRawSha256"] != control["resultSha256"]
                or slot["seed"] != control["seed"]
                or slot["scopeId"] != record["scope"]
                or slot["taskId"] != public["taskId"]
                or review["servedWavSha256"] != public["servedWavSha256"]
            ):
                raise ValueError(f"revealed execution binding failed: {public['blindItemId']}")
            provider = slot["providerId"]
            known_identity = model_identity_by_provider.setdefault(
                provider, control["modelIdentitySha256"]
            )
            if known_identity != control["modelIdentitySha256"]:
                raise ValueError(f"provider model identity drift: {provider}")
            derived = derive_item(review, record["scope"])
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
            results_by_key[(provider, record["scope"])].append(
                {
                    "taskId": public["taskId"],
                    "blindItemId": public["blindItemId"],
                    "slotId": control["slotId"],
                    "servedWavSha256": public["servedWavSha256"],
                    "humanHighQualityPass": derived["humanHighQualityPass"],
                    "reasonCodes": derived["reasonCodes"],
                    "systematicWrongClass": derived["systematicWrongClass"],
                    "unresolvedRuntimeOrNoSignal": derived[
                        "unresolvedRuntimeOrNoSignal"
                    ],
                    "qualityTier": review["qualityTier"],
                    "decisionConfidence": review["decisionConfidence"],
                    "notes": review["notes"],
                }
            )
        reveal = {
            "contract": "timbre_model_generated_sfx_review_post_reveal_v1",
            "revealReceiptId": f"post_review_reveal_batch84_{label}_manual_replay_v3",
            "reviewSessionId": record["public"]["reviewSessionId"],
            "outerPackageCanonicalSha256": SERVER.BASE.sha(
                SERVER.BASE.canonical_bytes(record["outer"])
            ),
            "humanResponseRawSha256": SERVER.BASE.sha(response_raw),
            "humanResponseCanonicalSha256": SERVER.BASE.sha(
                SERVER.BASE.canonical_bytes(response)
            ),
            "revealedControlRawSha256": SERVER.BASE.sha(record["sealedRaw"]),
            "revealedControlCanonicalSha256": SERVER.BASE.sha(
                SERVER.BASE.canonical_bytes(record["sealed"])
            ),
            "sealedControlRawCommitmentSha256": SERVER.BASE.sha(record["sealedRaw"]),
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
        reveal_path = review_root / f"control/{label}/post-review-reveal.json"
        reveal_raw = SERVER.BASE.pretty_bytes(reveal)
        reveal_documents.append((reveal_path, reveal_raw))
        scope_evidence.append(
            {
                "label": label,
                "scopeId": record["scope"],
                "reviewSessionId": record["public"]["reviewSessionId"],
                "publicEnvelopeRawSha256": SERVER.BASE.sha(record["publicRaw"]),
                "outerPackageRawSha256": SERVER.BASE.sha(record["outerRaw"]),
                "sealedControlRawSha256": SERVER.BASE.sha(record["sealedRaw"]),
                "humanResponseRawSha256": SERVER.BASE.sha(response_raw),
                "humanResponseCanonicalSha256": SERVER.BASE.sha(
                    SERVER.BASE.canonical_bytes(response)
                ),
                "postReviewRevealRawSha256": SERVER.BASE.sha(reveal_raw),
            }
        )

    scoped_candidates = []
    for provider in PROVIDERS:
        for scope_id in TASKS:
            items = results_by_key[(provider, scope_id)]
            item_by_task = {item["taskId"]: item for item in items}
            if set(item_by_task) != set(TASKS[scope_id]):
                raise ValueError(f"scoped task denominator mismatch: {provider}/{scope_id}")
            ordered = [item_by_task[task] for task in TASKS[scope_id]]
            scoped_candidates.append(
                {
                    "providerId": provider,
                    "modelIdentitySha256": model_identity_by_provider[provider],
                    "scopeId": scope_id,
                    "itemResults": ordered,
                    **scope_disposition(ordered),
                }
            )

    a2_scopes = [
        {"providerId": row["providerId"], "scopeId": row["scopeId"]}
        for row in scoped_candidates
        if row["a1Disposition"] == "advance_to_a2"
    ]
    stopped_scopes = [
        {"providerId": row["providerId"], "scopeId": row["scopeId"]}
        for row in scoped_candidates
        if row["a1Disposition"] == "stop_scope_after_a1"
    ]
    if a2_scopes != [
        {"providerId": "sa3_medium_post_trained", "scopeId": "ui_system_interaction"},
        {"providerId": "sa3_medium_post_trained", "scopeId": "game_magic_skill"},
    ] or stopped_scopes != [
        {"providerId": "sa3_small_sfx_post_trained", "scopeId": "ui_system_interaction"},
        {"providerId": "sa3_small_sfx_post_trained", "scopeId": "game_magic_skill"},
    ]:
        raise ValueError("actual A1 disposition does not match the frozen stop formula")

    adjudication = {
        "contract": "timbre_model_generated_sfx_round_a1_adjudication_v1",
        "adjudicationId": "model_generated_sfx_round_a1_batch84_adjudication_v1",
        "adjudicatedAtUtc": now_utc(),
        "executionManifest": {
            "path": relative(execution_path),
            "rawSha256": SERVER.BASE.sha(execution_raw),
        },
        "deliveryManifest": {
            "path": relative(delivery_path),
            "rawSha256": SERVER.BASE.sha(delivery_raw),
        },
        "reviewProtocolId": "manual_single_play_replay_unbounded_v1",
        "scopeEvidence": scope_evidence,
        "scopedCandidates": scoped_candidates,
        "globalDisposition": "advance_medium_to_a2_stop_small_sfx_both_scopes",
        "a2ProviderScopes": a2_scopes,
        "stoppedProviderScopes": stopped_scopes,
        "authority": {
            "a2GenerationLimitedToListedProviderScopes": True,
            "trainingAuthorized": False,
            "qualificationGranted": False,
            "productionReachable": False,
            "productionReady": False,
        },
    }
    validate("A1 adjudication", validators["adjudication"], adjudication)
    adjudication_path = review_root / "control/post-review-adjudication.json"
    adjudication_raw = SERVER.BASE.pretty_bytes(adjudication)
    for path, raw in [*reveal_documents, (adjudication_path, adjudication_raw)]:
        if path.exists():
            raise FileExistsError(f"post-review evidence is write-once: {path}")
    for path, raw in [*reveal_documents, (adjudication_path, adjudication_raw)]:
        SERVER.BASE.write_response_once(path, raw)
    print(
        json.dumps(
            {
                "adjudicationPath": relative(adjudication_path),
                "adjudicationRawSha256": SERVER.BASE.sha(adjudication_raw),
                "a2ProviderScopes": a2_scopes,
                "stoppedProviderScopes": stopped_scopes,
            },
            ensure_ascii=False,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
