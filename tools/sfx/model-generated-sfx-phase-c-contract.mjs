import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

import Ajv2020 from "ajv/dist/2020.js";

import {
  parseStrictJson,
  sha256Canonical,
  sha256Raw,
  validateDocument,
  validateLevelMatchReceipt,
} from "./model-generated-sfx-phase-b-contract.mjs";

const repositoryRoot = resolve(fileURLToPath(new URL("../..", import.meta.url)));
const toolRelativePath = "tools/sfx/model-generated-sfx-phase-c-contract.mjs";
const planRelativePath =
  "plan/sfx-production-platform/MODEL-GENERATED-SFX-QUALITY-ADAPTATION-DEVELOPMENT-PLAN-v1.md";
const suiteRelativePath =
  "schemas/sfx/qualification/model-generated-sfx-round-ab-benchmark-suite.v1.json";
const phaseADossierRelativePath =
  "outputs/sfx-batch80/model-generated-sfx-phase-a-v1/phase-a-dossier.json";
const localWorkerRelativePath = "workers/sfx/worker.py";
const officialModelSourcePath =
  "D:/WorkWork/Assist/music_and_sound/offline-cache/staging/stable-audio-3-official-source/stable_audio_3/model.py";

const schemaPaths = Object.freeze({
  providerProjection: "schemas/sfx/model-generated-sfx-provider-projection.v1.schema.json",
  codecGatePlan: "schemas/sfx/model-generated-sfx-codec-gate-plan.v1.schema.json",
  codecHumanReview: "schemas/sfx/model-generated-sfx-codec-human-review.v1.schema.json",
  holdoutLifecycle: "schemas/sfx/model-generated-sfx-holdout-lifecycle.v1.schema.json",
  readiness: "schemas/sfx/model-generated-sfx-phase-c-readiness.v1.schema.json",
});

const ajv = new Ajv2020({ allErrors: true, strict: true });
const validators = Object.freeze(
  Object.fromEntries(
    Object.entries(schemaPaths).map(([name, path]) => [
      name,
      ajv.compile(JSON.parse(readFileSync(resolve(repositoryRoot, path), "utf8"))),
    ]),
  ),
);

const providerDefinitions = Object.freeze([
  Object.freeze({
    providerId: "sa3_medium_post_trained",
    modelId: "stable-audio-3-medium",
    inventoryId: "sa3_medium_post_trained",
    seedSalt: "sa3_medium_post_trained_round_ab_v1",
  }),
  Object.freeze({
    providerId: "sa3_small_sfx_post_trained",
    modelId: "stable-audio-3-small-sfx",
    inventoryId: "sa3_small_sfx_post_trained",
    seedSalt: "sa3_small_sfx_post_trained_round_ab_v1",
  }),
]);

export const scopeTasks = Object.freeze({
  ui_core4_v1: Object.freeze(["select", "dismiss", "confirm", "error"]),
  magic_phase_primitives4_v1: Object.freeze([
    "charge_release_impact",
    "launch_travel_impact",
    "activation_sustain_collapse",
    "summon_materialize_decay",
  ]),
});

const noAuthority = Object.freeze({
  generationAuthorized: false,
  trainingAuthorized: false,
  qualificationGranted: false,
  productionReachable: false,
  productionReady: false,
});

function rawFile(relativePath) {
  return readFileSync(resolve(repositoryRoot, relativePath));
}

function strictFile(relativePath) {
  return parseStrictJson(rawFile(relativePath));
}

function evidence(relativePath) {
  return { path: relativePath, rawSha256: sha256Raw(rawFile(relativePath)) };
}

function writeJson(path, value) {
  writeFileSync(path, `${JSON.stringify(value, null, 2)}\n`, { encoding: "utf8", flag: "wx" });
}

function assertUnique(values, label, errors) {
  if (new Set(values).size !== values.length) errors.push(`${label} must be unique`);
}

function isRealUtcInstant(value) {
  const match = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2}):(\d{2})(?:\.\d{1,9})?Z$/.exec(
    value,
  );
  if (!match) return false;
  const [, year, month, day, hour, minute, second] = match.map(Number);
  const instant = new Date(Date.UTC(year, month - 1, day, hour, minute, second));
  return (
    instant.getUTCFullYear() === year &&
    instant.getUTCMonth() === month - 1 &&
    instant.getUTCDate() === day &&
    instant.getUTCHours() === hour &&
    instant.getUTCMinutes() === minute &&
    instant.getUTCSeconds() === second
  );
}

