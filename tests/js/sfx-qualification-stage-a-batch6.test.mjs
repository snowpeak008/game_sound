import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";
import Ajv2020 from "ajv/dist/2020.js";

const root = resolve(import.meta.dirname, "..", "..");
const loadJson = async (path) => JSON.parse(await readFile(resolve(root, path), "utf8"));
const clone = (value) => structuredClone(value);
const canonicalJson = (value) => {
  if (value === null) return "null";
  if (typeof value === "string") return JSON.stringify(value);
  if (typeof value === "number" || typeof value === "boolean") return String(value);
  if (Array.isArray(value)) return `[${value.map(canonicalJson).join(",")}]`;
  return `{${Object.keys(value).sort().map((key) => `${JSON.stringify(key)}:${canonicalJson(value[key])}`).join(",")}}`;
};
const sha256 = (value) => createHash("sha256").update(canonicalJson(value)).digest("hex");

function compileStageAPlan(suite) {
  const frozenSeeds = [104729, 130363, 155921];
  let ordinal = 0;
  const trials = [];
  for (const { category, scenarios } of suite.categories) {
    for (const { scenario_id, intent } of scenarios) {
      for (const prompt_strategy of suite.prompt_strategies) {
        for (const seed of frozenSeeds) {
          ordinal += 1;
          trials.push({
            trial_id: `stage-a-trial-${String(ordinal).padStart(2, "0")}`,
            ordinal, category, scenario_id, intent_sha256: sha256(intent), prompt_strategy, seed,
            qualification_granted: false,
          });
        }
      }
    }
  }
  return {
    schema_version: "1.0.0", plan_id: "sfx-stage-a-core-plan-v1", suite_id: suite.suite_id,
    suite_sha256: sha256(suite), frozen_seed_set_id: suite.frozen_seed_set_id,
    prompt_strategies: suite.prompt_strategies, frozen_seeds: frozenSeeds,
    expected_trial_count: 48, allow_seed_extension: false, trials,
    real_run_authorized: false, qualification_granted: false,
  };
}

function publicPreparation(suite, plan) {
  return {
    schema_version: "1.0.0", suite_id: suite.suite_id, suite_sha256: sha256(suite),
    plan_id: plan.plan_id, plan_sha256: sha256(plan),
    categories: suite.categories.map(({ category, scenarios }) => ({
      category, scenario_ids: scenarios.map(({ scenario_id }) => scenario_id),
      scenario_count: 2, trial_count: 12,
    })),
    strategy_count: 2, seed_count: 3, expected_trial_count: 48,
    blocker_codes: ["SFX_STAGE_A_REAL_RUN_NOT_AUTHORIZED", "SFX_STAGE_A_HUMAN_REVIEW_PENDING"],
    real_run_authorized: false, qualification_granted: false,
  };
}

async function suiteValidator() {
  const [intentSchema, suiteSchema] = await Promise.all([
    loadJson("schemas/sfx/sfx-production-intent.v1.schema.json"),
    loadJson("schemas/sfx/sfx-stage-a-suite.v1.schema.json"),
  ]);
  const ajv = new Ajv2020({ allErrors: true, strict: true });
  ajv.addSchema(intentSchema);
  return ajv.compile(suiteSchema);
}

test("Batch 6 Stage A suite is an exact offline 48-trial diagnostic matrix", async () => {
  const [suite, validate] = await Promise.all([
    loadJson("schemas/sfx/qualification/stage-a-core-suite.v1.json"),
    suiteValidator(),
  ]);
  assert.equal(validate(suite), true, JSON.stringify(validate.errors));
  assert.deepEqual(suite.categories.map(({ category }) => category), ["ui", "impact", "foley", "ambience"]);
  assert.deepEqual(suite.categories.map(({ scenarios }) => scenarios.length), [2, 2, 2, 2]);
  assert.deepEqual(suite.prompt_strategies, ["official_caption_short", "structured_physical_event"]);
  assert.equal(suite.seed_count, 3);
  assert.equal(suite.expected_trial_count, 48);
  assert.equal(suite.allow_seed_extension, false);
  assert.equal(suite.qualification_granted, false);
  assert.equal(new Set(suite.categories.flatMap(({ scenarios }) => scenarios.map(({ scenario_id }) => scenario_id))).size, 8);
  assert.equal(sha256(suite), "ab70800fd7dbaffc57599f80e742c0d8fe6ce6d2f12001ded2cbb16babbdd321");
});

