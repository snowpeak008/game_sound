import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import test from "node:test";

import {
  buildBlindPreReviewPackage,
  compileProviderPrompt,
  deriveCodecGatePass,
  deriveProviderSeed,
  scopeTasks,
  validatePhaseCDocuments,
} from "../../tools/sfx/model-generated-sfx-phase-c-contract.mjs";
import {
  parseStrictJson,
  sha256Canonical,
  sha256Raw,
} from "../../tools/sfx/model-generated-sfx-phase-b-contract.mjs";

const root = resolve(import.meta.dirname, "../..");
const outputDirectory = resolve(
  root,
  "outputs/sfx-batch82/model-generated-sfx-phase-c-v1",
);
const load = (path) => parseStrictJson(readFileSync(resolve(root, path)));
const loadOutput = (name) => parseStrictJson(readFileSync(resolve(outputDirectory, name)));
const clone = (value) => structuredClone(value);

function documents() {
  return {
    providerProjection: loadOutput("provider-projection.json"),
    codecGatePlan: loadOutput("codec-gate-plan.json"),
    holdoutLifecycle: loadOutput("holdout-lifecycle.json"),
    readiness: loadOutput("phase-c-readiness.json"),
    directory: outputDirectory,
  };
}

function codecReview(overrides = {}) {
  return {
    contract: "timbre_model_generated_sfx_codec_human_review_v1",
    reviewId: "codec_review_test_v1",
    codecGatePlanSha256: "1".repeat(64),
    providerId: "sa3_medium_post_trained",
    scopeId: "ui_core4_v1",
    reviewerId: "human_reviewer",
    reviewedAtUtc: "2026-08-25T09:00:00Z",
    pairs: Array.from({ length: 8 }, (_, index) => ({
      pairId: `codec_pair_${index + 1}`,
      sourceWavSha256: (index + 1).toString(16).repeat(64).slice(0, 64),
      reconstructionWavSha256: (index + 9).toString(16).repeat(64).slice(0, 64),
      sourceIdentityPreserved: true,
      temporalEnvelopePreserved: true,
      materialOrPhasePreserved: true,
      noNewArtifact: true,
      comfort: true,
      qualityTier: "solid",
      decisionConfidence: "high",
      notes: `synthetic schema test pair ${index + 1}`,
    })),
    humanReviewComplete: true,
    trainingQualificationGranted: false,
    productionQualificationGranted: false,
    ...overrides,
  };
}

test("Batch 82 checked-in Phase C documents close exact schemas and file evidence", () => {
  assert.deepEqual(validatePhaseCDocuments(documents()), { valid: true, errors: [] });
});

test("provider compiler and all 80 provider-specific seeds are deterministic", () => {
  const docs = documents();
  const suite = load(
    "schemas/sfx/qualification/model-generated-sfx-round-ab-benchmark-suite.v1.json",
  );
  assert.equal(docs.providerProjection.compiledPrompts.length, 16);
  assert.equal(docs.providerProjection.seedMappings.length, 80);
  for (const provider of docs.providerProjection.providers) {
    const prompts = docs.providerProjection.compiledPrompts.filter(
      (entry) => entry.providerId === provider.providerId,
    );
    assert.deepEqual(
      prompts.map((entry) => entry.benchmarkId),
      suite.items.map((item) => item.benchmarkId),
    );
    prompts.forEach((entry, index) => {
      const expected = compileProviderPrompt(suite.items[index]);
      assert.equal(entry.prompt, expected);
      assert.equal(
        entry.promptUtf8Sha256,
        createHash("sha256").update(expected, "utf8").digest("hex"),
      );
      assert.equal(entry.negativePrompt, "");
    });
    for (const item of suite.items) {
      for (const trialIndex of [1, 2, 3, 4, 5]) {
        const row = docs.providerProjection.seedMappings.find(
          (entry) =>
            entry.providerId === provider.providerId &&
            entry.benchmarkId === item.benchmarkId &&
            entry.trialIndex === trialIndex,
        );
        assert.equal(
          row.seed,
          deriveProviderSeed(provider.seedSalt, item.benchmarkId, trialIndex),
        );
      }
    }
  }
});

