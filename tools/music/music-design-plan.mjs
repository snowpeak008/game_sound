import { readFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import Ajv2020 from "ajv/dist/2020.js";

import { sha256Canonical } from "../jobs/generation-job-ledger.mjs";

export const MUSIC_DESIGN_PLAN_SCHEMA_VERSION = "1.0.0";
export const MUSIC_DESIGN_PLAN_ALGORITHM_VERSION = "music-design-plan-contract-v1";

export const MUSIC_DESIGN_PLAN_CODES = Object.freeze({
  PLAN_INVALID: "MUSIC_DESIGN_PLAN_INVALID",
  SCHEMA_INVALID: "MUSIC_DESIGN_PLAN_SCHEMA_INVALID"
});

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DEFAULT_SCHEMA_URL = new URL("../../schemas/music/music-design-plan.v1.schema.json", import.meta.url);

export class MusicDesignPlanError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "MusicDesignPlanError";
    this.code = code;
    this.details = details;
  }
}

export async function loadMusicDesignPlanSchema(schemaUrl = DEFAULT_SCHEMA_URL) {
  return JSON.parse(await readFile(schemaUrl, "utf8"));
}

export function validateMusicDesignPlanSchema(schema, plan) {
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const valid = validate(plan);
  return {
    valid,
    errors: valid ? [] : (validate.errors ?? []).map((error) => `${error.instancePath || "/"} ${error.message}`)
  };
}

export function validateMusicDesignPlan(plan, { schema = null } = {}) {
  const errors = [];
  if (schema) {
    const schemaValidation = validateMusicDesignPlanSchema(schema, plan);
    errors.push(...schemaValidation.errors);
  }
  errors.push(...semanticErrors(plan));
  const warnings = semanticWarnings(plan);
  return {
    valid: errors.length === 0,
    errors,
    warnings,
    fingerprint: errors.length === 0 ? sha256Canonical(plan) : null
  };
}

export function assertMusicDesignPlanValid(plan, { schema = null } = {}) {
  const validation = validateMusicDesignPlan(plan, { schema });
  if (!validation.valid) {
    throw new MusicDesignPlanError(MUSIC_DESIGN_PLAN_CODES.PLAN_INVALID, `MusicDesignPlan invalid: ${validation.errors.join("; ")}`, {
      errors: validation.errors,
      warnings: validation.warnings
    });
  }
  return plan;
}

