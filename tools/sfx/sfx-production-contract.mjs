import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";

import Ajv2020 from "ajv/dist/2020.js";


export const SFX_PRODUCTION_SCHEMA_VERSION = "1.0.0";
export const SFX_CATEGORIES = Object.freeze(["ui", "action", "skill", "weapon", "impact", "foley", "ambience"]);
export const SFX_PROMPT_STRATEGIES = Object.freeze([
  "official_caption_short",
  "structured_physical_event",
  "isolated_layer",
]);
export const SFX_REJECTION_CODES = Object.freeze([
  "noise_without_event",
  "piercing_or_harsh",
  "wrong_event",
  "wrong_temporal_shape",
  "wrong_material_or_scale",
  "unwanted_impact",
  "unwanted_music_or_rhythm",
  "repetition_or_loop_artifact",
  "muddy_or_indistinct",
  "mastering_degraded_source",
  "other_described",
]);
export const SFX_QUALIFICATION_BUDGETS = Object.freeze({
  prompt_diagnostic: Object.freeze({
    scenario_count: 2,
    seed_count_per_cell: 3,
    prompt_strategy_count: 2,
    expected_trial_count: 12,
    allow_seed_extension: false,
  }),
  category_qualification: Object.freeze({
    scenario_count: 8,
    seed_count_per_cell: 4,
    prompt_strategy_count: 1,
    expected_trial_count: 32,
    allow_seed_extension: false,
  }),
});
export const SFX_QUALIFICATION_THRESHOLDS = Object.freeze({
  prompt_diagnostic: Object.freeze({
    minimum_human_pass_numerator: 0,
    minimum_human_pass_denominator: 12,
    minimum_passes_per_scenario: 0,
    maximum_severe_failures: 0,
  }),
  category_qualification: Object.freeze({
    minimum_human_pass_numerator: 24,
    minimum_human_pass_denominator: 32,
    minimum_passes_per_scenario: 2,
    maximum_severe_failures: 0,
  }),
});

const SCHEMA_URLS = Object.freeze({
  intent: new URL("../../schemas/sfx/sfx-production-intent.v1.schema.json", import.meta.url),
  capability: new URL("../../schemas/sfx/sfx-provider-capability.v1.schema.json", import.meta.url),
  promptPlan: new URL("../../schemas/sfx/sfx-prompt-plan.v1.schema.json", import.meta.url),
  qualification: new URL("../../schemas/sfx/sfx-qualification-report.v1.schema.json", import.meta.url),
});
const SEVERE_REJECTION_CODES = new Set(["piercing_or_harsh"]);

export const SFX_PRODUCTION_CODES = Object.freeze({
  INTENT_INVALID: "SFX_PRODUCTION_INTENT_INVALID",
  CAPABILITY_INVALID: "SFX_PROVIDER_CAPABILITY_INVALID",
  ROUTE_UNQUALIFIED: "SFX_PROVIDER_ROUTE_UNQUALIFIED",
  PROMPT_PLAN_INVALID: "SFX_PROMPT_PLAN_INVALID",
  QUALIFICATION_INVALID: "SFX_QUALIFICATION_INVALID",
});

export class SfxProductionContractError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "SfxProductionContractError";
    this.code = code;
    this.details = details;
  }
}

export async function loadSfxProductionSchemas() {
  const entries = await Promise.all(Object.entries(SCHEMA_URLS).map(async ([key, url]) => [
    key,
    JSON.parse(await readFile(url, "utf8")),
  ]));
  return Object.fromEntries(entries);
}

export function validateSfxProductionIntent(schema, intent) {
  return schemaResult(schema, intent, semanticIntentErrors(intent));
}

export function validateSfxProviderCapability(schema, capability) {
  return schemaResult(schema, capability, semanticCapabilityErrors(capability));
}

export function validateSfxPromptPlan(schema, plan, { intent = null, capability = null } = {}) {
  const errors = semanticPromptPlanErrors(plan, { intent, capability });
  return schemaResult(schema, plan, errors);
}

export function validateSfxQualificationReport(schema, report) {
  const errors = semanticQualificationErrors(report);
  return schemaResult(schema, report, errors);
}

