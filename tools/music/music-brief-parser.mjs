import { readFile } from "node:fs/promises";
import { pathToFileURL } from "node:url";

import Ajv2020 from "ajv/dist/2020.js";

import { sha256Canonical } from "../jobs/generation-job-ledger.mjs";
import { validateAndNormalizeAudioBrief } from "./audio-brief.mjs";

export const MUSIC_BRIEF_INTENT_SCHEMA_VERSION = "1.0.0";
export const MUSIC_TAXONOMY_VERSION = "music-taxonomy.phase2.v1";

export const MUSIC_TAXONOMY = Object.freeze({
  moodTags: Object.freeze([
    "ambient",
    "bright",
    "calm",
    "clear rhythm",
    "dark",
    "electronic",
    "epic",
    "focused",
    "mechanical",
    "mysterious",
    "playful",
    "tense"
  ]),
  highEnergy: Object.freeze(["epic", "tense", "clear rhythm"]),
  lowEnergy: Object.freeze(["ambient", "calm"]),
  brightTone: Object.freeze(["bright", "playful", "clear rhythm"]),
  darkTone: Object.freeze(["dark", "mysterious", "tense"])
});

const DEFAULT_INTENT_SCHEMA_URL = new URL("../../schemas/music/music-brief-intent.v1.schema.json", import.meta.url);
const DEFAULT_AUDIO_BRIEF_SCHEMA_URL = new URL("../../schemas/music/audio-brief.v1.schema.json", import.meta.url);

export async function loadMusicBriefIntentSchema(schemaUrl = DEFAULT_INTENT_SCHEMA_URL) {
  return JSON.parse(await readFile(schemaUrl, "utf8"));
}

export async function loadAudioBriefSchema(schemaUrl = DEFAULT_AUDIO_BRIEF_SCHEMA_URL) {
  return JSON.parse(await readFile(schemaUrl, "utf8"));
}

export function validateMusicBriefIntent(schema, intent) {
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const valid = validate(intent);
  return {
    valid,
    errors: valid ? [] : (validate.errors ?? []).map((error) => `${error.instancePath || "/"} ${error.message}`)
  };
}

export function parseMusicBrief(audioBriefSchema, input, { declaredProviderCapabilities = [] } = {}) {
  const normalized = validateAndNormalizeAudioBrief(audioBriefSchema, input);
  const errors = [...normalized.errors];
  const warnings = [];
  if (normalized.brief?.kind !== "bgm") errors.push("/kind Music parser only accepts kind=bgm");
  if (!normalized.brief?.content?.bgm) errors.push("/content/bgm is required");
  if (!normalized.brief || normalized.brief.kind !== "bgm" || !normalized.brief.content?.bgm) {
    return { valid: false, errors, warnings, intent: null, brief: normalized.brief };
  }

  const brief = normalized.brief;
  const mood = parseMood(brief, warnings);
  const tempo = parseTempo(brief);
  const meter = parseMeter(brief);
  const key = parseKey(brief);
  const duration = parseDuration(brief);
  const structure = parseStructure(brief, duration);
  const delivery = parseDelivery(brief);
  const capabilityRequirements = parseCapabilityRequirements(brief, declaredProviderCapabilities, warnings);
  addBoundaryErrors({ brief, tempo, duration, structure, delivery, errors });

  const intent = {
    schema_version: MUSIC_BRIEF_INTENT_SCHEMA_VERSION,
    brief_id: brief.brief_id,
    locale: brief.locale,
    unity_event_key: brief.delivery.unity_event_key,
    taxonomy_version: MUSIC_TAXONOMY_VERSION,
    source_hashes: {
      normalized_brief_sha256: sha256Canonical(brief)
    },
    mood,
    tempo,
    meter,
    key,
    structure,
    duration,
    delivery,
    generation_hints: generationHints({ mood, tempo, meter, structure, brief }),
    capability_requirements: capabilityRequirements,
    extensions: {
      unknown_mood_tags: mood.unknown_tags,
      original_labels: {
        mood_tags: brief.content.bgm.mood_tags,
        key: brief.content.bgm.key,
        structure: brief.content.bgm.structure
      },
      requested_capabilities: capabilityRequirements.required_declared_capabilities
    },
    validation: {
      valid: errors.length === 0,
      errors,
      warnings
    }
  };

  return { valid: intent.validation.valid, errors, warnings, intent, brief };
}

