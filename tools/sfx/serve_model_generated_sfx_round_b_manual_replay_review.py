from __future__ import annotations

import argparse
from http.server import ThreadingHTTPServer
import importlib.util
import json
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
DEFAULT_REVIEW = ROOT / "outputs/sfx-batch86/round-b-manual-replay-review-v1"
EXPECTED_COUNTS = {"ui": 11, "magic": 12}


def load_manual_server():
    path = ROOT / "tools/sfx/serve_model_generated_sfx_round_a1_manual_replay_review.py"
    spec = importlib.util.spec_from_file_location("batch86_manual_review_server", path)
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
    parser.add_argument("--port", type=int, default=8812)
    return parser.parse_args()


class RoundBAuthority(MANUAL.ManualReplayAuthority):
    def __init__(self, review_root: Path):
        super().__init__(review_root, expected_item_count=EXPECTED_COUNTS)
        for label, record in self.scopes.items():
            expected_session = f"review_round_b_{label}_batch86_manual_replay_v1"
            if record["public"]["reviewSessionId"] != expected_session:
                raise ValueError(f"{label} Round B review session rebound")
            fixed = record["sealed"]["fixedDenominator"]
            if fixed["roundId"] != "round_b" or fixed["expectedSlotCount"] != 12:
                raise ValueError(f"{label} Round B fixed denominator rebound")
            if len(fixed["slotIds"]) != 12 or len(set(fixed["slotIds"])) != 12:
                raise ValueError(f"{label} Round B slot denominator rebound")

    def expected_review_id(self, label: str) -> str:
        return f"human_round_b_{label}_batch86_manual_replay_v1"


def main() -> int:
    arguments = parse_args()
    authority = RoundBAuthority(arguments.review_root)
    server = ThreadingHTTPServer(
        (arguments.host, arguments.port), MANUAL.BASE.make_handler(authority)
    )
    print(
        json.dumps(
            {
                "status": "ready",
                "round": "round_b",
                "protocol": MANUAL.PROTOCOL["protocolId"],
                "minimumCompletedPlayCount": 1,
                "manualReplayAllowed": True,
                "scheduledRepeatRequirement": False,
                "uiReviewItemCount": EXPECTED_COUNTS["ui"],
                "magicReviewItemCount": EXPECTED_COUNTS["magic"],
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