test("provider prompt, seed, scope task, and authority rebinding fail closed", () => {
  for (const mutate of [
    (docs) => {
      docs.providerProjection.compiledPrompts[0].prompt += " extra";
    },
    (docs) => {
      docs.providerProjection.seedMappings[0].seed += 1;
    },
    (docs) => {
      docs.providerProjection.providers.reverse();
    },
    (docs) => {
      docs.providerProjection.providers[0].modelSha256 = "f".repeat(64);
    },
    (docs) => {
      docs.providerProjection.providers[0].seedSalt = "agent_chosen_seed_salt";
      docs.providerProjection.seedMappings
        .filter((entry) => entry.providerId === docs.providerProjection.providers[0].providerId)
        .forEach((entry) => {
          entry.seed = deriveProviderSeed(
            docs.providerProjection.providers[0].seedSalt,
            entry.benchmarkId,
            entry.trialIndex,
          );
        });
    },
    (docs) => {
      docs.codecGatePlan.candidateScopes[0].taskIds[0] = "session_end";
    },
    (docs) => {
      docs.providerProjection.authority.generationAuthorized = true;
    },
  ]) {
    const docs = clone(documents());
    docs.directory = outputDirectory;
    mutate(docs);
    assert.equal(validatePhaseCDocuments(docs).valid, false);
  }
});

test("codec gate is exactly 8/8 and never grants training or production", () => {
  assert.deepEqual(deriveCodecGatePass(codecReview()), {
    valid: true,
    pass: true,
    passCount: 8,
    errors: [],
  });
  const oneFailure = codecReview();
  oneFailure.pairs[3].materialOrPhasePreserved = false;
  assert.deepEqual(deriveCodecGatePass(oneFailure), {
    valid: true,
    pass: false,
    passCount: 7,
    errors: [],
  });
  const duplicate = codecReview();
  duplicate.pairs[1].sourceWavSha256 = duplicate.pairs[0].sourceWavSha256;
  const result = deriveCodecGatePass(duplicate);
  assert.equal(result.valid, false);
  assert.equal(result.pass, false);
  assert.match(result.errors.join("\n"), /source WAVs must be unique/);
  const invalidDate = codecReview({ reviewedAtUtc: "2026-02-31T09:00:00Z" });
  assert.equal(deriveCodecGatePass(invalidDate).valid, false);
});

test("codec and holdout plans preserve exact denominator and no sealed-data access", () => {
  const docs = documents();
  assert.equal(docs.codecGatePlan.selectionAlgorithm.pairCount, 8);
  assert.equal(docs.codecGatePlan.selectionAlgorithm.sealedHoldoutAllowed, false);
  assert.deepEqual(
    docs.codecGatePlan.candidateScopes.map((entry) => entry.taskIds),
    [
      scopeTasks.ui_core4_v1,
      scopeTasks.magic_phase_primitives4_v1,
      scopeTasks.ui_core4_v1,
      scopeTasks.magic_phase_primitives4_v1,
    ],
  );
  assert.equal(docs.holdoutLifecycle.state, "planned_uncommitted");
  assert.equal(docs.holdoutLifecycle.custody.assignedCustodianId, null);
  assert.equal(docs.holdoutLifecycle.custody.developmentAgentHasHiddenAccess, false);
  assert.deepEqual(
    docs.holdoutLifecycle.holdouts.map((entry) => [
      entry.holdoutType,
      entry.slotCountPerDomain,
      entry.commitments,
    ]),
    [
      ["datasetFamilyHoldout", 24, null],
      ["qualificationSpecHoldout", 24, null],
    ],
  );
});

