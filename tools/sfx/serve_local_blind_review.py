#!/usr/bin/env python3
"""Serve a local blind-review package and persist its human response in place."""

from __future__ import annotations

import argparse
from hashlib import sha256
from http import HTTPStatus
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import re
import tempfile
import threading
from typing import Any
import unicodedata
from urllib.parse import unquote, urlsplit


MAX_RESPONSE_BYTES = 128 * 1024
UTC_TIMESTAMP_PATTERN = re.compile(
    r"^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(?:\.[0-9]{1,9})?Z$"
)
ROOT_COMPARISON_PACK_FIELDS = {
    "contract", "packageId", "packageSha256", "eventId", "catalogSlotId",
    "productionReachable", "items",
}
ROOT_COMPARISON_ITEM_FIELDS = {
    "reviewItemId", "order", "displayName", "mechanismSummary", "causalSummary",
    "forbiddenInterpretations", "audioFile", "rootPackManifestSha256", "rootPack",
}
ROOT_COMPARISON_EXPECTED_ITEMS = (
    {
        "reviewItemId": "style_a",
        "order": 1,
        "displayName": "柔毡陷扣",
        "mechanismSummary": "非线性聚合物薄膜越过微型势垒并阻尼落稳；没有自由振荡器或额外闭合声。",
        "causalSummary": "选中膜发生一次连续陷扣并自行稳定。",
        "forbiddenInterpretations": ["按钮执行", "气泡", "吸盘", "低频闷鼓", "第二次确认"],
        "audioFile": "01-polymer-dimple.wav",
        "bindingId": "polymer_dimple_menu_item_selected_root_to_select_v1",
        "themeId": "polymer_dimple",
        "styleId": "soft_round--balanced",
    },
    {
        "reviewItemId": "style_b",
        "order": 2,
        "displayName": "瓷点轻触",
        "mechanismSummary": "一次带限点接触把能量连续传入高阻尼瓷片非整数模态。",
        "causalSummary": "接触标记立即转入同一瓷片的短促衰减，没有第二次再激励。",
        "forbiddenInterpretations": ["铃铛", "消息通知", "玻璃杯", "硬币", "长高频振铃"],
        "audioFile": "02-porcelain-point.wav",
        "bindingId": "porcelain_point_menu_item_selected_root_to_select_v1",
        "themeId": "porcelain_point",
        "styleId": "luxury_glass--balanced",
    },
    {
        "reviewItemId": "style_c",
        "order": 3,
        "displayName": "栅格逻辑",
        "mechanismSummary": "单次 Gray-code 地址边沿驱动开关电容网络，已有电荷随后被锁存并快速耗散。",
        "causalSummary": "地址写入连续转入同一电路状态的锁存耗散。",
        "forbiddenInterpretations": ["普通电子哔声", "激光", "游戏硬币", "射击", "数据 chatter"],
        "audioFile": "03-raster-logic.wav",
        "bindingId": "raster_logic_menu_item_selected_root_to_select_v1",
        "themeId": "raster_logic",
        "styleId": "retro_pixel--balanced",
    },
)


class ResponseAlreadyExistsError(Exception):
    """Raised when a completed human response already occupies the target path."""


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


def load_root_comparison_static_cache(
    root: Path, public_manifest: dict[str, Any]
) -> dict[str, tuple[str, bytes]]:
    """Load immutable UI resources after checking them against trusted startup authority."""
    if public_manifest.get("reviewContract") != "system_interaction_root_comparison_v1":
        return {}
    manifest_path = root / "review-manifest.json"
    review_html_path = root / "review.html"
    trusted_review_html_path = Path(__file__).with_name(
        "system_interaction_root_comparison_review.html"
    )
    try:
        manifest_bytes = manifest_path.read_bytes()
        review_html_bytes = review_html_path.read_bytes()
        trusted_review_html_bytes = trusted_review_html_path.read_bytes()
    except OSError as error:
        raise ValueError(f"root comparison UI resource could not be read: {error}") from error
    decoded_manifest = load_strict_json_bytes(
        manifest_bytes, "root comparison public review manifest"
    )
    require(
        isinstance(decoded_manifest, dict)
        and canonical_json_bytes(decoded_manifest) == canonical_json_bytes(public_manifest),
        "root comparison cached public manifest drifted from startup authority",
    )
    require(
        review_html_bytes == trusted_review_html_bytes,
        "root comparison review HTML drifted from trusted template",
    )
    return {
        "/review-manifest.json": ("application/json; charset=utf-8", manifest_bytes),
        "/review.html": ("text/html; charset=utf-8", review_html_bytes),
    }


def valid_token(value: Any) -> bool:
    if not isinstance(value, str):
        return False
    encoded = value.encode("utf-8")
    return (
        2 <= len(encoded) <= 96
        and value[0].isascii()
        and value[0].islower()
        and all(character.isascii() and (character.islower() or character.isdigit() or character == "_") for character in value)
    )


def valid_sha256(value: Any) -> bool:
    return isinstance(value, str) and len(value) == 64 and all(character in "0123456789abcdef" for character in value)


def valid_utc_timestamp(value: Any) -> bool:
    return isinstance(value, str) and UTC_TIMESTAMP_PATTERN.fullmatch(value) is not None


def validate_note(value: Any, label: str) -> None:
    require(isinstance(value, str) and len(value) <= 1000, f"{label} invalid")
    require(
        not any(unicodedata.category(character) == "Cc" for character in value),
        f"{label} contains control characters",
    )


def root_manifest_projection(root_pack: dict[str, Any]) -> dict[str, Any]:
    return {
        "reviewContract": "system_interaction_root_anchor_v1",
        "packageId": root_pack.get("packageId"),
        "packageSha256": root_pack.get("packageSha256"),
        "rootTarget": root_pack.get("rootTarget"),
        "item": root_pack.get("item"),
    }


