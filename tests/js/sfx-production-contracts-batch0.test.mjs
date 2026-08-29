import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

import {
  SFX_PRODUCTION_CODES,
  SfxProductionContractError,
  buildSfxPromptPlan,
  buildSfxQualificationReport,
  canonicalSha256,
  loadSfxProductionSchemas,
  validateSfxProductionIntent,
  validateSfxPromptPlan,
  validateSfxProviderCapability,
  validateSfxQualificationReport,
} from "../../tools/sfx/sfx-production-contract.mjs";


const root = resolve(import.meta.dirname, "..", "..");
const SHA_A = "a".repeat(64);
const SHA_B = "b".repeat(64);
const SHA_C = "c".repeat(64);

function productionIntent(overrides = {}) {
  return {
    schema_version: "1.0.0",
    intent_id: "sfx-intent-ui-enter-01",
    event_key: "ui.system.enter",
    locale: "zh-CN",
    category: "ui",
    use_case: "one_shot",
    design: {
      source: "A compact two-note interface confirmation",
      action: "A gentle upward opening gesture played once",
      object: "Game system interface",
      materials: ["soft electronic tone", "warm muted bell"],
      energy_character: "calm and confident",
      temporal: {
        onset: "clean rounded onset",
        body: "two clearly separated rising notes",
        tail: "short controlled decay",
        target_ms: 900,
        loop: false,
      },
      perspective: "close centered interface perspective",
      space: "dry with only a very short refined room tail",
      desired_timbre: ["warm", "clear", "non-piercing"],
      recognition_cues: ["lower first note", "higher second note", "single enter gesture"],
    },
    constraints: {
      forbidden_artifacts: ["speech", "music bed", "harsh whistle", "repeated loop"],
      speech: "forbidden",
      music: "forbidden",
    },
    layer_roles: ["transient", "body", "tail"],
    mastering_profile: "ui_tonal_soft",
    human_review_required: true,
    ...overrides,
  };
}

function providerCapability({ qualifiedCategory = null, negativePrompt = "unsupported_no_effect" } = {}) {
  return {
    schema_version: "1.0.0",
    capability_id: "sa3-small-sfx-local-standard-v1",
    provider_id: "sfx.local.stable_audio_3_small_sfx",
    display_name: "Stable Audio 3 Small SFX local diagnostic provider",
    adapter_id: "sa3-small-sfx-posttrained-prompt-v1",
    locality: "local_offline",
    model: {
      pack_id: "stable-audio-3-small-sfx",
      revision: "ae12755283df9d62ca39a9b050a39a0b607b8c20",
      sha256: SHA_A,
    },
    runtime: {
      profile_id: "sa3-small-sfx-posttrained-standard-8step",
      revision: "9ae61a0ae72fb22c80caf00378c61882fff25921",
      sha256: SHA_B,
    },
    prompt: {
      positive_prompt: "supported",
      negative_prompt: negativePrompt,
      strategies: ["official_caption_short", "structured_physical_event", "isolated_layer"],
      duration_control: "approximate",
      deterministic_seed: "supported_internal_only",
    },
    runtime_control_owner: "verified_provider_profile",
    category_routes: ["ui", "action", "skill", "weapon", "impact", "foley", "ambience"].map((category) => ({
      category,
      status: category === qualifiedCategory ? "source_development_qualified" : "diagnostic_only",
      qualification_report_id: category === qualifiedCategory ? `qualification-${category}-01` : null,
      qualification_report_sha256: category === qualifiedCategory ? SHA_C : null,
    })),
    network_audio_allowed: false,
    no_implicit_provider_fallback: true,
  };
}

function artifact(path, sha = SHA_A) {
  return { path, sha256: sha, bytes: 144_044 };
}

function humanReview({ passed, rejectionCode = "noise_without_event" }) {
  return {
    reviewer_kind: "human",
    recognizable_event: passed,
    matches_design_spec: passed,
    pleasant_and_safe: passed,
    usable_as_layer: passed,
    usable_as_finished_effect: passed,
    commercial_readiness: passed ? "source_development_usable" : "not_ready",
    rejection_codes: passed ? [] : [rejectionCode],
    notes: passed ? "The event is recognizable and suitable for continued source development." : "The requested event is not present in the generated sound.",
  };
}

function reviewedTrial({ scenarioId, strategy, seed, passed = true, rejectionCode = "noise_without_event", technicalPassed = true }) {
  const trialId = `${scenarioId}-${strategy}-${seed}`;
  return {
    trial_id: trialId,
    scenario_id: scenarioId,
    prompt_strategy: strategy,
    seed,
    state: "reviewed",
    raw: artifact(`raw/${trialId}.wav`, SHA_A),
    mastered: artifact(`mastered/${trialId}.wav`, SHA_B),
    technical: {
      passed: technicalPassed,
      failure_codes: technicalPassed ? [] : ["body_ratio"],
    },
    human_review: humanReview({ passed, rejectionCode }),
  };
}