export function compileProviderPrompt(benchmarkItem) {
  const spec = benchmarkItem.soundDesignSpec;
  const source = spec.sourceObject.replaceAll("_", " ");
  return `TrackType: SFX, ${source}. ${spec.motion} ${spec.profileEnvelope.perspective} ${spec.profileEnvelope.dynamics}`;
}

export function deriveProviderSeed(seedSalt, benchmarkId, trialIndex) {
  const digest = createHash("sha256")
    .update(`${seedSalt}\n${benchmarkId}\n${trialIndex}`, "utf8")
    .digest("hex");
  return Number(BigInt(`0x${digest.slice(0, 16)}`) % 2147483647n) + 1;
}

function encodeJson(value) {
  return Buffer.from(`${JSON.stringify(value, null, 2)}\n`, "utf8");
}

export function buildBlindPreReviewPackage({
  publicEnvelope,
  sealedControl,
  levelMatchRawDocuments,
  reviewSessionNonceRaw,
  outerPackageId,
}) {
  const publicDocument = structuredClone(publicEnvelope);
  const sealedDocument = structuredClone(sealedControl);
  const publicSchema = validateDocument("publicEnvelope", publicDocument);
  const sealedSchema = validateDocument("sealedControl", sealedDocument);
  const errors = [...publicSchema.errors, ...sealedSchema.errors];
  if (!Buffer.isBuffer(reviewSessionNonceRaw) || reviewSessionNonceRaw.length < 16) {
    errors.push("review session nonce must be at least 128 bits");
  }
  if (publicDocument.reviewSessionId !== sealedDocument.reviewSessionId) {
    errors.push("pre-review session rebinding");
  }
  if (publicDocument.benchmarkManifestSha256 !== sealedDocument.benchmarkManifestSha256) {
    errors.push("pre-review benchmark rebinding");
  }
  if (
    publicDocument.orderPlanCommitmentSha256 !== sealedDocument.balancePlan.planSha256
  ) {
    errors.push("pre-review order plan rebinding");
  }
  if (levelMatchRawDocuments.length !== publicDocument.pairs.length) {
    errors.push("pre-review level-match denominator mismatch");
  }
  const levelMatchHashes = levelMatchRawDocuments.map((raw, index) => {
    let receipt;
    try {
      receipt = parseStrictJson(raw);
    } catch (error) {
      errors.push(`level-match receipt ${index} strict decode: ${error.message}`);
      return null;
    }
    const result = validateLevelMatchReceipt(receipt);
    errors.push(...result.errors.map((error) => `level-match receipt ${index}: ${error}`));
    return sha256Raw(raw);
  });
  publicDocument.pairs.forEach((pair, index) => {
    if (pair.levelMatchTransformReceiptSha256 !== levelMatchHashes[index]) {
      errors.push(`public pair level-match receipt rebinding ${pair.blindPairId}`);
    }
    const sealedPair = sealedDocument.pairs[index];
    if (
      !sealedPair ||
      sealedPair.blindPairId !== pair.blindPairId ||
      sealedPair.levelMatchTransformReceiptSha256 !== levelMatchHashes[index]
    ) {
      errors.push(`sealed pair level-match receipt rebinding ${pair.blindPairId}`);
    }
  });
  if (errors.length) return { valid: false, errors };
  const publicRaw = encodeJson(publicDocument);
  const sealedRaw = encodeJson(sealedDocument);
  const outerPackage = {
    contract: "timbre_model_generated_sfx_review_outer_package_v1",
    outerPackageId,
    reviewSessionId: publicDocument.reviewSessionId,
    benchmarkManifestSha256: publicDocument.benchmarkManifestSha256,
    publicEnvelopeCanonicalSha256: sha256Canonical(publicDocument),
    sealedControlCanonicalSha256: sha256Canonical(sealedDocument),
    sealedControlRawCommitmentSha256: sha256Raw(sealedRaw),
    reviewSessionNonceSha256: sha256Raw(reviewSessionNonceRaw),
    itemCount: publicDocument.items.length,
    pairCount: publicDocument.pairs.length,
    productionReachable: false,
    productionReady: false,
  };
  const outerSchema = validateDocument("outerPackage", outerPackage);
  if (!outerSchema.valid) return { valid: false, errors: outerSchema.errors };
  return {
    valid: true,
    errors: [],
    publicEnvelope: publicDocument,
    publicRaw,
    sealedControl: sealedDocument,
    sealedRaw,
    outerPackage,
    outerRaw: encodeJson(outerPackage),
  };
}

