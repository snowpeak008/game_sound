import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdtempSync, readFileSync, rmdirSync, unlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  EXPECTED_BENCHMARKS,
  EXPECTED_BENCHMARK_COMMITMENTS,
  rehashBenchmarkSuite,
  sha256Canonical,
  validateBenchmarkSuite,
} from "../../tools/sfx/model-generated-sfx-benchmark-contract.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const json = (path) => JSON.parse(readFileSync(resolve(root, path), "utf8"));
const rawSha256 = (path) => createHash("sha256").update(readFileSync(resolve(root, path))).digest("hex");
const clone = (value) => structuredClone(value);

const paths = Object.freeze({
  suite: "schemas/sfx/qualification/model-generated-sfx-round-ab-benchmark-suite.v1.json",
  ui: "schemas/sfx/qualification/model-generated-sfx-ui-domain-plan.v1.json",
  magic: "schemas/sfx/qualification/model-generated-sfx-magic-domain-plan.v1.json",
  catalog: "schemas/sfx/qualification/system-interaction-slot-catalog.v1.json",
  profile: "schemas/sfx/qualification/system-interaction-required-profile.flagship-general.v1.json",
  dossier: "outputs/sfx-batch80/model-generated-sfx-phase-a-v1/phase-a-dossier.json",
});

const benchmarkSchema = json("schemas/sfx/model-generated-sfx-benchmark-suite.v1.schema.json");
const schemaItemIdentity = (index) =>
  Object.fromEntries(
    Object.entries(benchmarkSchema.properties.items.prefixItems[index].allOf[1].properties).map(([key, value]) => [
      key,
      value.const,
    ]),
  );

function authorities() {
  return {
    root,
    uiPlan: json(paths.ui),
    magicPlan: json(paths.magic),
    catalog: json(paths.catalog),
    requiredProfile: json(paths.profile),
  };
}

test("Batch 80 suite closes exact order, semantic bindings, hashes, and no-authority boundary", () => {
  const suite = json(paths.suite);
  const result = validateBenchmarkSuite(suite, authorities());
  assert.deepEqual(result, { valid: true, errors: [] });
  assert.deepEqual(
    suite.items.map((item) => [item.benchmarkId, item.domainId, item.taskId]),
    EXPECTED_BENCHMARKS,
  );
  for (const item of suite.items) {
    assert.equal(item.intentSha256, sha256Canonical(item.sfxBriefIntent));
    assert.equal(item.soundDesignSpecSha256, sha256Canonical(item.soundDesignSpec));
    assert.deepEqual(EXPECTED_BENCHMARK_COMMITMENTS[item.benchmarkId], {
      intentSha256: item.intentSha256,
      soundDesignSpecSha256: item.soundDesignSpecSha256,
    });
    assert.equal(Object.isFrozen(EXPECTED_BENCHMARK_COMMITMENTS[item.benchmarkId]), true);
    assert.deepEqual(item.authority, suite.authority);
  }
  assert.equal(Object.isFrozen(EXPECTED_BENCHMARK_COMMITMENTS), true);
  assert.equal(suite.items[0].catalogBinding.slotId, "select");
  assert.equal(suite.items[1].catalogBinding.slotId, "dismiss");
  assert.equal(suite.items[2].catalogBinding.slotId, "confirm_light");
  assert.equal(suite.items[3].catalogBinding, null);
  assert.equal(suite.items[3].catalogGapCode, "pure_error_slot_absent");
  assert.ok(suite.items.slice(4).every((item) => item.catalogBinding === null));
  assert.ok(suite.items.slice(4).every((item) => item.catalogGapCode === "non_system_skill_domain"));
});

test("Batch 80 fails closed on domain-plan swaps and rehashed magic semantic drift", () => {
  assert.deepEqual(
    Array.from({ length: 8 }, (_, index) => schemaItemIdentity(index)),
    EXPECTED_BENCHMARKS.map(([benchmarkId, domainId, taskId], index) => ({
      order: index + 1,
      benchmarkId,
      domainPlanId:
        domainId === "ui_system_interaction"
          ? "model_generated_sfx_ui_core4_v1"
          : "model_generated_sfx_magic_phase_primitives4_v1",
      domainId,
      taskId,
    })),
  );

  const swappedPlans = clone(json(paths.suite));
  [swappedPlans.items[0].domainPlanId, swappedPlans.items[4].domainPlanId] = [
    swappedPlans.items[4].domainPlanId,
    swappedPlans.items[0].domainPlanId,
  ];
  assert.ok(validateBenchmarkSuite(swappedPlans, authorities()).errors.some((error) => /domainPlanId/.test(error)));

  const rehashedMagicDrift = clone(json(paths.suite));
  const arcaneSpec = rehashedMagicDrift.items[4].soundDesignSpec;
  arcaneSpec.sourceObject = "single_summoned_stone_rune";
  arcaneSpec.materialIds = ["stone_grit", "low_arcane_energy", "dust"];
  arcaneSpec.profileEnvelope.profileId = "magic_stone_rune_summon_v1";
  arcaneSpec.profileEnvelope.themeId = "magic_stone_rune_summon_v1";
  rehashBenchmarkSuite(rehashedMagicDrift);
  const driftResult = validateBenchmarkSuite(rehashedMagicDrift, authorities());
  assert.equal(driftResult.valid, false);
  assert.ok(driftResult.errors.some((error) => /frozen sound-design-spec commitment/.test(error)));
});