function diagnosticTrials() {
  const scenarios = ["ui-enter", "ui-exit"];
  const strategies = ["official_caption_short", "structured_physical_event"];
  const seeds = [9101, 9102, 9103];
  const trials = [];
  for (const scenarioId of scenarios) {
    for (const strategy of strategies) {
      for (const seed of seeds) {
        trials.push(reviewedTrial({
          scenarioId,
          strategy,
          seed,
          passed: strategy === "official_caption_short" && seed !== 9103,
        }));
      }
    }
  }
  return trials;
}

function qualificationTrials() {
  const trials = [];
  for (let scenario = 1; scenario <= 8; scenario += 1) {
    for (let seedIndex = 1; seedIndex <= 4; seedIndex += 1) {
      trials.push(reviewedTrial({
        scenarioId: `ui-case-${scenario}`,
        strategy: "official_caption_short",
        seed: 9200 + seedIndex,
        passed: seedIndex <= 3,
      }));
    }
  }
  return trials;
}

test("Batch 0 SFX production schemas strict-compile and accept the provider-neutral fixture", async () => {
  const schemas = await loadSfxProductionSchemas();
  for (const schema of Object.values(schemas)) {
    assert.doesNotThrow(() => new Ajv2020({ allErrors: true, strict: true }).compile(schema));
  }
  const intent = productionIntent();
  const capability = providerCapability();
  assert.equal(validateSfxProductionIntent(schemas.intent, intent).valid, true);
  const sharedFixture = JSON.parse(await readFile(resolve(root, "tests/fixtures/sfx/sfx-production-intent.valid.v1.json"), "utf8"));
  assert.deepEqual(sharedFixture, intent);
  assert.equal(validateSfxProductionIntent(schemas.intent, sharedFixture).valid, true);
  assert.equal(validateSfxProviderCapability(schemas.capability, capability).valid, true);
  const plan = buildSfxPromptPlan({
    intent,
    capability,
    strategy: "official_caption_short",
    seed: 9101,
    mode: "diagnostic",
    schemas,
  });
  assert.equal(validateSfxPromptPlan(schemas.promptPlan, plan, { intent, capability }).valid, true);
});

test("Batch 0 public intent rejects provider-native controls and malformed layer or loop semantics", async () => {
  const { intent: schema } = await loadSfxProductionSchemas();
  for (const mutate of [
    (value) => { value.seed = 17; },
    (value) => { value.steps = 50; },
    (value) => { value.cfg = 7; },
    (value) => { value.negative_prompt = "noise"; },
    (value) => { value.model_path = "model"; },
    (value) => { value.use_case = "isolated_layer"; },
    (value) => { value.use_case = "loop"; },
  ]) {
    const changed = structuredClone(productionIntent());
    mutate(changed);
    assert.equal(validateSfxProductionIntent(schema, changed).valid, false, JSON.stringify(changed));
  }
  const validLoop = productionIntent({
    category: "ambience",
    use_case: "loop",
    design: {
      ...productionIntent().design,
      temporal: { ...productionIntent().design.temporal, target_ms: 20_000, loop: true },
    },
    mastering_profile: "ambience_natural",
  });
  assert.equal(validateSfxProductionIntent(schema, validLoop).valid, true);
});

test("Batch 0 SA3 post-trained plan omits the ineffective negative prompt and hides runtime knobs", async () => {
  const schemas = await loadSfxProductionSchemas();
  const intent = productionIntent();
  const capability = providerCapability();
  const plan = buildSfxPromptPlan({
    intent,
    capability,
    strategy: "structured_physical_event",
    seed: 9102,
    mode: "diagnostic",
    schemas,
  });
  assert.deepEqual(plan.negative_prompt, {
    status: "omitted_unsupported_no_effect",
    text: null,
    source_constraints_preserved_in_review: true,
  });
  assert.equal(plan.runtime_binding.controls_owned_by, "verified_provider_profile");
  for (const forbidden of ["steps", "cfg", "sampler", "model_path", "checkpoint"]) {
    assert.equal(JSON.stringify(plan).includes(`\"${forbidden}\"`), false);
  }
  const forged = structuredClone(plan);
  forged.negative_prompt = {
    status: "compiled_supported",
    text: "speech, noise",
    source_constraints_preserved_in_review: true,
  };
  assert.equal(validateSfxPromptPlan(schemas.promptPlan, forged, { intent, capability }).valid, false);
});

test("Batch 0 category readiness is route-scoped and diagnostic authority cannot submit production", async () => {
  const schemas = await loadSfxProductionSchemas();
  const intent = productionIntent();
  assert.throws(
    () => buildSfxPromptPlan({
      intent,
      capability: providerCapability(),
      strategy: "official_caption_short",
      seed: 9101,
      mode: "production",
      schemas,
    }),
    (error) => error instanceof SfxProductionContractError && error.code === SFX_PRODUCTION_CODES.ROUTE_UNQUALIFIED,
  );
  const qualified = providerCapability({ qualifiedCategory: "ui" });
  assert.doesNotThrow(() => buildSfxPromptPlan({
    intent,
    capability: qualified,
    strategy: "official_caption_short",
    seed: 9101,
    mode: "production",
    schemas,
  }));
  const duplicate = structuredClone(qualified);
  duplicate.category_routes[1].category = "ui";
  assert.equal(validateSfxProviderCapability(schemas.capability, duplicate).valid, false);
});

