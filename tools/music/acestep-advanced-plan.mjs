import { readFile, stat } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import Ajv2020 from "ajv/dist/2020.js";

import { sha256Canonical } from "../jobs/generation-job-ledger.mjs";
import { assertMusicDesignPlanValid, loadMusicDesignPlanSchema } from "./music-design-plan.mjs";

export const ACESTEP_GENERATION_PLAN_SCHEMA_VERSION = "1.0.0";
export const ACESTEP_ADVANCED_PLAN_ALGORITHM_VERSION = "acestep-advanced-generation-plan-v1";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DEFAULT_SCHEMA_URL = new URL("../../schemas/music/acestep-generation-plan.v1.schema.json", import.meta.url);
const DEFAULT_ACE_SOURCE = "offline-cache/ACE-Step-1.5-v0.1.8";
const DEFAULT_CHECKPOINTS = "offline-cache/models/ACE-Step1.5/19671f406d603126926c1b7e2adc169acbcade22";
const DEFAULT_OUTPUT_ROOT = ".project-evidence/runs/acestep-advanced";
const RUNNER_PATH = "tools/music/run_acestep_spike.py";

const CORE_MODEL_DIRS = ["acestep-v15-turbo", "Qwen3-Embedding-0.6B", "vae"];
const AUDIO_TO_AUDIO_TASKS = new Set(["repaint", "cover", "cover-nofsq", "extract", "lego", "complete"]);

export async function loadAceStepGenerationPlanSchema(schemaUrl = DEFAULT_SCHEMA_URL) {
  return JSON.parse(await readFile(schemaUrl, "utf8"));
}

export function validateAceStepGenerationPlan(schema, plan) {
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const valid = validate(plan);
  const schemaErrors = valid ? [] : (validate.errors ?? []).map((error) => `${error.instancePath || "/"} ${error.message}`);
  return {
    valid: valid && semanticErrors(plan).length === 0,
    errors: [...schemaErrors, ...semanticErrors(plan)]
  };
}