function roundForTrial(trialIndex) {
  if (trialIndex === 1) return "A1";
  if (trialIndex === 2) return "A2";
  return "B";
}

export function buildProviderProjection({ suite, phaseADossier }) {
  const compilerSourceSha256 = sha256Raw(rawFile(toolRelativePath));
  const providers = providerDefinitions.map((definition) => {
    const inventory = phaseADossier.modelInventory.find(
      (entry) => entry.modelId === definition.inventoryId,
    );
    if (!inventory) throw new Error(`missing Phase A inventory ${definition.inventoryId}`);
    return {
      providerId: definition.providerId,
      modelId: definition.modelId,
      checkpointRole: "post_trained",
      modelRevision: inventory.identity.modelRevision,
      modelSha256: inventory.identity.observedModelSha256,
      modelBytes: inventory.identity.modelBytes,
      textEncoderSha256: inventory.identity.textEncoderSha256,
      runtimeRevision: inventory.identity.runtimeRevision,
      closureLevel: inventory.identity.closureLevel,
      capabilityEvidence: {
        officialSourceRevision: inventory.identity.runtimeRevision,
        officialModelSourcePath,
        officialModelSourceRawSha256: sha256Raw(readFileSync(officialModelSourcePath)),
        localWorkerPath: localWorkerRelativePath,
        localWorkerRawSha256: sha256Raw(rawFile(localWorkerRelativePath)),
      },
      capabilities: {
        prompt: "effective",
        durationSeconds: { minimum: 0.05, maximum: 120 },
        seed: "effective_positive_int32",
        steps: 8,
        cfgScaleEffect: "accepted_but_ineffective_for_post_trained",
        negativePromptEffect: "accepted_but_ineffective_for_post_trained",
        nativeSampleRateHz: 44100,
        nativeChannels: 2,
        chunkedDecode: true,
        durationPaddingSeconds: 6,
        truncateToRequestedDuration: true,
      },
      seedSalt: definition.seedSalt,
      readiness: "projection_only_full_runtime_closure_and_generation_authorization_missing",
    };
  });
  const compiledPrompts = providers.flatMap((provider) =>
    suite.items.map((item) => {
      const prompt = compileProviderPrompt(item);
      return {
        providerId: provider.providerId,
        benchmarkOrder: item.order,
        benchmarkId: item.benchmarkId,
        soundDesignSpecSha256: item.soundDesignSpecSha256,
        prompt,
        promptUtf8Sha256: createHash("sha256").update(prompt, "utf8").digest("hex"),
        negativePrompt: "",
        durationSeconds: item.soundDesignSpec.durationMs.target / 1000,
        steps: 8,
        cfgScale: 1,
      };
    }),
  );
  const seedMappings = providers.flatMap((provider) =>
    suite.items.flatMap((item) =>
      [1, 2, 3, 4, 5].map((trialIndex) => ({
        providerId: provider.providerId,
        benchmarkId: item.benchmarkId,
        trialIndex,
        round: roundForTrial(trialIndex),
        seed: deriveProviderSeed(provider.seedSalt, item.benchmarkId, trialIndex),
        algorithm: "sha256_provider_salt_benchmark_trial_mod_2147483647_v1",
      })),
    ),
  );
  return {
    contract: "timbre_model_generated_sfx_provider_projection_v1",
    projectionId: "model_generated_sfx_round_ab_sa3_existing_v1",
    status: "round_a_prepared_generation_not_authorized",
    sourcePlan: evidence(planRelativePath),
    benchmarkSuite: { ...evidence(suiteRelativePath), suiteId: suite.suiteId },
    compiler: {
      compilerId: "provider_neutral_source_action_space_v1",
      compilerVersion: 1,
      sourcePath: toolRelativePath,
      sourceRawSha256: compilerSourceSha256,
      template: "TrackType: SFX, {sourceObject}. {motion} {perspective} {dynamics}",
      negativePrompt: "",
      forbiddenHandling:
        "positive_prompt_contains_only_source_action_space_and_dynamics_forbidden_facts_remain_review_gates",
      durationSource: "soundDesignSpec.durationMs.target",
    },
    providers,
    compiledPrompts,
    seedMappings,
    authority: noAuthority,
  };
}

