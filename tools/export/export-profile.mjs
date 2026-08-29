import crypto from "node:crypto";

export const EXPORT_PROFILE_SCHEMA_VERSION = "1.0.0";
export const EXPORT_PROFILE_FINGERPRINT_ALGORITHM = "export-profile-sha256-v1";
export const EXPORT_PROFILE_CONTENT_KINDS = Object.freeze(["sfx", "bgm", "dialogue"]);

const DEFAULT_RERENDER_FIELDS = Object.freeze([
  "schema_version",
  "content_kind",
  "target",
  "audio",
  "loudness",
  "unity_import.loop",
  "render_invalidation",
]);

const BUILT_IN_PROFILES = Object.freeze({
  sfx: Object.freeze({
    schema_version: EXPORT_PROFILE_SCHEMA_VERSION,
    profile_id: "sfx.default.v1",
    display_name: "SFX Default",
    content_kind: "sfx",
    target: Object.freeze({
      engine: "unity",
      platform: "windows",
      relative_root: "exports/unity/sfx",
    }),
    audio: Object.freeze({
      codec: "pcm_s24le",
      sample_rate_hz: 48_000,
      bit_depth: 24,
      channels: "source",
      dither: "none",
    }),
    loudness: Object.freeze({
      mode: "peak_guard",
      integrated_lufs: null,
      true_peak_db: -1,
      loudness_range: null,
    }),
    unity_import: Object.freeze({
      load_type: "decompress_on_load",
      compression_format: "pcm",
      quality: 1,
      preload_audio_data: true,
      force_to_mono: false,
      loop: false,
      mixer_group: "SFX",
    }),
    render_invalidation: Object.freeze({
      fingerprint_algorithm: EXPORT_PROFILE_FINGERPRINT_ALGORITHM,
      rerender_fields: DEFAULT_RERENDER_FIELDS,
    }),
  }),
  bgm: Object.freeze({
    schema_version: EXPORT_PROFILE_SCHEMA_VERSION,
    profile_id: "bgm.default.v1",
    display_name: "BGM Default",
    content_kind: "bgm",
    target: Object.freeze({
      engine: "unity",
      platform: "windows",
      relative_root: "exports/unity/bgm",
    }),
    audio: Object.freeze({
      codec: "pcm_s24le",
      sample_rate_hz: 48_000,
      bit_depth: 24,
      channels: "stereo",
      dither: "none",
    }),
    loudness: Object.freeze({
      mode: "integrated_lufs",
      integrated_lufs: -18,
      true_peak_db: -1,
      loudness_range: 10,
    }),
    unity_import: Object.freeze({
      load_type: "streaming",
      compression_format: "vorbis",
      quality: 0.75,
      preload_audio_data: false,
      force_to_mono: false,
      loop: true,
      mixer_group: "Music",
    }),
    render_invalidation: Object.freeze({
      fingerprint_algorithm: EXPORT_PROFILE_FINGERPRINT_ALGORITHM,
      rerender_fields: DEFAULT_RERENDER_FIELDS,
    }),
  }),
  dialogue: Object.freeze({
    schema_version: EXPORT_PROFILE_SCHEMA_VERSION,
    profile_id: "dialogue.default.v1",
    display_name: "Dialogue Default",
    content_kind: "dialogue",
    target: Object.freeze({
      engine: "unity",
      platform: "windows",
      relative_root: "exports/unity/dialogue",
    }),
    audio: Object.freeze({
      codec: "pcm_s24le",
      sample_rate_hz: 48_000,
      bit_depth: 24,
      channels: "mono",
      dither: "none",
    }),
    loudness: Object.freeze({
      mode: "dialogue_integrated_lufs",
      integrated_lufs: -20,
      true_peak_db: -2,
      loudness_range: 7,
    }),
    unity_import: Object.freeze({
      load_type: "compressed_in_memory",
      compression_format: "vorbis",
      quality: 0.65,
      preload_audio_data: true,
      force_to_mono: true,
      loop: false,
      mixer_group: "Dialogue",
    }),
    render_invalidation: Object.freeze({
      fingerprint_algorithm: EXPORT_PROFILE_FINGERPRINT_ALGORITHM,
      rerender_fields: DEFAULT_RERENDER_FIELDS,
    }),
  }),
});

export function createDefaultExportProfile(contentKind, overrides = {}) {
  const base = BUILT_IN_PROFILES[contentKind];
  if (!base) {
    throw new Error(`Unsupported export profile content kind: ${contentKind}`);
  }
  return deepMerge(cloneJson(base), overrides);
}

export function getBuiltInExportProfiles() {
  return Object.fromEntries(
    EXPORT_PROFILE_CONTENT_KINDS.map((contentKind) => [
      contentKind,
      createDefaultExportProfile(contentKind),
    ]),
  );
}

export function fingerprintExportProfile(profile) {
  return crypto.createHash("sha256").update(stableStringify(profile)).digest("hex");
}

export function compareExportProfiles(previous, next) {
  const previousFingerprint = fingerprintExportProfile(previous);
  const nextFingerprint = fingerprintExportProfile(next);
  const rerenderFields = new Set([
    ...toFieldList(previous.render_invalidation?.rerender_fields),
    ...toFieldList(next.render_invalidation?.rerender_fields),
  ]);
  const rerenderReasons = [];
  for (const field of rerenderFields) {
    if (!deepEqual(getByPath(previous, field), getByPath(next, field))) {
      rerenderReasons.push(field);
    }
  }

  const unityImportChanged = !deepEqual(previous.unity_import, next.unity_import);
  const targetChanged = !deepEqual(previous.target, next.target);
  return {
    profileChanged: previousFingerprint !== nextFingerprint,
    previousFingerprint,
    nextFingerprint,
    requiresRerender: rerenderReasons.length > 0,
    requiresReexport: rerenderReasons.length > 0 || unityImportChanged || targetChanged,
    rerenderReasons,
  };
}

function toFieldList(value) {
  return Array.isArray(value) ? value : [];
}

function getByPath(value, path) {
  return path.split(".").reduce((current, segment) => current?.[segment], value);
}

function deepEqual(left, right) {
  return stableStringify(left) === stableStringify(right);
}

function cloneJson(value) {
  return JSON.parse(JSON.stringify(value));
}

function deepMerge(base, override) {
  if (!override || typeof override !== "object" || Array.isArray(override)) {
    return base;
  }
  for (const [key, value] of Object.entries(override)) {
    if (
      value &&
      typeof value === "object" &&
      !Array.isArray(value) &&
      base[key] &&
      typeof base[key] === "object" &&
      !Array.isArray(base[key])
    ) {
      base[key] = deepMerge(base[key], value);
    } else {
      base[key] = value;
    }
  }
  return base;
}

function stableStringify(value) {
  if (value === null || typeof value !== "object") {
    return JSON.stringify(value);
  }
  if (Array.isArray(value)) {
    return `[${value.map((item) => stableStringify(item)).join(",")}]`;
  }
  return `{${Object.keys(value)
    .sort()
    .map((key) => `${JSON.stringify(key)}:${stableStringify(value[key])}`)
    .join(",")}}`;
}
