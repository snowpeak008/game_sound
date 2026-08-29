from __future__ import annotations

import argparse
from http.server import ThreadingHTTPServer
import importlib.util
import json
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
DEFAULT_REVIEW = ROOT / "outputs/sfx-batch87/prompt-ablation-blind-review-v1"
EXPECTED_COUNTS = {"ui": 2, "magic": 2}


def load_manual_server():
    path = ROOT / "tools/sfx/serve_model_generated_sfx_round_a1_manual_replay_review.py"
    spec = importlib.util.spec_from_file_location("batch87_manual_review_server", path)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot import manual replay review server")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


MANUAL = load_manual_server()


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--review-root", type=Path, default=DEFAULT_REVIEW)
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=8813)
    return parser.parse_args()


class PromptAblationAuthority(MANUAL.ManualReplayAuthority):
    def __init__(self, review_root: Path):
        super().__init__(review_root, expected_item_count=EXPECTED_COUNTS)
        source_path = self.root / "control/source-closure.json"
        source_raw = source_path.read_bytes()
        source = MANUAL.BASE.strict_bytes(source_raw)
        source_sha = MANUAL.BASE.sha(source_raw)
        if source.get("contract") != "timbre_model_generated_sfx_prompt_ablation_source_closure_v1":
            raise ValueError("Batch87 source closure contract rebound")
        if source.get("promptIsOnlyInferenceParameterDifference") is not True:
            raise ValueError("Batch87 source closure is not prompt-only")
        if source.get("singleAttemptPerNaturalSlot") is not True:
            raise ValueError("Batch87 natural attempt denominator rebound")
        for label, record in self.scopes.items():
            expected_session = f"review_prompt_ablation_{label}_batch87_v1"
            if record["public"]["reviewSessionId"] != expected_session:
                raise ValueError(f"{label} Batch87 review session rebound")
            if record["public"]["benchmarkManifestSha256"] != source_sha:
                raise ValueError(f"{label} Batch87 source closure rebound")
            if record["outer"]["benchmarkManifestSha256"] != source_sha:
                raise ValueError(f"{label} Batch87 outer source rebound")
            if record["sealed"]["benchmarkManifestSha256"] != source_sha:
                raise ValueError(f"{label} Batch87 sealed source rebound")
            fixed = record["sealed"]["fixedDenominator"]
            if fixed["roundId"] != "round_b" or fixed["expectedSlotCount"] != 2:
                raise ValueError(f"{label} Batch87 fixed denominator rebound")
            if len(fixed["slotIds"]) != 2 or len(set(fixed["slotIds"])) != 2:
                raise ValueError(f"{label} Batch87 slot denominator rebound")
        self.source_path = source_path
        self.source_sha = source_sha

    def expected_review_id(self, label: str) -> str:
        return f"human_prompt_ablation_{label}_batch87_v1"


def main() -> int:
    arguments = parse_args()
    authority = PromptAblationAuthority(arguments.review_root)
    server = ThreadingHTTPServer(
        (arguments.host, arguments.port), MANUAL.BASE.make_handler(authority)
    )
    print(
        json.dumps(
            {
                "status": "ready",
                "experiment": "prompt_ablation_batch87_v1",
                "protocol": MANUAL.PROTOCOL["protocolId"],
                "minimumCompletedPlayCount": 1,
                "manualReplayAllowed": True,
                "scheduledRepeatRequirement": False,
                "uiReviewItemCount": 2,
                "magicReviewItemCount": 2,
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