export function buildSfxPromptPlan({
  intent,
  capability,
  strategy,
  seed,
  mode = "diagnostic",
  schemas,
}) {
  requireValidation(
    validateSfxProductionIntent(schemas?.intent, intent),
    SFX_PRODUCTION_CODES.INTENT_INVALID,
    "SFX production intent is invalid",
  );
  requireValidation(
    validateSfxProviderCapability(schemas?.capability, capability),
    SFX_PRODUCTION_CODES.CAPABILITY_INVALID,
    "SFX provider capability is invalid",
  );
  if (!SFX_PROMPT_STRATEGIES.includes(strategy) || !capability.prompt.strategies.includes(strategy)) {
    throw new SfxProductionContractError(
      SFX_PRODUCTION_CODES.PROMPT_PLAN_INVALID,
      `Provider does not support prompt strategy: ${strategy}`,
    );
  }
  if (!Number.isSafeInteger(seed) || seed < 1 || seed > 2_147_483_647) {
    throw new SfxProductionContractError(SFX_PRODUCTION_CODES.PROMPT_PLAN_INVALID, "seed must be an internal positive 31-bit integer");
  }
  const route = capability.category_routes.find((candidate) => candidate.category === intent.category);
  if (!route || route.status === "unqualified" || (mode === "production" && route.status !== "source_development_qualified")) {
    throw new SfxProductionContractError(
      SFX_PRODUCTION_CODES.ROUTE_UNQUALIFIED,
      `Provider route ${intent.category} is not admitted for ${mode}`,
      { category: intent.category, status: route?.status ?? "missing" },
    );
  }

  const segments = promptSegments(intent);
  const compiledPositiveText = compilePositivePrompt(intent, strategy, segments);
  const negativeSupported = capability.prompt.negative_prompt === "supported";
  const negativePrompt = negativeSupported
    ? {
        status: "compiled_supported",
        text: intent.constraints.forbidden_artifacts.join(", "),
        source_constraints_preserved_in_review: true,
      }
    : {
        status: "omitted_unsupported_no_effect",
        text: null,
        source_constraints_preserved_in_review: true,
      };
  const runtimeBinding = {
    seed,
    duration_ms: intent.design.temporal.target_ms,
    runtime_profile_id: capability.runtime.profile_id,
    runtime_profile_sha256: capability.runtime.sha256,
    controls_owned_by: "verified_provider_profile",
  };
  const identity = {
    intent_sha256: canonicalSha256(intent),
    capability_sha256: canonicalSha256(capability),
    strategy,
    runtime_binding: runtimeBinding,
  };
  const plan = {
    schema_version: SFX_PRODUCTION_SCHEMA_VERSION,
    prompt_plan_id: `sfx-prompt-${canonicalSha256(identity).slice(0, 24)}`,
    intent_id: intent.intent_id,
    intent_sha256: identity.intent_sha256,
    capability_id: capability.capability_id,
    capability_sha256: identity.capability_sha256,
    provider_id: capability.provider_id,
    category: intent.category,
    strategy,
    segments,
    compiled_positive_text: compiledPositiveText,
    negative_prompt: negativePrompt,
    runtime_binding: runtimeBinding,
    capability_translations: capabilityTranslations(intent, capability),
    no_implicit_provider_fallback: true,
    human_review_required: true,
  };
  requireValidation(
    validateSfxPromptPlan(schemas?.promptPlan, plan, { intent, capability }),
    SFX_PRODUCTION_CODES.PROMPT_PLAN_INVALID,
    "Compiled SFX prompt plan is invalid",
  );
  return plan;
}