export function buildCodecGatePlan() {
  return {
    contract: "timbre_model_generated_sfx_codec_gate_plan_v1",
    planId: "model_generated_sfx_codec_gate_batch82_v1",
    status: "algorithm_frozen_pairs_blocked_missing_validation_dataset",
    sourcePlanSha256: sha256Raw(rawFile(planRelativePath)),
    selectionAlgorithm: {
      algorithmId: "codec_validation_family_round_robin_v1",
      sourceSplit: "validation",
      sealedHoldoutAllowed: false,
      taskCount: 4,
      familiesPerTask: 2,
      pairCount: 8,
      familyReuseAllowed: false,
      selectionBeforeListening: true,
      sourceAndReconstructionOrder: "deterministic_balanced_blind_order_from_plan_sha",
    },
    reviewPredicate: {
      requiredBooleanFields: [
        "sourceIdentityPreserved",
        "temporalEnvelopePreserved",
        "materialOrPhasePreserved",
        "noNewArtifact",
        "comfort",
      ],
      qualityTiers: ["solid", "exceptional"],
      requiredConfidence: "high",
      requiredPassCount: 8,
    },
    candidateScopes: providerDefinitions.flatMap((provider) =>
      Object.entries(scopeTasks).map(([scopeId, taskIds]) => ({
        providerId: provider.providerId,
        scopeId,
        taskIds: [...taskIds],
        selectedPairs: [],
        disposition: "blocked_missing_validation_dataset_and_frozen_codec_projection",
      })),
    ),
    authority: {
      trainingAuthorized: false,
      qualificationGranted: false,
      productionReachable: false,
    },
  };
}

export function buildHoldoutLifecycle() {
  const holdout = (holdoutType) => ({
    holdoutType,
    domainIds: ["ui_system_interaction", "game_magic_skill"],
    eventsOrClustersPerDomain: 4,
    familiesPerEventOrCluster: 2,
    providerSeedsPerFamily: 3,
    slotCountPerDomain: 24,
    mappingShape:
      "holdoutFamilyId_to_soundDesignSpecSha256_to_themeMaterialProfileSha256_to_threeProviderSeeds",
    commitments: null,
    reveal: null,
    retirement: null,
  });
  return {
    contract: "timbre_model_generated_sfx_holdout_lifecycle_v1",
    lifecycleId: "model_generated_sfx_holdout_gate_v1",
    gateVersion: "model_generated_sfx_gate_v1",
    state: "planned_uncommitted",
    custody: {
      requiredRole: "independent_human_or_external_custodian",
      assignedCustodianId: null,
      developmentAgentHasHiddenAccess: false,
    },
    holdouts: [holdout("datasetFamilyHoldout"), holdout("qualificationSpecHoldout")],
    revealPolicy: {
      allowedRevealCount: 1,
      requiredFrozenInputs: [
        "model_closures",
        "training_runs",
        "checkpoints",
        "prompt_compiler",
        "delivery_transform",
        "human_schema",
        "human_pass_predicate",
        "gate_thresholds",
      ],
      postRevealDisposition: "retire_immediately_after_single_evaluation",
      amendmentRequiresNewGateVersionAndHoldout: true,
    },
    authority: {
      trainingAuthorized: false,
      revealAuthorized: false,
      revealAuthorizationReceiptSha256: null,
      qualificationGranted: false,
      productionReachable: false,
    },
  };
}