test("Batch 6 Stage A suite schema rejects drift, extension, and authority escalation", async () => {
  const [suite, validate] = await Promise.all([
    loadJson("schemas/sfx/qualification/stage-a-core-suite.v1.json"),
    suiteValidator(),
  ]);
  const mutations = [];
  const reordered = clone(suite); reordered.categories.reverse(); mutations.push(reordered);
  const extraScenario = clone(suite); extraScenario.categories[0].scenarios.push(clone(extraScenario.categories[0].scenarios[0])); mutations.push(extraScenario);
  const extraStrategy = clone(suite); extraStrategy.prompt_strategies.push("isolated_layer"); mutations.push(extraStrategy);
  const seedExtension = clone(suite); seedExtension.allow_seed_extension = true; mutations.push(seedExtension);
  const qualification = clone(suite); qualification.qualification_granted = true; mutations.push(qualification);
  const suiteId = clone(suite); suiteId.suite_id = "replacement-suite"; mutations.push(suiteId);
  const seedSetId = clone(suite); seedSetId.frozen_seed_set_id = "replacement-seeds"; mutations.push(seedSetId);
  const unknown = clone(suite); unknown.provider_id = "forbidden"; mutations.push(unknown);
  const loopDrift = clone(suite); loopDrift.categories[3].scenarios[0].intent.design.temporal.loop = false; mutations.push(loopDrift);
  const duplicateScenarioId = clone(suite); duplicateScenarioId.categories[0].scenarios[1].scenario_id = duplicateScenarioId.categories[0].scenarios[0].scenario_id; mutations.push(duplicateScenarioId);
  const duplicateIntent = clone(suite); duplicateIntent.categories[0].scenarios[1].intent = clone(duplicateIntent.categories[0].scenarios[0].intent); mutations.push(duplicateIntent);
  for (const mutation of mutations) assert.equal(validate(mutation), false, JSON.stringify(mutation));
});

