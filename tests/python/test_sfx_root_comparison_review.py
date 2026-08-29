from __future__ import annotations

from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import copy
from hashlib import sha256
from http.server import ThreadingHTTPServer
import importlib.util
import json
from pathlib import Path
import threading
from typing import Iterator
from unittest.mock import patch
from urllib.error import HTTPError
from urllib.request import Request, urlopen

from jsonschema import Draft202012Validator
from referencing import Registry, Resource


ROOT = Path(__file__).resolve().parents[2]


def load_server():
    path = ROOT / "tools/sfx/serve_local_blind_review.py"
    spec = importlib.util.spec_from_file_location("root_comparison_review_server", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


SERVER = load_server()


def read_json(path: str) -> dict:
    return json.loads((ROOT / path).read_text(encoding="utf-8"))


def canonical_bytes(value: object) -> bytes:
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")


def pretty_bytes(value: object) -> bytes:
    return json.dumps(value, ensure_ascii=False, indent=2).encode("utf-8")


def artifact_payloads(order: int) -> tuple[bytes, dict, dict]:
    return (
        f"fixture WAV bytes {order}".encode(),
        {
            "contract": "fixture_system_interaction_event_score_v1",
            "event_id": "menu_item_selected",
            "engine_source_sha256": sha256(f"fixture engine {order}".encode()).hexdigest(),
            "fixture_order": order,
        },
        {
            "contract": "fixture_system_interaction_root_preflight_v1",
            "passed": True,
            "fixture_order": order,
        },
    )


def comparison_pack() -> dict:
    source_pack = read_json(
        "outputs/sfx-batch71/chip-retro-menu-select-root-anchor-v1/rust-review-pack-manifest.json"
    )
    items = []
    slugs = ("polymer-dimple", "porcelain-point", "raster-logic")
    for order, (expected, slug) in enumerate(
        zip(SERVER.ROOT_COMPARISON_EXPECTED_ITEMS, slugs, strict=True), start=1
    ):
        root_pack = copy.deepcopy(source_pack)
        binding = read_json(
            f"schemas/sfx/qualification/system-interaction-root-anchor-binding.{slug}-menu-item-selected.v1.json"
        )
        audio, score, preflight = artifact_payloads(order)
        root_pack["item"]["wavSha256"] = sha256(audio).hexdigest()
        root_pack["item"]["scoreSha256"] = sha256(canonical_bytes(score)).hexdigest()
        root_pack["item"]["preflightReceiptSha256"] = sha256(canonical_bytes(preflight)).hexdigest()
        root_pack["rootTarget"] = {
            "contract": "timbre_system_interaction_root_anchor_review_target_v1",
            "bindingId": binding["bindingId"],
            "bindingSha256": sha256(canonical_bytes(binding)).hexdigest(),
            "approvalManifestId": binding["approvalManifestId"],
            "catalogId": binding["catalogId"],
            "catalogVersion": binding["catalogVersion"],
            "requiredProfileId": binding["requiredProfileId"],
            "slotId": binding["slotId"],
            "themeId": binding["themeId"],
            "eventId": binding["eventId"],
            "scoreSha256": root_pack["item"]["scoreSha256"],
            "briefId": binding["briefId"],
            "briefSha256": binding["briefSha256"],
            "styleId": binding["styleId"],
        }
        root_content = {
            "contract": root_pack["contract"],
            "rootTarget": root_pack["rootTarget"],
            "productionReachable": root_pack["productionReachable"],
            "item": root_pack["item"],
        }
        root_pack_sha = sha256(canonical_bytes(root_content)).hexdigest()
        root_pack["packageId"] = f"system_root_review_{root_pack_sha[:16]}"
        root_pack["packageSha256"] = root_pack_sha
        items.append(
            {
                "reviewItemId": expected["reviewItemId"],
                "order": order,
                "displayName": expected["displayName"],
                "mechanismSummary": expected["mechanismSummary"],
                "causalSummary": expected["causalSummary"],
                "forbiddenInterpretations": expected["forbiddenInterpretations"],
                "audioFile": expected["audioFile"],
                "rootPackManifestSha256": sha256(pretty_bytes(root_pack)).hexdigest(),
                "rootPack": root_pack,
            }
        )
    content = {
        "contract": "timbre_system_interaction_root_comparison_review_pack_v1",
        "eventId": "menu_item_selected",
        "catalogSlotId": "select",
        "productionReachable": False,
        "items": items,
    }
    package_sha = sha256(canonical_bytes(content)).hexdigest()
    return {
        "contract": content["contract"],
        "packageId": f"system_root_comparison_{package_sha[:16]}",
        "packageSha256": package_sha,
        "eventId": content["eventId"],
        "catalogSlotId": content["catalogSlotId"],
        "productionReachable": content["productionReachable"],
        "items": content["items"],
    }


def public_manifest(pack: dict) -> dict:
    return {
        "schemaVersion": "1.0.0",
        "reviewContract": "system_interaction_root_comparison_v1",
        "purpose": "bounded_three_root_candidate_comparison",
        **copy.deepcopy(pack),
        "humanReviewComplete": False,
        "productionQualificationGranted": False,
    }


def human_response(pack: dict) -> dict:
    reviewed_at = "2026-08-23T13:30:00.000Z"
    quality_tiers = ["reject", "marginal", "solid"]
    reviews = []
    for index, item in enumerate(pack["items"]):
        root_pack = item["rootPack"]
        root_item = root_pack["item"]
        reviews.append(
            {
                "reviewItemId": item["reviewItemId"],
                "rootReview": {
                    "contract": "timbre_system_interaction_root_anchor_human_review_v1",
                    "reviewId": f"root_review_{index + 1:02}",
                    "reviewerId": "human_reviewer",
                    "reviewedAtUtc": reviewed_at,
                    "packageId": root_pack["packageId"],
                    "packageSha256": root_pack["packageSha256"],
                    "slotId": root_item["slotId"],
                    "scoreSha256": root_item["scoreSha256"],
                    "wavSha256": root_item["wavSha256"],
                    "preflightReceiptSha256": root_item["preflightReceiptSha256"],
                    "rootTarget": root_pack["rootTarget"],
                    "eventClarity": index != 0,
                    "causalCoherence": True,
                    "themeIdentityClear": index == 2,
                    "comfort": index > 0,
                    "repetitionSuitable": index > 0,
                    "productionUsable": index == 2,
                    "qualityTier": quality_tiers[index],
                    "decisionConfidence": "high",
                    "notes": "  候选 A 原始文字，  " if index == 0 else f"候选 {index + 1} 原始文字",
                    "humanReviewComplete": True,
                    "productionQualificationGranted": False,
                },
            }
        )
    ids = [item["reviewItemId"] for item in pack["items"]]
    return {
        "contract": "timbre_system_interaction_root_comparison_human_review_v1",
        "reviewId": "root_comparison_review_01",
        "reviewerId": "human_reviewer",
        "reviewedAtUtc": reviewed_at,
        "packageId": pack["packageId"],
        "packageSha256": pack["packageSha256"],
        "reviews": reviews,
        "sameFamilyPairs": [
            {"left": ids[0], "right": ids[1], "relationship": "same_family_minor_variant", "notes": "  AB 原样，  "},
            {"left": ids[0], "right": ids[2], "relationship": "independent", "notes": "AC 原样"},
            {"left": ids[1], "right": ids[2], "relationship": "uncertain", "notes": "BC 原样"},
        ],
        "humanReviewComplete": True,
        "productionQualificationGranted": False,
    }


def write_comparison_artifacts(root: Path, manifest: dict) -> None:
    root.mkdir(parents=True, exist_ok=True)
    for order, item in enumerate(manifest["items"], start=1):
        audio, score, preflight = artifact_payloads(order)
        (root / item["audioFile"]).write_bytes(audio)
        root_pack_directory = root / "root-packs" / item["reviewItemId"]
        root_pack_directory.mkdir(parents=True, exist_ok=True)
        (root_pack_directory / "rust-review-pack-manifest.json").write_bytes(
            pretty_bytes(item["rootPack"])
        )
        (root_pack_directory / "candidate-event-score.json").write_bytes(pretty_bytes(score))
        (root_pack_directory / "machine-preflight-receipt.json").write_bytes(
            pretty_bytes(preflight)
        )
    write_top_pack_manifest(root, manifest)
    write_public_review_manifest(root, manifest)
    (root / "review.html").write_bytes(
        (ROOT / "tools/sfx/system_interaction_root_comparison_review.html").read_bytes()
    )


def write_top_pack_manifest(root: Path, manifest: dict) -> None:
    rust_pack = {field: manifest[field] for field in SERVER.ROOT_COMPARISON_PACK_FIELDS}
    (root / "rust-review-pack-manifest.json").write_bytes(pretty_bytes(rust_pack))


def write_public_review_manifest(root: Path, manifest: dict) -> None:
    (root / "review-manifest.json").write_bytes(pretty_bytes(manifest))


def rehash_public_comparison_manifest(manifest: dict) -> None:
    content = {
        "contract": manifest["contract"],
        "eventId": manifest["eventId"],
        "catalogSlotId": manifest["catalogSlotId"],
        "productionReachable": manifest["productionReachable"],
        "items": manifest["items"],
    }
    package_sha256 = sha256(canonical_bytes(content)).hexdigest()
    manifest["packageSha256"] = package_sha256
    manifest["packageId"] = f"system_root_comparison_{package_sha256[:16]}"


def schema_registry(*schemas: dict) -> Registry:
    registry = Registry()
    for schema in schemas:
        registry = registry.with_resource(schema["$id"], Resource.from_contents(schema))
    return registry


@contextmanager
def running_server(root: Path, response_path: Path, manifest: dict) -> Iterator[str]:
    write_comparison_artifacts(root, manifest)
    server = ThreadingHTTPServer(
        ("127.0.0.1", 0),
        SERVER.make_handler(root, response_path, manifest),
    )
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        yield f"http://127.0.0.1:{server.server_address[1]}"
    finally:
        server.shutdown()
        server.server_close()
        thread.join(timeout=5)


def post(url: str, body: bytes) -> tuple[int, dict]:
    request = Request(
        f"{url}/submit",
        data=body,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    try:
        with urlopen(request, timeout=5) as response:  # noqa: S310 - loopback-only test server
            return response.status, json.loads(response.read().decode("utf-8"))
    except HTTPError as error:
        return error.code, json.loads(error.read().decode("utf-8"))


def get_bytes(url: str, path: str) -> tuple[int, bytes]:
    with urlopen(f"{url}/{path}", timeout=5) as response:  # noqa: S310 - loopback-only test server
        return response.status, response.read()


def get_error_bytes(url: str, path: str) -> tuple[int, bytes]:
    try:
        return get_bytes(url, path)
    except HTTPError as error:
        return error.code, error.read()


def test_comparison_schemas_accept_only_the_bounded_three_pack_and_full_root_reviews() -> None:
    target_schema = read_json("schemas/sfx/system-interaction-root-anchor-review-target.v1.schema.json")
    root_pack_schema = read_json("schemas/sfx/system-interaction-root-anchor-review-pack.v1.schema.json")
    root_review_schema = read_json("schemas/sfx/system-interaction-root-anchor-human-review.v1.schema.json")
    pack_schema = read_json("schemas/sfx/system-interaction-root-comparison-review-pack.v1.schema.json")
    review_schema = read_json("schemas/sfx/system-interaction-root-comparison-human-review.v1.schema.json")
    registry = schema_registry(target_schema, root_pack_schema, root_review_schema, pack_schema, review_schema)
    pack = comparison_pack()
    response = human_response(pack)
    Draft202012Validator(pack_schema, registry=registry).validate(pack)
    Draft202012Validator(review_schema, registry=registry).validate(response)

    short_pack = copy.deepcopy(pack)
    short_pack["items"].pop()
    assert list(Draft202012Validator(pack_schema, registry=registry).iter_errors(short_pack))
    unknown = copy.deepcopy(response)
    unknown["reviews"][0]["future"] = True
    assert list(Draft202012Validator(review_schema, registry=registry).iter_errors(unknown))
    dishonest = copy.deepcopy(response)
    dishonest["productionQualificationGranted"] = True
    assert list(Draft202012Validator(review_schema, registry=registry).iter_errors(dishonest))


def test_comparison_validator_rebinds_every_root_review_and_preserves_text() -> None:
    pack = comparison_pack()
    manifest = public_manifest(pack)
    response = human_response(pack)
    assert SERVER.validate_response(response, manifest) is response
    assert response["reviews"][0]["rootReview"]["notes"] == "  候选 A 原始文字，  "
    assert response["sameFamilyPairs"][0]["notes"] == "  AB 原样，  "

    rebound = copy.deepcopy(response)
    rebound["reviews"][1]["rootReview"]["wavSha256"] = "0" * 64
    try:
        SERVER.validate_response(rebound, manifest)
    except ValueError as error:
        assert "wavSha256 binding drift" in str(error)
    else:
        raise AssertionError("rebound WAV identity must fail")

    reordered = copy.deepcopy(response)
    reordered["sameFamilyPairs"][0], reordered["sameFamilyPairs"][1] = (
        reordered["sameFamilyPairs"][1],
        reordered["sameFamilyPairs"][0],
    )
    try:
        SERVER.validate_response(reordered, manifest)
    except ValueError as error:
        assert "same-family identity/order drift" in str(error)
    else:
        raise AssertionError("reordered same-family pairs must fail")

    duplicate_review_id = copy.deepcopy(response)
    duplicate_review_id["reviews"][1]["rootReview"]["reviewId"] = (
        duplicate_review_id["reviews"][0]["rootReview"]["reviewId"]
    )
    try:
        SERVER.validate_response(duplicate_review_id, manifest)
    except ValueError as error:
        assert "nested review ids are not unique" in str(error)
    else:
        raise AssertionError("duplicate nested review ids must fail")


def test_comparison_handler_closes_root_manifests_audio_score_and_preflight(tmp_path: Path) -> None:
    pack = comparison_pack()
    manifest = public_manifest(pack)
    write_comparison_artifacts(tmp_path, manifest)
    response_path = tmp_path / "human-response.json"
    assert SERVER.make_handler(tmp_path, response_path, manifest)

    first = manifest["items"][0]
    root_pack_path = (
        tmp_path / "root-packs" / first["reviewItemId"] / "rust-review-pack-manifest.json"
    )
    root_pack_path.write_bytes(root_pack_path.read_bytes() + b" ")
    try:
        SERVER.make_handler(tmp_path, response_path, manifest)
    except ValueError as error:
        assert "manifest byte hash drift" in str(error)
    else:
        raise AssertionError("root manifest raw-byte drift must block server construction")

    write_comparison_artifacts(tmp_path, manifest)
    original_manifest_sha = first["rootPackManifestSha256"]
    duplicate_key_manifest = b'{"contract":"duplicate",' + root_pack_path.read_bytes()[1:]
    root_pack_path.write_bytes(duplicate_key_manifest)
    first["rootPackManifestSha256"] = sha256(duplicate_key_manifest).hexdigest()
    rehash_public_comparison_manifest(manifest)
    write_top_pack_manifest(tmp_path, manifest)
    write_public_review_manifest(tmp_path, manifest)
    try:
        SERVER.make_handler(tmp_path, response_path, manifest)
    except ValueError as error:
        assert "duplicate JSON key: contract" in str(error)
    else:
        raise AssertionError("duplicate-key root manifest must block server construction")
    first["rootPackManifestSha256"] = original_manifest_sha
    rehash_public_comparison_manifest(manifest)

    write_comparison_artifacts(tmp_path, manifest)
    audio_path = tmp_path / first["audioFile"]
    audio_path.write_bytes(audio_path.read_bytes() + b"drift")
    try:
        SERVER.make_handler(tmp_path, response_path, manifest)
    except ValueError as error:
        assert "WAV byte hash drift" in str(error)
    else:
        raise AssertionError("WAV drift must block server construction")

    write_comparison_artifacts(tmp_path, manifest)
    score_path = tmp_path / "root-packs" / first["reviewItemId"] / "candidate-event-score.json"
    score = json.loads(score_path.read_text(encoding="utf-8"))
    score["fixture_order"] = 99
    score_path.write_bytes(pretty_bytes(score))
    try:
        SERVER.make_handler(tmp_path, response_path, manifest)
    except ValueError as error:
        assert "score canonical hash drift" in str(error)
    else:
        raise AssertionError("score drift must block server construction")

    write_comparison_artifacts(tmp_path, manifest)
    preflight_path = (
        tmp_path / "root-packs" / first["reviewItemId"] / "machine-preflight-receipt.json"
    )
    preflight = json.loads(preflight_path.read_text(encoding="utf-8"))
    preflight["passed"] = False
    preflight_path.write_bytes(pretty_bytes(preflight))
    try:
        SERVER.make_handler(tmp_path, response_path, manifest)
    except ValueError as error:
        assert "preflight canonical hash drift" in str(error)
    else:
        raise AssertionError("preflight drift must block server construction")


def test_comparison_handler_rejects_outer_root_and_registered_copy_rebinding(tmp_path: Path) -> None:
    base = public_manifest(comparison_pack())

    projection_root = tmp_path / "projection"
    projection = copy.deepcopy(base)
    write_comparison_artifacts(projection_root, projection)
    top_path = projection_root / "rust-review-pack-manifest.json"
    top = json.loads(top_path.read_text(encoding="utf-8"))
    top["eventId"] = "menu_opened"
    top_path.write_bytes(pretty_bytes(top))
    try:
        SERVER.make_handler(projection_root, projection_root / "human.json", projection)
    except ValueError as error:
        assert "public projection drifted" in str(error)
    else:
        raise AssertionError("top-level Rust/public projection drift must block startup")

    outer_root = tmp_path / "outer"
    outer = copy.deepcopy(base)
    outer["packageSha256"] = "0" * 64
    write_comparison_artifacts(outer_root, outer)
    try:
        SERVER.make_handler(outer_root, outer_root / "human.json", outer)
    except ValueError as error:
        assert "outer canonical package identity drift" in str(error)
    else:
        raise AssertionError("outer canonical identity drift must block startup")

    nested_root = tmp_path / "nested"
    nested = copy.deepcopy(base)
    nested_pack = nested["items"][0]["rootPack"]
    nested_pack["packageSha256"] = "0" * 64
    nested["items"][0]["rootPackManifestSha256"] = sha256(pretty_bytes(nested_pack)).hexdigest()
    rehash_public_comparison_manifest(nested)
    write_comparison_artifacts(nested_root, nested)
    try:
        SERVER.make_handler(nested_root, nested_root / "human.json", nested)
    except ValueError as error:
        assert "nested canonical package identity drift" in str(error)
    else:
        raise AssertionError("nested root package identity drift must block startup")

    copy_root = tmp_path / "copy"
    copy_drift = copy.deepcopy(base)
    copy_drift["items"][0]["displayName"] = "看似合理但未注册的文案"
    rehash_public_comparison_manifest(copy_drift)
    write_comparison_artifacts(copy_root, copy_drift)
    try:
        SERVER.make_handler(copy_root, copy_root / "human.json", copy_drift)
    except ValueError as error:
        assert "registered displayName drift" in str(error)
    else:
        raise AssertionError("re-signed unregistered review copy must block startup")


def test_http_save_rejects_duplicate_keys_is_atomic_and_is_write_once(tmp_path: Path) -> None:
    pack = comparison_pack()
    manifest = public_manifest(pack)
    response = human_response(pack)
    response_path = tmp_path / "human-response.json"
    encoded = json.dumps(response, ensure_ascii=False).encode("utf-8")
    duplicate = encoded.replace(b"{", b'{"contract":"duplicate",', 1)
    with running_server(tmp_path, response_path, manifest) as url:
        status, body = post(url, duplicate)
        assert status == 400
        assert body["error"] == "invalid_review_response"
        assert "duplicate JSON key: contract" in body["message"]
        assert not response_path.exists()

        with ThreadPoolExecutor(max_workers=2) as pool:
            results = list(pool.map(lambda _: post(url, encoded), range(2)))
        assert sorted(result[0] for result in results) == [200, 409]
        conflict = next(body for status, body in results if status == 409)
        assert conflict["error"] == "review_response_already_exists"

    raw = response_path.read_bytes()
    saved = json.loads(raw.decode("utf-8", errors="strict"), object_pairs_hook=SERVER.reject_duplicate_keys)
    assert saved["reviews"][0]["rootReview"]["notes"] == "  候选 A 原始文字，  "
    assert saved["sameFamilyPairs"][0]["notes"] == "  AB 原样，  "
    assert not list(tmp_path.glob(".human-response.json.*.tmp"))


def test_http_comparison_rejects_invalid_nested_review_id_and_fake_utc_shape(tmp_path: Path) -> None:
    pack = comparison_pack()
    manifest = public_manifest(pack)
    response = human_response(pack)
    response_path = tmp_path / "human-response.json"
    with running_server(tmp_path, response_path, manifest) as url:
        bad_id = copy.deepcopy(response)
        bad_id["reviews"][0]["rootReview"]["reviewId"] = "BAD-ID"
        status, body = post(url, json.dumps(bad_id, ensure_ascii=False).encode("utf-8"))
        assert status == 400
        assert body["error"] == "invalid_review_response"
        assert "root review id invalid" in body["message"]

        fake_time = copy.deepcopy(response)
        fake_time["reviews"][0]["rootReview"]["reviewedAtUtc"] = "abcd-ef-ghTij:kl:mnZ"
        status, body = post(url, json.dumps(fake_time, ensure_ascii=False).encode("utf-8"))
        assert status == 400
        assert body["error"] == "invalid_review_response"
        assert "root review time invalid" in body["message"]
        assert not response_path.exists()


def test_http_comparison_caches_verified_audio_and_revalidates_before_save(tmp_path: Path) -> None:
    pack = comparison_pack()
    manifest = public_manifest(pack)
    response = human_response(pack)
    encoded = json.dumps(response, ensure_ascii=False).encode("utf-8")
    response_path = tmp_path / "human-response.json"
    first = manifest["items"][0]
    expected_audio = artifact_payloads(1)[0]
    with running_server(tmp_path, response_path, manifest) as url:
        audio_path = tmp_path / first["audioFile"]
        audio_path.write_bytes(b"post-startup WAV drift")
        status, served = get_bytes(url, first["audioFile"])
        assert status == 200
        assert served == expected_audio
        status, body = post(url, encoded)
        assert status == 400
        assert "WAV byte hash drift" in body["message"]
        assert not response_path.exists()

        write_comparison_artifacts(tmp_path, manifest)
        root_pack_path = (
            tmp_path / "root-packs" / first["reviewItemId"] / "rust-review-pack-manifest.json"
        )
        root_pack_path.write_bytes(root_pack_path.read_bytes() + b"post-startup manifest drift")
        status, served = get_bytes(url, first["audioFile"])
        assert status == 200
        assert served == expected_audio
        status, body = post(url, encoded)
        assert status == 400
        assert "manifest byte hash drift" in body["message"]
        assert not response_path.exists()


def test_http_comparison_caches_verified_ui_and_rejects_unbound_wav_get(tmp_path: Path) -> None:
    pack = comparison_pack()
    manifest = public_manifest(pack)
    response_path = tmp_path / "human-response.json"
    trusted_html = (ROOT / "tools/sfx/system_interaction_root_comparison_review.html").read_bytes()
    with running_server(tmp_path, response_path, manifest) as url:
        tampered_manifest = copy.deepcopy(manifest)
        tampered_manifest["items"][0]["audioFile"] = "unbound-injected.wav"
        (tmp_path / "review-manifest.json").write_bytes(pretty_bytes(tampered_manifest))
        (tmp_path / "review.html").write_bytes(b"<html>tampered review UI</html>")
        (tmp_path / "unbound-injected.wav").write_bytes(b"unverified audio")

        status, served_manifest = get_bytes(url, "review-manifest.json")
        assert status == 200
        assert json.loads(served_manifest.decode("utf-8")) == manifest
        status, served_html = get_bytes(url, "review.html")
        assert status == 200
        assert served_html == trusted_html
        status, root_html = get_bytes(url, "")
        assert status == 200
        assert root_html == trusted_html
        status, body = get_error_bytes(url, "unbound-injected.wav")
        assert status == 404
        assert json.loads(body.decode("utf-8"))["error"] == "unbound_review_audio"
        assert not response_path.exists()


def test_http_persistence_oserror_is_structured_and_leaves_no_response(tmp_path: Path) -> None:
    pack = comparison_pack()
    manifest = public_manifest(pack)
    encoded = json.dumps(human_response(pack), ensure_ascii=False).encode("utf-8")
    response_path = tmp_path / "human-response.json"
    with running_server(tmp_path, response_path, manifest) as url:
        with patch.object(SERVER.os, "replace", side_effect=OSError("simulated disk failure")):
            status, body = post(url, encoded)
    assert status == 500
    assert body == {
        "error": "review_response_persistence_failed",
        "message": "simulated disk failure",
    }
    assert not response_path.exists()
    assert not list(tmp_path.glob(".human-response.json.*.tmp"))


def test_review_page_collects_all_dimensions_and_does_not_trim_human_notes() -> None:
    page = (ROOT / "tools/sfx/system_interaction_root_comparison_review.html").read_text(encoding="utf-8")
    for field in (
        "eventClarity",
        "causalCoherence",
        "themeIdentityClear",
        "comfort",
        "repetitionSuitable",
        "productionUsable",
        "qualityTier",
        "decisionConfidence",
        "sameFamilyPairs",
    ):
        assert field in page
    assert "system_interaction_root_comparison_v1" in page
    assert "timbre_system_interaction_root_anchor_human_review_v1" in page
    assert "productionQualificationGranted: false" in page
    assert "notes: card.querySelector" in page
    assert ".value.trim()" not in page
