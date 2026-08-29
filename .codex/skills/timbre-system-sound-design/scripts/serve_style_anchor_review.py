#!/usr/bin/env python3
from __future__ import annotations

import argparse
import json
import os
from http import HTTPStatus
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path


class Handler(SimpleHTTPRequestHandler):
    review_dir: Path
    expected_ids: tuple[str, ...]

    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=str(self.review_dir), **kwargs)

    def do_POST(self) -> None:
        if self.path != "/submit":
            self.send_error(HTTPStatus.NOT_FOUND)
            return
        try:
            length = int(self.headers.get("Content-Length", "0"))
            if length <= 0 or length > 65_536:
                raise ValueError("invalid payload size")
            payload = json.loads(self.rfile.read(length))
            if payload.get("contract") != "timbre_system_style_anchor_review_v1":
                raise ValueError("wrong contract")
            responses = payload.get("responses")
            if not isinstance(responses, list) or len(responses) != len(self.expected_ids):
                raise ValueError("wrong response count")
            if tuple(item.get("item_id") for item in responses) != self.expected_ids:
                raise ValueError("response identity/order mismatch")
            for item in responses:
                if item.get("verdict") not in {"distinct", "same_family", "uncertain"}:
                    raise ValueError("invalid verdict")
                notes = item.get("notes")
                if not isinstance(notes, str) or len(notes) > 1000 or any(ord(char) < 32 and char not in "\t\n\r" for char in notes):
                    raise ValueError("invalid notes")
            target = self.review_dir / "human-response.json"
            temporary = self.review_dir / "human-response.json.tmp"
            temporary.write_text(json.dumps(payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
            os.replace(temporary, target)
            self._json(HTTPStatus.OK, {"saved": True, "path": target.name})
        except (ValueError, TypeError, json.JSONDecodeError) as error:
            self._json(HTTPStatus.BAD_REQUEST, {"error": str(error)})

    def _json(self, status: HTTPStatus, body: dict) -> None:
        encoded = json.dumps(body, ensure_ascii=False).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(encoded)))
        self.end_headers()
        self.wfile.write(encoded)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("review_dir", type=Path)
    parser.add_argument("--port", type=int, default=8790)
    args = parser.parse_args()
    review_dir = args.review_dir.resolve()
    manifest = json.loads((review_dir / "manifest.json").read_text(encoding="utf-8"))
    Handler.review_dir = review_dir
    Handler.expected_ids = tuple(item["item_id"] for item in manifest["items"])
    server = ThreadingHTTPServer(("127.0.0.1", args.port), Handler)
    print(f"http://127.0.0.1:{args.port}/review.html", flush=True)
    server.serve_forever()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
