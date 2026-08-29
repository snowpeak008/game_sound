import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

import Ajv2020 from "ajv/dist/2020.js";

const repositoryRoot = resolve(fileURLToPath(new URL("../..", import.meta.url)));
const benchmarkSuiteSchema = JSON.parse(
  readFileSync(resolve(repositoryRoot, "schemas/sfx/model-generated-sfx-benchmark-suite.v1.schema.json"), "utf8"),
);
const validateBenchmarkSuiteSchema = new Ajv2020({ allErrors: true, strict: true }).compile(benchmarkSuiteSchema);

export const EXPECTED_BENCHMARKS = Object.freeze([
  Object.freeze(["ui_select_porcelain_v1", "ui_system_interaction", "select"]),
  Object.freeze(["ui_dismiss_porcelain_v1", "ui_system_interaction", "dismiss"]),
  Object.freeze(["ui_confirm_light_porcelain_v1", "ui_system_interaction", "confirm"]),
  Object.freeze(["ui_error_porcelain_v1", "ui_system_interaction", "error"]),
  Object.freeze(["magic_arcane_crystal_charge_release_impact_v1", "game_magic_skill", "charge_release_impact"]),
  Object.freeze(["magic_firebolt_launch_travel_impact_v1", "game_magic_skill", "launch_travel_impact"]),
  Object.freeze(["magic_glass_energy_shield_activation_sustain_collapse_v1", "game_magic_skill", "activation_sustain_collapse"]),
  Object.freeze(["magic_stone_rune_summon_materialize_decay_v1", "game_magic_skill", "summon_materialize_decay"]),
]);

export const EXPECTED_BENCHMARK_COMMITMENTS = Object.freeze({
  ui_select_porcelain_v1: Object.freeze({
    intentSha256: "4895e2dd81023c8533bbeb7b08ee20b6fc76aee9f27045b767d7086d76648aea",
    soundDesignSpecSha256: "063b4e9052e4317b79b048f4b8c4849a06bbba92555d005f97043e4959745686",
  }),
  ui_dismiss_porcelain_v1: Object.freeze({
    intentSha256: "7c819b3df7d67556c4b4694d156f4603df55eb55c04c36c1e8f0d997896b8daa",
    soundDesignSpecSha256: "27b499edfa377bcf7a3d2cd8ef3c42a3d7630e97aa7415037609ceeb66cda03a",
  }),
  ui_confirm_light_porcelain_v1: Object.freeze({
    intentSha256: "513a8501f6c58029a9fa9b82375837e262cc529c0f3907641943d1d07ce10b98",
    soundDesignSpecSha256: "3212d3362dbb32090e0a3456d2efb95930286d7e3cbf91dbeeae9912b696eb99",
  }),
  ui_error_porcelain_v1: Object.freeze({
    intentSha256: "f1d2aa073aea39dd818c2f1494fcd46c37269cbcc613c1ad8d13c2cef7dcdaf8",
    soundDesignSpecSha256: "86cfaa818cee0606916ae3a0148b184b35dacf39f598c9f8433278d2bd133e8d",
  }),
  magic_arcane_crystal_charge_release_impact_v1: Object.freeze({
    intentSha256: "e5a9b1327d5aa47862b2e770f6c9f62be83f81953a69142af784e5c0ca74780f",
    soundDesignSpecSha256: "4a3ad1512a5c30bc457e3299e851580d77f29644b2f6e18e94c5d42cbc447287",
  }),
  magic_firebolt_launch_travel_impact_v1: Object.freeze({
    intentSha256: "0d610bef5d1de91ac09b4760407e60cccd667971d8d9f83c2a7b89ff75fb154e",
    soundDesignSpecSha256: "cdcd3fd167d70138fae95e0813f01c7d2b4399360c753411d4032e071710cb71",
  }),
  magic_glass_energy_shield_activation_sustain_collapse_v1: Object.freeze({
    intentSha256: "90ea4b9dc02eec8667997237297424f36a1e53487503e5e0df320ed976a216c3",
    soundDesignSpecSha256: "4092faea6bb936393dbf3c2f28b07b0ae6f9f26a30d44a1fd98934128d93accd",
  }),
  magic_stone_rune_summon_materialize_decay_v1: Object.freeze({
    intentSha256: "c9fd876643e62eb13eb905452f41f053d941871683daee24b70831f8179f3eec",
    soundDesignSpecSha256: "02b1a38f534695cde80fdab83e6d7e197f252f7631b537c0a64695a21e353cf3",
  }),
});