function parseMood(brief, warnings) {
  const tags = brief.content.bgm.mood_tags.map(normalizeLabel);
  const known = unique(tags.filter((tag) => MUSIC_TAXONOMY.moodTags.includes(tag)));
  const unknown = unique(tags.filter((tag) => !MUSIC_TAXONOMY.moodTags.includes(tag)));
  for (const tag of unknown) warnings.push(`/content/bgm/mood_tags unknown taxonomy preserved: ${tag}`);
  if (unknown.length > 0) warnings.push("/content/bgm/mood_tags no automatic nearest mood mapping applied");
  return {
    known_tags: known,
    unknown_tags: unknown,
    energy: inferEnergy(known),
    tone: inferTone(known)
  };
}

function parseTempo(brief) {
  const bpm = brief.content.bgm.bpm;
  return {
    target_bpm: bpm.target,
    min_bpm: bpm.min,
    max_bpm: bpm.max,
    frames_per_beat: Math.round((48000 * 60) / bpm.target)
  };
}

function parseMeter(brief) {
  const [beats, unit] = brief.content.bgm.time_signature.split("/").map((part) => Number(part));
  return {
    time_signature: brief.content.bgm.time_signature,
    beats_per_bar: beats,
    beat_unit: unit
  };
}

function parseKey(brief) {
  const value = String(brief.content.bgm.key ?? "").trim();
  return {
    label: value || "unspecified",
    specified: value.length > 0
  };
}

function parseDuration(brief) {
  return {
    target_ms: brief.duration.target_ms,
    hard_min_ms: brief.duration.hard_min_ms,
    hard_max_ms: brief.duration.hard_max_ms,
    target_frames: msToFrames(brief.duration.target_ms),
    hard_min_frames: msToFrames(brief.duration.hard_min_ms),
    hard_max_frames: msToFrames(brief.duration.hard_max_ms),
    class: durationClass(brief.duration.target_ms)
  };
}

function parseStructure(brief, duration) {
  const kind = structureKind(brief);
  return {
    kind,
    requested_loop: brief.loop,
    segments: segmentPlan(kind, duration.target_frames)
  };
}

function parseDelivery(brief) {
  return {
    spatial_intent: brief.spatial_intent,
    delivery_channels: brief.delivery.channels,
    render_channels: 2
  };
}

function parseCapabilityRequirements(brief, declaredProviderCapabilities, warnings) {
  const requested = requestedCapabilities(brief);
  const declared = new Set(declaredProviderCapabilities.map(normalizeCapability));
  const missing = requested.filter((capability) => !declared.has(capability));
  if (missing.length > 0) {
    warnings.push(`/capability_requirements provider must declare support before use: ${missing.join(", ")}`);
  }
  return {
    provider_must_declare_support: true,
    guaranteed_by_parser: false,
    required_declared_capabilities: requested,
    missing_declared_capabilities: missing
  };
}

function generationHints({ mood, tempo, meter, structure, brief }) {
  const arrangementNotes = [];
  if (brief.user_intent.negative_prompt.some((item) => /muddy|crowded|dense/iu.test(item))) {
    arrangementNotes.push("keep arrangement sparse and instrument groups separated");
  }
  if (structure.kind === "intro_loop_outro") arrangementNotes.push("generate clear intro, loop core and outro edit points");
  return {
    recommended_provider_tags: unique([
      ...mood.known_tags,
      structure.kind,
      `${tempo.target_bpm}bpm`,
      meter.time_signature,
      brief.spatial_intent
    ]),
    candidate_count: {
      min: 1,
      max: 4,
      recommended: structure.kind === "intro_loop_outro" ? 2 : 1
    },
    arrangement_notes: arrangementNotes
  };
}

function addBoundaryErrors({ brief, tempo, duration, structure, delivery, errors }) {
  if (tempo.min_bpm > tempo.max_bpm) errors.push("/content/bgm/bpm min must be <= max");
  if (tempo.target_bpm < tempo.min_bpm || tempo.target_bpm > tempo.max_bpm) {
    errors.push("/content/bgm/bpm target must be within min/max");
  }
  if (duration.hard_min_ms > duration.hard_max_ms) errors.push("/duration hard_min_ms must be <= hard_max_ms");
  if (duration.target_ms < duration.hard_min_ms || duration.target_ms > duration.hard_max_ms) {
    errors.push("/duration target_ms must be within hard_min_ms/hard_max_ms");
  }
  if (brief.spatial_intent !== "stereo_music") errors.push("/spatial_intent BGM requires stereo_music");
  if (!["stereo", "source"].includes(delivery.delivery_channels)) errors.push("/delivery/channels BGM requires stereo or source delivery");
  if (brief.content.bgm.structure === "one_shot" && brief.loop !== "none") {
    errors.push("/content/bgm/structure one_shot requires loop=none");
  }
  if (brief.content.bgm.structure === "loop" && brief.loop !== "seamless") {
    errors.push("/content/bgm/structure loop requires loop=seamless");
  }
  if (brief.content.bgm.structure === "intro_loop_outro" && brief.loop !== "intro_loop_outro") {
    errors.push("/content/bgm/structure intro_loop_outro requires loop=intro_loop_outro");
  }
  if (structure.kind === "intro_loop_outro" && duration.target_ms < 15000) {
    errors.push("/duration intro_loop_outro BGM requires at least 15000 ms for editable segments");
  }
}

