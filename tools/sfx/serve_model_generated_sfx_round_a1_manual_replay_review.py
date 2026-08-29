from __future__ import annotations

import argparse
from http.server import ThreadingHTTPServer
import importlib.util
import json
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
DEFAULT_REVIEW = ROOT / "outputs/sfx-batch84/round-a1-manual-replay-review-v3"
PROTOCOL = {
    "digitalGain": 1,
    "manualReplayAllowed": True,
    "minimumCompletedPlayCount": 1,
    "protocolId": "manual_single_play_replay_unbounded_v1",
    "scheduledRepeatRequirement": False,
}


def load_base():
    path = ROOT / "tools/sfx/serve_model_generated_sfx_round_a1_review.py"
    spec = importlib.util.spec_from_file_location("batch84_review_v1_server", path)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot import Batch84 review server")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


BASE = load_base()


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--review-root", type=Path, default=DEFAULT_REVIEW)
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=8810)
    return parser.parse_args()


class ManualReplayAuthority(BASE.ReviewAuthority):
    def __init__(
        self,
        review_root: Path,
        expected_item_count: int | dict[str, int] = 8,
    ):
        super().__init__(review_root, expected_item_count=expected_item_count)
        self.response_validator = self._schema_validator(
            ROOT / "schemas/sfx/model-generated-sfx-review-human-response.v3.schema.json"
        )
        for label, record in self.scopes.items():
            if record["public"]["contract"] != (
                "timbre_model_generated_sfx_review_public_envelope_v3"
            ):
                raise ValueError(f"{label} is not a manual-replay public envelope")
            for item in record["public"]["items"]:
                if item["playbackProtocol"] != PROTOCOL:
                    raise ValueError(
                        f"{label}/{item['blindItemId']} is not bound to manual replay"
                    )

    def expected_review_id(self, label: str) -> str:
        return f"human_a1_{label}_batch84_manual_replay_v3"

    def validate_response(self, label: str, value: dict[str, Any]) -> list[str]:
        record = self.scopes[label]
        errors = [
            f"{list(error.path)} {error.message}"
            for error in sorted(
                self.response_validator.iter_errors(value),
                key=lambda error: list(error.path),
            )
        ]
        if errors:
            return errors
        public, outer = record["public"], record["outer"]
        expected = {
            "reviewId": self.expected_review_id(label),
            "reviewSessionId": public["reviewSessionId"],
            "outerPackageCanonicalSha256": BASE.sha(BASE.canonical_bytes(outer)),
            "publicEnvelopeCanonicalSha256": BASE.sha(BASE.canonical_bytes(public)),
            "sealedControlRawCommitmentSha256": BASE.sha(record["sealedRaw"]),
            "reviewSessionNonce": record["nonce"],
            "submittedVia": "local_human_review_page",
            "humanAttestation": True,
            "humanReviewComplete": True,
            "writeOnce": True,
            "productionQualificationGranted": False,
        }
        for key, expected_value in expected.items():
            if value.get(key) != expected_value:
                errors.append(f"response rebound: {key}")
        reviewer = value["reviewer"]
        if reviewer.get("kind") != "human" or reviewer.get("reviewerId") != "human_reviewer":
            errors.append("reviewer identity rebound")
        if not BASE.valid_timestamp(reviewer.get("reviewedAtUtc", "")):
            errors.append("invalid reviewer timestamp")
        reviews = value["itemReviews"]
        if len(reviews) != self.expected_count(label) or value["pairDecisions"] != []:
            errors.append("response denominator mismatch")
            return errors
        for index, (item, review) in enumerate(zip(public["items"], reviews, strict=True), 1):
            if review["order"] != index or review["blindItemId"] != item["blindItemId"]:
                errors.append(f"item order rebound at {index}")
                continue
            if (
                review["servedWavSha256"] != item["servedWavSha256"]
                or review["scopeId"] != record["scope"]
            ):
                errors.append(f"{item['blindItemId']} audio/scope rebound")
            playback = review["playbackEvidence"]
            if (
                playback["atLeastOnePlayCompleted"] is not True
                or playback["observedCompletedPlayCount"] < 1
            ):
                errors.append(f"{item['blindItemId']} has no completed play")
            expected_kind = "ui" if label == "ui" else "magic"
            if review["domainFields"]["kind"] != expected_kind:
                errors.append(f"{item['blindItemId']} domain fields rebound")
            if BASE.CONTROL_CHARS.search(review["notes"]):
                errors.append(f"{item['blindItemId']} notes contain forbidden controls")
        return errors


def main() -> int:
    arguments = parse_args()
    authority = ManualReplayAuthority(arguments.review_root)
    server = ThreadingHTTPServer((arguments.host, arguments.port), BASE.make_handler(authority))
    print(
        json.dumps(
            {
                "status": "ready",
                "protocol": PROTOCOL["protocolId"],
                "minimumCompletedPlayCount": 1,
                "manualReplayAllowed": True,
                "scheduledRepeatRequirement": False,
                "url": f"http://{arguments.host}:{arguments.port}/",
                "reviewRoot": str(authority.root),
            },
            ensure_ascii=False,
        ),
        flush=True,
    )
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