test("Batch 6 freezes strict internal-plan and public-preparation contracts", async () => {
  const [planSchema, preparationSchema, suite, rust] = await Promise.all([
    loadJson("schemas/sfx/sfx-stage-a-plan.v1.schema.json"),
    loadJson("schemas/sfx/sfx-stage-a-preparation.v1.schema.json"),
    loadJson("schemas/sfx/qualification/stage-a-core-suite.v1.json"),
    readFile(resolve(root, "crates/application/src/sfx_qualification.rs"), "utf8"),
  ]);
  const ajv = new Ajv2020({ allErrors: true, strict: true });
  const validatePlan = ajv.compile(planSchema);
  const validatePreparation = ajv.compile(preparationSchema);
  assert.deepEqual(planSchema.properties.frozen_seeds.prefixItems.map(({ const: value }) => value), [104729, 130363, 155921]);
  assert.equal(planSchema.properties.trials.minItems, 48);
  assert.equal(planSchema.properties.trials.maxItems, 48);
  assert.equal(preparationSchema.properties.expected_trial_count.const, 48);
  assert.equal(preparationSchema.properties.real_run_authorized.const, false);
  assert.equal(preparationSchema.properties.qualification_granted.const, false);
  const plan = compileStageAPlan(suite);
  assert.equal(validatePlan(plan), true, JSON.stringify(validatePlan.errors));
  assert.equal(sha256(plan), "8bf337debed8548dff8915755713274cea8193c2ac3c95c291b4b51c80024efb");
  for (const mutation of [
    (() => { const value = clone(plan); [value.trials[0], value.trials[1]] = [value.trials[1], value.trials[0]]; return value; })(),
    (() => { const value = clone(plan); value.trials[0] = clone(value.trials[1]); return value; })(),
    (() => { const value = clone(plan); value.trials[0].seed = 999983; return value; })(),
    (() => { const value = clone(plan); value.plan_id = "replacement-plan"; return value; })(),
    (() => { const value = clone(plan); value.suite_id = "replacement-suite"; return value; })(),
    (() => { const value = clone(plan); value.frozen_seed_set_id = "replacement-seeds"; return value; })(),
    (() => { const value = clone(plan); value.suite_sha256 = "f".repeat(64); return value; })(),
    (() => { const value = clone(plan); value.trials[0].intent_sha256 = "f".repeat(64); return value; })(),
    (() => { const value = clone(plan); value.real_run_authorized = true; return value; })(),
  ]) assert.equal(validatePlan(mutation), false);
  const preparation = publicPreparation(suite, plan);
  assert.equal(validatePreparation(preparation), true, JSON.stringify(validatePreparation.errors));
  for (const mutation of [
    (() => { const value = clone(preparation); value.categories.reverse(); return value; })(),
    (() => { const value = clone(preparation); value.categories[0].scenario_ids.pop(); return value; })(),
    (() => { const value = clone(preparation); value.seed = 104729; return value; })(),
    (() => { const value = clone(preparation); value.suite_sha256 = "f".repeat(64); return value; })(),
    (() => { const value = clone(preparation); value.plan_sha256 = "f".repeat(64); return value; })(),
    (() => { const value = clone(preparation); delete value.plan_sha256; return value; })(),
    (() => { const value = clone(preparation); value.real_run_authorized = true; return value; })(),
    (() => { const value = clone(preparation); value.qualification_granted = null; return value; })(),
  ]) assert.equal(validatePreparation(mutation), false);
  for (const privateName of ["frozen_seeds", "seed", "provider_id", "model", "runtime", "path", "prompt"]) {
    assert.equal(JSON.stringify(preparationSchema).includes(`\"${privateName}\"`), false, privateName);
  }
  assert.match(rust, /No model, GPU, filesystem output, evidence, route, or qualification state is touched/u);
  assert.doesNotMatch(rust, /fn (?:start|run|execute)_stage_a/u);
});

test("Batch 6 exposes preparation as read-only Desktop IPC and MCP state", async () => {
  const [contracts, ipc, panel, tauri, build, capability, mcp] = await Promise.all([
    readFile(resolve(root, "apps/desktop/src/sfx-production/contracts.ts"), "utf8"),
    readFile(resolve(root, "apps/desktop/src/sfx-production/ipc.ts"), "utf8"),
    readFile(resolve(root, "apps/desktop/src/sfx-production/SfxProductionPanel.tsx"), "utf8"),
    readFile(resolve(root, "apps/desktop/src-tauri/src/lib.rs"), "utf8"),
    readFile(resolve(root, "apps/desktop/src-tauri/build.rs"), "utf8"),
    readFile(resolve(root, "apps/desktop/src-tauri/capabilities/default.json"), "utf8"),
    readFile(resolve(root, "crates/mcp-server/src/lib.rs"), "utf8"),
  ]);
  for (const source of [ipc, tauri, build, mcp]) assert.match(source, /get_sfx_stage_a_preparation/u);
  assert.match(capability, /allow-get-sfx-stage-a-preparation/u);
  assert.match(contracts, /readonly expectedTrialCount: 48/u);
  assert.match(contracts, /readonly realRunAuthorized: false/u);
  assert.match(contracts, /readonly qualificationGranted: false/u);
  assert.match(panel, /Stage A 离线准备/u);
  assert.match(panel, /未授权真实运行/u);
  for (const source of [ipc, panel, mcp]) {
    assert.doesNotMatch(source, /(?:start|run|execute)_sfx_stage_a/u);
  }
});