export function buildWarTensionSorrowDesignPlan({
  seedBase = 2026072084,
  roughDurationSeconds = 300
} = {}) {
  const naturalDurationSeconds = 276;
  const sections = [
    section({
      section_id: "intro_distant_threat",
      role: "intro",
      start_seconds: 0,
      end_seconds: 38,
      intensity: 0.2,
      tension: 0.34,
      emotion: "distant battlefield pressure",
      arrangement_goal: "Establish a low, patient pulse with enough rhythm to avoid ambience-only output.",
      lead_motifs: ["falling_minor_third", "snare_heartbeat"],
      required_layers: ["low string drone", "muted military snare", "distant brass swell", "sub battlefield rumble"],
      ace_caption:
        "cinematic war score intro, distant battlefield tension, low strings, muted military snare heartbeat, restrained brass swell, dark minor harmony, clear pulse, wide clean mix, no vocals"
    }),
    section({
      section_id: "first_escalation",
      role: "buildup",
      start_seconds: 38,
      end_seconds: 92,
      intensity: 0.48,
      tension: 0.62,
      emotion: "threat getting closer",
      arrangement_goal: "Add ostinato motion, larger percussion and brass answers while keeping the main motif recognizable.",
      lead_motifs: ["falling_minor_third", "rising_four_note_ostinato"],
      required_layers: ["cello ostinato", "low brass answers", "timpani pulses", "snare rolls", "dark horn counterline"],
      ace_caption:
        "grand cinematic battle buildup, cello ostinato, timpani pulses, snare rolls, low brass answers, dark horn counterline, tension rising, clear rhythm, minor key, no vocals"
    }),
    section({
      section_id: "fragile_release",
      role: "release",
      start_seconds: 92,
      end_seconds: 130,
      intensity: 0.28,
      tension: 0.36,
      emotion: "fragile calm after impact",
      arrangement_goal: "Drop density without creating silence; expose the sad motif on solo cello with soft harmonic support.",
      lead_motifs: ["falling_minor_third", "lonely_cello_answer"],
      required_layers: ["solo cello", "soft piano pulses", "quiet string pad", "distant low drum tail"],
      ace_caption:
        "tragic cinematic release, lonely solo cello melody, soft piano pulses, quiet string pad, distant low drum tail, fragile calm, sorrowful minor harmony, clean dynamics, no vocals"
    }),
    section({
      section_id: "second_escalation",
      role: "relapse",
      start_seconds: 130,
      end_seconds: 192,
      intensity: 0.7,
      tension: 0.78,
      emotion: "battle pressure returns harder",
      arrangement_goal: "Rebuild faster than the first escalation with higher string tremolo and denser drums.",
      lead_motifs: ["rising_four_note_ostinato", "brass_alarm"],
      required_layers: ["string tremolo", "taiko-like war drums", "trombones", "horns", "low synth-free drone", "metal impacts"],
      ace_caption:
        "war score second escalation, urgent string tremolo, taiko-like war drums, trombones and horns, distant metal impacts, pressure returning harder, tense cinematic orchestra, clear layered rhythm, no vocals"
    }),
    section({
      section_id: "tragic_climax",
      role: "climax",
      start_seconds: 192,
      end_seconds: 244,
      intensity: 0.88,
      tension: 0.86,
      emotion: "tense victory turning into grief",
      arrangement_goal: "Reach the largest sound but turn harmony and melody downward into sadness instead of triumph.",
      lead_motifs: ["falling_minor_third", "brass_alarm", "wounded_heroic_line"],
      required_layers: ["full low strings", "heroic wounded brass", "timpani", "snare ensemble", "suspended cymbal", "solo cello lament"],
      ace_caption:
        "epic tragic war climax, full low strings, wounded heroic brass, timpani and snare ensemble, suspended cymbal swells, solo cello lament, tense but sorrowful, cinematic orchestra, clean wide mix, no vocals"
    }),
    section({
      section_id: "aftermath_farewell",
      role: "aftermath",
      start_seconds: 244,
      end_seconds: naturalDurationSeconds,
      intensity: 0.42,
      tension: 0.55,
      emotion: "exhausted sorrow with danger still present",
      arrangement_goal: "Let the rhythm decay while the low threat remains under the farewell motif.",
      lead_motifs: ["falling_minor_third", "lonely_cello_answer"],
      required_layers: ["solo cello", "low brass shadow", "soft military snare echo", "low string pedal", "dark room tail"],
      ace_caption:
        "cinematic war aftermath, exhausted sorrow, solo cello farewell, low brass shadow, soft snare echo, low string pedal, tension still present, tragic ending, no vocals, no silence"
    })
  ];

  return {
    schema_version: MUSIC_DESIGN_PLAN_SCHEMA_VERSION,
    plan_id: `music-design-${sha256Canonical({ seedBase, roughDurationSeconds, sections: sections.map((item) => item.section_id) }).slice(0, 16)}`,
    title: "Ashen Flags",
    source: {
      user_prompt:
        "Create a grand instrumental war score around five minutes: tension grows, releases, returns stronger, and ends tense but sad.",
      rough_duration_seconds: roughDurationSeconds,
      strict_duration: false,
      instrumental: true,
      lyrics_language: null,
      design_pack_refs: [
        "knowledge/music_design_experience/music_director_contract.md",
        "knowledge/music_design_experience/genre_playbooks.md"
      ]
    },
    intent: {
      use_case: "local source-stage music quality development",
      summary:
        "A cinematic instrumental war arc with two escalations, one fragile release, and a tragic ending. The plan is model-led and section-based.",
      mood_arc: ["distant threat", "pressure rises", "fragile calm", "pressure returns", "tragic climax", "exhausted farewell"],
      negative_constraints: [
        "no long silence",
        "no clipping or broken drum transient",
        "no single-instrument drone-only output",
        "no pop dance groove",
        "no vocals"
      ]
    },
    musical_form: {
      natural_duration_seconds: naturalDurationSeconds,
      duration_reason:
        "The arc uses six phrase-sized sections. It stays near five minutes but ends at the point where the second escalation and tragic aftermath finish naturally.",
      bpm_start: 76,
      bpm_end: 96,
      key_center: "D minor",
      time_signature: "4/4",
      section_count: sections.length
    },
    sections,
    tracks: [
      track("low_strings", "harmony", "cellos and contrabasses, dark bow pressure", "low", "wide", sections, "harmonic weight and threat"),
      track("solo_cello", "melody", "lyrical solo cello with restrained vibrato", "mid", "center", [sections[2], sections[4], sections[5]], "tragic human motif"),
      track("military_snare", "drums", "dry military snare rolls and echoes", "mid", "center", [sections[0], sections[1], sections[4], sections[5]], "pulse and marching pressure"),
      track("war_drums", "percussion", "timpani and taiko-like low drums", "low", "wide", [sections[1], sections[3], sections[4]], "escalation impact"),
      track("brass", "harmony", "French horns, trombones and low brass", "mid", "wide", [sections[0], sections[1], sections[3], sections[4], sections[5]], "alarm, scale and grief"),
      track("piano_fragile", "texture", "soft low piano pulses", "mid", "center", [sections[2]], "release section fragility"),
      track("metal_impacts", "fx", "distant metal hits and cymbal swells", "high", "moving", [sections[3], sections[4]], "battlefield edge without noise bed")
    ],
    generation_strategy: {
      primary_route: "segmented_text2music_then_repaint",
      ace_step_model: "acestep-v15-turbo",
      lm_required: true,
      lm_model: "acestep-5Hz-lm-0.6B",
      allow_model_duration_override: true,
      candidates_per_section: 2,
      seed_base: seedBase,
      assembly: {
        route: "bar_aligned_section_assembly",
        handle_seconds: 2.5,
        crossfade_seconds: 1.5,
        target_loudness_lufs: -16,
        preserve_section_markers: true
      },
      repair_pass: {
        enabled: true,
        task_type: "repaint",
        repair_windows_from_quality_report: true,
        max_window_seconds: 32
      }
    },
    acceptance_focus: [
      "the first minute must contain a clear rhythmic and harmonic idea",
      "each escalation must add more than volume",
      "the release must remain audible and musical, not silent",
      "the climax must feel tense and sad at the same time",
      "the ending must preserve danger while resolving emotionally"
    ]
  };
}