export function buildReadiness({ observedAtUtc, providerPath, codecPath, holdoutPath, phaseADossier }) {
  const inventory = Object.fromEntries(
    phaseADossier.modelInventory
      .filter((entry) =>
        [
          "sa3_medium_post_trained",
          "sa3_small_sfx_post_trained",
          "sa3_medium_base",
          "sa3_small_sfx_base",
        ].includes(entry.modelId),
      )
      .map((entry) => [entry.modelId, entry]),
  );
  const postTrainedBlockers = [
    "full_runtime_artifact_closure_missing",
    "provider_adapter_three_stage_output_not_implemented",
    "generation_authorization_missing",
  ];
  const baseBlockers = [
    "base_checkpoint_missing",
    "training_dependencies_missing",
    "training_preflight_not_run",
  ];
  const models = [
    "sa3_medium_post_trained",
    "sa3_small_sfx_post_trained",
    "sa3_medium_base",
    "sa3_small_sfx_base",
  ].map((modelId) => {
    const entry = inventory[modelId];
    if (!entry) throw new Error(`missing Phase A inventory ${modelId}`);
    const postTrained = entry.checkpointRole === "post_trained";
    return {
      modelId,
      checkpointRole: entry.checkpointRole,
      physicalState: entry.physicalState,
      runnableForExistingInference: postTrained && entry.runnableAssetsPresent,
      trainableNow: false,
      closureLevel: entry.identity.closureLevel,
      historicalHumanEvidencePolicy: postTrained
        ? "reuse_exact_historical_bytes_only_no_new_claim"
        : "missing_no_evidence_post_trained_evidence_not_transferable",
      blockers: postTrained ? postTrainedBlockers : baseBlockers,
    };
  });
  return {
    contract: "timbre_model_generated_sfx_phase_c_readiness_v1",
    readinessId: "model_generated_sfx_phase_c_batch82_v1",
    batchId: "batch82",
    observedAtUtc,
    authorities: {
      phaseADossier: evidence(phaseADossierRelativePath),
      providerProjection: evidence(providerPath),
      codecGatePlan: evidence(codecPath),
      holdoutLifecycle: evidence(holdoutPath),
    },
    models,
    deliveryIdentityGap: {
      modelNativeSampleRateHz: 44100,
      currentWorkerPersistsModelNativeRaw: false,
      currentWorkerPersistsResampled48000AsRaw: true,
      threeStageResultContractAvailable: true,
      existingHistoricalOutputsCanBeUpgradedWithoutRerender: false,
      requiredFutureStages: ["model_native_raw", "delivery_input_48000", "delivery_final"],
      gapDisposition: "future_provider_adapter_must_persist_native_raw_before_resample",
    },
    phase1Readiness: {
      providerProjectionFrozen: true,
      providerSeedMappingFrozen: true,
      codecAlgorithmFrozen: true,
      codecPairsAvailable: false,
      holdoutLifecycleFrozen: true,
      holdoutCommitted: false,
      blindPackageBuilderReadyForRealArtifacts: true,
    },
    phase2Disposition: "completed_read_only_with_blockers_no_generation",
    externalStateBoundary: {
      nextState: "awaiting_phase3_model_or_base_checkpoint_intake_authorization",
      requiresUserAuthorization: true,
      prohibitedUntilAuthorized: [
        "accept_gated_terms",
        "download_model_or_base_checkpoint",
        "install_training_dependencies",
        "run_gpu_inference",
        "generate_audio",
        "train_adapter",
        "start_human_review",
      ],
    },
    authority: noAuthority,
  };
}

function validateSchema(name, value, errors) {
  if (!validators[name](value)) {
    errors.push(
      ...validators[name].errors.map(
        (error) => `${name}${error.instancePath || "/"} ${error.message}`,
      ),
    );
  }
}

