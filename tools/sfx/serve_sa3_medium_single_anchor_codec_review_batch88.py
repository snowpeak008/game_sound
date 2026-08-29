"""Serve the immutable Batch88 codec diagnostic and save one strict human response."""

from __future__ import annotations

import argparse
from datetime import datetime
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import importlib.util
import json
import mimetypes
import os
from pathlib import Path, PurePosixPath
import threading
from urllib.parse import unquote, urlsplit
import uuid

from jsonschema import Draft202012Validator, FormatChecker


ROOT = Path(__file__).resolve().parents[2]
DEFAULT_ROOT = ROOT / "outputs/sfx-batch88/sa3-medium-single-anchor-codec-diagnostic-v1"
PACK_SCHEMA = ROOT / "schemas/sfx/model-generated-sfx-single-anchor-codec-review-pack.v1.schema.json"
RESPONSE_SCHEMA = ROOT / "schemas/sfx/model-generated-sfx-single-anchor-codec-human-review.v1.schema.json"
PAGE_TEMPLATE = ROOT / "tools/sfx/sa3_medium_single_anchor_codec_review_batch88.html"
MAX_BODY = 32 * 1024


def load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot import {path}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


RUNNER = load_module(
    "batch88_codec_runner",
    ROOT / "tools/sfx/run_sa3_medium_single_anchor_codec_diagnostic_batch88.py",
)
BUILDER = load_module(
    "batch88_codec_review_builder",
    ROOT / "tools/sfx/build_sa3_medium_single_anchor_codec_review_batch88.py",
)


class ReviewAuthority:
    def __init__(self, root: Path):
        self.root = root.resolve(strict=True)
        self.response_path = self.root / "human-response.json"
        self.lock = threading.Lock()
        self.pack_schema = RUNNER.strict_json(PACK_SCHEMA)
        self.response_schema = RUNNER.strict_json(RESPONSE_SCHEMA)
        self.pack_validator = Draft202012Validator(
            self.pack_schema, format_checker=FormatChecker()
        )
        self.response_validator = Draft202012Validator(
            self.response_schema, format_checker=FormatChecker()
        )
        self.cache = self.validate_and_cache()

    def validate_and_cache(self) -> dict[str, bytes]:
        diagnostic = BUILDER.validate_diagnostic(self.root)
        manifest_path = self.root / "review-manifest.json"
        manifest_raw = manifest_path.read_bytes()
        manifest = RUNNER.strict_json(manifest_path)
        errors = sorted(self.pack_validator.iter_errors(manifest), key=lambda e: list(e.path))
        if errors:
            raise ValueError(f"review manifest schema failure: {errors[0].message}")
        expected_sha = RUNNER.sha256_bytes(
            RUNNER.canonical_bytes(BUILDER.review_content(manifest))
        )
        if manifest["reviewPackageSha256"] != expected_sha:
            raise ValueError("review package SHA rebound")
        if manifest["reviewPackageId"] != f"sa3_codec_review_{expected_sha[:16]}":
            raise ValueError("review package ID rebound")
        diagnostic_path = self.root / "diagnostic-manifest.json"
        if manifest["diagnosticManifestRawSha256"] != RUNNER.sha256_file(diagnostic_path):
            raise ValueError("diagnostic manifest raw SHA rebound")
        if manifest["diagnosticPackageId"] != diagnostic["packageId"]:
            raise ValueError("diagnostic package ID rebound")
        if manifest["diagnosticPackageSha256"] != diagnostic["packageSha256"]:
            raise ValueError("diagnostic package SHA rebound")
        cache = {
            "/review-manifest.json": manifest_raw,
            "/index.html": PAGE_TEMPLATE.read_bytes(),
            "/review.html": PAGE_TEMPLATE.read_bytes(),
        }
        role_order = ["source_original", "resample_only_control", "codec_reconstruction"]
        if [item["role"] for item in manifest["artifacts"]] != role_order:
            raise ValueError("review artifact role order rebound")
        if [item["order"] for item in manifest["artifacts"]] != [1, 2, 3]:
            raise ValueError("review artifact order rebound")
        for item in manifest["artifacts"]:
            path = self.root / item["auditionFile"]
            raw = path.read_bytes()
            if RUNNER.sha256_bytes(raw) != item["auditionWavSha256"]:
                raise ValueError(f"audition derivative rebound: {path.name}")
            cache[f"/{path.name}"] = raw
        if (self.root / "index.html").read_bytes() != cache["/index.html"]:
            raise ValueError("index page differs from trusted template")
        if (self.root / "review.html").read_bytes() != cache["/review.html"]:
            raise ValueError("review page differs from trusted template")
        self.manifest = manifest
        return cache

    def validate_response(self, value: object) -> None:
        errors = sorted(self.response_validator.iter_errors(value), key=lambda e: list(e.path))
        if errors:
            raise ValueError(errors[0].message)
        assert isinstance(value, dict)
        manifest = self.manifest
        by_role = {item["role"]: item for item in manifest["artifacts"]}
        exact = {
            "reviewId": "human_sa3_codec_anchor_batch88_v1",
            "reviewPackageId": manifest["reviewPackageId"],
            "reviewPackageSha256": manifest["reviewPackageSha256"],
            "diagnosticManifestRawSha256": manifest["diagnosticManifestRawSha256"],
            "sourceAuthorityWavSha256": by_role["source_original"]["authorityWavSha256"],
            "resampleControlAuthorityWavSha256": by_role["resample_only_control"]["authorityWavSha256"],
            "codecReconstructionAuthorityWavSha256": by_role["codec_reconstruction"]["authorityWavSha256"],
            "sourceAuditionWavSha256": by_role["source_original"]["auditionWavSha256"],
            "resampleControlAuditionWavSha256": by_role["resample_only_control"]["auditionWavSha256"],
            "codecReconstructionAuditionWavSha256": by_role["codec_reconstruction"]["auditionWavSha256"],
        }
        for key, expected in exact.items():
            if value.get(key) != expected:
                raise ValueError(f"response binding rebound: {key}")
        reviewed = str(value["reviewedAtUtc"])
        if not reviewed.endswith("Z"):
            raise ValueError("review timestamp must end in Z")
        datetime.fromisoformat(reviewed[:-1] + "+00:00")
        positive = all(
            value[key]
            for key in (
                "resampleOnlyTransparent",
                "sourceIdentityPreserved",
                "temporalEnvelopePreserved",
                "materialPreserved",
                "noNewArtifact",
                "comfort",
            )
        ) and value["qualityTier"] in ("solid", "exceptional") and value[
            "decisionConfidence"
        ] == "high"
        if not positive and len(value["notes"].strip()) < 2:
            raise ValueError("non-passing review requires a concrete note")

    def save_once(self, raw: bytes) -> str:
        value = json.loads(
            raw.decode("utf-8", errors="strict"),
            object_pairs_hook=self._pairs,
            parse_constant=self._reject_constant,
        )
        self.validate_response(value)
        with self.lock:
            # Revalidate all on-disk authorities at the persistence boundary.
            self.validate_and_cache()
            if self.response_path.exists():
                raise FileExistsError("human response already exists")
            payload = RUNNER.pretty_bytes(value)
            temporary = self.response_path.with_name(
                f".{self.response_path.name}.{uuid.uuid4().hex}.tmp"
            )
            try:
                with temporary.open("xb") as handle:
                    handle.write(payload)
                    handle.flush()
                    os.fsync(handle.fileno())
                os.replace(temporary, self.response_path)
            finally:
                if temporary.exists():
                    temporary.unlink()
        return RUNNER.sha256_file(self.response_path)

    @staticmethod
    def _pairs(values):
        result = {}
        for key, value in values:
            if key in result:
                raise ValueError(f"duplicate JSON key: {key}")
            result[key] = value
        return result

    @staticmethod
    def _reject_constant(value):
        raise ValueError(f"non-finite JSON constant: {value}")


