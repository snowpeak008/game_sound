from __future__ import annotations

import argparse
from http.server import ThreadingHTTPServer
import importlib.util
import json
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
DEFAULT_REVIEW = ROOT / "outputs/sfx-batch85/round-a2-manual-replay-review-v1"


def load_manual_server():
    path = ROOT / "tools/sfx/serve_model_generated_sfx_round_a1_manual_replay_review.py"
    spec = importlib.util.spec_from_file_location("batch85_manual_review_server", path)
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
    parser.add_argument("--port", type=int, default=8811)
    return parser.parse_args()


class RoundA2Authority(MANUAL.ManualReplayAuthority):
    def __init__(self, review_root: Path):
        super().__init__(review_root, expected_item_count=4)
        for label, record in self.scopes.items():
            expected_session = f"review_a2_{label}_batch85_manual_replay_v1"
            if record["public"]["reviewSessionId"] != expected_session:
                raise ValueError(f"{label} A2 review session rebound")
            fixed = record["sealed"]["fixedDenominator"]
            if fixed["roundId"] != "a2" or fixed["expectedSlotCount"] != 4:
                raise ValueError(f"{label} A2 fixed denominator rebound")

    def expected_review_id(self, label: str) -> str:
        return f"human_a2_{label}_batch85_manual_replay_v1"


def main() -> int:
    arguments = parse_args()
    authority = RoundA2Authority(arguments.review_root)
    server = ThreadingHTTPServer(
        (arguments.host, arguments.port), MANUAL.BASE.make_handler(authority)
    )
    print(
        json.dumps(
            {
                "status": "ready",
                "round": "a2",
                "protocol": MANUAL.PROTOCOL["protocolId"],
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