test("Batch 0 diagnostic report keeps paired seeds exact and exposes machine false reassurance", async () => {
  const { qualification: schema } = await loadSfxProductionSchemas();
  const report = buildSfxQualificationReport({
    phase: "prompt_diagnostic",
    reportId: "diagnostic-ui-01",
    providerId: "sfx.local.stable_audio_3_small_sfx",
    capabilitySha256: SHA_A,
    modelSha256: SHA_B,
    runtimeSha256: SHA_C,
    category: "ui",
    promptStrategies: ["official_caption_short", "structured_physical_event"],
    trials: diagnosticTrials(),
    schema,
  });
  assert.equal(report.quality_status, "diagnostic_complete");
  assert.equal(report.summary.human_pass_count, 4);
  assert.equal(report.summary.human_fail_count, 8);
  assert.equal(report.summary.machine_false_reassurance_count, 8);
  assert.equal(report.automatic_approval, false);

  const unpaired = structuredClone(report);
  unpaired.trials.find((trial) => trial.prompt_strategy === "structured_physical_event").seed = 9999;
  unpaired.summary = report.summary;
  assert.equal(validateSfxQualificationReport(schema, unpaired).valid, false);

  const duplicateSeed = structuredClone(report);
  duplicateSeed.trials[1].seed = duplicateSeed.trials[0].seed;
  assert.equal(validateSfxQualificationReport(schema, duplicateSeed).valid, false);
});

test("Batch 0 qualification uses the frozen 32-item denominator and cannot hide a failed seed", async () => {
  const { qualification: schema } = await loadSfxProductionSchemas();
  const args = {
    phase: "category_qualification",
    reportId: "qualification-ui-01",
    providerId: "sfx.local.fixture",
    capabilitySha256: SHA_A,
    modelSha256: SHA_B,
    runtimeSha256: SHA_C,
    category: "ui",
    promptStrategies: ["official_caption_short"],
    trials: qualificationTrials(),
    schema,
  };
  const qualified = buildSfxQualificationReport(args);
  assert.equal(qualified.summary.human_pass_count, 24);
  assert.equal(qualified.summary.human_fail_count, 8);
  assert.equal(qualified.summary.scenario_floor_met, true);
  assert.equal(qualified.quality_status, "source_development_qualified");

  const twentyThree = qualificationTrials();
  twentyThree[0] = reviewedTrial({
    scenarioId: twentyThree[0].scenario_id,
    strategy: twentyThree[0].prompt_strategy,
    seed: twentyThree[0].seed,
    passed: false,
  });
  const rejected = buildSfxQualificationReport({ ...args, reportId: "qualification-ui-02", trials: twentyThree });
  assert.equal(rejected.summary.human_pass_count, 23);
  assert.equal(rejected.quality_status, "unqualified_for_category");

  const missing = structuredClone(qualified);
  missing.trials.pop();
  assert.equal(validateSfxQualificationReport(schema, missing).valid, false);
});

test("Batch 0 severe human failures and coordinated summary or status forgery fail closed", async () => {
  const { qualification: schema } = await loadSfxProductionSchemas();
  const trials = qualificationTrials();
  trials[3] = reviewedTrial({
    scenarioId: trials[3].scenario_id,
    strategy: trials[3].prompt_strategy,
    seed: trials[3].seed,
    passed: false,
    rejectionCode: "piercing_or_harsh",
  });
  const report = buildSfxQualificationReport({
    phase: "category_qualification",
    reportId: "qualification-ui-harsh",
    providerId: "sfx.local.fixture",
    capabilitySha256: SHA_A,
    modelSha256: SHA_B,
    runtimeSha256: SHA_C,
    category: "ui",
    promptStrategies: ["official_caption_short"],
    trials,
    schema,
  });
  assert.equal(report.summary.human_pass_count, 24);
  assert.equal(report.summary.severe_failure_count, 1);
  assert.equal(report.quality_status, "unqualified_for_category");

  for (const mutate of [
    (value) => { value.summary.severe_failure_count = 0; },
    (value) => { value.quality_status = "source_development_qualified"; },
    (value) => { value.automatic_approval = true; },
    (value) => { value.thresholds.minimum_human_pass_numerator = 1; },
  ]) {
    const forged = structuredClone(report);
    mutate(forged);
    assert.equal(validateSfxQualificationReport(schema, forged).valid, false);
  }
});

test("Batch 0 contract implementation has no model invocation network or process surface", async () => {
  const source = await readFile(resolve(root, "tools/sfx/sfx-production-contract.mjs"), "utf8");
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.equal(canonicalSha256(productionIntent()).length, 64);
});
