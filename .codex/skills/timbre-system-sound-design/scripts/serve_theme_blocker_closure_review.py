#!/usr/bin/env python3
from __future__ import annotations

import argparse
import json
import os
from http import HTTPStatus
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path


FULL_ALLOWED = {
    "event_clarity": {"clear", "unclear", "uncertain"}, "causal_coherence": {"coherent", "incoherent", "uncertain"},
    "comfort": {"comfortable", "uncomfortable", "uncertain"}, "repetition": {"suitable", "unsuitable", "uncertain"},
    "production_usability": {"usable", "not_usable", "uncertain"}, "theme_cohesion": {"cohesive", "incohesive", "uncertain"},
    "quality_tier": {"reject", "marginal", "solid", "exceptional"}, "decision_confidence": {"low", "medium", "high"},
}
QUALITY_ALLOWED = {"quality_tier": FULL_ALLOWED["quality_tier"], "decision_confidence": FULL_ALLOWED["decision_confidence"]}
BASE_POSITIVE = {"event_clarity": "clear", "causal_coherence": "coherent", "comfort": "comfortable", "repetition": "suitable", "production_usability": "usable", "theme_cohesion": "cohesive"}


class Handler(SimpleHTTPRequestHandler):
    review_dir: Path
    expected: tuple[tuple[str, str], ...]

    def __init__(self, *args, **kwargs): super().__init__(*args, directory=str(self.review_dir), **kwargs)

    def do_POST(self) -> None:
        if self.path != "/submit": self.send_error(HTTPStatus.NOT_FOUND); return
        try:
            length = int(self.headers.get("Content-Length", "0"))
            if length <= 0 or length > 131_072: raise ValueError("invalid payload size")
            payload = json.loads(self.rfile.read(length))
            if payload.get("contract") != "timbre_theme_blocker_closure_review_v1": raise ValueError("wrong contract")
            responses = payload.get("responses")
            if not isinstance(responses, list) or len(responses) != len(self.expected): raise ValueError("wrong response count")
            if tuple((item.get("item_id"), item.get("review_kind")) for item in responses) != self.expected: raise ValueError("response identity/order mismatch")
            for item in responses:
                allowed = QUALITY_ALLOWED if item["review_kind"] == "quality_only_existing_anchor" else FULL_ALLOWED
                if set(item) != {"item_id", "review_kind", *allowed, "notes"}: raise ValueError("unknown or missing response field")
                for key, values in allowed.items():
                    if item.get(key) not in values: raise ValueError(f"invalid {key}")
                notes = item.get("notes")
                base_pass = item["review_kind"] == "quality_only_existing_anchor" or all(item.get(key) == value for key, value in BASE_POSITIVE.items())
                quality_pass = item.get("quality_tier") in {"solid", "exceptional"} and item.get("decision_confidence") == "high"
                if not isinstance(notes, str) or len(notes) > 1000 or ((not base_pass or not quality_pass) and len(notes.strip()) < 4): raise ValueError("non-solid high-confidence responses require notes")
            target = self.review_dir / "human-response.json"; temporary = self.review_dir / "human-response.json.tmp"
            temporary.write_text(json.dumps(payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"); os.replace(temporary, target)
            self._json(HTTPStatus.OK, {"saved": True, "path": target.name})
        except (ValueError, TypeError, json.JSONDecodeError) as error: self._json(HTTPStatus.BAD_REQUEST, {"error": str(error)})

    def _json(self, status: HTTPStatus, body: dict) -> None:
        encoded = json.dumps(body, ensure_ascii=False).encode("utf-8"); self.send_response(status); self.send_header("Content-Type", "application/json; charset=utf-8"); self.send_header("Content-Length", str(len(encoded))); self.end_headers(); self.wfile.write(encoded)


def main() -> int:
    parser = argparse.ArgumentParser(); parser.add_argument("review_dir", type=Path); parser.add_argument("--port", type=int, default=8794); args = parser.parse_args()
    review_dir = args.review_dir.resolve(); manifest = json.loads((review_dir / "manifest.json").read_text(encoding="utf-8"))
    Handler.review_dir = review_dir; Handler.expected = tuple((item["item_id"], item["review_kind"]) for item in manifest["items"])
    server = ThreadingHTTPServer(("127.0.0.1", args.port), Handler); print(f"http://127.0.0.1:{args.port}/review.html", flush=True); server.serve_forever(); return 0


if __name__ == "__main__": raise SystemExit(main())
