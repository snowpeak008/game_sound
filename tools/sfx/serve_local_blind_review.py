#!/usr/bin/env python3
"""Serve one hash-bound system-interaction review and persist its response once."""

from __future__ import annotations

import argparse
from hashlib import sha256
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import re
import tempfile
import threading
from typing import Any
from urllib.parse import unquote, urlsplit


MAX_RESPONSE_BYTES = 128 * 1024
SHA256_PATTERN = re.compile(r"^[0-9a-f]{64}$")
TOKEN_PATTERN = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$")
PACK_CONTRACT = "timbre_system_interaction_candidate_review_pack_v1"
REVIEW_CONTRACT = "timbre_system_interaction_candidate_human_review_v1"


class ResponseAlreadyExistsError(Exception):
    """Raised when the package already has a completed human response."""


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def reject_duplicate_keys(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
    value: dict[str, Any] = {}
    for key, item in pairs:
        if key in value:
            raise ValueError(f"duplicate JSON key: {key}")
        value[key] = item
    return value


def reject_nonfinite_number(value: str) -> None:
    raise ValueError(f"non-finite JSON number: {value}")


def canonical_json_bytes(value: Any) -> bytes:
    return json.dumps(
        value,
        ensure_ascii=False,
        sort_keys=True,
        separators=(",", ":"),
        allow_nan=False,
    ).encode("utf-8")


def load_strict_json_bytes(raw: bytes, label: str) -> Any:
    try:
        return json.loads(
            raw.decode("utf-8", errors="strict"),
            object_pairs_hook=reject_duplicate_keys,
            parse_constant=reject_nonfinite_number,
        )
    except (UnicodeDecodeError, json.JSONDecodeError, ValueError) as error:
        raise ValueError(f"{label} is not strict JSON: {error}") from error


def read_strict_json_file(path: Path, label: str) -> Any:
    try:
        return load_strict_json_bytes(path.read_bytes(), label)
    except OSError as error:
        raise ValueError(f"{label} could not be read: {error}") from error


def validate_manifest(value: Any) -> tuple[dict[str, Any], bytes]:
    require(isinstance(value, dict), "review manifest must be an object")
    require(
        set(value)
        == {
            "contract",
            "packageId",
            "packageSha256",
            "themeId",
            "anchorEventId",
            "productionTarget",
            "productionReachable",
            "items",
        },
        "review manifest fields drift",
    )
    require(value.get("contract") == PACK_CONTRACT, "review contract drift")
    require(value.get("productionReachable") is False, "review package reaches production")
    require(TOKEN_PATTERN.fullmatch(value.get("packageId", "")) is not None, "package id invalid")
    require(SHA256_PATTERN.fullmatch(value.get("packageSha256", "")) is not None, "package hash invalid")
    for field in ("themeId", "anchorEventId"):
        require(TOKEN_PATTERN.fullmatch(value.get(field, "")) is not None, f"{field} invalid")
    target = value.get("productionTarget")
    require(
        isinstance(target, dict) and set(target) == {"eventId", "styleId"},
        "production target invalid",
    )
    require(
        all(TOKEN_PATTERN.fullmatch(target.get(field, "")) is not None for field in target),
        "production target identity invalid",
    )
    items = value.get("items")
    require(isinstance(items, list) and len(items) == 1, "review UI requires exactly one item")
    item = items[0]
    require(
        isinstance(item, dict)
        and set(item)
        == {
            "slotId",
            "candidateEventId",
            "candidateScoreSha256",
            "candidateWavSha256",
            "preflightReceiptSha256",
        },
        "review item fields drift",
    )
    require(item.get("slotId") == "candidate_01", "review slot must be candidate_01")
    require(TOKEN_PATTERN.fullmatch(item.get("candidateEventId", "")) is not None, "candidate event invalid")
    for field in ("candidateScoreSha256", "candidateWavSha256", "preflightReceiptSha256"):
        require(SHA256_PATTERN.fullmatch(item.get(field, "")) is not None, f"{field} invalid")

    content = {
        "contract": value["contract"],
        "themeId": value["themeId"],
        "anchorEventId": value["anchorEventId"],
        "productionTarget": target,
        "productionReachable": False,
        "items": items,
    }
    expected_hash = sha256(canonical_json_bytes(content)).hexdigest()
    require(value["packageSha256"] == expected_hash, "review package hash drift")
    require(value["packageId"] == f"system_review_{expected_hash[:16]}", "review package id drift")
    return value, canonical_json_bytes(value)


def validate_response(value: Any, manifest: dict[str, Any]) -> dict[str, Any]:
    require(isinstance(value, dict), "response must be an object")
    require(
        set(value)
        == {
            "contract",
            "reviewId",
            "reviewerId",
            "packageId",
            "packageSha256",
            "slotId",
            "candidateScoreSha256",
            "candidateWavSha256",
            "preflightReceiptSha256",
            "productionTarget",
            "eventClarity",
            "causalCoherence",
            "comfort",
            "repetitionSuitable",
            "productionUsable",
            "themeCohesive",
            "qualityTier",
            "decisionConfidence",
            "notes",
        },
        "response fields drift",
    )
    item = manifest["items"][0]
    require(value.get("contract") == REVIEW_CONTRACT, "human review contract drift")
    for field in ("reviewId", "reviewerId"):
        require(TOKEN_PATTERN.fullmatch(value.get(field, "")) is not None, f"{field} invalid")
    for field in ("packageId", "packageSha256"):
        require(value.get(field) == manifest[field], f"{field} rebound")
    for field in ("slotId", "candidateScoreSha256", "candidateWavSha256", "preflightReceiptSha256"):
        require(value.get(field) == item[field], f"{field} rebound")
    require(value.get("productionTarget") == manifest["productionTarget"], "production target rebound")
    for field in (
        "eventClarity",
        "causalCoherence",
        "comfort",
        "repetitionSuitable",
        "productionUsable",
        "themeCohesive",
    ):
        require(type(value.get(field)) is bool, f"{field} must be boolean")
    require(value.get("qualityTier") in {"reject", "marginal", "solid", "exceptional"}, "quality tier invalid")
    require(value.get("decisionConfidence") in {"low", "medium", "high"}, "confidence invalid")
    notes = value.get("notes")
    require(isinstance(notes, str) and len(notes) <= 1_000, "notes invalid")
    require(
        not any(ord(character) < 32 or 127 <= ord(character) <= 159 for character in notes),
        "notes contain control characters",
    )
    return value


def persist_response_write_once(response_path: Path, value: dict[str, Any]) -> None:
    response_path.parent.mkdir(parents=True, exist_ok=True)
    if response_path.exists():
        raise ResponseAlreadyExistsError("a completed human response already exists")
    encoded = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
    descriptor, temporary_name = tempfile.mkstemp(
        dir=response_path.parent,
        prefix=f".{response_path.name}.",
        suffix=".tmp",
    )
    temporary = Path(temporary_name)
    try:
        with os.fdopen(descriptor, "wb") as stream:
            stream.write(encoded)
            stream.flush()
            os.fsync(stream.fileno())
        if response_path.exists():
            raise ResponseAlreadyExistsError("a completed human response already exists")
        os.replace(temporary, response_path)
    finally:
        temporary.unlink(missing_ok=True)


def make_handler(
    response_path: Path,
    manifest: dict[str, Any],
    manifest_bytes: bytes,
    page_bytes: bytes,
    wav_bytes: bytes,
):
    persistence_lock = threading.Lock()
    static = {
        "/": ("text/html; charset=utf-8", page_bytes),
        "/review.html": ("text/html; charset=utf-8", page_bytes),
        "/review-manifest.json": ("application/json; charset=utf-8", manifest_bytes),
        "/candidate_01.wav": ("audio/wav", wav_bytes),
    }

    class ReviewHandler(BaseHTTPRequestHandler):
        def end_headers(self) -> None:
            self.send_header("Cache-Control", "no-store")
            self.send_header("X-Content-Type-Options", "nosniff")
            super().end_headers()

        def do_GET(self) -> None:
            path = unquote(urlsplit(self.path).path)
            if path == "/health":
                self.send_json(HTTPStatus.OK, {"status": "ready", "responseExists": response_path.is_file()})
                return
            cached = static.get(path)
            if cached is None:
                self.send_json(HTTPStatus.NOT_FOUND, {"error": "not_found"})
                return
            self.send_bytes(HTTPStatus.OK, cached[0], cached[1])

        def do_POST(self) -> None:
            if unquote(urlsplit(self.path).path) != "/submit":
                self.send_json(HTTPStatus.NOT_FOUND, {"error": "not_found"})
                return
            try:
                length_text = self.headers.get("Content-Length")
                require(length_text is not None and length_text.isdigit(), "content length missing")
                length = int(length_text)
                require(0 < length <= MAX_RESPONSE_BYTES, "response size invalid")
                require(self.headers.get_content_type() == "application/json", "content type must be application/json")
                payload = load_strict_json_bytes(self.rfile.read(length), "human response")
                validated = validate_response(payload, manifest)
                with persistence_lock:
                    persist_response_write_once(response_path, validated)
            except ResponseAlreadyExistsError as error:
                self.send_json(HTTPStatus.CONFLICT, {"error": "response_exists", "message": str(error)})
                return
            except ValueError as error:
                self.send_json(HTTPStatus.BAD_REQUEST, {"error": "invalid_response", "message": str(error)})
                return
            except OSError as error:
                self.send_json(HTTPStatus.INTERNAL_SERVER_ERROR, {"error": "persistence_failed", "message": str(error)})
                return
            self.send_json(HTTPStatus.OK, {"status": "saved", "responseFile": response_path.name})

        def send_json(self, status: HTTPStatus, value: dict[str, Any]) -> None:
            self.send_bytes(
                status,
                "application/json; charset=utf-8",
                (json.dumps(value, ensure_ascii=False) + "\n").encode("utf-8"),
            )

        def send_bytes(self, status: HTTPStatus, content_type: str, body: bytes) -> None:
            self.send_response(status)
            self.send_header("Content-Type", content_type)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, format: str, *args: Any) -> None:
            print(f"[review-server] {self.address_string()} {format % args}", flush=True)

    return ReviewHandler


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, required=True)
    parser.add_argument("--response", type=Path, required=True)
    parser.add_argument("--port", type=int, default=8766)
    args = parser.parse_args()
    root = args.root.resolve()
    response_path = args.response.resolve()
    require(root.is_dir(), "review root missing")
    manifest, manifest_bytes = validate_manifest(
        read_strict_json_file(root / "review-manifest.json", "review manifest")
    )
    wav_bytes = (root / "candidate_01.wav").read_bytes()
    require(
        sha256(wav_bytes).hexdigest() == manifest["items"][0]["candidateWavSha256"],
        "candidate WAV hash drift",
    )
    page_bytes = Path(__file__).with_name("system_interaction_candidate_review.html").read_bytes()
    server = ThreadingHTTPServer(
        ("127.0.0.1", args.port),
        make_handler(response_path, manifest, manifest_bytes, page_bytes, wav_bytes),
    )
    print(
        json.dumps(
            {"status": "ready", "url": f"http://127.0.0.1:{args.port}/", "response": str(response_path)},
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
