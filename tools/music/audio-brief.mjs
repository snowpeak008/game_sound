import { pathToFileURL } from "node:url";
import { readFile } from "node:fs/promises";

import Ajv2020 from "ajv/dist/2020.js";

export const AUDIO_BRIEF_SCHEMA_VERSION = "1.0.0";
export const CURRENT_AUDIO_BRIEF_MAJOR = 1;

const defaultConstraints = Object.freeze({
  offline_required: true,
  commercial_release: true,
  no_cloud_fallback: true,
  disallow_voice_cloning: true,
  disallow_living_artist_imitation: true,
  requires_human_approval: true
});

const defaultDelivery = Object.freeze({
  sample_rate_hz: 48000,
  format: "wav_pcm24",
  channels: "source"
});

const forbiddenKeys = new Set([
  "api_key",
  "command",
  "download",
  "endpoint",
  "executable",
  "ffmpeg_args",
  "network",
  "path",
  "powershell",
  "secret",
  "shell",
  "token",
  "url"
]);

const forbiddenStringPatterns = [
  { label: "URL", pattern: /https?:\/\//iu },
  { label: "shell command", pattern: /\b(?:bash|cmd\.exe|curl|powershell(?:\.exe)?|pwsh(?:\.exe)?|wget)\b/iu },
  { label: "credential reference", pattern: /\b(?:access[_ -]?token|api[_-]?key|bearer\s+[a-z0-9._-]+|oauth)\b/iu },
  { label: "path traversal", pattern: /\.\.[\\/]/u },
  { label: "absolute filesystem path", pattern: /\b[a-z]:[\\/][^\s]+/iu }
];

function isPlainObject(value) {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

function normalizeString(value) {
  return value.trim().replace(/\s+/gu, " ");
}

function stableArrayKey(value) {
  if (typeof value === "string") return `s:${value.toLocaleLowerCase("en-US")}`;
  return `j:${JSON.stringify(value)}`;
}

function normalizeValue(value) {
  if (typeof value === "string") return normalizeString(value);
  if (Array.isArray(value)) {
    const output = [];
    const seen = new Set();
    for (const item of value) {
      const normalized = normalizeValue(item);
      if (typeof normalized === "string" && normalized.length === 0) continue;
      const key = stableArrayKey(normalized);
      if (seen.has(key)) continue;
      seen.add(key);
      output.push(normalized);
    }
    return output;
  }
  if (isPlainObject(value)) {
    const output = {};
    for (const [key, child] of Object.entries(value)) output[key] = normalizeValue(child);
    return output;
  }
  return value;
}

function normalizeUnityEventKey(value) {
  if (typeof value !== "string") return value;
  return normalizeString(value)
    .toLocaleLowerCase("en-US")
    .replace(/\s+/gu, ".")
    .replace(/[^a-z0-9._-]+/gu, "-")
    .replace(/[._-]{2,}/gu, (match) => match[0])
    .replace(/^[._-]+|[._-]+$/gu, "");
}

export function normalizeAudioBrief(input) {
  const source = structuredClone(input);
  if (!isPlainObject(source)) return source;

  const brief = normalizeValue(source);
  brief.schema_version ??= AUDIO_BRIEF_SCHEMA_VERSION;
  brief.constraints = {
    ...defaultConstraints,
    ...(isPlainObject(brief.constraints) ? brief.constraints : {})
  };
  brief.delivery = {
    ...defaultDelivery,
    ...(isPlainObject(brief.delivery) ? brief.delivery : {})
  };
  if (typeof brief.delivery.unity_event_key === "string") {
    brief.delivery.unity_event_key = normalizeUnityEventKey(brief.delivery.unity_event_key);
  }
  brief.extensions = isPlainObject(brief.extensions) ? brief.extensions : {};
  return brief;
}

export function classifyAudioBriefVersion(brief) {
  const version = brief?.schema_version;
  if (typeof version !== "string") return { status: "missing_version", major: null, version };
  const match = /^([0-9]+)\.([0-9]+)\.([0-9]+)$/u.exec(version);
  if (!match) return { status: "invalid_version", major: null, version };
  const major = Number(match[1]);
  if (major === CURRENT_AUDIO_BRIEF_MAJOR) return { status: "current_major", major, version };
  if (major > CURRENT_AUDIO_BRIEF_MAJOR) return { status: "future_major_requires_adr", major, version };
  return { status: "unsupported_legacy_major", major, version };
}

function schemaErrors(validateSchema) {
  return (validateSchema.errors ?? []).map((error) => `${error.instancePath || "/"} ${error.message}`);
}

function addVersionErrors(brief, errors) {
  const version = classifyAudioBriefVersion(brief);
  if (version.status === "current_major") return;
  if (version.status === "future_major_requires_adr") {
    errors.push(`/schema_version future major ${version.version} requires ADR before AudioBrief schema change`);
    return;
  }
  if (version.status === "unsupported_legacy_major") {
    errors.push(`/schema_version unsupported legacy major ${version.version}`);
    return;
  }
  errors.push(`/schema_version ${version.status}`);
}

function addDurationErrors(brief, errors) {
  const duration = brief?.duration;
  if (!isPlainObject(duration)) return;
  const { hard_min_ms: hardMinMs, hard_max_ms: hardMaxMs, target_ms: targetMs } = duration;
  if (Number.isFinite(hardMinMs) && Number.isFinite(hardMaxMs) && hardMinMs > hardMaxMs) {
    errors.push("/duration hard_min_ms exceeds hard_max_ms");
  }
  if (Number.isFinite(targetMs) && Number.isFinite(hardMinMs) && targetMs < hardMinMs) {
    errors.push("/duration target_ms is below hard_min_ms");
  }
  if (Number.isFinite(targetMs) && Number.isFinite(hardMaxMs) && targetMs > hardMaxMs) {
    errors.push("/duration target_ms exceeds hard_max_ms");
  }
}

function presentContentSlots(brief) {
  const content = brief?.content;
  if (!isPlainObject(content)) return [];
  return ["sfx", "bgm", "dialogue"].filter((slot) => content[slot] !== null && content[slot] !== undefined);
}

function addContentErrors(brief, errors) {
  const kind = brief?.kind;
  const content = brief?.content;
  if (!isPlainObject(content)) return;
  const slots = presentContentSlots(brief);
  if (slots.length !== 1) errors.push("/content exactly one kind branch must be non-null");
  if (typeof kind === "string" && !slots.includes(kind)) errors.push(`/content/${kind} must be non-null for kind=${kind}`);
  for (const slot of slots) {
    if (slot !== kind) errors.push(`/content/${slot} must be null when kind=${kind}`);
  }
}

function addSfxErrors(brief, errors) {
  if (brief?.kind !== "sfx") return;
  if (brief.loop === "intro_loop_outro") errors.push("/loop sfx cannot use intro_loop_outro");
  if (!["mono_positional", "stereo_ui", "stereo_ambience"].includes(brief.spatial_intent)) {
    errors.push("/spatial_intent is incompatible with kind=sfx");
  }
  if (brief.spatial_intent?.startsWith("stereo_") && brief.delivery?.channels === "mono") {
    errors.push("/delivery/channels mono conflicts with stereo sfx spatial intent");
  }
}

function addBgmErrors(brief, errors) {
  if (brief?.kind !== "bgm") return;
  const bgm = brief.content?.bgm;
  if (!isPlainObject(bgm)) return;
  if (!["stereo_music", "stereo_ambience"].includes(brief.spatial_intent)) {
    errors.push("/spatial_intent is incompatible with kind=bgm");
  }
  if (brief.delivery?.channels === "mono") errors.push("/delivery/channels mono conflicts with kind=bgm");
  if (brief.loop === "none" && bgm.structure !== "one_shot") errors.push("/content/bgm/structure must be one_shot when loop=none");
  if (brief.loop === "seamless" && bgm.structure !== "loop") errors.push("/content/bgm/structure must be loop when loop=seamless");
  if (brief.loop === "intro_loop_outro" && bgm.structure !== "intro_loop_outro") {
    errors.push("/content/bgm/structure must be intro_loop_outro when loop=intro_loop_outro");
  }

  const bpm = bgm.bpm;
  if (!isPlainObject(bpm)) return;
  if (Number.isFinite(bpm.min) && Number.isFinite(bpm.max) && bpm.min > bpm.max) {
    errors.push("/content/bgm/bpm min exceeds max");
  }
  if (Number.isFinite(bpm.target) && Number.isFinite(bpm.min) && bpm.target < bpm.min) {
    errors.push("/content/bgm/bpm target is below min");
  }
  if (Number.isFinite(bpm.target) && Number.isFinite(bpm.max) && bpm.target > bpm.max) {
    errors.push("/content/bgm/bpm target exceeds max");
  }
}

function addDialogueErrors(brief, errors) {
  if (brief?.kind !== "dialogue") return;
  if (brief.loop !== "none") errors.push("/loop dialogue must use none");
  if (brief.spatial_intent !== "mono_dialogue") errors.push("/spatial_intent dialogue must use mono_dialogue");
  if (brief.delivery?.channels !== "mono") errors.push("/delivery/channels dialogue must render mono");
}

function addExecutionSurfaceErrors(value, location, errors) {
  if (typeof value === "string") {
    for (const { label, pattern } of forbiddenStringPatterns) {
      if (pattern.test(value)) errors.push(`${location || "/"} contains forbidden ${label}`);
    }
    return;
  }
  if (Array.isArray(value)) {
    value.forEach((child, index) => addExecutionSurfaceErrors(child, `${location}/${index}`, errors));
    return;
  }
  if (!isPlainObject(value)) return;
  for (const [key, child] of Object.entries(value)) {
    const childLocation = `${location}/${key}`;
    if (forbiddenKeys.has(key.toLocaleLowerCase("en-US"))) errors.push(`${childLocation} is an execution surface`);
    addExecutionSurfaceErrors(child, childLocation, errors);
  }
}

export function validateAudioBriefV1(schema, brief) {
  const validateSchema = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const errors = [];
  addVersionErrors(brief, errors);
  if (!validateSchema(brief)) errors.push(...schemaErrors(validateSchema));
  addDurationErrors(brief, errors);
  addContentErrors(brief, errors);
  addSfxErrors(brief, errors);
  addBgmErrors(brief, errors);
  addDialogueErrors(brief, errors);
  addExecutionSurfaceErrors(brief, "", errors);
  return { valid: errors.length === 0, errors };
}

export function validateAndNormalizeAudioBrief(schema, input) {
  const brief = normalizeAudioBrief(input);
  const result = validateAudioBriefV1(schema, brief);
  return { ...result, brief };
}

async function main() {
  const [schemaPath, briefPath] = process.argv.slice(2);
  if (!schemaPath || !briefPath) throw new Error("Usage: audio-brief <schema> <brief>");
  const schema = JSON.parse(await readFile(schemaPath, "utf8"));
  const input = JSON.parse(await readFile(briefPath, "utf8"));
  const result = validateAndNormalizeAudioBrief(schema, input);
  if (!result.valid) {
    for (const error of result.errors) console.error(error);
    process.exitCode = 1;
    return;
  }
  console.log(`VALID ${briefPath} kind=${result.brief.kind} locale=${result.brief.locale}`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();