const EXPECTED_DOMAIN_PLANS = Object.freeze({
  ui_system_interaction: "model_generated_sfx_ui_core4_v1",
  game_magic_skill: "model_generated_sfx_magic_phase_primitives4_v1",
});

const EXPECTED_UI_BINDINGS = Object.freeze({
  select: "select",
  dismiss: "dismiss",
  confirm: "confirm_light",
});

const FORBIDDEN_GENERATION_KEYS = new Set([
  "prompt",
  "negativePrompt",
  "negative_prompt",
  "seed",
  "modelId",
  "modelIdentity",
  "providerId",
  "audioFile",
  "outputPath",
]);

export function canonicalJson(value) {
  if (value === null || typeof value !== "object") return JSON.stringify(value);
  if (Array.isArray(value)) return `[${value.map((entry) => canonicalJson(entry)).join(",")}]`;
  return `{${Object.keys(value)
    .sort()
    .map((key) => `${JSON.stringify(key)}:${canonicalJson(value[key])}`)
    .join(",")}}`;
}

export function sha256Canonical(value) {
  return createHash("sha256").update(canonicalJson(value), "utf8").digest("hex");
}

export function sha256Bytes(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

export function rehashBenchmarkSuite(suite) {
  for (const item of suite.items ?? []) {
    item.intentSha256 = sha256Canonical(item.sfxBriefIntent);
    item.soundDesignSpecSha256 = sha256Canonical(item.soundDesignSpec);
  }
  return suite;
}

export function validateBenchmarkSuite(suite, authorities) {
  const errors = schemaErrors(validateBenchmarkSuiteSchema, suite);
  if (errors.length) return { valid: false, errors };
  if (suite?.contract !== "timbre_model_generated_sfx_benchmark_suite_v1") {
    errors.push("suite contract mismatch");
  }
  if (suite?.suiteId !== "model_generated_sfx_round_ab_core8_v1") {
    errors.push("suite id mismatch");
  }
  validateFalseAuthority(suite?.authority, "suite.authority", errors);
  if (suite?.seedPolicy?.providerSpecificMappingStatus !== "deferred_until_exact_closures_and_batch_b_contract") {
    errors.push("provider-specific seed mapping must remain deferred to Batch B exact closures");
  }
  if (suite?.seedPolicy?.mappingAuthority !== false) errors.push("seed mapping authority must be false");

  if (!Array.isArray(suite?.items) || suite.items.length !== EXPECTED_BENCHMARKS.length) {
    errors.push("suite must contain exactly eight items");
  } else {
    const ids = new Set();
    suite.items.forEach((item, index) => {
      const [expectedId, expectedDomain, expectedTask] = EXPECTED_BENCHMARKS[index];
      const path = `items[${index}]`;
      if (item.order !== index + 1) errors.push(`${path}.order mismatch`);
      if (item.benchmarkId !== expectedId) errors.push(`${path}.benchmarkId mismatch`);
      if (item.domainId !== expectedDomain) errors.push(`${path}.domainId mismatch`);
      if (item.taskId !== expectedTask) errors.push(`${path}.taskId mismatch`);
      if (item.domainPlanId !== EXPECTED_DOMAIN_PLANS[expectedDomain]) errors.push(`${path}.domainPlanId mismatch`);
      if (ids.has(item.benchmarkId)) errors.push(`${path}.benchmarkId duplicated`);
      ids.add(item.benchmarkId);
      if (item.providerNeutral !== true) errors.push(`${path}.providerNeutral must be true`);
      validateFalseAuthority(item.authority, `${path}.authority`, errors);
      const actualIntentSha256 = sha256Canonical(item.sfxBriefIntent);
      const actualSoundDesignSpecSha256 = sha256Canonical(item.soundDesignSpec);
      const commitment = EXPECTED_BENCHMARK_COMMITMENTS[expectedId];
      if (item.intentSha256 !== actualIntentSha256) errors.push(`${path}.intentSha256 mismatch`);
      if (item.soundDesignSpecSha256 !== actualSoundDesignSpecSha256) {
        errors.push(`${path}.soundDesignSpecSha256 mismatch`);
      }
      if (actualIntentSha256 !== commitment.intentSha256) errors.push(`${path}.frozen intent commitment mismatch`);
      if (actualSoundDesignSpecSha256 !== commitment.soundDesignSpecSha256) {
        errors.push(`${path}.frozen sound-design-spec commitment mismatch`);
      }
      validateSpec(item, path, errors);
      validateCatalogBinding(item, path, errors);
    });
  }

  findForbiddenKeys(suite, "suite", errors);
  validateAuthorities(suite, authorities, errors);
  return { valid: errors.length === 0, errors };
}

export function assertBenchmarkSuiteValid(suite, authorities) {
  const result = validateBenchmarkSuite(suite, authorities);
  if (!result.valid) throw new Error(`model-generated SFX benchmark invalid: ${result.errors.join("; ")}`);
  return suite;
}

function validateSpec(item, path, errors) {
  const spec = item.soundDesignSpec;
  if (!spec || typeof spec !== "object") {
    errors.push(`${path}.soundDesignSpec missing`);
    return;
  }
  const duration = spec.durationMs ?? {};
  if (!(duration.minimum <= duration.target && duration.target <= duration.maximum)) {
    errors.push(`${path}.duration must satisfy minimum <= target <= maximum`);
  }
  const phases = spec.causalPhases;
  if (!Array.isArray(phases) || phases.length < 2) {
    errors.push(`${path}.causalPhases must contain at least two phases`);
    return;
  }
  let cursor = 0;
  const phaseIds = new Set();
  for (const [phaseIndex, phase] of phases.entries()) {
    if (phase.startMs !== cursor) errors.push(`${path}.causalPhases[${phaseIndex}] is not contiguous`);
    if (!(phase.endMs > phase.startMs)) errors.push(`${path}.causalPhases[${phaseIndex}] has invalid bounds`);
    if (phaseIds.has(phase.phaseId)) errors.push(`${path}.causalPhases phaseId duplicated`);
    phaseIds.add(phase.phaseId);
    cursor = phase.endMs;
  }
  if (cursor !== duration.target) errors.push(`${path}.causalPhases must end at target duration`);
  if (!Array.isArray(spec.successCriteria) || spec.successCriteria.length < 3) {
    errors.push(`${path}.successCriteria incomplete`);
  }
  if (!Array.isArray(spec.forbiddenInterpretations) || spec.forbiddenInterpretations.length < 2) {
    errors.push(`${path}.forbiddenInterpretations incomplete`);
  }
  if (item.domainId === "ui_system_interaction") {
    if (duration.minimum < 100 || duration.maximum > 800) errors.push(`${path}.UI duration out of domain bounds`);
    if (spec.sourceObject !== "small_damped_glazed_porcelain_ui_tile") errors.push(`${path}.UI source object drift`);
    if (spec.profileEnvelope?.profileId !== "ui_damped_porcelain_microinteraction_v1") {
      errors.push(`${path}.UI profile drift`);
    }
    if (spec.profileEnvelope?.themeId !== "damped_porcelain_ui") errors.push(`${path}.UI theme drift`);
    if (!spec.materialIds?.includes("glazed_porcelain") || !spec.materialIds?.includes("internal_felt_damping")) {
      errors.push(`${path}.UI materials drift`);
    }
  } else if (duration.minimum < 1000 || duration.maximum > 5000) {
    errors.push(`${path}.magic duration out of domain bounds`);
  }
}

function validateCatalogBinding(item, path, errors) {
  if (item.domainId === "game_magic_skill") {
    if (item.catalogBinding !== null || item.catalogGapCode !== "non_system_skill_domain") {
      errors.push(`${path}.magic item must not bind the system catalog`);
    }
    return;
  }
  if (item.taskId === "error") {
    if (item.catalogBinding !== null || item.catalogGapCode !== "pure_error_slot_absent") {
      errors.push(`${path}.pure error must remain an explicit catalog gap`);
    }
    return;
  }
  const expectedSlot = EXPECTED_UI_BINDINGS[item.taskId];
  if (item.catalogBinding?.slotId !== expectedSlot || item.catalogGapCode !== null) {
    errors.push(`${path}.catalog binding mismatch`);
  }
}

function validateFalseAuthority(authority, path, errors) {
  for (const field of [
    "generationAuthorized",
    "trainingAuthorized",
    "qualificationGranted",
    "productionReachable",
    "productionReady",
  ]) {
    if (authority?.[field] !== false) errors.push(`${path}.${field} must be false`);
  }
}

function schemaErrors(validate, value) {
  if (validate(value)) return [];
  return (validate.errors ?? []).map(
    ({ instancePath, keyword, message, params }) =>
      `schema ${instancePath || "/"} ${keyword}${params?.additionalProperty ? ` (${params.additionalProperty})` : ""}: ${message}`,
  );
}

function findForbiddenKeys(value, path, errors) {
  if (Array.isArray(value)) {
    value.forEach((entry, index) => findForbiddenKeys(entry, `${path}[${index}]`, errors));
    return;
  }
  if (!value || typeof value !== "object") return;
  for (const [key, entry] of Object.entries(value)) {
    if (FORBIDDEN_GENERATION_KEYS.has(key)) errors.push(`${path}.${key} is forbidden in the Batch A benchmark`);
    findForbiddenKeys(entry, `${path}.${key}`, errors);
  }
}

function validateAuthorities(suite, authorities, errors) {
  if (!authorities) return;
  const { root, uiPlan, magicPlan, catalog, requiredProfile } = authorities;
  const expectedDomainPlans = [
    ["model_generated_sfx_ui_core4_v1", uiPlan],
    ["model_generated_sfx_magic_phase_primitives4_v1", magicPlan],
  ];
  expectedDomainPlans.forEach(([id, plan], index) => {
    const ref = suite.domainPlans?.[index];
    if (ref?.domainPlanId !== id) errors.push(`domainPlans[${index}] identity mismatch`);
    if (plan?.domainPlanId !== id) errors.push(`loaded domain plan ${id} mismatch`);
    if (root && ref?.path && sha256Bytes(readFileSync(resolve(root, ref.path))) !== ref.rawSha256) {
      errors.push(`domainPlans[${index}] raw SHA mismatch`);
    }
    validateFalseAuthority(plan?.authority, `${id}.authority`, errors);
  });
  if (catalog?.catalogId !== suite.catalogAuthority?.catalogId || catalog?.catalogVersion !== "1.0.0") {
    errors.push("catalog authority identity mismatch");
  }
  if (catalog?.frozenSlotsSha256 !== suite.catalogAuthority?.frozenSlotsSha256) {
    errors.push("catalog frozenSlotsSha256 mismatch");
  }
  if (root && sha256Bytes(readFileSync(resolve(root, suite.catalogAuthority.path))) !== suite.catalogAuthority.rawSha256) {
    errors.push("catalog raw SHA mismatch");
  }
  if (requiredProfile?.profileId !== suite.requiredProfileAuthority?.profileId) {
    errors.push("required profile identity mismatch");
  }
  if (root && sha256Bytes(readFileSync(resolve(root, suite.requiredProfileAuthority.path))) !== suite.requiredProfileAuthority.rawSha256) {
    errors.push("required profile raw SHA mismatch");
  }
  const slotIds = new Set((catalog?.slots ?? []).map((slot) => slot.slotId));
  for (const slotId of Object.values(EXPECTED_UI_BINDINGS)) {
    if (!slotIds.has(slotId)) errors.push(`catalog missing expected slot ${slotId}`);
  }
}

function loadJson(path) {
  return JSON.parse(readFileSync(path, "utf8"));
}

function defaultPaths() {
  return {
    root: repositoryRoot,
    suitePath: resolve(repositoryRoot, "schemas/sfx/qualification/model-generated-sfx-round-ab-benchmark-suite.v1.json"),
    uiPath: resolve(repositoryRoot, "schemas/sfx/qualification/model-generated-sfx-ui-domain-plan.v1.json"),
    magicPath: resolve(repositoryRoot, "schemas/sfx/qualification/model-generated-sfx-magic-domain-plan.v1.json"),
    catalogPath: resolve(repositoryRoot, "schemas/sfx/qualification/system-interaction-slot-catalog.v1.json"),
    profilePath: resolve(repositoryRoot, "schemas/sfx/qualification/system-interaction-required-profile.flagship-general.v1.json"),
  };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const mode = process.argv[2] ?? "--verify";
  const paths = defaultPaths();
  const suitePath = process.argv[3] ? resolve(process.argv[3]) : paths.suitePath;
  const suite = loadJson(suitePath);
  const authorities = {
    root: paths.root,
    uiPlan: loadJson(paths.uiPath),
    magicPlan: loadJson(paths.magicPath),
    catalog: loadJson(paths.catalogPath),
    requiredProfile: loadJson(paths.profilePath),
  };
  if (mode === "--rehash") {
    rehashBenchmarkSuite(suite);
    assertBenchmarkSuiteValid(suite, authorities);
    writeFileSync(suitePath, `${JSON.stringify(suite, null, 2)}\n`, "utf8");
  } else if (mode !== "--verify") {
    throw new Error(`unsupported mode ${mode}`);
  } else {
    assertBenchmarkSuiteValid(suite, authorities);
  }
  process.stdout.write(`${JSON.stringify({ valid: true, suiteId: suite.suiteId, itemCount: suite.items.length })}\n`);
}