function validateProviderProjection(value, errors) {
  validateSchema("providerProjection", value, errors);
  if (errors.length) return;
  const suiteRaw = rawFile(value.benchmarkSuite.path);
  const suite = parseStrictJson(suiteRaw);
  if (sha256Raw(suiteRaw) !== value.benchmarkSuite.rawSha256) {
    errors.push("provider projection benchmark suite raw SHA mismatch");
  }
  if (suite.suiteId !== value.benchmarkSuite.suiteId) {
    errors.push("provider projection benchmark suite ID mismatch");
  }
  if (sha256Raw(rawFile(value.sourcePlan.path)) !== value.sourcePlan.rawSha256) {
    errors.push("provider projection source plan raw SHA mismatch");
  }
  if (sha256Raw(rawFile(value.compiler.sourcePath)) !== value.compiler.sourceRawSha256) {
    errors.push("provider projection compiler source raw SHA mismatch");
  }
  const phaseADossier = strictFile(phaseADossierRelativePath);
  const providerIds = value.providers.map((entry) => entry.providerId);
  if (JSON.stringify(providerIds) !== JSON.stringify(providerDefinitions.map((entry) => entry.providerId))) {
    errors.push("provider projection provider order mismatch");
  }
  assertUnique(providerIds, "provider IDs", errors);
  value.providers.forEach((provider, index) => {
    const definition = providerDefinitions[index];
    const inventory = phaseADossier.modelInventory.find(
      (entry) => entry.modelId === definition?.inventoryId,
    );
    if (
      !definition ||
      !inventory ||
      provider.providerId !== definition.providerId ||
      provider.modelId !== definition.modelId ||
      provider.seedSalt !== definition.seedSalt ||
      provider.modelRevision !== inventory.identity.modelRevision ||
      provider.modelSha256 !== inventory.identity.observedModelSha256 ||
      provider.modelBytes !== inventory.identity.modelBytes ||
      provider.textEncoderSha256 !== inventory.identity.textEncoderSha256 ||
      provider.runtimeRevision !== inventory.identity.runtimeRevision ||
      provider.closureLevel !== inventory.identity.closureLevel ||
      provider.capabilityEvidence.officialSourceRevision !== inventory.identity.runtimeRevision ||
      provider.capabilityEvidence.officialModelSourcePath !== officialModelSourcePath ||
      provider.capabilityEvidence.officialModelSourceRawSha256 !==
        sha256Raw(readFileSync(officialModelSourcePath)) ||
      provider.capabilityEvidence.localWorkerPath !== localWorkerRelativePath ||
      provider.capabilityEvidence.localWorkerRawSha256 !==
        sha256Raw(rawFile(localWorkerRelativePath))
    ) {
      errors.push(`provider Phase A identity rebinding ${provider.providerId}`);
    }
  });
  const expectedPromptKeys = [];
  const expectedSeedKeys = [];
  for (const provider of value.providers) {
    for (const item of suite.items) {
      const key = `${provider.providerId}:${item.benchmarkId}`;
      expectedPromptKeys.push(key);
      const row = value.compiledPrompts.find(
        (entry) => `${entry.providerId}:${entry.benchmarkId}` === key,
      );
      if (!row) {
        errors.push(`missing compiled prompt ${key}`);
        continue;
      }
      const expectedPrompt = compileProviderPrompt(item);
      if (row.prompt !== expectedPrompt) errors.push(`compiled prompt mismatch ${key}`);
      const expectedPromptSha = createHash("sha256").update(expectedPrompt, "utf8").digest("hex");
      if (row.promptUtf8Sha256 !== expectedPromptSha) errors.push(`prompt SHA mismatch ${key}`);
      if (row.soundDesignSpecSha256 !== item.soundDesignSpecSha256) {
        errors.push(`sound design spec rebinding ${key}`);
      }
      if (row.durationSeconds !== item.soundDesignSpec.durationMs.target / 1000) {
        errors.push(`duration rebinding ${key}`);
      }
      for (const trialIndex of [1, 2, 3, 4, 5]) {
        const seedKey = `${key}:${trialIndex}`;
        expectedSeedKeys.push(seedKey);
        const seedRow = value.seedMappings.find(
          (entry) => `${entry.providerId}:${entry.benchmarkId}:${entry.trialIndex}` === seedKey,
        );
        if (!seedRow) {
          errors.push(`missing provider seed mapping ${seedKey}`);
          continue;
        }
        const expectedSeed = deriveProviderSeed(provider.seedSalt, item.benchmarkId, trialIndex);
        if (seedRow.seed !== expectedSeed || seedRow.round !== roundForTrial(trialIndex)) {
          errors.push(`provider seed mapping mismatch ${seedKey}`);
        }
      }
    }
  }
  assertUnique(
    value.compiledPrompts.map((entry) => `${entry.providerId}:${entry.benchmarkId}`),
    "compiled prompt keys",
    errors,
  );
  assertUnique(
    value.seedMappings.map(
      (entry) => `${entry.providerId}:${entry.benchmarkId}:${entry.trialIndex}`,
    ),
    "seed mapping keys",
    errors,
  );
  if (JSON.stringify(value.compiledPrompts.map((entry) => `${entry.providerId}:${entry.benchmarkId}`)) !== JSON.stringify(expectedPromptKeys)) {
    errors.push("compiled prompt order mismatch");
  }
  if (JSON.stringify(value.seedMappings.map((entry) => `${entry.providerId}:${entry.benchmarkId}:${entry.trialIndex}`)) !== JSON.stringify(expectedSeedKeys)) {
    errors.push("seed mapping order mismatch");
  }
}