def validate_root_comparison_artifacts(
    root: Path, public_manifest: dict[str, Any]
) -> dict[str, bytes]:
    """Fail closed before serving a comparison whose on-disk evidence has drifted."""
    if public_manifest.get("reviewContract") != "system_interaction_root_comparison_v1":
        return {}
    pack_projection = {
        field: public_manifest.get(field) for field in ROOT_COMPARISON_PACK_FIELDS
    }
    rust_pack_manifest = read_strict_json_file(
        root / "rust-review-pack-manifest.json", "root comparison Rust pack manifest"
    )
    require(
        isinstance(rust_pack_manifest, dict)
        and set(rust_pack_manifest) == ROOT_COMPARISON_PACK_FIELDS,
        "root comparison Rust pack manifest fields invalid",
    )
    require(
        canonical_json_bytes(rust_pack_manifest) == canonical_json_bytes(pack_projection),
        "root comparison public projection drifted from Rust pack manifest",
    )
    require(
        pack_projection["contract"]
        == "timbre_system_interaction_root_comparison_review_pack_v1"
        and pack_projection["eventId"] == "menu_item_selected"
        and pack_projection["catalogSlotId"] == "select"
        and pack_projection["productionReachable"] is False,
        "root comparison pack identity drift",
    )
    items = public_manifest.get("items")
    require(isinstance(items, list) and len(items) == 3, "root comparison item denominator invalid")
    outer_content = {
        "contract": pack_projection["contract"],
        "eventId": pack_projection["eventId"],
        "catalogSlotId": pack_projection["catalogSlotId"],
        "productionReachable": pack_projection["productionReachable"],
        "items": items,
    }
    outer_sha256 = sha256(canonical_json_bytes(outer_content)).hexdigest()
    require(
        pack_projection["packageSha256"] == outer_sha256
        and pack_projection["packageId"] == f"system_root_comparison_{outer_sha256[:16]}",
        "root comparison outer canonical package identity drift",
    )
    resolved_root = root.resolve()
    package_sha256s: list[str] = []
    wav_sha256s: list[str] = []
    binding_ids: list[str] = []
    theme_ids: list[str] = []
    score_sha256s: list[str] = []
    engine_source_sha256s: list[str] = []
    audio_cache: dict[str, bytes] = {}
    for item, expected in zip(items, ROOT_COMPARISON_EXPECTED_ITEMS, strict=True):
        require(isinstance(item, dict), "root comparison item invalid")
        require(set(item) == ROOT_COMPARISON_ITEM_FIELDS, "root comparison item fields invalid")
        review_item_id = item.get("reviewItemId")
        audio_file = item.get("audioFile")
        root_pack = item.get("rootPack")
        require(valid_token(review_item_id), "root comparison review item id invalid")
        for field in (
            "reviewItemId", "order", "displayName", "mechanismSummary", "causalSummary",
            "forbiddenInterpretations", "audioFile",
        ):
            require(
                item.get(field) == expected[field],
                f"root comparison registered {field} drift: {review_item_id}",
            )
        require(
            isinstance(audio_file, str)
            and Path(audio_file).name == audio_file
            and Path(audio_file).suffix.lower() == ".wav",
            "root comparison audio file invalid",
        )
        require(isinstance(root_pack, dict), "root comparison nested root pack missing")
        require(
            set(root_pack)
            == {"contract", "packageId", "packageSha256", "rootTarget", "productionReachable", "item"},
            "root comparison nested root pack fields invalid",
        )
        root_item = root_pack.get("item")
        require(isinstance(root_item, dict), "root comparison nested root item missing")
        root_target = root_pack.get("rootTarget")
        require(isinstance(root_target, dict), "root comparison root target missing")
        require(
            root_pack.get("contract") == "timbre_system_interaction_root_anchor_review_pack_v1"
            and root_pack.get("productionReachable") is False
            and root_target.get("bindingId") == expected["bindingId"]
            and root_target.get("themeId") == expected["themeId"]
            and root_target.get("styleId") == expected["styleId"]
            and root_target.get("eventId") == "menu_item_selected"
            and root_target.get("slotId") == "select"
            and root_item.get("eventId") == "menu_item_selected"
            and root_item.get("slotId") == "candidate_01"
            and root_item.get("scoreSha256") == root_target.get("scoreSha256"),
            f"root comparison registered root binding drift: {review_item_id}",
        )
        root_content = {
            "contract": root_pack["contract"],
            "rootTarget": root_target,
            "productionReachable": root_pack["productionReachable"],
            "item": root_item,
        }
        root_package_sha256 = sha256(canonical_json_bytes(root_content)).hexdigest()
        require(
            root_pack.get("packageSha256") == root_package_sha256
            and root_pack.get("packageId") == f"system_root_review_{root_package_sha256[:16]}",
            f"root comparison nested canonical package identity drift: {review_item_id}",
        )
        package_sha256s.append(root_pack["packageSha256"])
        wav_sha256s.append(root_item.get("wavSha256"))
        binding_ids.append(root_target["bindingId"])
        theme_ids.append(root_target["themeId"])
        score_sha256s.append(root_item.get("scoreSha256"))

        root_pack_directory = root / "root-packs" / review_item_id
        root_manifest_path = root_pack_directory / "rust-review-pack-manifest.json"
        audio_path = root / audio_file
        score_path = root_pack_directory / "candidate-event-score.json"
        preflight_path = root_pack_directory / "machine-preflight-receipt.json"
        for path, label in (
            (root_manifest_path, "root pack manifest"),
            (audio_path, "root comparison audio"),
            (score_path, "root comparison score"),
            (preflight_path, "root comparison preflight"),
        ):
            try:
                require(path.resolve().is_relative_to(resolved_root), f"{label} escapes review root")
            except OSError as error:
                raise ValueError(f"{label} path could not be resolved: {error}") from error

        try:
            root_manifest_bytes = root_manifest_path.read_bytes()
            audio_bytes = audio_path.read_bytes()
        except OSError as error:
            raise ValueError(f"root comparison artifact could not be read: {error}") from error
        require(
            valid_sha256(item.get("rootPackManifestSha256"))
            and sha256(root_manifest_bytes).hexdigest() == item["rootPackManifestSha256"],
            f"root comparison root pack manifest byte hash drift: {review_item_id}",
        )
        decoded_root_manifest = load_strict_json_bytes(
            root_manifest_bytes, f"root pack manifest {review_item_id}"
        )
        require(
            canonical_json_bytes(decoded_root_manifest) == canonical_json_bytes(root_pack),
            f"root comparison embedded root pack drift: {review_item_id}",
        )
        require(
            valid_sha256(root_item.get("wavSha256"))
            and sha256(audio_bytes).hexdigest() == root_item["wavSha256"],
            f"root comparison WAV byte hash drift: {review_item_id}",
        )
        audio_cache[f"/{audio_file}"] = audio_bytes

        score = read_strict_json_file(score_path, f"root comparison score {review_item_id}")
        preflight = read_strict_json_file(
            preflight_path, f"root comparison preflight {review_item_id}"
        )
        require(
            valid_sha256(root_item.get("scoreSha256"))
            and sha256(canonical_json_bytes(score)).hexdigest() == root_item["scoreSha256"],
            f"root comparison score canonical hash drift: {review_item_id}",
        )
        require(
            valid_sha256(root_item.get("preflightReceiptSha256"))
            and sha256(canonical_json_bytes(preflight)).hexdigest()
            == root_item["preflightReceiptSha256"],
            f"root comparison preflight canonical hash drift: {review_item_id}",
        )
        engine_source_sha256 = score.get("engine_source_sha256") if isinstance(score, dict) else None
        require(
            valid_sha256(engine_source_sha256),
            f"root comparison engine source identity invalid: {review_item_id}",
        )
        engine_source_sha256s.append(engine_source_sha256)

    for label, identities in (
        ("root package", package_sha256s),
        ("root WAV", wav_sha256s),
        ("root binding", binding_ids),
        ("root theme", theme_ids),
        ("root score", score_sha256s),
        ("engine source", engine_source_sha256s),
    ):
        require(
            len(identities) == 3 and len(set(identities)) == 3,
            f"root comparison {label} identities are not unique",
        )
    return audio_cache


