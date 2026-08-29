import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..", "..");
const schemaPath = resolve(root, "schemas/contracts/schema-probe.v1.schema.json");
const schemaSource = await readFile(schemaPath, "utf8");
const schema = JSON.parse(schemaSource);
const schemaHash = createHash("sha256").update(schemaSource).digest("hex");
const unityBundleSchemaPath = resolve(root, "schemas/unity/unity-bundle.v1.schema.json");
const unityBundleSchemaSource = await readFile(unityBundleSchemaPath, "utf8");
const unityBundleSchema = JSON.parse(unityBundleSchemaSource);
const unityBundleSchemaHash = createHash("sha256").update(unityBundleSchemaSource).digest("hex");

if (
  schema.title !== "SchemaProbe" ||
  schema.properties?.schema_version?.const !== 1 ||
  !Array.isArray(schema.properties?.locale?.enum) ||
  schema.properties.locale.enum.length !== 2
) {
  throw new Error("schema-probe.v1 no longer matches the supported generation spike subset");
}

if (
  unityBundleSchema.title !== "Unity Bundle v1 Contract" ||
  unityBundleSchema.properties?.schema_version?.const !== "1.0.0" ||
  !Array.isArray(unityBundleSchema.$defs?.bundle_file?.properties?.role?.enum) ||
  !Array.isArray(unityBundleSchema.$defs?.bundle_file?.properties?.action?.enum)
) {
  throw new Error("unity-bundle.v1 no longer matches the supported Unity C# generation subset");
}

const locales = schema.properties.locale.enum;
const maxTags = schema.properties.tags.maxItems;
const maxNoteLength = schema.properties.note.maxLength;
const unityBundleVersion = unityBundleSchema.properties.schema_version.const;
const unityBundleMaxFiles = unityBundleSchema.properties.files.maxItems;
const unityBundleRoles = unityBundleSchema.$defs.bundle_file.properties.role.enum;
const unityBundleActions = unityBundleSchema.$defs.bundle_file.properties.action.enum;
const unityBundleModes = unityBundleSchema.properties.mode.enum;
const unityBundleContentKinds = unityBundleSchema.properties.profile.properties.content_kind.enum;
const unityBundleAudioCodec = unityBundleSchema.$defs.audio_contract.properties.codec.const;
const unityBundleSampleRateHz = unityBundleSchema.$defs.audio_contract.properties.sample_rate_hz.const;
const unityBundleRightsStatus = unityBundleSchema.properties.rights_closure.properties.status.const;
const unityBundleRightsScope = unityBundleSchema.properties.rights_closure.properties.scope.const;
const unityBundleApprovedStatus = unityBundleSchema.$defs.right_record.properties.status.const;
const unityBundleRelativePathPattern = unityBundleSchema.$defs.relative_path.pattern;
const unityBundleUuidPattern = unityBundleSchema.$defs.uuid.pattern;
const unityBundleSha256Pattern = unityBundleSchema.$defs.sha256.pattern;
const unityBundleDateTimePattern = unityBundleSchema.$defs.date_time.pattern;
const unityBundleUnityKeyPattern = unityBundleSchema.$defs.unity_key.pattern;
const unityBundleIdPattern = unityBundleSchema.properties.bundle_id.pattern;
const unityBundleProfileIdPattern = unityBundleSchema.properties.profile.properties.profile_id.pattern;
const unityBundleMaxSafeInteger = unityBundleSchema.$defs.safe_non_negative_integer.maximum;

function csharpString(value) {
  return JSON.stringify(value);
}

function csharpArray(values) {
  return `new[] { ${values.map(csharpString).join(", ")} }`;
}

