import { createHash } from "node:crypto";
import { mkdir, readFile, stat, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { pathToFileURL } from "node:url";

import {
  buildPx088MusicQualityContracts,
  loadMusicQualitySchema,
  validateMusicQualityContract
} from "./music-quality-contracts.mjs";
import { sha256Canonical } from "../jobs/generation-job-ledger.mjs";

export const GENERATION_ADMISSION_PREDICATES = Object.freeze([
  ["offline", "blocked_not_offline"],
  ["source_stage_authorization", "blocked_missing_source_stage_authorization"],
  ["local_modelpack", "blocked_missing_local_modelpack"],
  ["revision_bytes_sha256_closure", "blocked_hash_closure"],
  ["license_receipt", "blocked_missing_license_receipt"],
  ["sbom", "blocked_missing_sbom"],
  ["dependency_lock", "blocked_missing_dependency_lock"],
  ["runtime", "blocked_missing_runtime"],
  ["runner", "blocked_missing_runner"],
  ["capacity", "blocked_insufficient_capacity"],
  ["argv_model_paths", "blocked_argv_model_path_mismatch"]
]);

const root = resolve(import.meta.dirname, "..", "..");
const modelSpecs = Object.freeze({
  turbo: { path: "offline-cache/models/ACE-Step1.5/19671f406d603126926c1b7e2adc169acbcade22/acestep-v15-turbo", routes: ["turbo_text2music", "turbo_sectioned_assembly", "turbo_repaint"] },
  lm_0_6b: { path: "offline-cache/models/ACE-Step1.5/19671f406d603126926c1b7e2adc169acbcade22/acestep-5Hz-lm-0.6B", routes: ["lm_thinking"] },
  base: { path: "offline-cache/models/ACE-Step1.5/19671f406d603126926c1b7e2adc169acbcade22/acestep-v15-base", routes: ["base_extract", "base_lego", "base_complete"] }
});

export async function inspectLocalModelCapability({ projectRoot = root, modelPack, route, evidence = {} } = {}) {
  const spec = modelSpecs[modelPack];
  if (!spec) throw new Error(`Unknown model pack: ${modelPack}`);
  if (!spec.routes.includes(route)) throw new Error(`Route ${route} does not belong to ${modelPack}`);
  const modelPath = resolve(projectRoot, spec.path);
  const modelExists = await isDirectory(modelPath);
  const manifest = evidence.modelpack_manifest ?? null;
  const checks = {
    offline: evidence.offline === true,
    source_stage_authorization: evidence.source_stage_authorization?.authorized === true,
    model_exists: modelExists,
    revision: typeof manifest?.revision === "string" && manifest.revision.length > 0,
    bytes: Number.isSafeInteger(manifest?.bytes) && manifest.bytes > 0,
    sha256: typeof manifest?.sha256 === "string" && /^[a-f0-9]{64}$/u.test(manifest.sha256),
    license_receipt: evidence.license_receipt?.reviewer?.kind === "human" && evidence.license_receipt?.accepted === true,
    sbom: typeof evidence.sbom?.sha256 === "string" && /^[a-f0-9]{64}$/u.test(evidence.sbom.sha256),
    dependency_lock: typeof evidence.dependency_lock?.sha256 === "string" && /^[a-f0-9]{64}$/u.test(evidence.dependency_lock.sha256),
    runtime: typeof evidence.runtime?.version === "string" && evidence.runtime.version.length > 0,
    runner: typeof evidence.runner?.version === "string" && evidence.runner.version.length > 0,
    capacity: Number.isFinite(evidence.capacity?.available_bytes) && Number.isFinite(evidence.capacity?.required_bytes) && evidence.capacity.available_bytes >= evidence.capacity.required_bytes
  };
  const status = capabilityStatus(checks);
  return {
    schema_version: "1.0.0",
    model_pack: modelPack,
    route,
    expected_model_path: spec.path,
    status,
    checks,
    capability_enabled: status === "ready_for_admission"
  };
}

export async function evaluateGenerationAdmission({ projectRoot = root, modelPack, route, evidence = {}, argvModelPaths } = {}) {
  const spec = modelSpecs[modelPack];
  if (!spec) throw new Error(`Unknown model pack: ${modelPack}`);
  const capability = await inspectLocalModelCapability({ projectRoot, modelPack, route, evidence });
  const normalizedArgv = normalizeArgvPaths(argvModelPaths ?? [spec.path]);
  const expectedPath = spec.path;
  const checksByPredicate = {
    offline: capability.checks.offline,
    source_stage_authorization: capability.checks.source_stage_authorization,
    local_modelpack: capability.checks.model_exists,
    revision_bytes_sha256_closure: capability.checks.revision && capability.checks.bytes && capability.checks.sha256,
    license_receipt: capability.checks.license_receipt,
    sbom: capability.checks.sbom,
    dependency_lock: capability.checks.dependency_lock,
    runtime: capability.checks.runtime,
    runner: capability.checks.runner,
    capacity: capability.checks.capacity,
    argv_model_paths: normalizedArgv.every((path) => path === expectedPath) && normalizedArgv.includes(expectedPath)
  };
  const checks = GENERATION_ADMISSION_PREDICATES.map(([predicate, failure_status]) => ({ predicate, passed: checksByPredicate[predicate], failure_status }));
  const failure = checks.find((check) => !check.passed);
  const admission = {
    schema_version: "1.0.0",
    admission_id: `generation-admission-${sha256Canonical({ modelPack, route, checks, normalizedArgv }).slice(0, 16)}`,
    route,
    model_pack: modelPack,
    status: failure?.failure_status ?? "admitted_source_development_only",
    checks,
    argv_model_paths: normalizedArgv,
    model_invocation_authorized: failure === undefined
  };
  return admission;
}

export async function buildMusicQualityGenerationPlan({ projectRoot = root, themeEntry, lyricSelection = null, capabilities } = {}) {
  if (!themeEntry) throw new Error("themeEntry is required");
  const selected = lyricSelection?.generation_eligible === true ? lyricSelection : null;
  const sectionMap = themeEntry.lyric_design_brief.sections.map((section, index, all) => {
    const start = index * 480_000;
    const end = (index + 1) * 480_000;
    return { section_id: section.section_id, lyric_section_id: section.section_id, start_frame: start, end_frame: end, duration_reason: `${section.function} needs a distinct 10-second source-stage section for intelligible phrasing.`, transition_point: end, repair_triggers: ["clipping", "long_near_silence", "bad_transition", "localized_electronic_artifact"] };
  });
  const defaultCapabilities = capabilities ?? Object.fromEntries(await Promise.all([
    ["turbo_text2music", "turbo", "turbo_text2music"],
    ["turbo_sectioned_assembly", "turbo", "turbo_sectioned_assembly"],
    ["turbo_repaint", "turbo", "turbo_repaint"],
    ["lm_thinking", "lm_0_6b", "lm_thinking"],
    ["base_extract", "base", "base_extract"],
    ["base_lego", "base", "base_lego"],
    ["base_complete", "base", "base_complete"]
  ].map(async ([key, modelPack, route]) => [key, await inspectLocalModelCapability({ projectRoot, modelPack, route })])));
  const routes = Object.entries(defaultCapabilities).map(([route, capability]) => ({ route, status: capability.capability_enabled ? "ready_for_admission_only" : capability.status, reason: capability.capability_enabled ? "Every invocation still requires its own generation_admission." : `Independent ${capability.model_pack} capability check failed closed.` }));
  const selectedCandidate = selected ? findSelectedCandidate(themeEntry, selected.selected_candidate_id) : null;
  return {
    schema_version: "1.0.0",
    plan_id: `music-quality-plan-${sha256Canonical({ theme_id: themeEntry.theme_id, selected: selected?.selected_candidate_id ?? null, sectionMap }).slice(0, 16)}`,
    theme_id: themeEntry.theme_id,
    lyric_selection: {
      selected_candidate_id: selectedCandidate?.candidate_id ?? null,
      selected_candidate_sha256: selectedCandidate?.candidate_sha256 ?? null,
      human_selection_sha256: selected ? sha256Canonical(lyricSelection) : null,
      generation_eligible: selected !== null
    },
    vocal_performance_brief_id: themeEntry.vocal_performance_brief.brief_id,
    section_map: sectionMap,
    directions: [
      { direction_id: "direction-intimate-vocal", allowed_variable_changes: ["verse_chorus_emotion_arc", "harmony_density"], fixed_variables: ["selected_lyrics", "section_duration", "theme", "negative_constraints"] },
      { direction_id: "direction-rhythmic-space", allowed_variable_changes: ["rhythm_density", "spatial_density"], fixed_variables: ["selected_lyrics", "section_duration", "theme", "negative_constraints"] }
    ],
    routes,
    candidate_grade: selected ? "turbo_limited" : "not_executable",
    status: selected ? "ready_for_admission_only" : "blocked_lyric_not_human_selected"
  };
}

export async function dryRunMusicSectionAssembly({ projectRoot = root, plan, admission, outputDir, now = () => new Date("2026-07-30T00:00:00.000Z") } = {}) {
  if (!plan || !admission) throw new Error("plan and admission are required");
  const outputRoot = resolve(projectRoot, outputDir ?? ".project-evidence/tests/PX-090-music-quality-planning");
  const status = admission.status === "admitted_source_development_only" ? "dry_run_ready_pending_generation_admission" : "blocked_generation_admission";
  const sections = plan.section_map.map((section, index) => ({
    section_id: section.section_id,
    original_wav_sha256: sha256Canonical({ dry_run_only: true, plan_id: plan.plan_id, section_id: section.section_id }),
    start_frame: section.start_frame,
    end_frame: section.end_frame,
    output_start_frame: section.start_frame,
    output_end_frame: section.end_frame
  }));
  const assembly = {
    schema_version: "1.0.0",
    assembly_id: `music-assembly-${sha256Canonical({ plan_id: plan.plan_id, admission_id: admission.admission_id }).slice(0, 16)}`,
    status,
    sections,
    transitions: sections.slice(0, -1).map((section, index) => ({ from_section_id: section.section_id, to_section_id: sections[index + 1].section_id, start_frame: section.output_end_frame, end_frame: section.output_end_frame, rule: "sample_exact_join" })),
    tool: { name: "MusicSectionAssembly", version: "1.0.0-dry-run", argv: ["music-section-assembly", "--dry-run", "--sample-rate", "48000"] },
    staging_directory: `.project-evidence/staging/music/${plan.plan_id}`,
    output: { sha256: null, parent_sha256s: sections.map((section) => section.original_wav_sha256), audio_written: false },
    boundaries: { sample_exact_only: true, dsp_composition_forbidden: true, raw_audio_overwritten: false, model_inference_run: false }
  };
  const schema = await loadMusicQualitySchema("music_section_assembly", { projectRoot });
  assertValid(schema, assembly, "MusicSectionAssembly");
  await writeJson(resolve(outputRoot, "music-section-assembly.dry-run.json"), assembly);
  return { outputRoot, assembly, generated_at: now().toISOString() };
}

export async function buildPx090MusicQualityPlanning({ projectRoot = root, outputDir, now = () => new Date("2026-07-30T00:00:00.000Z") } = {}) {
  const outputRoot = resolve(projectRoot, outputDir ?? ".project-evidence/tests/PX-090-music-quality-planning");
  const phaseA = await buildPx088MusicQualityContracts({ projectRoot });
  const capabilitySchema = await loadMusicQualitySchema("local_model_capability", { projectRoot });
  const admissionSchema = await loadMusicQualitySchema("generation_admission", { projectRoot });
  const planSchema = await loadMusicQualitySchema("music_quality_generation_plan", { projectRoot });
  const capabilityEntries = [];
  for (const [modelPack, spec] of Object.entries(modelSpecs)) for (const route of spec.routes) {
    const capability = await inspectLocalModelCapability({ projectRoot, modelPack, route });
    assertValid(capabilitySchema, capability, "LocalModelCapability");
    capabilityEntries.push(capability);
  }
  const admissions = await Promise.all([
    evaluateGenerationAdmission({ projectRoot, modelPack: "turbo", route: "turbo_text2music" }),
    evaluateGenerationAdmission({ projectRoot, modelPack: "lm_0_6b", route: "lm_thinking" }),
    evaluateGenerationAdmission({ projectRoot, modelPack: "base", route: "base_extract" })
  ]);
  admissions.forEach((item) => assertValid(admissionSchema, item, "GenerationAdmission"));
  const plans = [];
  for (const entry of phaseA.contracts.themes) {
    const plan = await buildMusicQualityGenerationPlan({ projectRoot, themeEntry: entry });
    assertValid(planSchema, plan, "MusicQualityGenerationPlan");
    plans.push(plan);
  }
  const assembly = await dryRunMusicSectionAssembly({ projectRoot, plan: plans[0], admission: admissions[0], outputDir: outputRoot, now });
  const manifest = {
    schema_version: 1,
    task: "PX-090",
    status: "px090_music_quality_planning_blocked_pending_human_lyric_selection_and_generation_admission",
    generated_at: now().toISOString(),
    capability_matrix: capabilityEntries.map((item) => ({ model_pack: item.model_pack, route: item.route, status: item.status, capability_enabled: item.capability_enabled })),
    admission_statuses: admissions.map((item) => ({ model_pack: item.model_pack, route: item.route, status: item.status, model_invocation_authorized: item.model_invocation_authorized })),
    plans: plans.map((plan) => ({ plan_id: plan.plan_id, theme_id: plan.theme_id, status: plan.status, candidate_grade: plan.candidate_grade })),
    assembly_dry_run_path: "music-section-assembly.dry-run.json",
    boundaries: { local_offline_source_development: true, model_inference_run: false, model_download_attempted: false, terms_accepted_by_ai: false, project_document_written: false, provider_green: false, can_replace_mg003: false }
  };
  await writeJson(resolve(outputRoot, "local-model-capability.json"), capabilityEntries);
  await writeJson(resolve(outputRoot, "generation-admission.json"), admissions);
  await writeJson(resolve(outputRoot, "music-quality-generation-plans.json"), plans);
  await writeJson(resolve(outputRoot, "manifest.json"), manifest);
  return { outputRoot, manifest, capabilityEntries, admissions, plans, assembly: assembly.assembly };
}

function capabilityStatus(checks) {
  if (!checks.model_exists) return "blocked_missing_local_modelpack";
  if (!checks.revision || !checks.bytes || !checks.sha256) return "blocked_hash_closure";
  if (!checks.license_receipt) return "blocked_missing_license_receipt";
  if (!checks.sbom) return "blocked_missing_sbom";
  if (!checks.dependency_lock) return "blocked_missing_dependency_lock";
  if (!checks.runtime) return "blocked_missing_runtime";
  if (!checks.runner) return "blocked_missing_runner";
  if (!checks.capacity) return "blocked_insufficient_capacity";
  return "ready_for_admission";
}

function findSelectedCandidate(entry, candidateId) {
  const candidates = entry.lyric_candidates ?? [];
  return candidates.find((candidate) => candidate.candidate_id === candidateId) ?? null;
}

function normalizeArgvPaths(paths) {
  if (!Array.isArray(paths) || paths.length === 0) throw new Error("argvModelPaths must be a non-empty array");
  return paths.map((value) => {
    if (typeof value !== "string" || value.length === 0 || isAbsolute(value) || value.includes("..") || value.includes("\\")) throw new Error(`Unsafe argv model path: ${value}`);
    return value.replaceAll("\\", "/");
  });
}

async function isDirectory(path) {
  try { return (await stat(path)).isDirectory(); } catch (error) { if (error.code === "ENOENT") return false; throw error; }
}

function assertValid(schema, value, label) {
  const result = validateMusicQualityContract(schema, value);
  if (!result.valid) throw new Error(`${label} failed validation: ${result.errors.join("; ")}`);
}

async function writeJson(path, value) {
  await mkdir(dirname(path), { recursive: true });
  await writeFile(path, `${JSON.stringify(value, null, 2)}\n`, "utf8");
}

async function main() {
  const result = await buildPx090MusicQualityPlanning();
  console.log(JSON.stringify({ status: result.manifest.status, manifest_path: `${result.outputRoot.replaceAll("\\", "/")}/manifest.json` }, null, 2));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main().catch((error) => { console.error(error); process.exitCode = 1; });