def validate_root_comparison_response(
    value: dict[str, Any], public_manifest: dict[str, Any]
) -> dict[str, Any]:
    require(
        value.get("contract") == "timbre_system_interaction_root_comparison_human_review_v1",
        "root comparison response contract drift",
    )
    require(value.get("packageId") == public_manifest.get("packageId"), "root comparison package identity drift")
    require(value.get("packageSha256") == public_manifest.get("packageSha256"), "root comparison package hash drift")
    require(valid_token(value.get("reviewId")), "root comparison review id invalid")
    require(value.get("reviewerId") == "human_reviewer", "root comparison reviewer identity drift")
    require(valid_utc_timestamp(value.get("reviewedAtUtc")), "root comparison review time invalid")
    require(value.get("humanReviewComplete") is True, "root comparison human review is incomplete")
    require(
        value.get("productionQualificationGranted") is False,
        "root comparison review cannot grant production qualification",
    )

    expected_items = public_manifest.get("items")
    require(isinstance(expected_items, list) and len(expected_items) == 3, "root comparison item denominator invalid")
    expected_ids: list[str] = []
    root_packs: list[dict[str, Any]] = []
    for expected_order, item in enumerate(expected_items, start=1):
        require(isinstance(item, dict), "root comparison item invalid")
        review_item_id = item.get("reviewItemId")
        root_pack = item.get("rootPack")
        require(valid_token(review_item_id), "root comparison review item id invalid")
        require(item.get("order") == expected_order, "root comparison item order drift")
        require(valid_sha256(item.get("rootPackManifestSha256")), "root comparison root pack manifest hash invalid")
        require(isinstance(root_pack, dict), "root comparison root pack missing")
        require(
            set(root_pack)
            == {"contract", "packageId", "packageSha256", "rootTarget", "productionReachable", "item"},
            "root comparison nested root pack fields invalid",
        )
        require(
            root_pack.get("contract") == "timbre_system_interaction_root_anchor_review_pack_v1"
            and root_pack.get("productionReachable") is False,
            "root comparison nested root pack contract drift",
        )
        expected_ids.append(review_item_id)
        root_packs.append(root_pack)
    require(len(set(expected_ids)) == 3, "root comparison review item ids are not unique")

    reviews = value.get("reviews")
    require(isinstance(reviews, list) and len(reviews) == 3, "root comparison review denominator drift")
    require(
        [review.get("reviewItemId") if isinstance(review, dict) else None for review in reviews] == expected_ids,
        "root comparison review identity/order drift",
    )
    nested_review_ids: list[str] = []
    for review, root_pack in zip(reviews, root_packs, strict=True):
        require(
            set(review) == {"reviewItemId", "rootReview"},
            "root comparison review contains unknown or incomplete fields",
        )
        root_review = review.get("rootReview")
        require(isinstance(root_review, dict), "root comparison nested root review missing")
        validate_response(root_review, root_manifest_projection(root_pack))
        nested_review_ids.append(root_review.get("reviewId"))
        require(
            root_review.get("reviewerId") == value.get("reviewerId")
            and root_review.get("reviewedAtUtc") == value.get("reviewedAtUtc"),
            "root comparison nested reviewer/time drift",
        )
    require(
        len(set(nested_review_ids)) == 3,
        "root comparison nested review ids are not unique",
    )

    expected_pairs = [
        (expected_ids[0], expected_ids[1]),
        (expected_ids[0], expected_ids[2]),
        (expected_ids[1], expected_ids[2]),
    ]
    same_family_pairs = value.get("sameFamilyPairs")
    require(
        isinstance(same_family_pairs, list) and len(same_family_pairs) == 3,
        "root comparison same-family denominator drift",
    )
    require(
        [
            (pair.get("left"), pair.get("right")) if isinstance(pair, dict) else (None, None)
            for pair in same_family_pairs
        ]
        == expected_pairs,
        "root comparison same-family identity/order drift",
    )
    for pair in same_family_pairs:
        require(
            set(pair) == {"left", "right", "relationship", "notes"},
            "root comparison same-family fields invalid",
        )
        require(
            pair.get("relationship") in {"independent", "same_family_minor_variant", "uncertain"},
            "root comparison same-family relationship invalid",
        )
        validate_note(pair.get("notes"), "root comparison same-family notes")

    require(
        set(value)
        == {
            "contract",
            "reviewId",
            "reviewerId",
            "reviewedAtUtc",
            "packageId",
            "packageSha256",
            "reviews",
            "sameFamilyPairs",
            "humanReviewComplete",
            "productionQualificationGranted",
        },
        "root comparison response contains unknown or incomplete fields",
    )
    return value