const outputs = new Map([
  [
    "packages/schema/src/generated/schema-probe.ts",
    `// @generated from schema-probe.v1.schema.json sha256:${schemaHash}
export const SCHEMA_SHA256 = "${schemaHash}";
export type Locale = ${locales.map((value) => JSON.stringify(value)).join(" | ")};

export interface FrameRange {
  start_frame: number;
  end_frame: number;
}

export interface SchemaProbe {
  schema_version: 1;
  request_id: string;
  locale: Locale;
  frame_range: FrameRange;
  tags: string[];
  note?: string;
}

function objectValue(value: unknown, label: string): Record<string, unknown> {
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    throw new TypeError(\`\${label} must be an object.\`);
  }
  return value as Record<string, unknown>;
}

function rejectUnknown(value: Record<string, unknown>, allowed: readonly string[], label: string): void {
  for (const key of Object.keys(value)) {
    if (!allowed.includes(key)) throw new TypeError(\`\${label} contains unknown property: \${key}\`);
  }
}

export function parseSchemaProbe(input: unknown): SchemaProbe {
  const value = objectValue(input, "SchemaProbe");
  rejectUnknown(value, ["schema_version", "request_id", "locale", "frame_range", "tags", "note"], "SchemaProbe");
  if (value.schema_version !== 1) throw new TypeError("schema_version must be 1.");
  if (typeof value.request_id !== "string" || !/^[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/iu.test(value.request_id)) {
    throw new TypeError("request_id must be a UUID.");
  }
  if (!${JSON.stringify(locales)}.includes(value.locale as string)) throw new TypeError("locale is unsupported.");
  const range = objectValue(value.frame_range, "frame_range");
  rejectUnknown(range, ["start_frame", "end_frame"], "frame_range");
  if (!Number.isSafeInteger(range.start_frame) || (range.start_frame as number) < 0) throw new TypeError("start_frame is invalid.");
  if (!Number.isSafeInteger(range.end_frame) || (range.end_frame as number) <= (range.start_frame as number)) throw new TypeError("end_frame is invalid.");
  if (!Array.isArray(value.tags) || value.tags.length > ${maxTags} || value.tags.some((tag) => typeof tag !== "string" || tag.length === 0)) {
    throw new TypeError("tags are invalid.");
  }
  if (value.note !== undefined && (typeof value.note !== "string" || [...value.note].length > ${maxNoteLength})) {
    throw new TypeError("note is invalid.");
  }
  return {
    schema_version: 1,
    request_id: value.request_id,
    locale: value.locale as Locale,
    frame_range: { start_frame: range.start_frame as number, end_frame: range.end_frame as number },
    tags: [...value.tags],
    ...(value.note === undefined ? {} : { note: value.note }),
  };
}
`,
  ],
  [
    "crates/schema-probe/src/generated.rs",
    `// @generated from schema-probe.v1.schema.json sha256:${schemaHash}
use serde::{Deserialize, Serialize};

pub const SCHEMA_SHA256: &str = "${schemaHash}";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrameRange {
    pub start_frame: u64,
    pub end_frame: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Locale {
    #[serde(rename = "${locales[0]}")]
    ZhCn,
    #[serde(rename = "${locales[1]}")]
    EnUs,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchemaProbe {
    pub schema_version: u8,
    pub request_id: String,
    pub locale: Locale,
    pub frame_range: FrameRange,
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl SchemaProbe {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.schema_version != 1 {
            return Err("schema_version must be 1");
        }
        if !is_uuid(&self.request_id) {
            return Err("request_id must be a UUID");
        }
        if self.frame_range.end_frame <= self.frame_range.start_frame {
            return Err("frame range must be non-empty");
        }
        if self.tags.len() > ${maxTags} || self.tags.iter().any(String::is_empty) {
            return Err("tags are invalid");
        }
        if self
            .note
            .as_ref()
            .is_some_and(|note| note.chars().count() > ${maxNoteLength})
        {
            return Err("note is invalid");
        }
        Ok(())
    }
}

fn is_uuid(value: &str) -> bool {
    value.len() == 36
        && value.as_bytes()[8] == b'-'
        && value.as_bytes()[13] == b'-'
        && value.as_bytes()[18] == b'-'
        && value.as_bytes()[23] == b'-'
        && value.chars().enumerate().all(|(index, character)| {
            matches!(index, 8 | 13 | 18 | 23) || character.is_ascii_hexdigit()
        })
}
`,
  ],
  [
    "workers/shared/generated/schema_probe.py",
    `# @generated from schema-probe.v1.schema.json sha256:${schemaHash}
from __future__ import annotations

from dataclasses import asdict, dataclass
import uuid
from typing import Any

SCHEMA_SHA256 = "${schemaHash}"
LOCALES = frozenset(${JSON.stringify(locales).replaceAll('"', "'")})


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
        if not isinstance(tags, list) or len(tags) > ${maxTags} or any(not isinstance(tag, str) or not tag for tag in tags):
            raise ValueError("tags are invalid")
        note = raw.get("note")
        if note is not None and (not isinstance(note, str) or len(note) > ${maxNoteLength}):
            raise ValueError("note is invalid")
        return cls(1, request_id, locale, FrameRange(start, end), list(tags), note)

    def to_dict(self) -> dict[str, Any]:
        value = asdict(self)
        if self.note is None:
            value.pop("note")
        return value
`,
  ],
  [
    "unity/com.vendor.game-audio/Runtime/Generated/SchemaProbe.g.cs",
    `// <auto-generated schema-sha256="${schemaHash}" />
#nullable enable
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;

namespace MusicAndSound.Generated
{

public static class SchemaProbeContract
{
    public const string SchemaSha256 = "${schemaHash}";
}

[Serializable]
public sealed class FrameRange
{
    public long start_frame;

    public long end_frame;
}

[Serializable]
public sealed class SchemaProbe
{
    public int schema_version;

    public string request_id = "";

    public string locale = "";

    public FrameRange frame_range = new FrameRange();

    public List<string> tags = new List<string>();

    public string? note;

    public void Validate()
    {
        if (schema_version != 1) throw new InvalidDataException("schema_version must be 1.");
        if (!Guid.TryParseExact(request_id, "D", out _)) throw new InvalidDataException("request_id must be a UUID.");
        if (locale != "${locales[0]}" && locale != "${locales[1]}") throw new InvalidDataException("locale is unsupported.");
        if (frame_range == null || frame_range.start_frame < 0 || frame_range.end_frame <= frame_range.start_frame) throw new InvalidDataException("frame_range is invalid.");
        if (tags == null || tags.Count > ${maxTags} || tags.Any(string.IsNullOrEmpty)) throw new InvalidDataException("tags are invalid.");
        if (note != null && note.Length > ${maxNoteLength}) throw new InvalidDataException("note is invalid.");
    }
}
}
`,
  ],
  [
    "unity/com.vendor.game-audio/Runtime/Generated/UnityBundle.g.cs",
    `// <auto-generated schema-sha256="${unityBundleSchemaHash}" />
#nullable enable
using System;
using System.Collections.Generic;
using System.IO;
using System.Text.RegularExpressions;

namespace MusicAndSound.Generated
{

public static class UnityBundleContract
{
    public const string SchemaSha256 = "${unityBundleSchemaHash}";
    public const string SchemaVersion = "${unityBundleVersion}";
}

[Serializable]
public sealed class UnityBundleProject
{
    public string project_id = "";

    public long revision;

    public string document_path = "";

    public string document_sha256 = "";
}

[Serializable]
public sealed class UnityBundleProfile
{
    public string profile_id = "";

    public string content_kind = "";

    public string fingerprint = "";

    public string schema_version = "";
}

[Serializable]
public sealed class UnityBundleDiff
{
    public string? base_bundle_id;

    public bool profile_changed;

    public List<string> added_asset_ids = new List<string>();

    public List<string> updated_asset_ids = new List<string>();

    public List<string> removed_asset_ids = new List<string>();
}

[Serializable]
public sealed class UnityBundleRightRecord
{
    public string rights_record_id = "";

    public string status = "";

    public string basis = "";
}

[Serializable]
public sealed class UnityBundleRightsClosure
{
    public string status = "";

    public string scope = "";

    public List<UnityBundleRightRecord> records = new List<UnityBundleRightRecord>();
}

[Serializable]
public sealed class UnityBundleAudioContract
{
    public string codec = "";

    public int sample_rate_hz;

    public int channels;

    public long frame_count;
}

[Serializable]
public sealed class UnityBundleFile
{
    public string asset_id = "";

    public string role = "";

    public string unity_event_key = "";

    public string relative_path = "";

    public long bytes;

    public string sha256 = "";

    public UnityBundleAudioContract audio = new UnityBundleAudioContract();

    public string rights_record_id = "";

    public string action = "";
}

[Serializable]
public sealed class UnityBundleV1
{
    public string schema_version = "";

    public string bundle_id = "";

    public string created_at = "";

    public UnityBundleProject project = new UnityBundleProject();

    public UnityBundleProfile profile = new UnityBundleProfile();

    public string mode = "";

    public UnityBundleDiff diff = new UnityBundleDiff();

    public UnityBundleRightsClosure rights_closure = new UnityBundleRightsClosure();

    public List<UnityBundleFile> files = new List<UnityBundleFile>();
}

public static class UnityBundleValidator
{
    private const long MaxSafeInteger = ${unityBundleMaxSafeInteger}L;
    private static readonly Regex BundleIdPattern = NewRegex(${csharpString(unityBundleIdPattern)});
    private static readonly Regex DateTimePattern = NewRegex(${csharpString(unityBundleDateTimePattern)});
    private static readonly Regex ProfileIdPattern = NewRegex(${csharpString(unityBundleProfileIdPattern)});
    private static readonly Regex RelativePathPattern = NewRegex(${csharpString(unityBundleRelativePathPattern)});
    private static readonly Regex Sha256Pattern = NewRegex(${csharpString(unityBundleSha256Pattern)});
    private static readonly Regex UnityKeyPattern = NewRegex(${csharpString(unityBundleUnityKeyPattern)});
    private static readonly Regex UuidPattern = NewRegex(${csharpString(unityBundleUuidPattern)});

    public static void Validate(UnityBundleV1 bundle)
    {
        if (bundle == null) throw new InvalidDataException("bundle must not be null.");
        if (bundle.schema_version != UnityBundleContract.SchemaVersion) throw new InvalidDataException("unsupported schema_version.");
        RequireMatch(bundle.bundle_id, BundleIdPattern, "bundle_id is invalid.");
        RequireMatch(bundle.created_at, DateTimePattern, "created_at is invalid.");
        ValidateProject(bundle.project);
        ValidateProfile(bundle.profile);
        RequireOneOf(bundle.mode, ${csharpArray(unityBundleModes)}, "mode is invalid.");
        ValidateDiff(bundle.diff);
        ValidateRightsClosure(bundle.rights_closure);
        ValidateFiles(bundle.files);
    }

    private static void ValidateProject(UnityBundleProject project)
    {
        if (project == null) throw new InvalidDataException("project is required.");
        RequireMatch(project.project_id, UuidPattern, "project_id is invalid.");
        RequireSafeNonNegative(project.revision, "project.revision");
        RequireMatch(project.document_path, RelativePathPattern, "project.document_path is invalid.");
        RequireMatch(project.document_sha256, Sha256Pattern, "project.document_sha256 is invalid.");
    }

    private static void ValidateProfile(UnityBundleProfile profile)
    {
        if (profile == null) throw new InvalidDataException("profile is required.");
        RequireMatch(profile.profile_id, ProfileIdPattern, "profile.profile_id is invalid.");
        RequireOneOf(profile.content_kind, ${csharpArray(unityBundleContentKinds)}, "profile.content_kind is invalid.");
        RequireMatch(profile.fingerprint, Sha256Pattern, "profile.fingerprint is invalid.");
        if (profile.schema_version != UnityBundleContract.SchemaVersion) throw new InvalidDataException("profile.schema_version is invalid.");
    }

    private static void ValidateDiff(UnityBundleDiff diff)
    {
        if (diff == null) throw new InvalidDataException("diff is required.");
        if (diff.base_bundle_id != null) RequireMatch(diff.base_bundle_id, BundleIdPattern, "diff.base_bundle_id is invalid.");
        ValidateUuidArray(diff.added_asset_ids, "diff.added_asset_ids");
        ValidateUuidArray(diff.updated_asset_ids, "diff.updated_asset_ids");
        ValidateUuidArray(diff.removed_asset_ids, "diff.removed_asset_ids");
    }

    private static void ValidateRightsClosure(UnityBundleRightsClosure rightsClosure)
    {
        if (rightsClosure == null) throw new InvalidDataException("rights_closure is required.");
        if (rightsClosure.status != "${unityBundleRightsStatus}") throw new InvalidDataException("rights_closure.status is invalid.");
        if (rightsClosure.scope != "${unityBundleRightsScope}") throw new InvalidDataException("rights_closure.scope is invalid.");
        if (rightsClosure.records == null || rightsClosure.records.Count < 1) throw new InvalidDataException("rights_closure.records is invalid.");
        foreach (var record in rightsClosure.records)
        {
            if (record == null) throw new InvalidDataException("rights_closure.records contains null.");
            RequireMatch(record.rights_record_id, UuidPattern, "rights_record_id is invalid.");
            if (record.status != "${unityBundleApprovedStatus}") throw new InvalidDataException("right record status is invalid.");
            if (string.IsNullOrEmpty(record.basis) || record.basis.Length > 240) throw new InvalidDataException("right record basis is invalid.");
        }
    }

    private static void ValidateFiles(List<UnityBundleFile> files)
    {
        if (files == null || files.Count < 1 || files.Count > ${unityBundleMaxFiles}) throw new InvalidDataException("files is invalid.");
        foreach (var file in files)
        {
            ValidateFile(file);
        }
    }

    private static void ValidateFile(UnityBundleFile file)
    {
        if (file == null) throw new InvalidDataException("files contains null.");
        RequireMatch(file.asset_id, UuidPattern, "file.asset_id is invalid.");
        RequireOneOf(file.role, ${csharpArray(unityBundleRoles)}, "file.role is invalid.");
        RequireMatch(file.unity_event_key, UnityKeyPattern, "file.unity_event_key is invalid.");
        RequireMatch(file.relative_path, RelativePathPattern, "file.relative_path is invalid.");
        if (file.bytes < 1) throw new InvalidDataException("file.bytes is invalid.");
        RequireMatch(file.sha256, Sha256Pattern, "file.sha256 is invalid.");
        ValidateAudio(file.audio);
        RequireMatch(file.rights_record_id, UuidPattern, "file.rights_record_id is invalid.");
        RequireOneOf(file.action, ${csharpArray(unityBundleActions)}, "file.action is invalid.");
    }

    private static void ValidateAudio(UnityBundleAudioContract audio)
    {
        if (audio == null) throw new InvalidDataException("audio is required.");
        if (audio.codec != "${unityBundleAudioCodec}") throw new InvalidDataException("audio.codec is invalid.");
        if (audio.sample_rate_hz != ${unityBundleSampleRateHz}) throw new InvalidDataException("audio.sample_rate_hz is invalid.");
        if (audio.channels < 1 || audio.channels > 2) throw new InvalidDataException("audio.channels is invalid.");
        RequireSafeNonNegative(audio.frame_count, "audio.frame_count");
    }

    private static void ValidateUuidArray(List<string> values, string label)
    {
        if (values == null) throw new InvalidDataException(label + " is required.");
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (var value in values)
        {
            RequireMatch(value, UuidPattern, label + " contains an invalid UUID.");
            if (!seen.Add(value)) throw new InvalidDataException(label + " contains duplicate UUIDs.");
        }
    }

    private static void RequireSafeNonNegative(long value, string label)
    {
        if (value < 0 || value > MaxSafeInteger) throw new InvalidDataException(label + " is invalid.");
    }

    private static void RequireOneOf(string value, string[] allowed, string message)
    {
        if (Array.IndexOf(allowed, value) < 0) throw new InvalidDataException(message);
    }

    private static void RequireMatch(string value, Regex pattern, string message)
    {
        if (string.IsNullOrEmpty(value) || !pattern.IsMatch(value)) throw new InvalidDataException(message);
    }

    private static Regex NewRegex(string pattern)
    {
        return new Regex(pattern, RegexOptions.CultureInvariant | RegexOptions.IgnoreCase);
    }
}
}
`,
  ],
]);

for (const [relativePath, source] of outputs) {
  const outputPath = resolve(root, relativePath);
  await mkdir(dirname(outputPath), { recursive: true });
  await writeFile(outputPath, source.replaceAll("\r\n", "\n"), "utf8");
  console.log(`GENERATED ${relativePath}`);
}