export function buildSfxQualificationReport({
  phase,
  reportId,
  providerId,
  capabilitySha256,
  modelSha256,
  runtimeSha256,
  category,
  promptStrategies,
  trials,
  schema = null,
}) {
  const budget = structuredClone(SFX_QUALIFICATION_BUDGETS[phase]);
  const thresholds = structuredClone(SFX_QUALIFICATION_THRESHOLDS[phase]);
  if (!budget || !thresholds) {
    throw new SfxProductionContractError(SFX_PRODUCTION_CODES.QUALIFICATION_INVALID, `Unknown qualification phase: ${phase}`);
  }
  const summary = summarizeTrials(trials, thresholds);
  const complete = summary.observed_trial_count === budget.expected_trial_count
    && summary.generated_count + summary.runtime_failure_count === budget.expected_trial_count
    && summary.human_reviewed_count === summary.generated_count;
  let qualityStatus = "awaiting_human_review";
  if (complete && phase === "prompt_diagnostic") {
    qualityStatus = "diagnostic_complete";
  } else if (complete) {
    qualityStatus = summary.human_pass_count >= thresholds.minimum_human_pass_numerator
      && summary.severe_failure_count <= thresholds.maximum_severe_failures
      && summary.scenario_floor_met
      ? "source_development_qualified"
      : "unqualified_for_category";
  }
  const report = {
    schema_version: SFX_PRODUCTION_SCHEMA_VERSION,
    report_id: reportId,
    phase,
    provider_id: providerId,
    capability_sha256: capabilitySha256,
    model_sha256: modelSha256,
    runtime_sha256: runtimeSha256,
    category,
    prompt_strategies: [...promptStrategies],
    budget,
    thresholds,
    trials: structuredClone(trials),
    summary,
    quality_status: qualityStatus,
    automatic_approval: false,
  };
  requireValidation(
    validateSfxQualificationReport(schema, report),
    SFX_PRODUCTION_CODES.QUALIFICATION_INVALID,
    "SFX qualification report is invalid",
  );
  return report;
}

export function canonicalSha256(value) {
  return createHash("sha256").update(canonicalJson(value)).digest("hex");
}

export function canonicalJson(value) {
  return JSON.stringify(sortCanonical(value));
}

function schemaResult(schema, value, semanticErrors) {
  const errors = [];
  if (schema) {
    const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
    if (!validate(value)) errors.push(...formatAjvErrors(validate.errors));
  }
  errors.push(...semanticErrors);
  return {
    valid: errors.length === 0,
    errors,
    fingerprint: errors.length === 0 ? canonicalSha256(value) : null,
  };
}

function semanticIntentErrors(intent) {
  const errors = [];
  const forbiddenKeys = new Set(["prompt", "negative", "negative_prompt", "seed", "steps", "cfg", "sampler", "model_path", "checkpoint"]);
  for (const key of Object.keys(intent ?? {})) {
    if (forbiddenKeys.has(key)) errors.push(`/${key} is provider-native and forbidden in production intent`);
  }
  if (intent?.use_case === "isolated_layer" && intent?.layer_roles?.length !== 1) {
    errors.push("/layer_roles must contain exactly one role for isolated_layer");
  }
  if (intent?.category === "ambience" && intent?.use_case !== "loop" && intent?.use_case !== "one_shot") {
    errors.push("/use_case ambience supports only loop or one_shot in v1");
  }
  return errors;
}

function semanticCapabilityErrors(capability) {
  const errors = [];
  const routes = capability?.category_routes ?? [];
  const categories = routes.map((route) => route.category);
  if (new Set(categories).size !== categories.length) errors.push("/category_routes contains duplicate categories");
  if (SFX_CATEGORIES.some((category) => !categories.includes(category))) errors.push("/category_routes must cover every v1 category exactly once");
  for (const [index, route] of routes.entries()) {
    const hasEvidence = route.qualification_report_id !== null || route.qualification_report_sha256 !== null;
    if (route.status === "source_development_qualified") {
      if (route.qualification_report_id === null || route.qualification_report_sha256 === null) {
        errors.push(`/category_routes/${index} qualified route requires report id and hash`);
      }
    } else if (hasEvidence) {
      errors.push(`/category_routes/${index} non-qualified route must not claim qualification evidence`);
    }
  }
  if (capability?.locality === "cloud_remote" && capability?.network_audio_allowed !== true) {
    errors.push("/network_audio_allowed cloud provider requires an explicitly authorized capability record");
  }
  return errors;
}

