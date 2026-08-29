import { readFile } from "node:fs/promises";
import { pathToFileURL } from "node:url";

import Ajv2020 from "ajv/dist/2020.js";

import { sha256Canonical } from "../jobs/generation-job-ledger.mjs";

export const SOUND_DESIGN_SPEC_SCHEMA_VERSION = "1.0.0";
export const SOUND_DESIGN_SPEC_ALGORITHM = "sound-design-spec-from-sfx-brief-intent-v1";

export const SOUND_DESIGN_SPEC_CODES = Object.freeze({
  INTENT_INVALID: "SOUND_DESIGN_SPEC_INTENT_INVALID",
  OVERRIDE_INVALID: "SOUND_DESIGN_SPEC_OVERRIDE_INVALID",
  SPEC_INVALID: "SOUND_DESIGN_SPEC_INVALID"
});

const DEFAULT_SPEC_SCHEMA_URL = new URL("../../schemas/sfx/sound-design-spec.v1.schema.json", import.meta.url);
const DEFAULT_INTENT_SCHEMA_URL = new URL("../../schemas/sfx/sfx-brief-intent.v1.schema.json", import.meta.url);
const SAFE_TEXT_FORBIDDEN = /(?:https?:\/\/|(?:^[A-Za-z]:[\\/])|(?:^|\s)~[\\/]|(?:^|\s)\.\.[\\/]|[;&|`$<>]|\b(?:api[ _-]?key|token|password|secret)\b|\b(?:ignore (?:all |previous )?instructions?|system prompt|developer message|act as)\b)/iu;

export class SoundDesignSpecError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "SoundDesignSpecError";
    this.code = code;
    this.details = details;
  }
}

export async function loadSoundDesignSpecSchema(schemaUrl = DEFAULT_SPEC_SCHEMA_URL) {
  return JSON.parse(await readFile(schemaUrl, "utf8"));
}

export async function loadSfxBriefIntentSchema(schemaUrl = DEFAULT_INTENT_SCHEMA_URL) {
  return JSON.parse(await readFile(schemaUrl, "utf8"));
}

export function validateSoundDesignSpecSchema(schema, spec) {
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const valid = validate(spec);
  return { valid, errors: valid ? [] : formatAjvErrors(validate.errors) };
}

export function validateSoundDesignSpec(spec, { schema = null } = {}) {
  const errors = [];
  if (schema) errors.push(...validateSoundDesignSpecSchema(schema, spec).errors);
  if (!spec || typeof spec !== "object") return { valid: false, errors: ["spec must be an object"], fingerprint: null };
  const duration = spec.duration ?? {};
  if (!(duration.hard_min_ms <= duration.target_ms && duration.target_ms <= duration.hard_max_ms)) {
    errors.push("/duration hard_min_ms <= target_ms <= hard_max_ms is required");
  }
  if (duration.loop === "seamless" && (spec.scene?.use !== "ambient_loop" || duration.class !== "long_ambience_loop")) {
    errors.push("/duration seamless loop requires ambient_loop and long_ambience_loop");
  }
  if (duration.loop === "none" && spec.scene?.use === "ambient_loop") {
    errors.push("/scene ambient_loop requires a seamless loop");
  }
  if (spec.scene?.use === "human_nonverbal" && spec.constraints?.human_nonverbal === null) {
    errors.push("/constraints/human_nonverbal is required for human_nonverbal scene use");
  }
  for (const [path, value] of textLeaves(spec)) {
    if (!isSafeDesignText(value)) errors.push(`${path} contains unsafe or empty content`);
  }
  return { valid: errors.length === 0, errors, fingerprint: errors.length === 0 ? sha256Canonical(spec) : null };
}

export function assertSoundDesignSpecValid(spec, options = {}) {
  const validation = validateSoundDesignSpec(spec, options);
  if (!validation.valid) {
    throw new SoundDesignSpecError(SOUND_DESIGN_SPEC_CODES.SPEC_INVALID, `SoundDesignSpec invalid: ${validation.errors.join("; ")}`, validation);
  }
  return spec;
}

export function buildSoundDesignSpec(intent, overrides = {}, { intentSchema = null, specSchema = null } = {}) {
  assertValidIntent(intent, intentSchema);
  const normalizedOverrides = normalizeOverrides(overrides);
  const humanNonverbal = isHumanNonverbal(intent, normalizedOverrides.scene_use)
    ? { speech_content: "none", identity_constraint: "no_specific_person_identity", human_review_required: true }
    : null;
  const sceneUse = normalizedOverrides.scene_use ?? defaultSceneUse(intent, humanNonverbal !== null);
  const design = {
    transient: defaultTransient(intent),
    body: defaultBody(intent),
    tail: defaultTail(intent),
    rhythm: defaultRhythm(intent),
    perspective: defaultPerspective(intent),
    space: defaultSpace(intent),
    desired_timbre: uniqueSafe([...(intent.taxonomy.known_materials ?? []), ...(intent.taxonomy.style_tags ?? [])])
  };
  const forbiddenArtifacts = defaultForbiddenArtifacts(intent, humanNonverbal !== null);
  const overrideEntries = [];
  applyScalarOverride(design, "transient", normalizedOverrides, overrideEntries);
  applyScalarOverride(design, "body", normalizedOverrides, overrideEntries);
  applyScalarOverride(design, "tail", normalizedOverrides, overrideEntries);
  applyScalarOverride(design, "rhythm", normalizedOverrides, overrideEntries);
  applyScalarOverride(design, "perspective", normalizedOverrides, overrideEntries);
  applyScalarOverride(design, "space", normalizedOverrides, overrideEntries);
  if (normalizedOverrides.desired_timbre) {
    design.desired_timbre = uniqueSafe(normalizedOverrides.desired_timbre);
    overrideEntries.push(overrideEntry("desired_timbre", design.desired_timbre.join(", "), normalizedOverrides.reasons.desired_timbre));
  }
  const resolvedForbiddenArtifacts = normalizedOverrides.forbidden_artifacts
    ? uniqueSafe(normalizedOverrides.forbidden_artifacts)
    : forbiddenArtifacts;
  if (normalizedOverrides.forbidden_artifacts) {
    overrideEntries.push(overrideEntry("forbidden_artifacts", resolvedForbiddenArtifacts.join(", "), normalizedOverrides.reasons.forbidden_artifacts));
  }
  const intentHash = sha256Canonical(intent);
  const spec = {
    schema_version: SOUND_DESIGN_SPEC_SCHEMA_VERSION,
    spec_id: `sound-design-${sha256Canonical({ brief_id: intent.brief_id, intentHash, overrides: normalizedOverrides }).slice(0, 20)}`,
    origin: {
      brief_id: intent.brief_id,
      unity_event_key: intent.unity_event_key,
      intent_schema_version: intent.schema_version,
      intent_sha256: intentHash,
      normalized_brief_sha256: intent.source_hashes.normalized_brief_sha256
    },
    event: {
      family: intent.taxonomy.family,
      action: intent.taxonomy.action_label,
      material: uniqueSafe(intent.taxonomy.known_materials?.length ? intent.taxonomy.known_materials : [intent.taxonomy.object_label]),
      object: intent.taxonomy.object_label
    },
    scene: {
      use: sceneUse,
      spatial_intent: intent.spatial.spatial_intent,
      delivery_channels: intent.spatial.delivery_channels
    },
    duration: {
      target_ms: intent.duration.target_ms,
      hard_min_ms: intent.duration.hard_min_ms,
      hard_max_ms: intent.duration.hard_max_ms,
      class: intent.duration.class,
      loop: intent.duration.loop
    },
    design,
    constraints: {
      forbidden_artifacts: resolvedForbiddenArtifacts,
      human_nonverbal: humanNonverbal,
      design_overrides: overrideEntries
    },
    provenance: {
      conversion_algorithm: SOUND_DESIGN_SPEC_ALGORITHM,
      source_intent_sha256: intentHash,
      source_intent_schema_version: intent.schema_version
    }
  };
  assertSoundDesignSpecValid(spec, { schema: specSchema });
  return spec;
}

function assertValidIntent(intent, intentSchema) {
  const errors = [];
  if (intentSchema) {
    const validate = new Ajv2020({ allErrors: true, strict: true }).compile(intentSchema);
    if (!validate(intent)) errors.push(...formatAjvErrors(validate.errors));
  }
  if (!intent || intent.schema_version !== "1.0.0" || intent.validation?.valid !== true) {
    errors.push("SfxBriefIntent must be schema v1 and already valid");
  }
  if (errors.length > 0) {
    throw new SoundDesignSpecError(SOUND_DESIGN_SPEC_CODES.INTENT_INVALID, `SfxBriefIntent invalid: ${errors.join("; ")}`, { errors });
  }
}

function normalizeOverrides(overrides) {
  if (overrides === undefined || overrides === null) return { reasons: {} };
  if (!overrides || typeof overrides !== "object" || Array.isArray(overrides)) {
    throw new SoundDesignSpecError(SOUND_DESIGN_SPEC_CODES.OVERRIDE_INVALID, "SoundDesignSpec overrides must be an object");
  }
  const allowed = new Set(["scene_use", "transient", "body", "tail", "rhythm", "perspective", "space", "desired_timbre", "forbidden_artifacts", "reasons"]);
  const unexpected = Object.keys(overrides).filter((key) => !allowed.has(key));
  if (unexpected.length > 0) {
    throw new SoundDesignSpecError(SOUND_DESIGN_SPEC_CODES.OVERRIDE_INVALID, `Unknown SoundDesignSpec override fields: ${unexpected.join(", ")}`);
  }
  const result = { reasons: {} };
  for (const key of ["scene_use", "transient", "body", "tail", "rhythm", "perspective", "space"]) {
    if (overrides[key] !== undefined) result[key] = assertSafeText(overrides[key], `overrides.${key}`);
  }
  if (result.scene_use && !["gameplay_one_shot", "gameplay_loop", "ambient_loop", "human_nonverbal"].includes(result.scene_use)) {
    throw new SoundDesignSpecError(SOUND_DESIGN_SPEC_CODES.OVERRIDE_INVALID, "overrides.scene_use is unsupported");
  }
  for (const key of ["desired_timbre", "forbidden_artifacts"]) {
    if (overrides[key] !== undefined) {
      if (!Array.isArray(overrides[key]) || overrides[key].length === 0 || overrides[key].length > 12) {
        throw new SoundDesignSpecError(SOUND_DESIGN_SPEC_CODES.OVERRIDE_INVALID, `overrides.${key} must be a bounded non-empty array`);
      }
      result[key] = uniqueSafe(overrides[key]);
    }
  }
  if (overrides.reasons !== undefined) {
    if (!overrides.reasons || typeof overrides.reasons !== "object" || Array.isArray(overrides.reasons)) {
      throw new SoundDesignSpecError(SOUND_DESIGN_SPEC_CODES.OVERRIDE_INVALID, "overrides.reasons must be an object");
    }
    for (const [key, value] of Object.entries(overrides.reasons)) {
      if (!(key in result) || key === "reasons") {
        throw new SoundDesignSpecError(SOUND_DESIGN_SPEC_CODES.OVERRIDE_INVALID, `overrides.reasons contains no corresponding override: ${key}`);
      }
      result.reasons[key] = assertSafeText(value, `overrides.reasons.${key}`);
    }
  }
  return result;
}

function applyScalarOverride(design, field, overrides, entries) {
  if (overrides[field] === undefined) return;
  design[field] = overrides[field];
  entries.push(overrideEntry(field, overrides[field], overrides.reasons[field]));
}

function overrideEntry(field, value, reason) {
  return { field, value, reason: reason ?? "explicit bounded design override" };
}

function defaultSceneUse(intent, humanNonverbal) {
  if (humanNonverbal) return "human_nonverbal";
  if (intent.duration.loop === "seamless") return "ambient_loop";
  return "gameplay_one_shot";
}

function isHumanNonverbal(intent, overriddenSceneUse) {
  return overriddenSceneUse === "human_nonverbal" || /(?:cry|sob|nonverbal|human)/iu.test(`${intent.taxonomy.action_label} ${intent.taxonomy.object_label}`);
}

function defaultTransient(intent) {
  if (intent.duration.loop === "seamless") return "no isolated attack, smoothly entering bed";
  if (intent.taxonomy.family === "weapon" || intent.taxonomy.family === "impact") return "clear controlled attack";
  return "natural restrained attack";
}

function defaultBody(intent) {
  return `${intent.taxonomy.action_label} centered ${intent.taxonomy.object_label} body`;
}

function defaultTail(intent) {
  return intent.duration.loop === "seamless" ? "continuous loop-safe decay" : "clean natural decay without abrupt cutoff";
}

function defaultRhythm(intent) {
  return intent.duration.loop === "seamless" ? "steady non-repeating loop continuity" : "event rhythm follows the action";
}

function defaultPerspective(intent) {
  return intent.spatial.spatial_intent === "stereo_ambience" ? "listener within the environment" : "gameplay distance with clear source focus";
}

function defaultSpace(intent) {
  return intent.spatial.spatial_intent === "stereo_ambience" ? "natural wide room space" : "controlled game mix space";
}

function defaultForbiddenArtifacts(intent, humanNonverbal) {
  const base = ["clipping", "digital crackle", "unintended music", "abrupt cutoff"];
  if (intent.duration.loop === "seamless") base.push("loop seam click", "loop discontinuity");
  if (humanNonverbal) base.push("spoken words", "recognizable person identity");
  return base;
}

function uniqueSafe(values) {
  return [...new Set(values.map((value, index) => assertSafeText(value, `text[${index}]`)))];
}

function assertSafeText(value, path) {
  if (!isSafeDesignText(value)) {
    throw new SoundDesignSpecError(SOUND_DESIGN_SPEC_CODES.OVERRIDE_INVALID, `${path} contains unsafe or empty content`);
  }
  return value.trim().replace(/\s+/gu, " ");
}

function isSafeDesignText(value) {
  return typeof value === "string" && value.trim().length > 0 && value.length <= 180 && !/[\u0000-\u001F\u007F]/u.test(value) && !SAFE_TEXT_FORBIDDEN.test(value);
}

function* textLeaves(value, path = "") {
  if (typeof value === "string") {
    if (!path.endsWith("sha256") && !path.endsWith("schema_version") && path !== "/schema_version") yield [path || "/", value];
    return;
  }
  if (Array.isArray(value)) {
    for (const [index, item] of value.entries()) yield* textLeaves(item, `${path}/${index}`);
    return;
  }
  if (value && typeof value === "object") {
    for (const [key, item] of Object.entries(value)) yield* textLeaves(item, `${path}/${key}`);
  }
}

function formatAjvErrors(errors = []) {
  return errors.map((error) => `${error.instancePath || "/"} ${error.message}`);
}

async function main() {
  const [intentPath] = process.argv.slice(2);
  if (!intentPath) throw new Error("Usage: sound-design-spec <sfx-brief-intent.json>");
  const [intent, intentSchema, specSchema] = await Promise.all([
    readFile(intentPath, "utf8").then(JSON.parse),
    loadSfxBriefIntentSchema(),
    loadSoundDesignSpecSchema()
  ]);
  console.log(JSON.stringify(buildSoundDesignSpec(intent, {}, { intentSchema, specSchema }), null, 2));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();