test("blind pre-review builder derives a nonce-bound outer package without future human fields", () => {
  const fixtureDirectory = resolve(
    root,
    "tests/fixtures/sfx/model-generated-sfx-phase-b-review-v1",
  );
  const publicEnvelope = parseStrictJson(
    readFileSync(resolve(fixtureDirectory, "public-listener-envelope.json")),
  );
  const sealedControl = parseStrictJson(
    readFileSync(resolve(fixtureDirectory, "sealed-pre-review-control.json")),
  );
  const levelMatchRaw = readFileSync(resolve(fixtureDirectory, "level-match-receipt.json"));
  const nonce = Buffer.from("batch81_human_nonce_00000000000000000001", "utf8");
  const result = buildBlindPreReviewPackage({
    publicEnvelope,
    sealedControl,
    levelMatchRawDocuments: [levelMatchRaw],
    reviewSessionNonceRaw: nonce,
    outerPackageId: "outer_package_builder_test",
  });
  assert.equal(result.valid, true, result.errors?.join("\n"));
  assert.equal(result.outerPackage.publicEnvelopeCanonicalSha256, sha256Canonical(publicEnvelope));
  assert.equal(result.outerPackage.sealedControlCanonicalSha256, sha256Canonical(sealedControl));
  assert.equal(result.outerPackage.sealedControlRawCommitmentSha256, sha256Raw(result.sealedRaw));
  assert.equal(result.outerPackage.reviewSessionNonceSha256, sha256Raw(nonce));
  assert.equal(result.outerPackage.itemCount, 2);
  assert.equal(result.outerPackage.pairCount, 1);
  assert.equal("humanResponseSha256" in result.outerPackage, false);

  const rebound = clone(publicEnvelope);
  rebound.pairs[0].levelMatchTransformReceiptSha256 = "f".repeat(64);
  assert.equal(
    buildBlindPreReviewPackage({
      publicEnvelope: rebound,
      sealedControl,
      levelMatchRawDocuments: [levelMatchRaw],
      reviewSessionNonceRaw: nonce,
      outerPackageId: "outer_package_builder_rebound",
    }).valid,
    false,
  );
});

test("holdout state cannot claim committed, revealed, or retired without evidence", () => {
  for (const state of ["committed_sealed", "revealed_once", "retired"]) {
    const docs = clone(documents());
    docs.directory = outputDirectory;
    docs.holdoutLifecycle.state = state;
    assert.equal(validatePhaseCDocuments(docs).valid, false);
  }
});

test("Phase C remains read-only and stops at the explicit external-state boundary", () => {
  const readiness = documents().readiness;
  assert.equal(readiness.phase2Disposition, "completed_read_only_with_blockers_no_generation");
  assert.equal(readiness.deliveryIdentityGap.currentWorkerPersistsModelNativeRaw, false);
  assert.equal(readiness.deliveryIdentityGap.currentWorkerPersistsResampled48000AsRaw, true);
  assert.equal(readiness.phase1Readiness.codecPairsAvailable, false);
  assert.equal(readiness.phase1Readiness.holdoutCommitted, false);
  assert.equal(readiness.phase1Readiness.blindPackageBuilderReadyForRealArtifacts, true);
  assert.equal(readiness.externalStateBoundary.requiresUserAuthorization, true);
  assert.deepEqual(readiness.authority, {
    generationAuthorized: false,
    trainingAuthorized: false,
    qualificationGranted: false,
    productionReachable: false,
    productionReady: false,
  });
});

test("strict JSON decoder rejects duplicate keys, invalid UTF-8, and trailing data", () => {
  assert.throws(() => parseStrictJson(Buffer.from('{"a":1,"a":2}')), /duplicate JSON key/);
  assert.throws(() => parseStrictJson(Buffer.from([0xc3, 0x28])), /encoded data was not valid/);
  assert.throws(() => parseStrictJson(Buffer.from('{"a":1} trailing')), /trailing JSON content/);
});