function section(input) {
  return { lyrics_text: null, ...input };
}

function track(track_id, role, timbre, register, stereo_position, sections, fn) {
  const sectionIds = sections.map((item) => (typeof item === "string" ? item : item.section_id));
  return {
    track_id,
    role,
    timbre,
    register,
    stereo_position,
    appears_in_sections: sectionIds,
    function: fn
  };
}

function semanticErrors(plan) {
  const errors = [];
  if (!plan || typeof plan !== "object") return ["plan must be an object"];
  const sections = Array.isArray(plan.sections) ? plan.sections : [];
  const tracks = Array.isArray(plan.tracks) ? plan.tracks : [];
  if (plan.musical_form?.section_count !== undefined && plan.musical_form.section_count !== sections.length) {
    errors.push("/musical_form/section_count must match sections.length");
  }
  if (sections.length > 0) {
    if (sections[0].start_seconds !== 0) errors.push("/sections/0/start_seconds must be 0");
    for (let index = 0; index < sections.length; index += 1) {
      const current = sections[index];
      if (!(Number(current.end_seconds) > Number(current.start_seconds))) {
        errors.push(`/sections/${index} end_seconds must be greater than start_seconds`);
      }
      if (index > 0) {
        const previous = sections[index - 1];
        if (Math.abs(Number(current.start_seconds) - Number(previous.end_seconds)) > 0.05) {
          errors.push(`/sections/${index} must start where previous section ends`);
        }
      }
    }
    const lastEnd = Number(sections.at(-1).end_seconds);
    if (Number.isFinite(Number(plan.musical_form?.natural_duration_seconds)) && Math.abs(lastEnd - plan.musical_form.natural_duration_seconds) > 0.05) {
      errors.push("/musical_form/natural_duration_seconds must match final section end_seconds");
    }
    const sectionIds = new Set(sections.map((item) => item.section_id));
    for (const [trackIndex, trackItem] of tracks.entries()) {
      for (const sectionId of trackItem.appears_in_sections ?? []) {
        if (!sectionIds.has(sectionId)) errors.push(`/tracks/${trackIndex}/appears_in_sections contains unknown section: ${sectionId}`);
      }
    }
  }
  if (motionRange(sections.map((item) => item.intensity)) < 0.25) errors.push("/sections intensity arc is too flat");
  if (motionRange(sections.map((item) => item.tension)) < 0.25) errors.push("/sections tension arc is too flat");
  if (uniqueStrings(sections.flatMap((item) => item.required_layers ?? [])).length < 5) {
    errors.push("/sections required_layers need at least five distinct layer families");
  }
  if (plan.generation_strategy?.repair_pass?.enabled && plan.generation_strategy?.repair_pass?.task_type !== "repaint") {
    errors.push("/generation_strategy/repair_pass/task_type must be repaint when repair is enabled");
  }
  return errors;
}