def validate_response(value: Any, public_manifest: dict[str, Any]) -> dict[str, Any]:
    require(isinstance(value, dict), "response must be an object")
    if public_manifest.get("reviewContract") == "system_interaction_root_comparison_v1":
        return validate_root_comparison_response(value, public_manifest)
    if public_manifest.get("reviewContract") == "system_interaction_root_anchor_v1":
        require(
            value.get("contract") == "timbre_system_interaction_root_anchor_human_review_v1",
            "root anchor response contract drift",
        )
        item = public_manifest.get("item")
        require(isinstance(item, dict), "root anchor item missing")
        exact_bindings = {
            "packageId": public_manifest.get("packageId"),
            "packageSha256": public_manifest.get("packageSha256"),
            "slotId": item.get("slotId"),
            "scoreSha256": item.get("scoreSha256"),
            "wavSha256": item.get("wavSha256"),
            "preflightReceiptSha256": item.get("preflightReceiptSha256"),
            "rootTarget": public_manifest.get("rootTarget"),
        }
        for field, expected in exact_bindings.items():
            require(value.get(field) == expected, f"root anchor {field} binding drift")
        require(valid_token(value.get("reviewId")), "root review id invalid")
        require(value.get("reviewerId") == "human_reviewer", "root reviewer identity drift")
        require(valid_utc_timestamp(value.get("reviewedAtUtc")), "root review time invalid")
        for field in (
            "eventClarity", "causalCoherence", "themeIdentityClear", "comfort",
            "repetitionSuitable", "productionUsable",
        ):
            require(type(value.get(field)) is bool, f"{field} must be boolean")
        require(value.get("qualityTier") in {"reject", "marginal", "solid", "exceptional"}, "root quality tier invalid")
        require(value.get("decisionConfidence") in {"low", "medium", "high"}, "root confidence invalid")
        notes = value.get("notes")
        require(isinstance(notes, str) and len(notes) <= 1000, "root notes invalid")
        require(not any(unicodedata.category(character) == "Cc" for character in notes), "root notes contain control characters")
        require(value.get("humanReviewComplete") is True, "root human review is incomplete")
        require(value.get("productionQualificationGranted") is False, "root review cannot grant production qualification")
        require(set(value) == {
            "contract", "reviewId", "reviewerId", "reviewedAtUtc", "packageId",
            "packageSha256", "slotId", "scoreSha256", "wavSha256",
            "preflightReceiptSha256", "rootTarget", "eventClarity", "causalCoherence",
            "themeIdentityClear", "comfort", "repetitionSuitable", "productionUsable",
            "qualityTier", "decisionConfidence", "notes", "humanReviewComplete",
            "productionQualificationGranted",
        }, "root anchor response contains unknown or incomplete fields")
        return value
    if public_manifest.get("reviewContract") == "system_interaction_catalog_candidate_v1":
        require(
            value.get("contract") == "timbre_system_interaction_catalog_candidate_human_review_v1",
            "catalog candidate response contract drift",
        )
        expected_items = public_manifest.get("items")
        require(isinstance(expected_items, list) and len(expected_items) == 1, "catalog candidate denominator invalid")
        item = expected_items[0]
        exact_bindings = {
            "packageId": public_manifest.get("packageId"),
            "packageSha256": public_manifest.get("packageSha256"),
            "slotId": item.get("slotId"),
            "candidateScoreSha256": item.get("candidateScoreSha256"),
            "candidateWavSha256": item.get("candidateWavSha256"),
            "preflightReceiptSha256": item.get("preflightReceiptSha256"),
            "catalogTarget": public_manifest.get("catalogTarget"),
        }
        for field, expected in exact_bindings.items():
            require(value.get(field) == expected, f"catalog candidate {field} binding drift")
        require(isinstance(value.get("reviewId"), str) and value["reviewId"], "catalog review id missing")
        require(value.get("reviewerId") == "human_reviewer", "catalog reviewer identity drift")
        require(isinstance(value.get("reviewedAtUtc"), str) and value["reviewedAtUtc"], "catalog review time missing")
        for field in (
            "eventClarity", "causalCoherence", "comfort", "repetitionSuitable",
            "productionUsable", "themeCohesive",
        ):
            require(type(value.get(field)) is bool, f"{field} must be boolean")
        require(value.get("qualityTier") in {"reject", "marginal", "solid", "exceptional"}, "catalog quality tier invalid")
        require(value.get("decisionConfidence") in {"low", "medium", "high"}, "catalog confidence invalid")
        notes = value.get("notes")
        require(isinstance(notes, str) and len(notes) <= 1000, "catalog notes invalid")
        require(not any(unicodedata.category(character) == "Cc" for character in notes), "catalog notes contain control characters")
        require(value.get("humanReviewComplete") is True, "catalog human review is incomplete")
        require(value.get("productionQualificationGranted") is False, "catalog review cannot grant production qualification")
        require(set(value) == {
            "contract", "reviewId", "reviewerId", "reviewedAtUtc", "packageId",
            "packageSha256", "slotId", "candidateScoreSha256", "candidateWavSha256",
            "preflightReceiptSha256", "catalogTarget", "eventClarity", "causalCoherence",
            "comfort", "repetitionSuitable", "productionUsable", "themeCohesive",
            "qualityTier", "decisionConfidence", "notes", "humanReviewComplete",
            "productionQualificationGranted",
        }, "catalog candidate response contains unknown or incomplete fields")
        return value
    if public_manifest.get("contract") in {
        "timbre_system_interaction_atomic_action_review_pack_v1",
        "timbre_system_interaction_atomic_action_candidate_review_pack_v1",
    }:
        require(value.get("contract") == "timbre_system_interaction_atomic_action_review_submission_v1", "atomic response contract drift")
        require(value.get("packageId") == public_manifest.get("packageId"), "atomic response package identity drift")
        require(value.get("packageContentSha256") == public_manifest.get("contentSha256"), "atomic response package hash drift")
        require(value.get("humanReviewComplete") is True, "atomic review is incomplete")
        require(value.get("combinationAuthorizationGranted") is False, "atomic review cannot authorize combinations")
        require(value.get("validatedLibraryWriteAuthorized") is False, "package review cannot write the validated library")
        reviewer = value.get("reviewer")
        require(isinstance(reviewer, dict) and set(reviewer) == {"kind", "reviewedAtUtc"}, "atomic reviewer fields invalid")
        require(reviewer.get("kind") == "human", "atomic reviewer must be human")
        require(isinstance(reviewer.get("reviewedAtUtc"), str) and reviewer["reviewedAtUtc"], "atomic review time missing")
        items = public_manifest.get("items")
        decisions = value.get("decisions")
        require(isinstance(items, list) and len(items) == 4, "atomic item denominator invalid")
        require(isinstance(decisions, list) and len(decisions) == 4, "atomic decision denominator drift")
        require([item.get("actionId") for item in items] == [decision.get("actionId") for decision in decisions], "atomic action identity/order drift")
        for decision in decisions:
            require(set(decision) == {
                "actionId", "decision", "meaningRecognizable", "materialBelievable",
                "unexpectedSourceAbsent", "reusableWithinTheme", "repetitionComfortScore", "notes",
            }, "atomic decision fields invalid")
            require(decision.get("decision") in {"accepted_for_reference", "rejected"}, "atomic decision invalid")
            for field in ("meaningRecognizable", "materialBelievable", "unexpectedSourceAbsent", "reusableWithinTheme"):
                require(type(decision.get(field)) is bool, f"{field} must be boolean")
            require(type(decision.get("repetitionComfortScore")) is int and 1 <= decision["repetitionComfortScore"] <= 5, "atomic comfort invalid")
            notes = decision.get("notes")
            require(isinstance(notes, str) and 1 <= len(notes.strip()) <= 1000, "atomic notes invalid")
            if decision["decision"] == "accepted_for_reference":
                require(all(decision[field] for field in ("meaningRecognizable", "materialBelievable", "unexpectedSourceAbsent", "reusableWithinTheme")), "accepted atomic action truth table failed")
                require(decision["repetitionComfortScore"] >= 3, "accepted atomic action comfort too low")
        require(set(value) == {
            "contract", "packageId", "packageContentSha256", "reviewer", "decisions",
            "humanReviewComplete", "combinationAuthorizationGranted", "validatedLibraryWriteAuthorized",
        }, "atomic response contains unknown fields")
        return value
    require(value.get("schema_version") == "1.0.0", "response schema version drift")
    require(value.get("package_id") == public_manifest.get("package_id"), "response package identity drift")
    require(value.get("purpose") == public_manifest.get("purpose"), "response purpose drift")
    require(value.get("human_review_complete") is True, "human review is incomplete")
    grant_field = (
        "internal_stable_quality_granted"
        if "internal_stable_quality_granted" in public_manifest
        else "qualification_granted"
    )
    require(value.get(grant_field) is False, "review cannot grant qualification")
    reviewer = value.get("reviewer")
    require(isinstance(reviewer, dict) and reviewer.get("kind") == "human", "reviewer must be human")
    require(isinstance(reviewer.get("reviewed_at_utc"), str) and reviewer["reviewed_at_utc"], "review time missing")

    decisions = value.get("decisions")
    if public_manifest.get("review_contract") == "system_interaction_candidate_v1":
        expected_items = public_manifest.get("items", [])
        require(isinstance(expected_items, list) and len(expected_items) == 1, "candidate denominator invalid")
        require(isinstance(decisions, list) and len(decisions) == 1, "candidate decision denominator drift")
        require(
            [decision.get("slot_id") for decision in decisions]
            == [item["slot_id"] for item in expected_items],
            "candidate slot identity/order drift",
        )
        for decision in decisions:
            require(set(decision) == {
                "slot_id", "event_clarity", "causal_coherence", "comfort",
                "repetition_suitable", "production_usable", "theme_cohesive",
                "quality_tier", "decision_confidence", "notes",
            }, "candidate decision contains unknown or incomplete fields")
            for field in (
                "event_clarity", "causal_coherence", "comfort", "repetition_suitable",
                "production_usable", "theme_cohesive",
            ):
                require(type(decision.get(field)) is bool, f"{field} must be boolean")
            require(
                decision.get("quality_tier") in {"reject", "marginal", "solid", "exceptional"},
                "quality tier invalid",
            )
            require(
                decision.get("decision_confidence") in {"low", "medium", "high"},
                "decision confidence invalid",
            )
            require(
                isinstance(decision.get("notes"), str) and len(decision["notes"]) <= 1000,
                "notes invalid",
            )
        require(set(value) == {
            "schema_version", "package_id", "purpose", "reviewer", "decisions",
            "human_review_complete", grant_field,
        }, "candidate response contains unknown fields")
        return value
    if public_manifest.get("review_contract") == "palette_calibration_v1":
        expected_pairs = public_manifest.get("pairs", [])
        require(isinstance(expected_pairs, list) and len(expected_pairs) == 7, "palette pair denominator invalid")
        require(isinstance(decisions, list) and len(decisions) == 7, "palette decision denominator drift")
        require(
            [decision.get("pair_id") for decision in decisions]
            == [pair["pair_id"] for pair in expected_pairs],
            "palette decision identity/order drift",
        )
        for decision in decisions:
            require(set(decision) == {
                "pair_id", "palette_difference_clear", "palette_character_match",
                "event_semantics_preserved", "harmful_side_effects_absent",
                "candidate_production_usable", "notes",
            }, "palette decision contains unknown or incomplete fields")
            for field in (
                "palette_difference_clear", "palette_character_match",
                "event_semantics_preserved", "harmful_side_effects_absent",
                "candidate_production_usable",
            ):
                require(type(decision.get(field)) is bool, f"{field} must be boolean")
            require(isinstance(decision.get("notes"), str) and len(decision["notes"]) <= 500, "notes invalid")
        require(set(value) == {
            "schema_version", "package_id", "purpose", "reviewer", "decisions",
            "human_review_complete", grant_field,
        }, "palette response contains unknown fields")
        return value
    if public_manifest.get("review_contract") == "sonic_family_ab_v1":
        expected_pairs = public_manifest.get("pairs", [])
        require(isinstance(expected_pairs, list) and len(expected_pairs) == 10, "sonic family pair denominator invalid")
        require(isinstance(decisions, list) and len(decisions) == 10, "sonic family decision denominator drift")
        require(
            [decision.get("pair_id") for decision in decisions]
            == [pair["pair_id"] for pair in expected_pairs],
            "sonic family decision identity/order drift",
        )
        for decision in decisions:
            require(set(decision) == {"pair_id", "variants", "notes"}, "sonic family decision fields invalid")
            variants = decision.get("variants")
            require(isinstance(variants, dict) and set(variants) == {"A", "B"}, "sonic family variants invalid")
            for side in ("A", "B"):
                variant = variants[side]
                require(isinstance(variant, dict) and set(variant) == {
                    "semantic_identity", "event_structure", "timbre_comfort", "production_usable",
                }, "sonic family variant fields invalid")
                require(variant.get("semantic_identity") in {"pass", "fail"}, "semantic decision invalid")
                require(variant.get("event_structure") in {"pass", "fail"}, "structure decision invalid")
                require(type(variant.get("timbre_comfort")) is int and 1 <= variant["timbre_comfort"] <= 5, "comfort invalid")
                require(type(variant.get("production_usable")) is bool, "usable decision invalid")
            require(isinstance(decision.get("notes"), str) and len(decision["notes"]) <= 500, "notes invalid")
        suite = value.get("suite_assessment")
        require(isinstance(suite, dict) and set(suite) == {"A", "B", "preference", "notes"}, "suite assessment invalid")
        for side in ("A", "B"):
            assessment = suite[side]
            require(isinstance(assessment, dict) and set(assessment) == {
                "style_coherent", "event_distinctions_preserved", "production_suite_usable",
            }, "suite side assessment invalid")
            for field in ("style_coherent", "event_distinctions_preserved", "production_suite_usable"):
                require(type(assessment.get(field)) is bool, f"{field} must be boolean")
        require(suite.get("preference") in {"A", "B", "both", "neither"}, "suite preference invalid")
        require(isinstance(suite.get("notes"), str) and len(suite["notes"]) <= 500, "suite notes invalid")
        require(set(value) == {
            "schema_version", "package_id", "purpose", "reviewer", "decisions",
            "suite_assessment", "human_review_complete", grant_field,
        }, "sonic family response contains unknown fields")
        return value
    if public_manifest.get("review_contract") == "role_repair_v1":
        expected_items = public_manifest.get("items", [])
        require(isinstance(expected_items, list) and len(expected_items) == 5, "role repair denominator invalid")
        require(isinstance(decisions, list) and len(decisions) == 5, "role repair decision denominator drift")
        require(
            [decision.get("item_id") for decision in decisions]
            == [item["item_id"] for item in expected_items],
            "role repair decision identity/order drift",
        )
        for decision in decisions:
            require(set(decision) == {
                "item_id", "semantic_identity", "event_structure", "timbre_comfort",
                "production_usable", "a_family_match", "notes",
            }, "role repair decision fields invalid")
            require(decision.get("semantic_identity") in {"pass", "fail"}, "semantic decision invalid")
            require(decision.get("event_structure") in {"pass", "fail"}, "structure decision invalid")
            require(type(decision.get("timbre_comfort")) is int and 1 <= decision["timbre_comfort"] <= 5, "comfort invalid")
            require(type(decision.get("production_usable")) is bool, "usable decision invalid")
            require(type(decision.get("a_family_match")) is bool, "A-family match decision invalid")
            require(isinstance(decision.get("notes"), str) and len(decision["notes"]) <= 500, "notes invalid")
        require(set(value) == {
            "schema_version", "package_id", "purpose", "reviewer", "decisions",
            "human_review_complete", grant_field,
        }, "role repair response contains unknown fields")
        return value
    if public_manifest.get("review_contract") == "pacing_calibration_v1":
        expected_items = public_manifest.get("items", [])
        require(isinstance(expected_items, list) and len(expected_items) == 3, "pacing anchor denominator invalid")
        require(isinstance(decisions, list) and len(decisions) == 3, "pacing decision denominator drift")
        require(
            [decision.get("item_id") for decision in decisions]
            == [item["item_id"] for item in expected_items],
            "pacing decision identity/order drift",
        )
        for decision in decisions:
            require(set(decision) == {
                "item_id", "speed_appropriate", "semantic_identity", "event_structure",
                "timbre_comfort", "production_usable", "notes",
            }, "pacing decision fields invalid")
            require(decision.get("speed_appropriate") in {"appropriate", "too_fast", "too_slow"}, "speed decision invalid")
            require(decision.get("semantic_identity") in {"pass", "fail"}, "semantic decision invalid")
            require(decision.get("event_structure") in {"pass", "fail"}, "structure decision invalid")
            require(type(decision.get("timbre_comfort")) is int and 1 <= decision["timbre_comfort"] <= 5, "comfort invalid")
            require(type(decision.get("production_usable")) is bool, "usable decision invalid")
            require(isinstance(decision.get("notes"), str) and len(decision["notes"]) <= 500, "notes invalid")
        require(set(value) == {
            "schema_version", "package_id", "purpose", "reviewer", "decisions",
            "human_review_complete", grant_field,
        }, "pacing response contains unknown fields")
        return value
    if public_manifest.get("review_contract") == "independent_style_function_v1":
        expected_items = public_manifest.get("items", [])
        require(isinstance(expected_items, list) and len(expected_items) == 16, "style-function denominator invalid")
        require(isinstance(decisions, list) and len(decisions) == 16, "style-function decision denominator drift")
        require(
            [decision.get("item_id") for decision in decisions]
            == [item["item_id"] for item in expected_items],
            "style-function decision identity/order drift",
        )
        for decision in decisions:
            require(set(decision) == {
                "item_id", "function_identity", "style_identity", "content_logic",
                "pollution_absent", "timbre_comfort", "production_usable", "notes",
            }, "style-function decision fields invalid")
            for field in ("function_identity", "style_identity", "content_logic"):
                require(decision.get(field) in {"pass", "fail"}, f"{field} invalid")
            require(type(decision.get("pollution_absent")) is bool, "pollution decision invalid")
            require(type(decision.get("timbre_comfort")) is int and 1 <= decision["timbre_comfort"] <= 5, "comfort invalid")
            require(type(decision.get("production_usable")) is bool, "usable decision invalid")
            require(isinstance(decision.get("notes"), str) and len(decision["notes"]) <= 500, "notes invalid")
        suites = value.get("style_assessments")
        expected_styles = public_manifest.get("style_ids", [])
        require(isinstance(suites, list) and len(suites) == 4, "style assessment denominator drift")
        require([suite.get("style_id") for suite in suites] == expected_styles, "style assessment identity/order drift")
        for suite in suites:
            require(set(suite) == {
                "style_id", "suite_coherent", "independent_not_copy",
                "pollution_free", "production_suite_usable", "notes",
            }, "style assessment fields invalid")
            for field in ("suite_coherent", "independent_not_copy", "pollution_free", "production_suite_usable"):
                require(type(suite.get(field)) is bool, f"{field} must be boolean")
            require(isinstance(suite.get("notes"), str) and len(suite["notes"]) <= 500, "style notes invalid")
        require(set(value) == {
            "schema_version", "package_id", "purpose", "reviewer", "decisions",
            "style_assessments", "human_review_complete", grant_field,
        }, "style-function response contains unknown fields")
        return value
    if "items" in public_manifest:
        expected_items = public_manifest.get("items")
        require(isinstance(expected_items, list) and 1 <= len(expected_items) <= 12, "item denominator invalid")
        require(isinstance(decisions, list) and len(decisions) == len(expected_items), "decision denominator drift")
        expected_ids = [item["item_id"] for item in expected_items]
        require([decision.get("item_id") for decision in decisions] == expected_ids, "decision item identity/order drift")
        for decision in decisions:
            require(set(decision) == {"item_id", "semantic_identity", "event_structure", "timbre_comfort", "production_usable", "notes"}, "item decision contains unknown or incomplete fields")
            require(decision.get("semantic_identity") in {"pass", "fail"}, "semantic decision invalid")
            require(decision.get("event_structure") in {"pass", "fail"}, "structure decision invalid")
            require(type(decision.get("timbre_comfort")) is int and 1 <= decision["timbre_comfort"] <= 5, "comfort invalid")
            require(type(decision.get("production_usable")) is bool, "usable decision invalid")
            require(isinstance(decision.get("notes"), str) and len(decision["notes"]) <= 500, "notes invalid")
        require(set(value) == {
            "schema_version", "package_id", "purpose", "reviewer", "decisions",
            "human_review_complete", grant_field,
        }, "response contains unknown fields")
        return value

    expected_pairs = public_manifest.get("pairs", [])
    require(isinstance(expected_pairs, list) and 1 <= len(expected_pairs) <= 12, "pair denominator invalid")
    require(isinstance(decisions, list) and len(decisions) == len(expected_pairs), "decision denominator drift")
    expected_ids = [pair["pair_id"] for pair in expected_pairs]
    require([decision.get("pair_id") for decision in decisions] == expected_ids, "decision pair identity/order drift")
    for decision in decisions:
        variants = decision.get("variants")
        require(isinstance(variants, dict) and set(variants) == {"A", "B"}, "variant identity drift")
        for side in ("A", "B"):
            variant = variants[side]
            require(isinstance(variant, dict), "variant decision must be an object")
            base_variant_fields = {
                "semantic_identity",
                "event_structure",
                "timbre_comfort",
                "production_usable",
            }
            reuse_variant_fields = base_variant_fields | {
                "off_target_reusable",
                "reuse_description",
            }
            variant_fields = frozenset(variant)
            require(
                variant_fields in {frozenset(base_variant_fields), frozenset(reuse_variant_fields)},
                "variant decision contains unknown or incomplete fields",
            )
            require(variant.get("semantic_identity") in {"pass", "fail"}, "semantic decision invalid")
            require(variant.get("event_structure") in {"pass", "fail"}, "structure decision invalid")
            require(type(variant.get("timbre_comfort")) is int and 1 <= variant["timbre_comfort"] <= 5, "comfort invalid")
            require(type(variant.get("production_usable")) is bool, "usable decision invalid")
            if variant_fields == frozenset(reuse_variant_fields):
                require(type(variant.get("off_target_reusable")) is bool, "off-target reuse decision invalid")
                reuse_description = variant.get("reuse_description")
                require(isinstance(reuse_description, str) and len(reuse_description) <= 200, "reuse description invalid")
                if variant["off_target_reusable"]:
                    require(bool(reuse_description.strip()), "reusable off-target audio needs a reuse description")
        require(decision.get("preference") in {"A", "B", "both", "neither"}, "preference invalid")
        require(isinstance(decision.get("notes"), str) and len(decision["notes"]) <= 500, "notes invalid")
    require(set(value) == {
        "schema_version", "package_id", "purpose", "reviewer", "decisions",
        "human_review_complete", grant_field,
    }, "response contains unknown fields")
    return value


