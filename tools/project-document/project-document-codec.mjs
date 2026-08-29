import { compileProjectDocument } from "../schema/validate-project-document.mjs";

export const CURRENT_PROJECT_DOCUMENT_MAJOR = 1;

export const PROJECT_DOCUMENT_CODEC_ERROR = Object.freeze({
  INVALID_JSON: "PROJECT_DOCUMENT_INVALID_JSON",
  INVALID_VERSION: "PROJECT_DOCUMENT_INVALID_VERSION",
  READ_ONLY_FUTURE_MAJOR: "PROJECT_DOCUMENT_READ_ONLY_FUTURE_MAJOR",
  UNSUPPORTED_LEGACY_MAJOR: "PROJECT_DOCUMENT_UNSUPPORTED_LEGACY_MAJOR",
  VALIDATION_FAILED: "PROJECT_DOCUMENT_VALIDATION_FAILED",
  CANONICAL_ROUNDTRIP_FAILED: "PROJECT_DOCUMENT_CANONICAL_ROUNDTRIP_FAILED",
});

export const PROJECT_DOCUMENT_ROOT_KEY_ORDER = Object.freeze([
  "schema_version",
  "project_id",
  "revision",
  "display_name",
  "saved_at",
  "audio_settings",
  "assets",
  "timelines",
  "characters",
  "character_voice_assignments",
  "extensions",
]);

const ORDERED_OBJECT_PATTERNS = Object.freeze([
  Object.freeze({
    path: Object.freeze([]),
    order: PROJECT_DOCUMENT_ROOT_KEY_ORDER,
  }),
  Object.freeze({
    path: Object.freeze(["audio_settings"]),
    order: Object.freeze(["sample_rate_hz", "timeline_unit"]),
  }),
  Object.freeze({
    path: Object.freeze(["assets", "*"]),
    order: Object.freeze([
      "asset_id",
      "kind",
      "relative_path",
      "media_sha256",
      "rights_record_id",
      "sample_rate_hz",
      "channels",
      "frame_count",
    ]),
  }),
  Object.freeze({
    path: Object.freeze(["timelines", "*"]),
    order: Object.freeze(["track_id", "kind", "name", "clips"]),
  }),
  Object.freeze({
    path: Object.freeze(["timelines", "*", "clips", "*"]),
    order: Object.freeze([
      "clip_id",
      "asset_id",
      "timeline_start_frame",
      "source_start_frame",
      "source_end_frame",
      "gain_db",
      "pan",
    ]),
  }),
  Object.freeze({
    path: Object.freeze(["characters", "*"]),
    order: Object.freeze(["character_id", "display_name"]),
  }),
  Object.freeze({
    path: Object.freeze(["character_voice_assignments", "*"]),
    order: Object.freeze(["character_id", "locale", "voice_preset_id"]),
  }),
]);

export class ProjectDocumentCodecError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "ProjectDocumentCodecError";
    this.code = code;
    this.details = details;
  }
}

export function createProjectDocumentCodec(schema) {
  const validateCurrentDocument = compileProjectDocument(schema);

  return Object.freeze({
    classifyVersion: classifyProjectDocumentVersion,

    validate(document) {
      const version = classifyProjectDocumentVersion(document);
      if (version.status !== "current_writable") {
        return {
          valid: false,
          errors: [version.message],
          version,
        };
      }

      const validation = validateCurrentDocument(document);
      return {
        ...validation,
        version,
      };
    },

    parse(text) {
      return parseProjectDocumentText(text, validateCurrentDocument);
    },

    canonicalize(document) {
      return canonicalizeProjectDocument(document);
    },

    serialize(document) {
      return serializeProjectDocument(document, validateCurrentDocument);
    },

    stageWrite(previousText, nextDocument) {
      return stageProjectDocumentWrite(previousText, nextDocument, validateCurrentDocument);
    },
  });
}

export function classifyProjectDocumentVersion(document) {
  if (!isPlainObject(document)) {
    return invalidVersion("ProjectDocument root must be an object");
  }

  const rawVersion = document.schema_version;
  if (typeof rawVersion !== "string") {
    return invalidVersion("/schema_version must be a string");
  }

  const match = /^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$/u.exec(rawVersion);
  if (!match) {
    return invalidVersion("/schema_version must use major.minor.patch");
  }

  const [, majorText, minorText, patchText] = match;
  const version = {
    raw: rawVersion,
    major: Number(majorText),
    minor: Number(minorText),
    patch: Number(patchText),
  };

  if (version.major === CURRENT_PROJECT_DOCUMENT_MAJOR) {
    return {
      ...version,
      status: "current_writable",
      writable: true,
      readOnly: false,
      message: `ProjectDocument ${rawVersion} is writable by this codec`,
    };
  }

  if (version.major > CURRENT_PROJECT_DOCUMENT_MAJOR) {
    return {
      ...version,
      status: "future_major_read_only",
      writable: false,
      readOnly: true,
      message: `ProjectDocument ${rawVersion} is newer than supported major ${CURRENT_PROJECT_DOCUMENT_MAJOR}`,
    };
  }

  return {
    ...version,
    status: "unsupported_legacy_major",
    writable: false,
    readOnly: true,
    message: `ProjectDocument ${rawVersion} is older than supported major ${CURRENT_PROJECT_DOCUMENT_MAJOR}`,
  };
}