test("Batch 80 rehash leaves schema-invalid suite bytes unchanged", () => {
  const cases = [
    ["unknown top-level field", (suite) => (suite.unexpectedBatch80Field = true)],
    ["unknown nested field", (suite) => (suite.items[0].catalogBinding.unexpectedNestedField = true)],
    ["wrong catalog id", (suite) => (suite.items[0].catalogBinding.catalogId = "wrong_catalog")],
    ["wrong catalog version", (suite) => (suite.items[0].catalogBinding.catalogVersion = "9.9.9")],
  ];
  const toolPath = resolve(root, "tools/sfx/model-generated-sfx-benchmark-contract.mjs");

  for (const [name, mutate] of cases) {
    const temporaryDirectory = mkdtempSync(join(tmpdir(), "timbre-batch80-rehash-"));
    const suitePath = join(temporaryDirectory, "invalid-suite.json");
    try {
      const suite = clone(json(paths.suite));
      mutate(suite);
      writeFileSync(suitePath, JSON.stringify(suite), "utf8");
      const before = readFileSync(suitePath);
      const result = spawnSync(process.execPath, [toolPath, "--rehash", suitePath], {
        cwd: root,
        encoding: "utf8",
      });
      assert.notEqual(result.status, 0, `${name} unexpectedly passed: ${result.stdout}`);
      assert.deepEqual(readFileSync(suitePath), before, `${name} mutated invalid source bytes`);
    } finally {
      if (existsSync(suitePath)) unlinkSync(suitePath);
      rmdirSync(temporaryDirectory);
    }
  }
});

test("Batch 80 fails closed on catalog aliases that change event meaning", () => {
  const cases = [
    [1, { catalogId: "system_interaction_default_28", catalogVersion: "1.0.0", slotId: "session_end" }, null],
    [2, { catalogId: "system_interaction_default_28", catalogVersion: "1.0.0", slotId: "action_commit" }, null],
    [3, { catalogId: "system_interaction_default_28", catalogVersion: "1.0.0", slotId: "error_blocked" }, null],
    [4, { catalogId: "system_interaction_default_28", catalogVersion: "1.0.0", slotId: "select" }, null],
  ];
  for (const [index, binding, gap] of cases) {
    const suite = json(paths.suite);
    suite.items[index].catalogBinding = binding;
    suite.items[index].catalogGapCode = gap;
    const result = validateBenchmarkSuite(suite, authorities());
    assert.equal(result.valid, false, `rebound item ${index} must fail`);
    assert.ok(result.errors.some((error) => /catalog|magic item|pure error/.test(error)));
  }
});

test("Batch 80 detects phase, content-hash, and hidden generation-control drift", () => {
  const gap = json(paths.suite);
  gap.items[0].soundDesignSpec.causalPhases[1].startMs += 1;
  rehashBenchmarkSuite(gap);
  assert.equal(validateBenchmarkSuite(gap, authorities()).valid, false);

  const staleHash = json(paths.suite);
  staleHash.items[0].sfxBriefIntent.outcome += " Changed.";
  assert.ok(validateBenchmarkSuite(staleHash, authorities()).errors.some((error) => /intentSha256/.test(error)));

  const hiddenSeed = json(paths.suite);
  hiddenSeed.items[0].soundDesignSpec.seed = 1234;
  assert.ok(validateBenchmarkSuite(hiddenSeed, authorities()).errors.some((error) => /additionalProperties \(seed\)/.test(error)));
});

test("Batch 80 dossier binds benchmark artifacts and records zero model/audio operations", () => {
  const dossier = json(paths.dossier);
  assert.deepEqual(dossier.operationCounters, {
    downloadCount: 0,
    modelInvocationCount: 0,
    generatedAudioCount: 0,
    trainingRunCount: 0,
    productionMutationCount: 0,
  });
  assert.equal(dossier.phaseStatus, "phase_a_complete_no_generation_authority");
  assert.ok(Object.values(dossier.authority).every((value) => value === false));
  for (const artifact of dossier.benchmarkArtifacts) {
    assert.equal(rawSha256(artifact.path), artifact.rawSha256);
  }
  assert.equal(rawSha256(dossier.sourcePlan.path), dossier.sourcePlan.rawSha256);
});