def persist_response_write_once(response_path: Path, value: dict[str, Any]) -> None:
    response_path.parent.mkdir(parents=True, exist_ok=True)
    if response_path.exists():
        raise ResponseAlreadyExistsError("a completed human response already exists")
    encoded = json.dumps(value, ensure_ascii=False, indent=2) + "\n"
    descriptor, temporary_name = tempfile.mkstemp(
        dir=response_path.parent,
        prefix=f".{response_path.name}.",
        suffix=".tmp",
    )
    temporary = Path(temporary_name)
    try:
        with os.fdopen(descriptor, "w", encoding="utf-8", newline="\n") as stream:
            stream.write(encoded)
            stream.flush()
            os.fsync(stream.fileno())
        if response_path.exists():
            raise ResponseAlreadyExistsError("a completed human response already exists")
        os.replace(temporary, response_path)
    finally:
        temporary.unlink(missing_ok=True)


def make_handler(root: Path, response_path: Path, public_manifest: dict[str, Any]):
    comparison_audio_cache = validate_root_comparison_artifacts(root, public_manifest)
    comparison_static_cache = load_root_comparison_static_cache(root, public_manifest)
    comparison_mode = public_manifest.get("reviewContract") == "system_interaction_root_comparison_v1"
    persistence_lock = threading.Lock()

    class ReviewHandler(SimpleHTTPRequestHandler):
        def __init__(self, *args: Any, **kwargs: Any) -> None:
            super().__init__(*args, directory=str(root), **kwargs)

        def end_headers(self) -> None:
            self.send_header("Cache-Control", "no-store")
            self.send_header("X-Content-Type-Options", "nosniff")
            super().end_headers()

        def do_GET(self) -> None:
            requested_path = unquote(urlsplit(self.path).path)
            if requested_path == "/health":
                self.send_json(HTTPStatus.OK, {"status": "ready", "responseExists": response_path.is_file()})
                return
            if requested_path == "/" and comparison_mode:
                requested_path = "/review.html"
            if requested_path in comparison_static_cache:
                content_type, body = comparison_static_cache[requested_path]
                self.send_cached_bytes(HTTPStatus.OK, content_type, body)
                return
            if requested_path in comparison_audio_cache:
                self.send_cached_bytes(
                    HTTPStatus.OK, "audio/wav", comparison_audio_cache[requested_path]
                )
                return
            if comparison_mode and requested_path.lower().endswith(".wav"):
                self.send_json(
                    HTTPStatus.NOT_FOUND,
                    {"error": "unbound_review_audio", "path": requested_path},
                )
                return
            if self.path == "/":
                self.path = "/review.html"
            super().do_GET()

        def do_POST(self) -> None:
            if self.path != "/submit":
                self.send_json(HTTPStatus.NOT_FOUND, {"error": "not_found"})
                return
            try:
                length_text = self.headers.get("Content-Length")
                require(length_text is not None and length_text.isdigit(), "content length missing")
                length = int(length_text)
                require(0 < length <= MAX_RESPONSE_BYTES, "response size invalid")
                require(self.headers.get_content_type() == "application/json", "content type must be application/json")
                payload = json.loads(
                    self.rfile.read(length).decode("utf-8"),
                    object_pairs_hook=reject_duplicate_keys,
                )
                validated = validate_response(payload, public_manifest)
                with persistence_lock:
                    validate_root_comparison_artifacts(root, public_manifest)
                    persist_response_write_once(response_path, validated)
            except ResponseAlreadyExistsError as error:
                self.send_json(
                    HTTPStatus.CONFLICT,
                    {"error": "review_response_already_exists", "message": str(error)},
                )
                return
            except (ValueError, UnicodeDecodeError, json.JSONDecodeError) as error:
                self.send_json(HTTPStatus.BAD_REQUEST, {"error": "invalid_review_response", "message": str(error)})
                return
            except OSError as error:
                self.send_json(
                    HTTPStatus.INTERNAL_SERVER_ERROR,
                    {"error": "review_response_persistence_failed", "message": str(error)},
                )
                return
            self.send_json(HTTPStatus.OK, {"status": "saved", "responseFile": response_path.name})

        def send_json(self, status: HTTPStatus, value: dict[str, Any]) -> None:
            body = (json.dumps(value, ensure_ascii=False) + "\n").encode("utf-8")
            self.send_cached_bytes(status, "application/json; charset=utf-8", body)

        def send_cached_bytes(
            self, status: HTTPStatus, content_type: str, body: bytes
        ) -> None:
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
    require(
        not (root / "human-package-rejection.json").is_file(),
        "review package was revoked by human feedback",
    )
    public_manifest = read_strict_json_file(root / "review-manifest.json", "review manifest")
    require(isinstance(public_manifest, dict), "review manifest must be an object")
    server = ThreadingHTTPServer(("127.0.0.1", args.port), make_handler(root, response_path, public_manifest))
    print(json.dumps({"status": "ready", "url": f"http://127.0.0.1:{args.port}/", "response": str(response_path)}, ensure_ascii=False), flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
