"""Strictly adjudicate the Batch88 response without rewriting human fields or notes."""

from __future__ import annotations

import argparse
import importlib.util
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
DEFAULT_ROOT = ROOT / "outputs/sfx-batch88/sa3-medium-single-anchor-codec-diagnostic-v1"
BOOLEAN_FIELDS = (
    "resampleOnlyTransparent",
    "sourceIdentityPreserved",
    "temporalEnvelopePreserved",
    "materialPreserved",
    "noNewArtifact",
    "comfort",
)


def load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot import {path}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


RUNNER = load_module(
    "batch88_codec_runner_adjudication",
    ROOT / "tools/sfx/run_sa3_medium_single_anchor_codec_diagnostic_batch88.py",
)
SERVER = load_module(
    "batch88_codec_server_adjudication",
    ROOT / "tools/sfx/serve_sa3_medium_single_anchor_codec_review_batch88.py",
)


def derive(response: dict[str, Any], response_sha: str) -> dict[str, Any]:
    false_fields = [field for field in BOOLEAN_FIELDS if response[field] is False]
    tier_confidence_pass = response["qualityTier"] in (
        "solid",
        "exceptional",
    ) and response["decisionConfidence"] == "high"
    predicate = not false_fields and tier_confidence_pass
    conflict = bool(false_fields) and tier_confidence_pass
    return {
        "contract": "timbre_sa3_single_anchor_codec_post_review_adjudication_v1",
        "adjudicationId": "sa3_medium_codec_anchor_batch88_post_review_v1",
        "humanResponseRawSha256": response_sha,
        "reviewPackageId": response["reviewPackageId"],
        "reviewPackageSha256": response["reviewPackageSha256"],
        "diagnosticManifestRawSha256": response["diagnosticManifestRawSha256"],
        "humanFields": {
            **{field: response[field] for field in BOOLEAN_FIELDS},
            "qualityTier": response["qualityTier"],
            "decisionConfidence": response["decisionConfidence"],
            "notes": response["notes"],
        },
        "derived": {
            "falseRequiredBooleanFields": false_fields,
            "tierAndConfidencePredicateSatisfied": tier_confidence_pass,
            "singleAnchorCodecHumanHighQualityPredicateSatisfied": predicate,
            "internalResponseConflict": conflict,
            "adjudicationState": (
                "unresolved_internal_response_conflict"
                if conflict
                else "single_anchor_pass" if predicate else "single_anchor_non_pass"
            ),
            "clarificationRequired": conflict,
            "formalCodecGatePass": False,
            "formalCodecGatePairCount": 0,
            "trainingLabelAuthorized": False,
        },
        "forbiddenInferences": [
            "do_not_override_boolean_fields_from_quality_tier_or_notes",
            "do_not_override_quality_tier_or_notes_from_boolean_fields",
            "do_not_treat_single_anchor_as_batch82_eight_pair_codec_gate",
            "do_not_download_base_or_start_training_from_this_response",
            "do_not_generalize_ui_anchor_result_to_magic_scope",
        ],
        "authority": RUNNER.AUTHORITY,
    }


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--review-root", type=Path, default=DEFAULT_ROOT)
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    root = args.review_root.resolve(strict=True)
    authority = SERVER.ReviewAuthority(root)
    response_path = root / "human-response.json"
    response = RUNNER.strict_json(response_path)
    authority.validate_response(response)
    value = derive(response, RUNNER.sha256_file(response_path))
    RUNNER.write_json_once(root / "post-review-adjudication.json", value)
    print(RUNNER.sha256_file(root / "post-review-adjudication.json"))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