function semanticWarnings(plan) {
  const warnings = [];
  const sections = Array.isArray(plan?.sections) ? plan.sections : [];
  const repeatedMotifs = motifCounts(sections).filter(([, count]) => count >= 2);
  if (repeatedMotifs.length === 0) warnings.push("no motif recurs across sections; long-form coherence may be weak");
  const sparse = sections.filter((item) => (item.required_layers ?? []).length < 3).map((item) => item.section_id);
  if (sparse.length > 0) warnings.push(`sections with fewer than three layers: ${sparse.join(", ")}`);
  if (plan?.source?.strict_duration === true && plan?.generation_strategy?.allow_model_duration_override === true) {
    warnings.push("strict_duration=true conflicts with allow_model_duration_override=true");
  }
  return warnings;
}

function motionRange(values) {
  const finite = values.map(Number).filter(Number.isFinite);
  if (finite.length === 0) return 0;
  return Math.max(...finite) - Math.min(...finite);
}

function uniqueStrings(values) {
  return [...new Set(values.map((value) => String(value).trim().toLowerCase()).filter(Boolean))];
}

function motifCounts(sections) {
  const counts = new Map();
  for (const motif of sections.flatMap((item) => item.lead_motifs ?? [])) {
    const key = String(motif).trim().toLowerCase();
    if (key) counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  return [...counts.entries()];
}

async function main() {
  const [planPath] = process.argv.slice(2);
  const schema = await loadMusicDesignPlanSchema();
  const plan = planPath ? JSON.parse(await readFile(resolve(planPath), "utf8")) : buildWarTensionSorrowDesignPlan();
  const validation = validateMusicDesignPlan(plan, { schema });
  console.log(JSON.stringify({ valid: validation.valid, errors: validation.errors, warnings: validation.warnings, fingerprint: validation.fingerprint }, null, 2));
  if (!validation.valid) process.exitCode = 1;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();

export const DEFAULT_MUSIC_DESIGN_PLAN_SCHEMA_PATH = DEFAULT_SCHEMA_URL;
export const DEFAULT_PROJECT_ROOT = REPO_ROOT;