export async function buildAceStepAdvancedGenerationPlan({
  projectRoot = REPO_ROOT,
  designPlan,
  aceSourcePath = DEFAULT_ACE_SOURCE,
  checkpointsPath = DEFAULT_CHECKPOINTS,
  outputRoot = DEFAULT_OUTPUT_ROOT,
  route = null,
  inferenceSteps = 12,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const designSchema = await loadMusicDesignPlanSchema();
  assertMusicDesignPlanValid(designPlan, { schema: designSchema });

  const normalizedRoute = route ?? designPlan.generation_strategy.primary_route;
  const aceSource = resolveInput(root, aceSourcePath);
  const checkpoints = resolveInput(root, checkpointsPath);
  const output = resolveInput(root, outputRoot);
  const probe = await probeAceStepLocalModels({
    checkpointsPath: checkpoints,
    lmModel: designPlan.generation_strategy.lm_model
  });
  const designSha256 = sha256Canonical(designPlan);
  const generationPlanId = `acestep-gen-${sha256Canonical({
    algorithm: ACESTEP_ADVANCED_PLAN_ALGORITHM_VERSION,
    designSha256,
    route: normalizedRoute,
    outputRoot: toProjectPath(root, output)
  }).slice(0, 16)}`;

  const sectionJobs = designPlan.sections.map((section, index) =>
    buildSectionGenerationJob({
      root,
      aceSource,
      checkpoints,
      output,
      designPlan,
      section,
      sectionIndex: index,
      inferenceSteps,
      thinking: probe.lm_present && designPlan.generation_strategy.lm_required,
      lmModel: designPlan.generation_strategy.lm_model
    })
  );
  const repairWindows = plannedRepairWindows(designPlan);
  const repairJobs =
    normalizedRoute === "segmented_text2music_then_repaint" && designPlan.generation_strategy.repair_pass.enabled
      ? repairWindows.map((window, index) =>
          buildRepairJob({
            root,
            aceSource,
            checkpoints,
            output,
            designPlan,
            window,
            index,
            inferenceSteps,
            thinking: false
          })
        )
      : [];

  const blockingReasons = readinessBlockingReasons({ designPlan, probe, route: normalizedRoute });
  const plan = {
    schema_version: ACESTEP_GENERATION_PLAN_SCHEMA_VERSION,
    generation_plan_id: generationPlanId,
    music_design_plan_id: designPlan.plan_id,
    music_design_plan_sha256: designSha256,
    route: normalizedRoute,
    environment: {
      ace_source_path: toProjectPath(root, aceSource),
      checkpoints_path: toProjectPath(root, checkpoints),
      output_root: toProjectPath(root, output),
      offline_required: true,
      gpu_vram_tier: "8gb",
      required_model_dirs: [...CORE_MODEL_DIRS],
      optional_model_dirs: designPlan.generation_strategy.lm_model ? [designPlan.generation_strategy.lm_model] : [],
      present_model_dirs: probe.present_model_dirs,
      missing_model_dirs: probe.missing_model_dirs
    },
    jobs: [...sectionJobs, ...repairJobs],
    assembly: {
      plan_kind: "section_concatenate_crossfade",
      section_order: designPlan.sections.map((section) => section.section_id),
      crossfade_seconds: designPlan.generation_strategy.assembly.crossfade_seconds,
      handle_seconds: designPlan.generation_strategy.assembly.handle_seconds,
      target_sample_rate_hz: 48000,
      target_loudness_lufs: designPlan.generation_strategy.assembly.target_loudness_lufs,
      marker_policy: "preserve_design_section_markers"
    },
    repair: {
      enabled: repairJobs.length > 0,
      task_type: repairJobs.length > 0 ? "repaint" : "none",
      quality_report_required_before_repair: true,
      windows: repairWindows
    },
    readiness: {
      ready_to_run: blockingReasons.length === 0,
      lm_present: probe.lm_present,
      blocking_reasons: blockingReasons,
      can_run_route_a: probe.core_present && (!designPlan.generation_strategy.lm_required || probe.lm_present),
      can_run_route_b: probe.core_present && repairJobs.length > 0
    },
    boundaries: {
      local_offline_source_development: true,
      network_required: false,
      active_model_inference_run: false,
      final_quality_claim: false,
      sfx_scope_deferred: true,
      ui_scope_deferred: true
    },
    generated_at: now().toISOString()
  };
  return plan;
}

export async function probeAceStepLocalModels({ checkpointsPath, lmModel = "acestep-5Hz-lm-0.6B" } = {}) {
  const checkpoints = resolve(checkpointsPath ?? DEFAULT_CHECKPOINTS);
  const requiredChecks = [
    ["acestep-v15-turbo", "config.json"],
    ["acestep-v15-turbo", "model.safetensors"],
    ["acestep-v15-turbo", "silence_latent.pt"],
    ["Qwen3-Embedding-0.6B", "config.json"],
    ["Qwen3-Embedding-0.6B", "model.safetensors"],
    ["Qwen3-Embedding-0.6B", "tokenizer.json"],
    ["vae", "config.json"],
    ["vae", "diffusion_pytorch_model.safetensors"]
  ];
  const missingFiles = [];
  for (const [dirName, fileName] of requiredChecks) {
    if (!(await exists(join(checkpoints, dirName, fileName)))) missingFiles.push(`${dirName}/${fileName}`);
  }
  const lmChecks = lmModel ? [[lmModel, "config.json"], [lmModel, "model.safetensors"], [lmModel, "tokenizer.json"]] : [];
  const missingLmFiles = [];
  for (const [dirName, fileName] of lmChecks) {
    if (!(await exists(join(checkpoints, dirName, fileName)))) missingLmFiles.push(`${dirName}/${fileName}`);
  }
  const presentModelDirs = [];
  for (const dirName of [...CORE_MODEL_DIRS, ...(lmModel ? [lmModel] : [])]) {
    if (await exists(join(checkpoints, dirName))) presentModelDirs.push(dirName);
  }
  const missingModelDirs = [...CORE_MODEL_DIRS, ...(lmModel ? [lmModel] : [])].filter((dirName) => !presentModelDirs.includes(dirName));
  return {
    checkpoints_path: checkpoints,
    core_present: missingFiles.length === 0,
    lm_present: missingLmFiles.length === 0,
    present_model_dirs: presentModelDirs,
    missing_model_dirs: missingModelDirs,
    missing_files: missingFiles,
    missing_lm_files: missingLmFiles
  };
}

function buildSectionGenerationJob({ root, aceSource, checkpoints, output, designPlan, section, sectionIndex, inferenceSteps, thinking, lmModel }) {
  const bpm = bpmForSection(designPlan, sectionIndex);
  const sectionOutput = join(output, "sections", `${String(sectionIndex + 1).padStart(2, "0")}-${section.section_id}`);
  const seed = Number(designPlan.generation_strategy.seed_base) + sectionIndex * 101;
  const lyrics = designPlan.source.instrumental ? "[Instrumental]" : section.lyrics_text || "[Instrumental]";
  const args = [
    "python",
    RUNNER_PATH,
    "--source",
    toProjectPath(root, aceSource),
    "--checkpoints",
    toProjectPath(root, checkpoints),
    "--output",
    toProjectPath(root, sectionOutput),
    "--task-type",
    "text2music",
    "--duration",
    String(round(section.end_seconds - section.start_seconds, 3)),
    "--seed",
    String(seed),
    "--inference-steps",
    String(inferenceSteps),
    "--bpm",
    String(bpm),
    "--keyscale",
    designPlan.musical_form.key_center,
    "--timesignature",
    String(timeSignatureNumber(designPlan.musical_form.time_signature)),
    "--caption",
    section.ace_caption,
    "--lyrics",
    lyrics,
    thinking ? "--thinking" : "--no-thinking",
    "--lm-model-path",
    lmModel ?? "acestep-5Hz-lm-0.6B",
    "--lm-backend",
    "pt"
  ];
  return {
    job_id: `acestep-section-${String(sectionIndex + 1).padStart(2, "0")}-${section.section_id}`,
    phase: "section_generation",
    section_id: section.section_id,
    task_type: "text2music",
    caption: section.ace_caption,
    lyrics,
    instrumental: designPlan.source.instrumental,
    duration_seconds: round(section.end_seconds - section.start_seconds, 3),
    bpm,
    keyscale: designPlan.musical_form.key_center,
    timesignature: String(timeSignatureNumber(designPlan.musical_form.time_signature)),
    seed,
    inference_steps: inferenceSteps,
    thinking,
    use_cot_metas: thinking,
    src_audio: null,
    reference_audio: null,
    repainting_start: null,
    repainting_end: null,
    output_dir: toProjectPath(root, sectionOutput),
    command: args
  };
}

function buildRepairJob({ root, aceSource, checkpoints, output, designPlan, window, index, inferenceSteps, thinking }) {
  const outputDir = join(output, "repair", window.window_id);
  const srcAudio = join(output, "assembly", "assembled-draft.wav");
  const seed = Number(designPlan.generation_strategy.seed_base) + 50_000 + index * 101;
  const caption = `repair the assembled music around ${window.reason}; preserve the section markers, rhythm, melody, and emotional arc from the MusicDesignPlan`;
  const args = [
    "python",
    RUNNER_PATH,
    "--source",
    toProjectPath(root, aceSource),
    "--checkpoints",
    toProjectPath(root, checkpoints),
    "--output",
    toProjectPath(root, outputDir),
    "--task-type",
    "repaint",
    "--src-audio",
    toProjectPath(root, srcAudio),
    "--repainting-start",
    String(window.start_seconds),
    "--repainting-end",
    String(window.end_seconds),
    "--duration",
    String(designPlan.musical_form.natural_duration_seconds),
    "--seed",
    String(seed),
    "--inference-steps",
    String(inferenceSteps),
    "--bpm",
    String(Math.round((designPlan.musical_form.bpm_start + designPlan.musical_form.bpm_end) / 2)),
    "--keyscale",
    designPlan.musical_form.key_center,
    "--timesignature",
    String(timeSignatureNumber(designPlan.musical_form.time_signature)),
    "--caption",
    caption,
    "--lyrics",
    designPlan.source.instrumental ? "[Instrumental]" : "preserve existing vocal structure",
    thinking ? "--thinking" : "--no-thinking"
  ];
  return {
    job_id: `acestep-${window.window_id}`,
    phase: "repair_repaint",
    section_id: null,
    task_type: "repaint",
    caption,
    lyrics: designPlan.source.instrumental ? "[Instrumental]" : "preserve existing vocal structure",
    instrumental: designPlan.source.instrumental,
    duration_seconds: designPlan.musical_form.natural_duration_seconds,
    bpm: Math.round((designPlan.musical_form.bpm_start + designPlan.musical_form.bpm_end) / 2),
    keyscale: designPlan.musical_form.key_center,
    timesignature: String(timeSignatureNumber(designPlan.musical_form.time_signature)),
    seed,
    inference_steps: inferenceSteps,
    thinking,
    use_cot_metas: false,
    src_audio: toProjectPath(root, srcAudio),
    reference_audio: null,
    repainting_start: window.start_seconds,
    repainting_end: window.end_seconds,
    output_dir: toProjectPath(root, outputDir),
    command: args
  };
}

function plannedRepairWindows(designPlan) {
  if (!designPlan.generation_strategy.repair_pass.enabled) return [];
  const crossfade = Number(designPlan.generation_strategy.assembly.crossfade_seconds);
  const halfWindow = Math.min(
    Number(designPlan.generation_strategy.repair_pass.max_window_seconds) / 2,
    Math.max(3, crossfade * 2)
  );
  return designPlan.sections.slice(1).map((section) => ({
    window_id: `repair-transition-${section.section_id}`,
    source: "planned_transition",
    reason: `planned crossfade into ${section.section_id}`,
    start_seconds: round(Math.max(0, section.start_seconds - halfWindow), 3),
    end_seconds: round(Math.min(designPlan.musical_form.natural_duration_seconds, section.start_seconds + halfWindow), 3)
  }));
}

function readinessBlockingReasons({ designPlan, probe, route }) {
  const reasons = [];
  if (!probe.core_present) reasons.push(`missing ACE-Step core files: ${probe.missing_files.join(", ")}`);
  if (designPlan.generation_strategy.lm_required && !probe.lm_present) {
    reasons.push(`missing required ACE-Step LM files: ${probe.missing_lm_files.join(", ")}`);
  }
  if (route === "segmented_text2music_then_repaint" && !designPlan.generation_strategy.repair_pass.enabled) {
    reasons.push("route B requested but repair_pass.enabled is false");
  }
  return reasons;
}

function semanticErrors(plan) {
  const errors = [];
  const sectionJobs = (plan?.jobs ?? []).filter((job) => job.phase === "section_generation");
  const sectionOrder = plan?.assembly?.section_order ?? [];
  if (sectionJobs.length !== sectionOrder.length) errors.push("/jobs section_generation count must match assembly.section_order length");
  for (const job of plan?.jobs ?? []) {
    if (AUDIO_TO_AUDIO_TASKS.has(job.task_type) && !job.src_audio) errors.push(`/jobs/${job.job_id} ${job.task_type} requires src_audio`);
    if (job.task_type === "text2music" && job.src_audio) errors.push(`/jobs/${job.job_id} text2music must not set src_audio`);
    if (job.repainting_start !== null && Number(job.repainting_end) <= Number(job.repainting_start)) {
      errors.push(`/jobs/${job.job_id} repainting_end must be greater than repainting_start`);
    }
  }
  return errors;
}

function bpmForSection(designPlan, sectionIndex) {
  const count = Math.max(1, designPlan.sections.length - 1);
  const ratio = sectionIndex / count;
  return Math.round(designPlan.musical_form.bpm_start + (designPlan.musical_form.bpm_end - designPlan.musical_form.bpm_start) * ratio);
}

function timeSignatureNumber(value) {
  return String(value).split("/")[0];
}

function resolveInput(root, input) {
  if (!input) throw new Error("path is required");
  return isAbsolute(input) ? resolve(input) : resolve(root, input);
}

async function exists(path) {
  try {
    await stat(path);
    return true;
  } catch (error) {
    if (error?.code === "ENOENT") return false;
    throw error;
  }
}

function toProjectPath(root, absolutePath) {
  return relative(root, absolutePath).replaceAll("\\", "/");
}

function round(value, digits = 3) {
  return Number(Number(value).toFixed(digits));
}

async function main() {
  const [designPlanPath] = process.argv.slice(2);
  if (!designPlanPath) throw new Error("Usage: acestep-advanced-plan <music-design-plan.json>");
  const designPlan = JSON.parse(await readFile(resolve(designPlanPath), "utf8"));
  const [schema, plan] = await Promise.all([
    loadAceStepGenerationPlanSchema(),
    buildAceStepAdvancedGenerationPlan({ designPlan })
  ]);
  const validation = validateAceStepGenerationPlan(schema, plan);
  console.log(JSON.stringify({ valid: validation.valid, errors: validation.errors, plan }, null, 2));
  if (!validation.valid) process.exitCode = 1;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();

export const DEFAULT_ACE_SOURCE_PATH = DEFAULT_ACE_SOURCE;
export const DEFAULT_ACE_CHECKPOINTS_PATH = DEFAULT_CHECKPOINTS;
export const DEFAULT_ACESTEP_GENERATION_PLAN_SCHEMA_PATH = DEFAULT_SCHEMA_URL;