function validateCodecPlan(value, errors) {
  validateSchema("codecGatePlan", value, errors);
  if (errors.length) return;
  if (value.sourcePlanSha256 !== sha256Raw(rawFile(planRelativePath))) {
    errors.push("codec source plan raw SHA mismatch");
  }
  const expected = providerDefinitions.flatMap((provider) =>
    Object.entries(scopeTasks).map(([scopeId, taskIds]) => ({
      key: `${provider.providerId}:${scopeId}`,
      taskIds,
    })),
  );
  if (JSON.stringify(value.candidateScopes.map((entry) => `${entry.providerId}:${entry.scopeId}`)) !== JSON.stringify(expected.map((entry) => entry.key))) {
    errors.push("codec candidate scope order mismatch");
  }
  value.candidateScopes.forEach((entry, index) => {
    if (JSON.stringify(entry.taskIds) !== JSON.stringify(expected[index]?.taskIds)) {
      errors.push(`codec task set mismatch ${entry.providerId}:${entry.scopeId}`);
    }
  });
}

function validateHoldout(value, errors) {
  validateSchema("holdoutLifecycle", value, errors);
  if (errors.length) return;
  const types = value.holdouts.map((entry) => entry.holdoutType);
  if (JSON.stringify(types) !== JSON.stringify(["datasetFamilyHoldout", "qualificationSpecHoldout"])) {
    errors.push("holdout type order mismatch");
  }
  assertUnique(types, "holdout types", errors);
  for (const entry of value.holdouts) {
    for (const field of ["committedAtUtc"]) {
      if (entry.commitments?.[field] && !isRealUtcInstant(entry.commitments[field])) {
        errors.push(`holdout invalid UTC timestamp ${entry.holdoutType}:${field}`);
      }
    }
    if (entry.reveal?.revealedAtUtc && !isRealUtcInstant(entry.reveal.revealedAtUtc)) {
      errors.push(`holdout invalid UTC timestamp ${entry.holdoutType}:revealedAtUtc`);
    }
    if (entry.retirement?.retiredAtUtc && !isRealUtcInstant(entry.retirement.retiredAtUtc)) {
      errors.push(`holdout invalid UTC timestamp ${entry.holdoutType}:retiredAtUtc`);
    }
  }
}

function validateReadiness(value, directory, errors) {
  validateSchema("readiness", value, errors);
  if (errors.length) return;
  if (!isRealUtcInstant(value.observedAtUtc)) errors.push("readiness observedAtUtc is not a real UTC instant");
  for (const authority of Object.values(value.authorities)) {
    const raw = authority.path.startsWith("outputs/sfx-batch82/")
      ? readFileSync(resolve(repositoryRoot, authority.path))
      : rawFile(authority.path);
    if (sha256Raw(raw) !== authority.rawSha256) {
      errors.push(`readiness authority raw SHA mismatch ${authority.path}`);
    }
  }
  const dossier = strictFile(phaseADossierRelativePath);
  const expectedModels = [
    "sa3_medium_post_trained",
    "sa3_small_sfx_post_trained",
    "sa3_medium_base",
    "sa3_small_sfx_base",
  ];
  if (JSON.stringify(value.models.map((entry) => entry.modelId)) !== JSON.stringify(expectedModels)) {
    errors.push("readiness model order mismatch");
  }
  for (const row of value.models) {
    const inventory = dossier.modelInventory.find((entry) => entry.modelId === row.modelId);
    if (!inventory) errors.push(`readiness missing Phase A inventory ${row.modelId}`);
    else if (
      row.physicalState !== inventory.physicalState ||
      row.closureLevel !== inventory.identity.closureLevel
    ) {
      errors.push(`readiness Phase A inventory rebinding ${row.modelId}`);
    }
  }
  void directory;
}

export function validatePhaseCDocuments({ providerProjection, codecGatePlan, holdoutLifecycle, readiness, directory }) {
  const errors = [];
  validateProviderProjection(providerProjection, errors);
  validateCodecPlan(codecGatePlan, errors);
  validateHoldout(holdoutLifecycle, errors);
  validateReadiness(readiness, directory, errors);
  return { valid: errors.length === 0, errors };
}