function structureKind(brief) {
  if (brief.content.bgm.structure === "intro_loop_outro" || brief.loop === "intro_loop_outro") return "intro_loop_outro";
  if (brief.content.bgm.structure === "loop" || brief.loop === "seamless") return "seamless_loop";
  return "full";
}

function segmentPlan(kind, durationFrames) {
  if (kind === "intro_loop_outro" && durationFrames >= 48000 * 15) {
    const introFrames = Math.min(48000 * 8, Math.max(48000 * 4, Math.round(durationFrames * 0.18)));
    const outroFrames = introFrames;
    const loopStart = introFrames;
    const loopEnd = durationFrames - outroFrames;
    return [
      segment("intro", "intro", 0, introFrames, 0, 0),
      segment("loop", "loop", loopStart, loopEnd, 96000, 96000),
      segment("outro", "outro", loopEnd, durationFrames, 0, 0)
    ];
  }
  if (kind === "seamless_loop") return [segment("loop", "loop", 0, durationFrames, 0, 0)];
  return [segment("full", "full", 0, durationFrames, 0, 0)];
}

function segment(segment_id, role, startFrame, endFrame, handleInFrames, handleOutFrames) {
  const playableStart = Math.min(endFrame - 1, startFrame + handleInFrames);
  const playableEnd = Math.max(playableStart + 1, endFrame - handleOutFrames);
  return {
    segment_id,
    role,
    range: { start_frame: startFrame, end_frame: endFrame },
    playable_range: { start_frame: playableStart, end_frame: playableEnd },
    handle_in_frames: handleInFrames,
    handle_out_frames: handleOutFrames
  };
}

function requestedCapabilities(brief) {
  const explicit = Array.isArray(brief.extensions?.requested_capabilities)
    ? brief.extensions.requested_capabilities.map(normalizeCapability)
    : [];
  const prompt = `${brief.user_intent.prompt_text} ${brief.user_intent.purpose}`.toLocaleLowerCase("en-US");
  const inferred = [];
  if (/\bstems?\b/u.test(prompt)) inferred.push("stems");
  if (/\badaptive\b|\blayers?\b/u.test(prompt)) inferred.push("adaptive_layers");
  if (brief.content.bgm.structure === "intro_loop_outro") inferred.push("intro_loop_outro");
  if (brief.loop === "seamless" || brief.loop === "intro_loop_outro") inferred.push("loopable_music");
  return unique([...explicit, ...inferred]);
}

function normalizeCapability(value) {
  return normalizeLabel(value).replace(/\s+/gu, "_");
}

function normalizeLabel(value) {
  return String(value ?? "")
    .trim()
    .toLocaleLowerCase("en-US")
    .replace(/[_-]+/gu, " ")
    .replace(/\s+/gu, " ");
}

function unique(values) {
  return [...new Set(values.filter(Boolean))];
}

function inferEnergy(tags) {
  if (tags.some((tag) => MUSIC_TAXONOMY.highEnergy.includes(tag))) return "high";
  if (tags.some((tag) => MUSIC_TAXONOMY.lowEnergy.includes(tag))) return "low";
  return tags.length > 0 ? "medium" : "unknown";
}

function inferTone(tags) {
  if (tags.some((tag) => MUSIC_TAXONOMY.brightTone.includes(tag))) return "bright";
  if (tags.some((tag) => MUSIC_TAXONOMY.darkTone.includes(tag))) return "dark";
  return tags.length > 0 ? "neutral" : "unknown";
}

function msToFrames(ms) {
  return Math.max(0, Math.round(ms * 48));
}

function durationClass(targetMs) {
  if (targetMs <= 30000) return "short_music";
  if (targetMs <= 120000) return "medium_music";
  return "long_music";
}

async function main() {
  const [briefPath] = process.argv.slice(2);
  if (!briefPath) throw new Error("Usage: music-brief-parser <audio-brief.json>");
  const schema = await loadAudioBriefSchema();
  const brief = JSON.parse(await readFile(briefPath, "utf8"));
  const result = parseMusicBrief(schema, brief);
  console.log(JSON.stringify(result, null, 2));
  if (!result.valid) process.exitCode = 1;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();