export function parseProjectDocumentText(text, validateCurrentDocument) {
  let document;
  try {
    document = JSON.parse(text);
  } catch (error) {
    return {
      status: "invalid_json",
      writable: false,
      readOnly: false,
      document: null,
      version: null,
      validation: {
        valid: false,
        errors: [`JSON parse failed: ${error.message}`],
      },
    };
  }

  const version = classifyProjectDocumentVersion(document);
  if (version.status === "future_major_read_only") {
    return {
      status: "future_major_read_only",
      writable: false,
      readOnly: true,
      document,
      version,
      validation: {
        valid: false,
        skipped: true,
        errors: [version.message],
      },
    };
  }

  if (version.status === "unsupported_legacy_major" || version.status === "invalid_version") {
    return {
      status: version.status,
      writable: false,
      readOnly: version.readOnly,
      document,
      version,
      validation: {
        valid: false,
        errors: [version.message],
      },
    };
  }

  const validation = validateCurrentDocument(document);
  return {
    status: validation.valid ? "writable" : "invalid_current",
    writable: validation.valid,
    readOnly: false,
    document,
    version,
    validation,
  };
}

export function serializeProjectDocument(document, validateCurrentDocument) {
  assertWritableProjectDocument(document, validateCurrentDocument);

  const canonical = canonicalizeProjectDocument(document);
  const text = `${JSON.stringify(canonical, null, 2)}\n`;
  const reparsed = JSON.parse(text);
  const reparsedValidation = validateCurrentDocument(reparsed);
  if (!reparsedValidation.valid) {
    throw new ProjectDocumentCodecError(
      PROJECT_DOCUMENT_CODEC_ERROR.CANONICAL_ROUNDTRIP_FAILED,
      "Canonical ProjectDocument failed validation after JSON round-trip",
      { errors: reparsedValidation.errors },
    );
  }

  const reparsedText = `${JSON.stringify(canonicalizeProjectDocument(reparsed), null, 2)}\n`;
  if (reparsedText !== text) {
    throw new ProjectDocumentCodecError(
      PROJECT_DOCUMENT_CODEC_ERROR.CANONICAL_ROUNDTRIP_FAILED,
      "Canonical ProjectDocument JSON is not stable after round-trip",
      { reparsedText },
    );
  }

  return text;
}

export function stageProjectDocumentWrite(previousText, nextDocument, validateCurrentDocument) {
  try {
    return {
      ok: true,
      status: "staged",
      text: serializeProjectDocument(nextDocument, validateCurrentDocument),
      preservedText: previousText,
      error: null,
    };
  } catch (error) {
    return {
      ok: false,
      status: "preserved_previous",
      text: previousText,
      preservedText: previousText,
      error: normalizeCodecError(error),
    };
  }
}

export function canonicalizeProjectDocument(value, path = []) {
  if (Array.isArray(value)) {
    return value.map((item) => canonicalizeProjectDocument(item, [...path, "*"]));
  }

  if (!isPlainObject(value)) return value;

  const keys = orderedKeysForPath(value, path);
  return Object.fromEntries(keys.map((key) => [key, canonicalizeProjectDocument(value[key], [...path, key])]));
}

function assertWritableProjectDocument(document, validateCurrentDocument) {
  const version = classifyProjectDocumentVersion(document);
  if (version.status === "future_major_read_only") {
    throw new ProjectDocumentCodecError(
      PROJECT_DOCUMENT_CODEC_ERROR.READ_ONLY_FUTURE_MAJOR,
      "Refusing to serialize a future-major ProjectDocument as writable state",
      { version },
    );
  }

  if (version.status === "unsupported_legacy_major") {
    throw new ProjectDocumentCodecError(
      PROJECT_DOCUMENT_CODEC_ERROR.UNSUPPORTED_LEGACY_MAJOR,
      "Refusing to serialize an unsupported legacy ProjectDocument",
      { version },
    );
  }

  if (version.status === "invalid_version") {
    throw new ProjectDocumentCodecError(
      PROJECT_DOCUMENT_CODEC_ERROR.INVALID_VERSION,
      "Refusing to serialize a ProjectDocument with an invalid schema_version",
      { version },
    );
  }

  const validation = validateCurrentDocument(document);
  if (!validation.valid) {
    throw new ProjectDocumentCodecError(
      PROJECT_DOCUMENT_CODEC_ERROR.VALIDATION_FAILED,
      "Refusing to serialize an invalid ProjectDocument",
      { errors: validation.errors },
    );
  }
}

function normalizeCodecError(error) {
  if (error instanceof ProjectDocumentCodecError) {
    return {
      code: error.code,
      message: error.message,
      details: error.details,
    };
  }

  return {
    code: "PROJECT_DOCUMENT_UNKNOWN_ERROR",
    message: error instanceof Error ? error.message : String(error),
    details: {},
  };
}

function invalidVersion(message) {
  return {
    raw: null,
    major: null,
    minor: null,
    patch: null,
    status: "invalid_version",
    writable: false,
    readOnly: false,
    message,
  };
}

function orderedKeysForPath(value, path) {
  const keys = Object.keys(value);
  const configuredOrder = orderForPath(path);
  if (!configuredOrder) return keys.sort((left, right) => left.localeCompare(right));

  const configured = configuredOrder.filter((key) => Object.hasOwn(value, key));
  const configuredSet = new Set(configuredOrder);
  const extra = keys.filter((key) => !configuredSet.has(key)).sort((left, right) => left.localeCompare(right));
  return [...configured, ...extra];
}

function orderForPath(path) {
  for (const pattern of ORDERED_OBJECT_PATTERNS) {
    if (matchesPath(path, pattern.path)) return pattern.order;
  }
  return null;
}

function matchesPath(path, pattern) {
  return path.length === pattern.length && pattern.every((segment, index) => segment === "*" || path[index] === segment);
}

function isPlainObject(value) {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