export function deriveCodecPairPass(pair) {
  return (
    pair.sourceIdentityPreserved === true &&
    pair.temporalEnvelopePreserved === true &&
    pair.materialOrPhasePreserved === true &&
    pair.noNewArtifact === true &&
    pair.comfort === true &&
    ["solid", "exceptional"].includes(pair.qualityTier) &&
    pair.decisionConfidence === "high"
  );
}

export function deriveCodecGatePass(review) {
  const errors = [];
  validateSchema("codecHumanReview", review, errors);
  if (errors.length) return { valid: false, pass: false, errors };
  if (!isRealUtcInstant(review.reviewedAtUtc)) errors.push("codec review timestamp is not a real UTC instant");
  assertUnique(review.pairs.map((pair) => pair.pairId), "codec pair IDs", errors);
  assertUnique(review.pairs.map((pair) => pair.sourceWavSha256), "codec source WAVs", errors);
  assertUnique(
    review.pairs.map((pair) => pair.reconstructionWavSha256),
    "codec reconstruction WAVs",
    errors,
  );
  const passCount = review.pairs.filter(deriveCodecPairPass).length;
  return { valid: errors.length === 0, pass: errors.length === 0 && passCount === 8, passCount, errors };
}

function loadPhaseCDocuments(directory) {
  const load = (name) => parseStrictJson(readFileSync(resolve(directory, name)));
  return {
    providerProjection: load("provider-projection.json"),
    codecGatePlan: load("codec-gate-plan.json"),
    holdoutLifecycle: load("holdout-lifecycle.json"),
    readiness: load("phase-c-readiness.json"),
    directory,
  };
}

function build(directory, observedAtUtc) {
  if (!observedAtUtc || Number.isNaN(Date.parse(observedAtUtc)) || !observedAtUtc.endsWith("Z")) {
    throw new Error("--build requires a real UTC observedAtUtc ending in Z");
  }
  mkdirSync(directory, { recursive: true });
  const suite = strictFile(suiteRelativePath);
  const phaseADossier = strictFile(phaseADossierRelativePath);
  const providerProjection = buildProviderProjection({ suite, phaseADossier });
  const codecGatePlan = buildCodecGatePlan();
  const holdoutLifecycle = buildHoldoutLifecycle();
  const outputRelativeDirectory = directory
    .replace(`${repositoryRoot}\\`, "")
    .replaceAll("\\", "/");
  const providerPath = `${outputRelativeDirectory}/provider-projection.json`;
  const codecPath = `${outputRelativeDirectory}/codec-gate-plan.json`;
  const holdoutPath = `${outputRelativeDirectory}/holdout-lifecycle.json`;
  writeJson(resolve(directory, "provider-projection.json"), providerProjection);
  writeJson(resolve(directory, "codec-gate-plan.json"), codecGatePlan);
  writeJson(resolve(directory, "holdout-lifecycle.json"), holdoutLifecycle);
  const readiness = buildReadiness({
    observedAtUtc,
    providerPath,
    codecPath,
    holdoutPath,
    phaseADossier,
  });
  writeJson(resolve(directory, "phase-c-readiness.json"), readiness);
  const result = validatePhaseCDocuments(loadPhaseCDocuments(directory));
  if (!result.valid) throw new Error(result.errors.join("\n"));
  return result;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [command, pathArgument, observedAtUtc] = process.argv.slice(2);
  try {
    if (command === "--build") {
      const result = build(resolve(repositoryRoot, pathArgument), observedAtUtc);
      process.stdout.write(`${JSON.stringify(result)}\n`);
    } else if (command === "--verify") {
      const result = validatePhaseCDocuments(loadPhaseCDocuments(resolve(repositoryRoot, pathArgument)));
      process.stdout.write(`${JSON.stringify(result)}\n`);
      if (!result.valid) process.exitCode = 1;
    } else {
      throw new Error("usage: --build <relative-output-dir> <observedAtUtc> | --verify <relative-output-dir>");
    }
  } catch (error) {
    process.stderr.write(`${error.stack || error.message}\n`);
    process.exitCode = 1;
  }
}
