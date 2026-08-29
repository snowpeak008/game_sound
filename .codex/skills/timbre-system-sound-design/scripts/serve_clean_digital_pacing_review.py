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
    expected_id: str

    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=str(self.review_dir), **kwargs)

    def do_POST(self) -> None:
        if self.path != "/submit":
            self.send_error(HTTPStatus.NOT_FOUND)
            return
        try:
            length = int(self.headers.get("Content-Length", "0"))
            if length <= 0 or length > 32_768:
                raise ValueError("invalid payload size")
            payload = json.loads(self.rfile.read(length))
            if payload.get("contract") != "timbre_clean_digital_pacing_repair_review_v1":
                raise ValueError("wrong contract")
            item = payload.get("response")
            if not isinstance(item, dict) or set(item) != {"item_id", "pacing", "repetition", "production_usability", "notes"}:
                raise ValueError("unknown or missing response field")
            if item.get("item_id") != self.expected_id:
                raise ValueError("response identity mismatch")
            if item.get("pacing") not in {"right", "too_fast", "too_slow", "uncertain"}:
                raise ValueError("invalid pacing")
            if item.get("repetition") not in {"suitable", "unsuitable", "uncertain"}:
                raise ValueError("invalid repetition")
            if item.get("production_usability") not in {"usable", "not_usable", "uncertain"}:
                raise ValueError("invalid production usability")
            notes = item.get("notes")
            positive = item["pacing"] == "right" and item["repetition"] == "suitable" and item["production_usability"] == "usable"
            if not isinstance(notes, str) or len(notes) > 1000 or (not positive and len(notes.strip()) < 4):
                raise ValueError("negative or uncertain response requires at least four note characters")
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
    parser.add_argument("--port", type=int, default=8792)
    args = parser.parse_args()
    review_dir = args.review_dir.resolve()
    manifest = json.loads((review_dir / "manifest.json").read_text(encoding="utf-8"))
    Handler.review_dir = review_dir
    Handler.expected_id = manifest["item"]["item_id"]
    server = ThreadingHTTPServer(("127.0.0.1", args.port), Handler)
    print(f"http://127.0.0.1:{args.port}/review.html", flush=True)
    server.serve_forever()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
