"""Small offline validator for the frozen Batch 4A JSON Schema vocabulary.

The project already ships Ajv for cross-language verification, but the Python
intake core must not spawn Node.  This module evaluates every JSON Schema
keyword used by the material contracts directly from the checked-in schemas,
so the pre-promotion validator and Ajv share one source of constraints.
"""

from __future__ import annotations

import json
import math
import os
import re
import stat as stat_module
import uuid
from functools import lru_cache
from pathlib import Path
from typing import Any, Callable, Mapping


ARTIFACT_SCHEMA_FILES = {
    "material-acquisition-receipt.v1.json": "material-acquisition-receipt.v1.schema.json",
    "material-license-receipt.v1.json": "material-license-receipt.v1.schema.json",
    "material-source-file-manifest.v1.json": "material-source-file-manifest.v1.schema.json",
    "material-rights-record.v1.json": "material-rights-record.v1.schema.json",
    "material-catalog.v1.json": "material-catalog.v1.schema.json",
    "material-inspection-report.v1.json": "material-inspection-report.v1.schema.json",
    "material-sbom-lock.v1.json": "material-sbom-lock.v1.schema.json",
}
REGISTRY_SCHEMA_FILE = "material-source-registry.v1.schema.json"
PROJECT_RIGHTS_BRIDGE_SCHEMA_FILE = "material-project-rights-bridge.v1.schema.json"
ACQUISITION_WAVE_MANIFEST_SCHEMA_FILE = "material-acquisition-wave-manifest.v1.schema.json"
ACQUISITION_PIN_PROPOSAL_SCHEMA_FILE = "material-acquisition-pin-proposal.v1.schema.json"
PROJECT_ASSET_NAMESPACE_UUID = uuid.UUID("7d362f8a-4282-5c98-9b15-266fb08e22f4")
PROJECT_RIGHTS_NAMESPACE_UUID = uuid.UUID("b4b8a413-90b8-58bf-a7e5-44c4ed8875bd")
_SUPPORTED_SCHEMA_KEYWORDS = {
    "$schema", "$id", "$ref", "$defs", "title", "type", "const", "enum",
    "allOf", "oneOf", "not", "if", "then", "else", "required", "properties",
    "additionalProperties", "items", "prefixItems", "minItems", "maxItems", "uniqueItems",
    "minLength", "maxLength", "pattern", "minimum", "maximum",
}


class ContractValidationError(ValueError):
    """A non-sensitive JSON-contract failure."""

    def __init__(self, path: str, detail: str) -> None:
        self.path = path
        self.detail = detail
        super().__init__(f"{path}: {detail}")


def validate_named_schema(
    value: Any,
    schema_name: str,
    *,
    checkpoint: Callable[[], None] | None = None,
) -> None:
    schema = _load_schema(schema_name)
    _validate(value, schema, schema, "$", checkpoint)


def validate_artifact_bundle(
    artifacts: Mapping[str, Any],
    *,
    checkpoint: Callable[[], None] | None = None,
) -> None:
    if set(artifacts) != set(ARTIFACT_SCHEMA_FILES):
        raise ContractValidationError("$", "artifact set does not match the frozen seven-document contract")
    for artifact_name in sorted(ARTIFACT_SCHEMA_FILES):
        if checkpoint is not None:
            checkpoint()
        validate_named_schema(
            artifacts[artifact_name],
            ARTIFACT_SCHEMA_FILES[artifact_name],
            checkpoint=checkpoint,
        )


def validate_project_rights_bridge(value: Any, *, expected_material: Mapping[str, Any]) -> None:
    """Validate shape, trusted material hashes, and frozen UUID derivations."""

    validate_named_schema(value, PROJECT_RIGHTS_BRIDGE_SCHEMA_FILE)
    material = value["material"]
    project = value["project_document"]
    if not isinstance(expected_material, Mapping) or set(expected_material) != set(material):
        raise ContractValidationError("$.material", "trusted material evidence shape does not match")
    if not _json_equal(material, dict(expected_material)):
        raise ContractValidationError("$.material", "bridge hashes differ from trusted material evidence")
    expected_material_rights_id = f"material-rights-{material['canonical_source_sha256'][:32]}"
    expected_asset_id = str(
        uuid.uuid5(PROJECT_ASSET_NAMESPACE_UUID, f"material-asset:{material['canonical_source_sha256']}")
    )
    expected_project_rights_id = str(
        uuid.uuid5(PROJECT_RIGHTS_NAMESPACE_UUID, f"material-rights:{material['rights_record_sha256']}")
    )
    if material["rights_record_id"] != expected_material_rights_id:
        raise ContractValidationError("$.material.rights_record_id", "material rights identity does not close")
    if project["asset_id"] != expected_asset_id:
        raise ContractValidationError("$.project_document.asset_id", "asset UUIDv5 derivation does not close")
    if project["rights_record_id"] != expected_project_rights_id:
        raise ContractValidationError(
            "$.project_document.rights_record_id",
            "project rights UUIDv5 derivation does not close",
        )