function semanticPromptPlanErrors(plan, { intent, capability }) {
  const errors = [];
  if (intent) {
    if (plan?.intent_id !== intent.intent_id) errors.push("/intent_id does not match intent");
    if (plan?.intent_sha256 !== canonicalSha256(intent)) errors.push("/intent_sha256 does not match intent");
    if (plan?.category !== intent.category) errors.push("/category does not match intent");
    if (plan?.runtime_binding?.duration_ms !== intent.design.temporal.target_ms) errors.push("/runtime_binding/duration_ms does not match intent");
  }
  if (capability) {
    if (plan?.capability_id !== capability.capability_id) errors.push("/capability_id does not match capability");
    if (plan?.capability_sha256 !== canonicalSha256(capability)) errors.push("/capability_sha256 does not match capability");
    if (plan?.provider_id !== capability.provider_id) errors.push("/provider_id does not match capability");
    if (!capability.prompt.strategies.includes(plan?.strategy)) errors.push("/strategy is not supported by capability");
    if (plan?.runtime_binding?.runtime_profile_id !== capability.runtime.profile_id) errors.push("/runtime_binding/runtime_profile_id does not match capability");
    if (plan?.runtime_binding?.runtime_profile_sha256 !== capability.runtime.sha256) errors.push("/runtime_binding/runtime_profile_sha256 does not match capability");
    const negativeUnsupported = capability.prompt.negative_prompt === "unsupported_no_effect";
    if (negativeUnsupported && (plan?.negative_prompt?.status !== "omitted_unsupported_no_effect" || plan?.negative_prompt?.text !== null)) {
      errors.push("/negative_prompt must be omitted when provider declares unsupported_no_effect");
    }
    if (!negativeUnsupported && (plan?.negative_prompt?.status !== "compiled_supported" || typeof plan?.negative_prompt?.text !== "string")) {
      errors.push("/negative_prompt must be compiled when provider declares support");
    }
  }
  return errors;
}

function semanticQualificationErrors(report) {
  const errors = [];
  const expectedBudget = SFX_QUALIFICATION_BUDGETS[report?.phase];
  const expectedThresholds = SFX_QUALIFICATION_THRESHOLDS[report?.phase];
  if (!expectedBudget || !expectedThresholds) return ["/phase is unsupported"];
  if (canonicalJson(report.budget) !== canonicalJson(expectedBudget)) errors.push("/budget does not match frozen phase budget");
  if (canonicalJson(report.thresholds) !== canonicalJson(expectedThresholds)) errors.push("/thresholds do not match frozen phase thresholds");
  if (report?.prompt_strategies?.length !== expectedBudget.prompt_strategy_count) errors.push("/prompt_strategies does not match phase strategy count");
  if (new Set(report?.prompt_strategies ?? []).size !== report?.prompt_strategies?.length) errors.push("/prompt_strategies contains duplicates");

  const trials = report?.trials ?? [];
  const trialIds = trials.map((trial) => trial.trial_id);
  if (new Set(trialIds).size !== trialIds.length) errors.push("/trials contains duplicate trial_id");
  const scenarioIds = [...new Set(trials.map((trial) => trial.scenario_id))].sort();
  if (scenarioIds.length !== expectedBudget.scenario_count) errors.push("/trials does not contain the frozen number of scenarios");
  let frozenSeedSet = null;
  for (const scenarioId of scenarioIds) {
    const scenarioTrials = trials.filter((trial) => trial.scenario_id === scenarioId);
    for (const strategy of report?.prompt_strategies ?? []) {
      const cell = scenarioTrials.filter((trial) => trial.prompt_strategy === strategy);
      if (cell.length !== expectedBudget.seed_count_per_cell) errors.push(`/trials scenario ${scenarioId} strategy ${strategy} has wrong seed count`);
      const seeds = cell.map((trial) => trial.seed).sort((a, b) => a - b);
      if (new Set(seeds).size !== seeds.length) errors.push(`/trials scenario ${scenarioId} strategy ${strategy} contains duplicate seeds`);
      if (frozenSeedSet === null && seeds.length === expectedBudget.seed_count_per_cell) frozenSeedSet = seeds;
      if (frozenSeedSet !== null && canonicalJson(seeds) !== canonicalJson(frozenSeedSet)) {
        errors.push(`/trials scenario ${scenarioId} strategy ${strategy} must use the frozen batch seed set`);
      }
    }
    if (report?.phase === "prompt_diagnostic" && report.prompt_strategies.length === 2) {
      const seedSets = report.prompt_strategies.map((strategy) => scenarioTrials
        .filter((trial) => trial.prompt_strategy === strategy)
        .map((trial) => trial.seed)
        .sort((a, b) => a - b));
      if (canonicalJson(seedSets[0]) !== canonicalJson(seedSets[1])) errors.push(`/trials scenario ${scenarioId} prompt strategies must share identical seeds`);
    }
  }
  for (const [index, trial] of trials.entries()) {
    if (!(report?.prompt_strategies ?? []).includes(trial.prompt_strategy)) {
      errors.push(`/trials/${index}/prompt_strategy is not declared by the report`);
    }
  }
  for (const [index, trial] of trials.entries()) errors.push(...semanticTrialErrors(trial).map((error) => `/trials/${index}${error}`));

  const recomputed = summarizeTrials(trials, expectedThresholds);
  if (canonicalJson(report?.summary) !== canonicalJson(recomputed)) errors.push("/summary does not match trials");
  const complete = recomputed.observed_trial_count === expectedBudget.expected_trial_count
    && recomputed.generated_count + recomputed.runtime_failure_count === expectedBudget.expected_trial_count
    && recomputed.human_reviewed_count === recomputed.generated_count;
  let expectedStatus = "awaiting_human_review";
  if (complete && report.phase === "prompt_diagnostic") {
    expectedStatus = "diagnostic_complete";
  } else if (complete) {
    expectedStatus = recomputed.human_pass_count >= expectedThresholds.minimum_human_pass_numerator
      && recomputed.severe_failure_count <= expectedThresholds.maximum_severe_failures
      && recomputed.scenario_floor_met
      ? "source_development_qualified"
      : "unqualified_for_category";
  }
  if (report?.quality_status !== expectedStatus) errors.push(`/quality_status must be ${expectedStatus}`);
  return errors;
}

