# @generated from schema-probe.v1.schema.json sha256:c936903909ef25056c20efce1889a06df1082bdcef33eff19fdc18965d4a090f
from __future__ import annotations

from dataclasses import asdict, dataclass
import uuid
from typing import Any

SCHEMA_SHA256 = "c936903909ef25056c20efce1889a06df1082bdcef33eff19fdc18965d4a090f"
LOCALES = frozenset(['zh-CN','en-US'])


@dataclass(frozen=True, slots=True)
class FrameRange:
    start_frame: int
    end_frame: int


@dataclass(frozen=True, slots=True)
class SchemaProbe:
    schema_version: int
    request_id: str
    locale: str
    frame_range: FrameRange
    tags: list[str]
    note: str | None = None

    @classmethod
    def from_dict(cls, raw: dict[str, Any]) -> "SchemaProbe":
        allowed = {"schema_version", "request_id", "locale", "frame_range", "tags", "note"}
        if set(raw) - allowed:
            raise ValueError("SchemaProbe contains unknown properties")
        if raw.get("schema_version") != 1:
            raise ValueError("schema_version must be 1")
        request_id = raw.get("request_id")
        if not isinstance(request_id, str):
            raise ValueError("request_id must be a string")
        uuid.UUID(request_id)
        locale = raw.get("locale")
        if locale not in LOCALES:
            raise ValueError("locale is unsupported")
        range_raw = raw.get("frame_range")
        if not isinstance(range_raw, dict) or set(range_raw) != {"start_frame", "end_frame"}:
            raise ValueError("frame_range is invalid")
        start = range_raw["start_frame"]
        end = range_raw["end_frame"]
        if type(start) is not int or type(end) is not int or start < 0 or end <= start:
            raise ValueError("frame_range is invalid")
        tags = raw.get("tags")
        if not isinstance(tags, list) or len(tags) > 16 or any(not isinstance(tag, str) or not tag for tag in tags):
            raise ValueError("tags are invalid")
        note = raw.get("note")
        if note is not None and (not isinstance(note, str) or len(note) > 200):
            raise ValueError("note is invalid")
        return cls(1, request_id, locale, FrameRange(start, end), list(tags), note)

    def to_dict(self) -> dict[str, Any]:
        value = asdict(self)
        if self.note is None:
            value.pop("note")
        return value