def _strict_json_loads(text: str) -> Any:
    def reject_duplicate_keys(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                raise ValueError("duplicate JSON object key")
            result[key] = value
        return result

    return json.loads(text, object_pairs_hook=reject_duplicate_keys)


@lru_cache(maxsize=16)
def _load_schema(schema_name: str) -> dict[str, Any]:
    if schema_name not in {
        REGISTRY_SCHEMA_FILE,
        *ARTIFACT_SCHEMA_FILES.values(),
        PROJECT_RIGHTS_BRIDGE_SCHEMA_FILE,
        ACQUISITION_WAVE_MANIFEST_SCHEMA_FILE,
        ACQUISITION_PIN_PROPOSAL_SCHEMA_FILE,
    }:
        raise ContractValidationError("$", "unknown material schema")
    workspace_root = Path(__file__).absolute().parents[3]
    schema_root = workspace_root / "schemas"
    schema_directory = schema_root / "music"
    schema_path = schema_directory / schema_name
    try:
        for directory in (workspace_root, schema_root, schema_directory):
            directory_stat = os.lstat(directory)
            if (
                stat_module.S_ISLNK(directory_stat.st_mode)
                or bool(getattr(directory_stat, "st_file_attributes", 0) & 0x0400)
                or not stat_module.S_ISDIR(directory_stat.st_mode)
            ):
                raise OSError("material schema parent is not a regular directory")
        schema_stat = os.lstat(schema_path)
        if (
            stat_module.S_ISLNK(schema_stat.st_mode)
            or bool(getattr(schema_stat, "st_file_attributes", 0) & 0x0400)
            or not stat_module.S_ISREG(schema_stat.st_mode)
        ):
            raise OSError("material schema is not a regular file")
        value = _strict_json_loads(schema_path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, ValueError) as error:
        raise ContractValidationError("$", "checked-in material schema is unavailable or malformed") from error
    if not isinstance(value, dict):
        raise ContractValidationError("$", "checked-in material schema root is not an object")
    _assert_supported_schema(value, "$")
    return value


def _assert_supported_schema(schema: Any, path: str) -> None:
    if not isinstance(schema, Mapping):
        raise ContractValidationError(path, "schema node is not an object")
    unknown = set(schema) - _SUPPORTED_SCHEMA_KEYWORDS
    if unknown:
        raise ContractValidationError(path, f"unsupported schema keyword {sorted(unknown)[0]!r}")
    for container_name in ("properties", "$defs"):
        container = schema.get(container_name, {})
        if not isinstance(container, Mapping):
            raise ContractValidationError(path, f"{container_name} is not an object")
        for name, child in container.items():
            _assert_supported_schema(child, f"{path}.{container_name}.{name}")
    for list_name in ("allOf", "oneOf"):
        branches = schema.get(list_name, [])
        if not isinstance(branches, list):
            raise ContractValidationError(path, f"{list_name} is not an array")
        for index, child in enumerate(branches):
            _assert_supported_schema(child, f"{path}.{list_name}[{index}]")
    prefix_items = schema.get("prefixItems", [])
    if not isinstance(prefix_items, list):
        raise ContractValidationError(path, "prefixItems is not an array")
    for index, child in enumerate(prefix_items):
        _assert_supported_schema(child, f"{path}.prefixItems[{index}]")
    for child_name in ("not", "if", "then", "else", "items"):
        if child_name in schema:
            _assert_supported_schema(schema[child_name], f"{path}.{child_name}")
    additional = schema.get("additionalProperties")
    if isinstance(additional, Mapping):
        _assert_supported_schema(additional, f"{path}.additionalProperties")


def _validate(
    value: Any,
    schema: Mapping[str, Any],
    root: Mapping[str, Any],
    path: str,
    checkpoint: Callable[[], None] | None,
) -> None:
    if checkpoint is not None:
        checkpoint()
    reference = schema.get("$ref")
    if reference is not None:
        _validate(value, _resolve_reference(reference, root), root, path, checkpoint)

    for branch in schema.get("allOf", []):
        _validate(value, branch, root, path, checkpoint)

    if "if" in schema:
        try:
            _validate(value, schema["if"], root, path, checkpoint)
            condition_matches = True
        except ContractValidationError:
            condition_matches = False
        selected = schema.get("then") if condition_matches else schema.get("else")
        if selected is not None:
            _validate(value, selected, root, path, checkpoint)

    if "oneOf" in schema:
        successes = 0
        for branch in schema["oneOf"]:
            try:
                _validate(value, branch, root, path, checkpoint)
                successes += 1
            except ContractValidationError:
                pass
        if successes != 1:
            raise ContractValidationError(path, "oneOf requires exactly one matching branch")

    if "not" in schema:
        try:
            _validate(value, schema["not"], root, path, checkpoint)
        except ContractValidationError:
            pass
        else:
            raise ContractValidationError(path, "value matches a forbidden schema")

    if "type" in schema and not _matches_type(value, schema["type"]):
        raise ContractValidationError(path, f"expected type {schema['type']!r}")
    if "const" in schema and not _json_equal(value, schema["const"]):
        raise ContractValidationError(path, "value does not match const")
    if "enum" in schema and not any(_json_equal(value, candidate) for candidate in schema["enum"]):
        raise ContractValidationError(path, "value is outside enum")

    if isinstance(value, str):
        if "minLength" in schema and len(value) < schema["minLength"]:
            raise ContractValidationError(path, "string is shorter than minLength")
        if "maxLength" in schema and len(value) > schema["maxLength"]:
            raise ContractValidationError(path, "string exceeds maxLength")
        if "pattern" in schema and re.search(schema["pattern"], value) is None:
            raise ContractValidationError(path, "string does not match pattern")

    if _is_number(value):
        if "minimum" in schema and value < schema["minimum"]:
            raise ContractValidationError(path, "number is below minimum")
        if "maximum" in schema and value > schema["maximum"]:
            raise ContractValidationError(path, "number exceeds maximum")

    if isinstance(value, list):
        if "minItems" in schema and len(value) < schema["minItems"]:
            raise ContractValidationError(path, "array is shorter than minItems")
        if "maxItems" in schema and len(value) > schema["maxItems"]:
            raise ContractValidationError(path, "array exceeds maxItems")
        if schema.get("uniqueItems"):
            keys = [_canonical_key(item) for item in value]
            if len(keys) != len(set(keys)):
                raise ContractValidationError(path, "array items are not unique")
        prefix_items = schema.get("prefixItems", [])
        for index, item in enumerate(value):
            if index < len(prefix_items):
                _validate(item, prefix_items[index], root, f"{path}[{index}]", checkpoint)
            elif "items" in schema:
                _validate(item, schema["items"], root, f"{path}[{index}]", checkpoint)

    if isinstance(value, dict):
        required = schema.get("required", [])
        missing = [key for key in required if key not in value]
        if missing:
            raise ContractValidationError(path, f"missing required property {missing[0]!r}")
        properties = schema.get("properties", {})
        if schema.get("additionalProperties") is False:
            extras = [key for key in value if key not in properties]
            if extras:
                raise ContractValidationError(path, f"unknown property {extras[0]!r}")
        for key, child_schema in properties.items():
            if key in value:
                _validate(value[key], child_schema, root, f"{path}.{key}", checkpoint)


def _resolve_reference(reference: Any, root: Mapping[str, Any]) -> Mapping[str, Any]:
    if not isinstance(reference, str) or not reference.startswith("#/"):
        raise ContractValidationError("$", "only local JSON Pointer references are supported")
    current: Any = root
    for encoded in reference[2:].split("/"):
        token = encoded.replace("~1", "/").replace("~0", "~")
        if not isinstance(current, Mapping) or token not in current:
            raise ContractValidationError("$", "schema contains an unresolved local reference")
        current = current[token]
    if not isinstance(current, Mapping):
        raise ContractValidationError("$", "schema reference does not resolve to an object")
    return current


def _matches_type(value: Any, expected: Any) -> bool:
    variants = expected if isinstance(expected, list) else [expected]
    return any(
        (kind == "null" and value is None)
        or (kind == "boolean" and type(value) is bool)
        or (kind == "integer" and _is_json_integer(value))
        or (kind == "number" and _is_number(value))
        or (kind == "string" and isinstance(value, str))
        or (kind == "array" and isinstance(value, list))
        or (kind == "object" and isinstance(value, dict))
        for kind in variants
    )


def _is_number(value: Any) -> bool:
    return type(value) in {int, float} and (type(value) is int or math.isfinite(value))


def _is_json_integer(value: Any) -> bool:
    return type(value) is int or (type(value) is float and math.isfinite(value) and value.is_integer())


def _json_equal(left: Any, right: Any) -> bool:
    if _is_number(left) and _is_number(right):
        return left == right
    if type(left) is not type(right):
        return False
    if isinstance(left, list):
        return len(left) == len(right) and all(_json_equal(a, b) for a, b in zip(left, right))
    if isinstance(left, dict):
        return set(left) == set(right) and all(_json_equal(left[key], right[key]) for key in left)
    return left == right


def _canonical_key(value: Any) -> bytes:
    try:
        return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"), allow_nan=False).encode("utf-8")
    except (TypeError, ValueError) as error:
        raise ContractValidationError("$", "value is not representable as canonical JSON") from error