function semanticTrialErrors(trial) {
  const errors = [];
  const generated = trial?.state !== "runtime_failed";
  if (generated && (trial.raw === null || trial.mastered === null)) errors.push(" generated trial requires raw and mastered artifacts");
  if (generated && trial.raw?.path === trial.mastered?.path) errors.push(" raw and mastered artifact paths must be distinct");
  if (!generated && (trial.raw !== null || trial.mastered !== null)) errors.push(" runtime_failed trial must not claim artifacts");
  if (!generated && trial.human_review !== null) errors.push(" runtime_failed trial must not claim human review");
  if (trial?.state === "reviewed" && trial.human_review === null) errors.push(" reviewed trial requires human_review");
  if (trial?.state !== "reviewed" && trial.human_review !== null) errors.push(" non-reviewed trial must not claim human_review");
  if (trial?.technical?.passed && trial.technical.failure_codes.length !== 0) errors.push(" technical pass must have no failure codes");
  if (!trial?.technical?.passed && trial?.technical?.failure_codes?.length === 0) errors.push(" technical failure requires at least one failure code");
  if (trial?.human_review) {
    const passed = humanReviewPassed(trial.human_review);
    if (passed && trial.human_review.rejection_codes.length !== 0) errors.push(" passing human review must not carry rejection codes");
    if (!passed && trial.human_review.rejection_codes.length === 0) errors.push(" failing human review requires rejection codes");
  }
  return errors;
}

function summarizeTrials(trials, thresholds) {
  const values = Array.isArray(trials) ? trials : [];
  const generated = values.filter((trial) => trial.state !== "runtime_failed");
  const reviewed = values.filter((trial) => trial.state === "reviewed" && trial.human_review !== null);
  const passed = reviewed.filter((trial) => humanReviewPassed(trial.human_review));
  const failed = reviewed.filter((trial) => !humanReviewPassed(trial.human_review));
  const scenarioIds = [...new Set(values.map((trial) => trial.scenario_id))];
  const scenarioFloorMet = scenarioIds.every((scenarioId) => passed.filter((trial) => trial.scenario_id === scenarioId).length >= thresholds.minimum_passes_per_scenario);
  return {
    expected_trial_count: thresholds.minimum_human_pass_denominator,
    observed_trial_count: values.length,
    generated_count: generated.length,
    runtime_failure_count: values.length - generated.length,
    technical_pass_count: generated.filter((trial) => trial.technical.passed).length,
    technical_rejection_count: generated.filter((trial) => !trial.technical.passed).length,
    human_reviewed_count: reviewed.length,
    human_pass_count: passed.length,
    human_fail_count: failed.length,
    severe_failure_count: reviewed.filter((trial) => trial.human_review.rejection_codes.some((code) => SEVERE_REJECTION_CODES.has(code))).length,
    machine_false_reassurance_count: failed.filter((trial) => trial.technical.passed).length,
    scenario_floor_met: scenarioFloorMet,
  };
}