def make_handler(authority: ReviewAuthority):
    class Handler(BaseHTTPRequestHandler):
        def send_json(self, status: int, value: object) -> None:
            raw = RUNNER.pretty_bytes(value)
            self.send_response(status)
            self.send_header("Content-Type", "application/json; charset=utf-8")
            self.send_header("Content-Length", str(len(raw)))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(raw)

        def do_GET(self) -> None:
            path = unquote(urlsplit(self.path).path)
            if path == "/health":
                self.send_json(
                    200,
                    {
                        "status": "ready",
                        "responseExists": authority.response_path.exists(),
                        "reviewPackageId": authority.manifest["reviewPackageId"],
                    },
                )
                return
            if path == "/":
                path = "/index.html"
            if PurePosixPath(path).suffix.lower() == ".wav" and path not in authority.cache:
                self.send_error(404)
                return
            raw = authority.cache.get(path)
            if raw is None:
                self.send_error(404)
                return
            mime = mimetypes.guess_type(path)[0] or "application/octet-stream"
            self.send_response(200)
            self.send_header("Content-Type", mime)
            self.send_header("Content-Length", str(len(raw)))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(raw)

        def do_POST(self) -> None:
            if urlsplit(self.path).path != "/submit":
                self.send_error(404)
                return
            try:
                length = int(self.headers.get("Content-Length", "0"))
                if length <= 0 or length > MAX_BODY:
                    raise ValueError("invalid request body length")
                raw = self.rfile.read(length)
                response_sha = authority.save_once(raw)
                self.send_json(200, {"saved": True, "responseSha256": response_sha})
            except FileExistsError as error:
                self.send_json(409, {"error": str(error)})
            except (UnicodeDecodeError, json.JSONDecodeError, ValueError) as error:
                self.send_json(400, {"error": str(error)})
            except OSError as error:
                self.send_json(500, {"error": f"persistence failure: {error}"})

        def log_message(self, format: str, *args) -> None:
            return

    return Handler


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--review-root", type=Path, default=DEFAULT_ROOT)
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=8814)
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    authority = ReviewAuthority(args.review_root)
    server = ThreadingHTTPServer((args.host, args.port), make_handler(authority))
    print(
        json.dumps(
            {
                "status": "ready",
                "url": f"http://{args.host}:{args.port}/",
                "reviewPackageId": authority.manifest["reviewPackageId"],
                "responseExists": authority.response_path.exists(),
                "manualReplayAllowed": True,
                "minimumCompletedPlayCountPerArtifact": 1,
                "scheduledRepeatRequirement": False,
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
