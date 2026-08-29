// @generated from schema-probe.v1.schema.json sha256:c936903909ef25056c20efce1889a06df1082bdcef33eff19fdc18965d4a090f
export const SCHEMA_SHA256 = "c936903909ef25056c20efce1889a06df1082bdcef33eff19fdc18965d4a090f";
export type Locale = "zh-CN" | "en-US";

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
    throw new TypeError(`${label} must be an object.`);
  }
  return value as Record<string, unknown>;
}

function rejectUnknown(value: Record<string, unknown>, allowed: readonly string[], label: string): void {
  for (const key of Object.keys(value)) {
    if (!allowed.includes(key)) throw new TypeError(`${label} contains unknown property: ${key}`);
  }
}

export function parseSchemaProbe(input: unknown): SchemaProbe {
  const value = objectValue(input, "SchemaProbe");
  rejectUnknown(value, ["schema_version", "request_id", "locale", "frame_range", "tags", "note"], "SchemaProbe");
  if (value.schema_version !== 1) throw new TypeError("schema_version must be 1.");
  if (typeof value.request_id !== "string" || !/^[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/iu.test(value.request_id)) {
    throw new TypeError("request_id must be a UUID.");
  }
  if (!["zh-CN","en-US"].includes(value.locale as string)) throw new TypeError("locale is unsupported.");
  const range = objectValue(value.frame_range, "frame_range");
  rejectUnknown(range, ["start_frame", "end_frame"], "frame_range");
  if (!Number.isSafeInteger(range.start_frame) || (range.start_frame as number) < 0) throw new TypeError("start_frame is invalid.");
  if (!Number.isSafeInteger(range.end_frame) || (range.end_frame as number) <= (range.start_frame as number)) throw new TypeError("end_frame is invalid.");
  if (!Array.isArray(value.tags) || value.tags.length > 16 || value.tags.some((tag) => typeof tag !== "string" || tag.length === 0)) {
    throw new TypeError("tags are invalid.");
  }
  if (value.note !== undefined && (typeof value.note !== "string" || [...value.note].length > 200)) {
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