function humanReviewPassed(review) {
  return review.recognizable_event
    && review.matches_design_spec
    && review.pleasant_and_safe
    && (review.usable_as_layer || review.usable_as_finished_effect)
    && review.commercial_readiness !== "not_ready";
}

function promptSegments(intent) {
  const temporal = intent.design.temporal;
  const material = intent.design.materials.join(", ");
  const energy = intent.design.energy_character ? `, ${intent.design.energy_character}` : "";
  return {
    core_source: intent.design.source,
    action: intent.design.action,
    material_or_energy: `${material}${energy}`,
    temporal_shape: `${temporal.onset}, ${temporal.body}, ${temporal.tail}`,
    perspective: intent.design.perspective,
    space: intent.design.space,
    recording_character: recordingCharacter(intent.category),
  };
}

function compilePositivePrompt(intent, strategy, segments) {
  if (strategy === "official_caption_short") {
    return `${segments.core_source}. ${segments.action}. ${segments.material_or_energy}. ${segments.recording_character}.`;
  }
  if (strategy === "structured_physical_event") {
    return `${segments.core_source}. ${segments.action}. Material or energy: ${segments.material_or_energy}. `
      + `Temporal shape: ${segments.temporal_shape}. Perspective: ${segments.perspective}. `
      + `Space: ${segments.space}. ${segments.recording_character}. `
      + `Recognition cues: ${intent.design.recognition_cues.join(", ")}.`;
  }
  return `One isolated ${intent.layer_roles[0]} layer only. ${segments.core_source}. ${segments.action}. `
    + `${segments.material_or_energy}. Temporal shape: ${segments.temporal_shape}. `
    + `${segments.perspective}. ${segments.space}. ${segments.recording_character}.`;
}

function recordingCharacter(category) {
  const values = {
    ui: "clean close dry game-interface recording with a controlled spectrum",
    action: "clean close action foley recording with a readable motion contour",
    skill: "clean isolated game-skill layer with no unrelated musical phrase",
    weapon: "clean isolated weapon-action recording with physical scale and no unrelated impact",
    impact: "clean isolated impact recording with readable transient body and decay",
    foley: "natural close foley recording with clear material detail",
    ambience: "natural coherent field recording with stable continuous background",
  };
  return values[category];
}

function capabilityTranslations(intent, capability) {
  const negativeSupported = capability.prompt.negative_prompt === "supported";
  return [
    {
      capability: "negative_prompt",
      source_value: intent.constraints.forbidden_artifacts.join(", "),
      provider_value: negativeSupported ? "compiled into provider negative prompt" : "not sent because provider declares no effect",
      status: negativeSupported ? "translated_explicitly" : "omitted_unsupported",
    },
    {
      capability: "duration",
      source_value: `${intent.design.temporal.target_ms} ms`,
      provider_value: `${capability.prompt.duration_control} duration control via verified runtime profile`,
      status: capability.prompt.duration_control === "exact" ? "preserved" : "translated_explicitly",
    },
    {
      capability: "layer_role",
      source_value: intent.layer_roles.join(", "),
      provider_value: "retained in prompt plan and human review contract",
      status: "preserved",
    },
  ];
}

function requireValidation(result, code, message) {
  if (!result.valid) throw new SfxProductionContractError(code, `${message}: ${result.errors.join("; ")}`, result);
}

function formatAjvErrors(errors = []) {
  return errors.map((error) => `${error.instancePath || "/"} ${error.message ?? "invalid"}`);
}

function sortCanonical(value) {
  if (Array.isArray(value)) return value.map(sortCanonical);
  if (value && typeof value === "object") {
    return Object.fromEntries(Object.keys(value).sort().map((key) => [key, sortCanonical(value[key])]));
  }
  if (typeof value === "number" && !Number.isFinite(value)) throw new TypeError("canonical JSON cannot contain non-finite numbers");
  return value;
}
