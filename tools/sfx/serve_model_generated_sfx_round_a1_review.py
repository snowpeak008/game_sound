from __future__ import annotations

import argparse
from datetime import datetime, timezone
import hashlib
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import re
import secrets
import threading
from typing import Any
from urllib.parse import unquote, urlsplit

from jsonschema import Draft202012Validator


ROOT = Path(__file__).resolve().parents[2]
DEFAULT_REVIEW = ROOT / "outputs/sfx-batch84/round-a1-blind-review-v1"
SCOPES = {
    "ui": "ui_system_interaction",
    "magic": "game_magic_skill",
}
TOKEN = re.compile(r"^[a-z][a-z0-9_]{2,95}$")
TIMESTAMP = re.compile(
    r"^[0-9]{4}-(?:0[1-9]|1[0-2])-(?:0[1-9]|[12][0-9]|3[01])T"
    r"(?:[01][0-9]|2[0-3]):[0-5][0-9]:[0-5][0-9]\.[0-9]{3}Z$"
)
CONTROL_CHARS = re.compile(r"[\x00-\x08\x0b\x0c\x0e-\x1f\x7f]")


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--review-root", type=Path, default=DEFAULT_REVIEW)
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=8810)
    return parser.parse_args()


def strict_pairs(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
    value: dict[str, Any] = {}
    for key, item in pairs:
        if key in value:
            raise ValueError(f"duplicate JSON key: {key}")
        value[key] = item
    return value


def strict_bytes(raw: bytes) -> dict[str, Any]:
    text = raw.decode("utf-8", errors="strict")
    if text.startswith("\ufeff"):
        raise ValueError("UTF-8 BOM is forbidden")
    return json.loads(
        text,
        object_pairs_hook=strict_pairs,
        parse_constant=lambda token: (_ for _ in ()).throw(
            ValueError(f"non-finite JSON value: {token}")
        ),
    )


def canonical_bytes(value: Any) -> bytes:
    return json.dumps(
        value,
        ensure_ascii=False,
        sort_keys=True,
        separators=(",", ":"),
        allow_nan=False,
    ).encode("utf-8")


def pretty_bytes(value: Any) -> bytes:
    return (
        json.dumps(value, ensure_ascii=False, indent=2, sort_keys=True, allow_nan=False)
        + "\n"
    ).encode("utf-8")


def sha(raw: bytes) -> str:
    return hashlib.sha256(raw).hexdigest()


def valid_timestamp(value: str) -> bool:
    if not isinstance(value, str) or not TIMESTAMP.fullmatch(value):
        return False
    try:
        parsed = datetime.strptime(value, "%Y-%m-%dT%H:%M:%S.%fZ").replace(tzinfo=timezone.utc)
    except ValueError:
        return False
    return parsed.strftime("%Y-%m-%dT%H:%M:%S.") + f"{parsed.microsecond // 1000:03d}Z" == value


def write_response_once(path: Path, raw: bytes) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_name(f".{path.name}.{secrets.token_hex(12)}.tmp")
    flags = os.O_CREAT | os.O_EXCL | os.O_WRONLY | getattr(os, "O_BINARY", 0)
    descriptor = os.open(temporary, flags, 0o600)
    try:
        offset = 0
        while offset < len(raw):
            offset += os.write(descriptor, raw[offset:])
        os.fsync(descriptor)
    finally:
        os.close(descriptor)
    try:
        if path.exists():
            raise FileExistsError(path)
        os.replace(temporary, path)
    finally:
        temporary.unlink(missing_ok=True)
    if path.read_bytes() != raw:
        raise OSError("saved response readback mismatch")


class ReviewAuthority:
    def __init__(
        self,
        review_root: Path,
        expected_item_count: int | dict[str, int] = 8,
    ):
        self.root = review_root.resolve()
        self.expected_item_count = expected_item_count
        self.page_path = self.root / "public/review.html"
        self.page_raw = self.page_path.read_bytes()
        self.page_sha = sha(self.page_raw)
        self.response_validator = self._schema_validator(
            ROOT / "schemas/sfx/model-generated-sfx-review-human-response.v1.schema.json"
        )
        self.lock = threading.Lock()
        self.scopes = {label: self._load_scope(label, scope) for label, scope in SCOPES.items()}

    def expected_count(self, label: str) -> int:
        count = (
            self.expected_item_count[label]
            if isinstance(self.expected_item_count, dict)
            else self.expected_item_count
        )
        if not isinstance(count, int) or count < 1:
            raise ValueError(f"invalid {label} expected item count")
        return count

    @staticmethod
    def _schema_validator(path: Path) -> Draft202012Validator:
        schema = strict_bytes(path.read_bytes())
        Draft202012Validator.check_schema(schema)
        return Draft202012Validator(schema)

    def _load_scope(self, label: str, scope: str) -> dict[str, Any]:
        expected_count = self.expected_count(label)
        public_path = self.root / f"public/{label}/public-listener-envelope.json"
        outer_path = self.root / f"public/{label}/outer-review-package.json"
        sealed_path = self.root / f"control/{label}/sealed-pre-review-control.json"
        balance_path = self.root / f"control/{label}/balance-plan.json"
        nonce_path = self.root / f"control/{label}/review-session-nonce.txt"
        paths = [public_path, outer_path, sealed_path, balance_path, nonce_path]
        if any(not path.is_file() for path in paths):
            raise FileNotFoundError(f"incomplete {label} review package")
        public_raw, outer_raw, sealed_raw, balance_raw, nonce_raw = [path.read_bytes() for path in paths]
        public = strict_bytes(public_raw)
        outer = strict_bytes(outer_raw)
        sealed = strict_bytes(sealed_raw)
        balance = strict_bytes(balance_raw)
        nonce = nonce_raw.decode("utf-8", errors="strict")
        if public["scopeId"] != scope or len(public["items"]) != expected_count:
            raise ValueError(f"{label} public denominator mismatch")
        if public["reviewSessionId"] != outer["reviewSessionId"] or outer["reviewSessionId"] != sealed["reviewSessionId"]:
            raise ValueError(f"{label} review session rebound")
        if outer["publicEnvelopeCanonicalSha256"] != sha(canonical_bytes(public)):
            raise ValueError(f"{label} public canonical rebound")
        if outer["sealedControlCanonicalSha256"] != sha(canonical_bytes(sealed)):
            raise ValueError(f"{label} sealed canonical rebound")
        if outer["sealedControlRawCommitmentSha256"] != sha(sealed_raw):
            raise ValueError(f"{label} sealed raw rebound")
        if outer["reviewSessionNonceSha256"] != sha(nonce_raw):
            raise ValueError(f"{label} nonce rebound")
        if public["orderPlanCommitmentSha256"] != sha(canonical_bytes(balance)):
            raise ValueError(f"{label} balance plan rebound")
        if public["orderPlanCommitmentSha256"] != sealed["balancePlan"]["planSha256"]:
            raise ValueError(f"{label} public/control order rebound")
        public_ids = [item["blindItemId"] for item in public["items"]]
        sealed_ids = [item["blindItemId"] for item in sealed["items"]]
        if public_ids != sealed_ids or len(set(public_ids)) != expected_count:
            raise ValueError(f"{label} blind item denominator mismatch")
        audio = {}
        audio_paths = {}
        for item, control in zip(public["items"], sealed["items"], strict=True):
            if item["servedWavSha256"] != control["finalWavSha256"]:
                raise ValueError(f"{label}/{item['blindItemId']} WAV rebound")
            path = self.root / f"public/{label}/audio/{item['blindItemId']}.wav"
            raw = path.read_bytes()
            if sha(raw) != item["servedWavSha256"]:
                raise ValueError(f"{label}/{item['blindItemId']} served bytes rebound")
            audio[item["blindItemId"]] = raw
            audio_paths[item["blindItemId"]] = path
        return {
            "label": label,
            "scope": scope,
            "paths": paths,
            "pathHashes": {str(path): sha(path.read_bytes()) for path in paths},
            "audioPaths": audio_paths,
            "public": public,
            "publicRaw": public_raw,
            "outer": outer,
            "outerRaw": outer_raw,
            "sealed": sealed,
            "sealedRaw": sealed_raw,
            "balance": balance,
            "nonce": nonce,
            "audio": audio,
            "responsePath": self.root / f"control/{label}/human-response.json",
        }

    def assert_disk_unchanged(self, record: dict[str, Any]) -> None:
        if not self.page_path.is_file() or sha(self.page_path.read_bytes()) != self.page_sha:
            raise ValueError("review page changed after service startup")
        for path in record["paths"]:
            if not path.is_file() or sha(path.read_bytes()) != record["pathHashes"][str(path)]:
                raise ValueError(f"review authority changed after service startup: {path.name}")
        for blind_id, path in record["audioPaths"].items():
            if not path.is_file() or sha(path.read_bytes()) != sha(record["audio"][blind_id]):
                raise ValueError(f"review audio changed after service startup: {blind_id}")

    def context(self, label: str) -> dict[str, Any]:
        record = self.scopes[label]
        return {
            "reviewSessionId": record["public"]["reviewSessionId"],
            "scopeId": record["scope"],
            "publicEnvelopeRawSha256": sha(record["publicRaw"]),
            "publicEnvelopeCanonicalSha256": sha(canonical_bytes(record["public"])),
            "outerPackageRawSha256": sha(record["outerRaw"]),
            "outerPackageCanonicalSha256": sha(canonical_bytes(record["outer"])),
            "sealedControlRawCommitmentSha256": sha(record["sealedRaw"]),
            "reviewSessionNonce": record["nonce"],
            "expectedItemCount": self.expected_count(label),
            "expectedReviewId": self.expected_review_id(label),
            "responseExists": record["responsePath"].exists(),
        }

    def expected_review_id(self, label: str) -> str:
        return f"human_a1_{label}_batch84_v1"

    def validate_response(self, label: str, value: dict[str, Any]) -> list[str]:
        record = self.scopes[label]
        errors = [
            f"{list(error.path)} {error.message}"
            for error in sorted(self.response_validator.iter_errors(value), key=lambda error: list(error.path))
        ]
        if errors:
            return errors
        public, outer = record["public"], record["outer"]
        exact = {
            "reviewId": f"human_a1_{label}_batch84_v1",
            "reviewSessionId": public["reviewSessionId"],
            "outerPackageCanonicalSha256": sha(canonical_bytes(outer)),
            "publicEnvelopeCanonicalSha256": sha(canonical_bytes(public)),
            "sealedControlRawCommitmentSha256": sha(record["sealedRaw"]),
            "reviewSessionNonce": record["nonce"],
            "submittedVia": "local_human_review_page",
            "humanAttestation": True,
            "humanReviewComplete": True,
            "writeOnce": True,
            "productionQualificationGranted": False,
        }
        for key, expected in exact.items():
            if value.get(key) != expected:
                errors.append(f"response rebound: {key}")
        reviewer = value["reviewer"]
        if reviewer != {
            "kind": "human",
            "reviewerId": "human_reviewer",
            "reviewedAtUtc": reviewer.get("reviewedAtUtc"),
        }:
            errors.append("reviewer identity rebound")
        if not TOKEN.fullmatch(reviewer.get("reviewerId", "")) or not valid_timestamp(reviewer.get("reviewedAtUtc", "")):
            errors.append("invalid reviewer token or timestamp")
        reviews = value["itemReviews"]
        if len(reviews) != self.expected_count(label) or value["pairDecisions"] != []:
            errors.append("response denominator mismatch")
            return errors
        for index, (item, review) in enumerate(zip(public["items"], reviews, strict=True), 1):
            if review["order"] != index or review["blindItemId"] != item["blindItemId"]:
                errors.append(f"item order rebound at {index}")
                continue
            if review["servedWavSha256"] != item["servedWavSha256"] or review["scopeId"] != record["scope"]:
                errors.append(f"{item['blindItemId']} audio/scope rebound")
            evidence = review["playbackEvidence"]
            expected_count = item["playbackProtocol"]["requiredRepeatCount"]
            onsets = evidence["requiredSequenceOnsetsMs"]
            if evidence["requiredSequenceCompleted"] is not True or len(onsets) != expected_count:
                errors.append(f"{item['blindItemId']} playback incomplete")
            if onsets and onsets[0] < evidence["singleOnsetMs"] + item["audioDurationMs"]:
                errors.append(f"{item['blindItemId']} repeat began before single play ended")
            interval = item["playbackProtocol"]["repeatIntervalMs"]
            tolerance = item["playbackProtocol"]["onsetToleranceMs"]
            for onset_index in range(1, len(onsets)):
                if abs(onsets[onset_index] - onsets[onset_index - 1] - interval) > tolerance:
                    errors.append(f"{item['blindItemId']} playback interval outside tolerance")
            expected_kind = "ui" if label == "ui" else "magic"
            if review["domainFields"]["kind"] != expected_kind:
                errors.append(f"{item['blindItemId']} domain fields rebound")
            if CONTROL_CHARS.search(review["notes"]):
                errors.append(f"{item['blindItemId']} notes contain forbidden controls")
        return errors


def home_page(authority: ReviewAuthority) -> bytes:
    ui_done = authority.scopes["ui"]["responsePath"].exists()
    magic_done = authority.scopes["magic"]["responsePath"].exists()
    ui_count = authority.expected_count("ui")
    magic_count = authority.expected_count("magic")
    raw = f"""<!doctype html><html lang=\"zh-CN\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Timbre 匿名试听入口</title><style>body{{font:16px/1.6 system-ui;background:#0b0e13;color:#edf2ff;max-width:760px;margin:50px auto;padding:20px}}a{{display:block;margin:18px 0;padding:22px;border:1px solid #34445f;border-radius:14px;background:#141923;color:#9bc0ff;text-decoration:none}}small{{color:#9aa7bd}}</style><h1>模型音效匿名试听</h1><p>两个范围独立提交，不显示模型身份。请先完成 UI，再完成魔法。</p><a href=\"/ui/\"><strong>UI / 系统交互：{ui_count} 条</strong><br><small>{'已提交' if ui_done else '待试听'}</small></a><a href=\"/magic/\"><strong>游戏魔法技能：{magic_count} 条</strong><br><small>{'已提交' if magic_done else '待试听'}</small></a></html>"""
    return raw.encode("utf-8")


def make_handler(authority: ReviewAuthority):
    class Handler(BaseHTTPRequestHandler):
        server_version = "TimbreRoundA1Review/1.0"

        def log_message(self, format: str, *args: Any) -> None:
            print(f"{self.client_address[0]} {format % args}", flush=True)

        def send_raw(self, status: int, raw: bytes, content_type: str, head_only: bool = False) -> None:
            self.send_response(status)
            self.send_header("Content-Type", content_type)
            self.send_header("Content-Length", str(len(raw)))
            self.send_header("Cache-Control", "no-store")
            self.send_header("X-Content-Type-Options", "nosniff")
            self.end_headers()
            if not head_only:
                self.wfile.write(raw)

        def send_json(self, status: int, value: Any) -> None:
            self.send_raw(status, pretty_bytes(value), "application/json; charset=utf-8")

        def route_get(self, head_only: bool = False) -> None:
            path = unquote(urlsplit(self.path).path)
            if path == "/health":
                self.send_json(
                    200,
                    {
                        "status": "ready",
                        "uiResponseExists": authority.scopes["ui"]["responsePath"].exists(),
                        "magicResponseExists": authority.scopes["magic"]["responsePath"].exists(),
                    },
                )
                return
            if path == "/":
                self.send_raw(200, home_page(authority), "text/html; charset=utf-8", head_only)
                return
            if path in {"/ui", "/magic"}:
                self.send_response(308)
                self.send_header("Location", f"{path}/")
                self.end_headers()
                return
            if path in {"/ui/", "/magic/", "/ui/review.html", "/magic/review.html"}:
                self.send_raw(200, authority.page_raw, "text/html; charset=utf-8", head_only)
                return
            match = re.fullmatch(r"/api/(ui|magic)/(context|public|outer)", path)
            if match:
                label, resource = match.groups()
                record = authority.scopes[label]
                if resource == "context":
                    self.send_json(200, authority.context(label))
                elif resource == "public":
                    self.send_raw(200, record["publicRaw"], "application/json; charset=utf-8", head_only)
                else:
                    self.send_raw(200, record["outerRaw"], "application/json; charset=utf-8", head_only)
                return
            audio_match = re.fullmatch(r"/audio/(ui|magic)/(blind_(?:ui|magic)_[0-9]{2})\.wav", path)
            if audio_match:
                label, blind_id = audio_match.groups()
                raw = authority.scopes[label]["audio"].get(blind_id)
                if raw is None:
                    self.send_json(404, {"error": "unknown bound audio"})
                else:
                    self.send_raw(200, raw, "audio/wav", head_only)
                return
            self.send_json(404, {"error": "not found"})

        def do_GET(self) -> None:
            self.route_get(False)

        def do_HEAD(self) -> None:
            self.route_get(True)

        def do_POST(self) -> None:
            match = re.fullmatch(r"/api/(ui|magic)/submit", unquote(urlsplit(self.path).path))
            if not match:
                self.send_json(404, {"error": "not found"})
                return
            label = match.group(1)
            if self.headers.get_content_type() != "application/json":
                self.send_json(415, {"error": "application/json required"})
                return
            try:
                length = int(self.headers.get("Content-Length", "0"))
            except ValueError:
                self.send_json(400, {"error": "invalid Content-Length"})
                return
            if length < 2 or length > 256_000:
                self.send_json(413, {"error": "invalid response size"})
                return
            raw = self.rfile.read(length)
            try:
                value = strict_bytes(raw)
            except (UnicodeDecodeError, ValueError, json.JSONDecodeError) as error:
                self.send_json(400, {"error": f"strict JSON decode failed: {error}"})
                return
            with authority.lock:
                record = authority.scopes[label]
                if record["responsePath"].exists():
                    self.send_json(409, {"error": "human response already exists"})
                    return
                try:
                    authority.assert_disk_unchanged(record)
                    errors = authority.validate_response(label, value)
                    if errors:
                        self.send_json(400, {"error": "response validation failed", "details": errors})
                        return
                    persisted = pretty_bytes(value)
                    write_response_once(record["responsePath"], persisted)
                except FileExistsError:
                    self.send_json(409, {"error": "human response already exists"})
                    return
                except (OSError, ValueError) as error:
                    self.send_json(500, {"error": f"persistence failed: {error}"})
                    return
            self.send_json(201, {"saved": True, "responseRawSha256": sha(persisted)})

    return Handler


def main() -> int:
    arguments = parse_args()
    authority = ReviewAuthority(arguments.review_root)
    server = ThreadingHTTPServer((arguments.host, arguments.port), make_handler(authority))
    print(
        json.dumps(
            {
                "status": "ready",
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
