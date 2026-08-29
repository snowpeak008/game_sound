import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { spawnSync } from "node:child_process";
import test from "node:test";

import {
  deriveA1ScopeDisposition,
  deriveHumanHighQualityPass,
  deriveRoundBTrainingDisposition,
  deriveRoundCQualification,
  loadReviewDagFixture,
  parseStrictJson,
  sha256Canonical,
  sha256Raw,
  validateAttemptTransition,
  validateDocument,
  validateInferenceStartEvidence,
  validateLevelMatchReceipt,
  validateResultClosure,
  validateReviewDag,
  validateTrainingAdapterClosure,
} from "../../tools/sfx/model-generated-sfx-phase-b-contract.mjs";

const repositoryRoot = resolve(import.meta.dirname, "../..");
const fixtureDirectory = resolve(
  repositoryRoot,
  "tests/fixtures/sfx/model-generated-sfx-phase-b-review-v1",
);
const toolPath = resolve(repositoryRoot, "tools/sfx/model-generated-sfx-phase-b-contract.mjs");

const readJson = (name) =>
  JSON.parse(readFileSync(resolve(fixtureDirectory, name), "utf8"));
const clone = (value) => structuredClone(value);
const encode = (value) => Buffer.from(`${JSON.stringify(value, null, 2)}\n`, "utf8");

function fixtureDag() {
  return loadReviewDagFixture(fixtureDirectory);
}

function resealDag(dag) {
  const { documents, rawDocuments } = dag;
  rawDocuments.levelMatches = documents.levelMatches.map(encode);
  const levelHashes = rawDocuments.levelMatches.map(sha256Raw);
  documents.publicEnvelope.pairs.forEach((pair, index) => {
    pair.levelMatchTransformReceiptSha256 = levelHashes[index];
  });
  documents.sealedControl.pairs.forEach((pair, index) => {
    pair.levelMatchTransformReceiptSha256 = levelHashes[index];
  });
  documents.humanResponse.pairDecisions.forEach((pair, index) => {
    pair.levelMatchTransformReceiptSha256 = levelHashes[index];
  });

  rawDocuments.sealedControl = encode(documents.sealedControl);
  const controlRaw = sha256Raw(rawDocuments.sealedControl);
  const controlCanonical = sha256Canonical(documents.sealedControl);
  const publicCanonical = sha256Canonical(documents.publicEnvelope);
  Object.assign(documents.outerPackage, {
    publicEnvelopeCanonicalSha256: publicCanonical,
    sealedControlCanonicalSha256: controlCanonical,
    sealedControlRawCommitmentSha256: controlRaw,
  });
  const outerCanonical = sha256Canonical(documents.outerPackage);
  Object.assign(documents.humanResponse, {
    outerPackageCanonicalSha256: outerCanonical,
    publicEnvelopeCanonicalSha256: publicCanonical,
    sealedControlRawCommitmentSha256: controlRaw,
  });
  rawDocuments.humanResponse = encode(documents.humanResponse);
  Object.assign(documents.postReveal, {
    outerPackageCanonicalSha256: outerCanonical,
    humanResponseRawSha256: sha256Raw(rawDocuments.humanResponse),
    humanResponseCanonicalSha256: sha256Canonical(documents.humanResponse),
    revealedControlRawSha256: controlRaw,
    revealedControlCanonicalSha256: controlCanonical,
    sealedControlRawCommitmentSha256: controlRaw,
  });
  return dag;
}

function preparedAttempt() {
  const value = readJson("attempt-succeeded.json");
  Object.assign(value, {
    state: "prepared",
    inferenceStartedDurable: false,
    fsyncReceipt: null,
    audioBytesObserved: false,
    failure: null,
  });
  return value;
}

test("Batch81 schemas accept every frozen fixture and reject unknown fields", () => {
  const fixtures = [
    ["attempt", "attempt-succeeded.json"],
    ["inferenceStart", "inference-start-record.json"],
    ["result", "result-technical.json"],
    ["trainingRun", "training-run-planned.json"],
    ["adapterManifest", "adapter-manifest-planned.json"],
    ["levelMatch", "level-match-receipt.json"],
    ["publicEnvelope", "public-listener-envelope.json"],
    ["sealedControl", "sealed-pre-review-control.json"],
    ["outerPackage", "outer-review-package.json"],
    ["humanResponse", "human-response.json"],
    ["postReveal", "post-review-reveal.json"],
  ];
  for (const [contractName, fileName] of fixtures) {
    const value = readJson(fileName);
    assert.deepEqual(validateDocument(contractName, value), { valid: true, errors: [] });
    value.unexpectedBatch81Field = true;
    assert.equal(validateDocument(contractName, value).valid, false, fileName);
  }
});

test("Batch81 Node decoder rejects duplicate keys and malformed UTF-8", () => {
  assert.throws(
    () => parseStrictJson(Buffer.from('{"contract":"a","contract":"b"}', "utf8")),
    /duplicate JSON key/,
  );
  assert.throws(() => parseStrictJson(Buffer.from([0xc3, 0x28])), /encoded data was not valid/);
});

test("Batch81 rejects timestamp-shaped values that are not real UTC instants", () => {
  const human = readJson("human-response.json");
  human.reviewer.reviewedAtUtc = "2026-02-31T08:00:00.000Z";
  assert.equal(validateDocument("humanResponse", human).valid, false);
});

test("Batch81 attempt ledger is write-ahead and retries only whitelisted pre-inference failures", () => {
  const prepared = preparedAttempt();
  const startRecord = readJson("inference-start-record.json");
  const startRaw = readFileSync(resolve(fixtureDirectory, "inference-start-record.json"));
  const started = clone(prepared);
  Object.assign(started, {
    state: "inference_started",
    inferenceStartedDurable: true,
    fsyncReceipt: readJson("attempt-succeeded.json").fsyncReceipt,
  });
  const startEvidence = { inferenceStartRecord: startRecord, inferenceStartRaw: startRaw };
  assert.equal(validateAttemptTransition(prepared, started, startEvidence).valid, true);
  assert.equal(validateInferenceStartEvidence(started, startRecord, startRaw).valid, true);
  assert.equal(validateAttemptTransition(prepared, started).valid, false);

  const reboundStart = clone(startRecord);
  reboundStart.seed += 1;
  const reboundStartRaw = encode(reboundStart);
  const reboundStartAttempt = clone(started);
  reboundStartAttempt.fsyncReceipt.writeAheadRecordRawSha256 = sha256Raw(reboundStartRaw);
  assert.equal(
    validateAttemptTransition(prepared, reboundStartAttempt, {
      inferenceStartRecord: reboundStart,
      inferenceStartRaw: reboundStartRaw,
    }).valid,
    false,
  );

  const undurable = clone(started);
  undurable.fsyncReceipt = null;
  assert.equal(validateAttemptTransition(prepared, undurable, startEvidence).valid, false);

  const failedAfterStart = clone(started);
  Object.assign(failedAfterStart, {
    state: "failed_non_retryable",
    failure: {
      code: "inference_worker_crash",
      detailCode: "worker_exit_after_dispatch",
      occurredBeforeInference: false,
      retryable: false,
    },
  });
  assert.equal(validateAttemptTransition(started, failedAfterStart).valid, true);
  const reboundFsync = clone(failedAfterStart);
  reboundFsync.fsyncReceipt.receiptId = "fsync_receipt_rebound";
  assert.equal(validateAttemptTransition(started, reboundFsync).valid, false);

  const preFailure = clone(prepared);
  Object.assign(preFailure, {
    state: "failed_pre_inference_retryable",
    failure: {
      code: "preflight_worker_spawn_failed",
      detailCode: "process_not_created",
      occurredBeforeInference: true,
      retryable: true,
    },
  });
  assert.equal(validateAttemptTransition(prepared, preFailure).valid, true);
  const terminalPreflightFailure = clone(prepared);
  Object.assign(terminalPreflightFailure, {
    state: "failed_non_retryable",
    failure: {
      code: "invalid_runtime_contract",
      detailCode: "runtime_closure_not_admitted",
      occurredBeforeInference: true,
      retryable: false,
    },
  });
  assert.equal(validateAttemptTransition(prepared, terminalPreflightFailure).valid, true);
  const retry = clone(prepared);
  Object.assign(retry, {
    attemptId: "attempt_fixture_02",
    outputDirectoryId: "output_attempt_fixture_02",
    predecessorAttemptId: preFailure.attemptId,
  });
  assert.equal(validateAttemptTransition(preFailure, retry).valid, true);
  const reboundSeed = clone(retry);
  reboundSeed.seed += 1;
  assert.equal(validateAttemptTransition(preFailure, reboundSeed).valid, false);
  assert.equal(validateAttemptTransition(started, retry).valid, false);
});

test("Batch81 result preserves native, resampled, and delivered identities", () => {
  const attempt = readJson("attempt-succeeded.json");
  const result = readJson("result-technical.json");
  assert.equal(validateResultClosure(attempt, result).valid, true);
  const collapsedRaw = clone(result);
  collapsedRaw.stages[0].sha256 = collapsedRaw.stages[1].sha256;
  assert.equal(validateResultClosure(attempt, collapsedRaw).valid, false);
  const collapsedFinal = clone(result);
  collapsedFinal.stages[2].sha256 = collapsedFinal.stages[1].sha256;
  assert.equal(validateResultClosure(attempt, collapsedFinal).valid, false);
  const rebound = clone(result);
  rebound.requestFingerprint = "f".repeat(64);
  assert.equal(validateResultClosure(attempt, rebound).valid, false);
  const wrongDuration = clone(result);
  wrongDuration.stages[0].frames -= 1;
  assert.equal(validateResultClosure(attempt, wrongDuration).valid, false);
  assert.equal(validateResultClosure(preparedAttempt(), result).valid, false);
});

test("Batch81 adapter manifest cannot collapse parent/host or self-qualify", () => {
  const trainingRun = readJson("training-run-planned.json");
  const adapter = readJson("adapter-manifest-planned.json");
  assert.equal(validateTrainingAdapterClosure(trainingRun, adapter).valid, true);
  const rebound = clone(adapter);
  rebound.trainingParent.checkpointId = rebound.inferenceHost.checkpointId;
  assert.equal(validateTrainingAdapterClosure(trainingRun, rebound).valid, false);
  const selfQualified = clone(adapter);
  selfQualified.authority.qualificationGranted = true;
  assert.equal(validateTrainingAdapterClosure(trainingRun, selfQualified).valid, false);
  const invalidResume = clone(trainingRun);
  Object.assign(invalidResume.resume, {
    mode: "exact_resume",
    sourceRunId: "training_run_previous",
    optimizerRestored: false,
  });
  assert.equal(validateDocument("trainingRun", invalidResume).valid, false);
  const prematureMaterialized = clone(adapter);
  prematureMaterialized.manifestState = "materialized_unqualified";
  prematureMaterialized.files = [
    {
      role: "adapter_weights",
      relativePath: "adapter/weights.safetensors",
      bytes: 1024,
      sha256: "9".repeat(64),
    },
  ];
  assert.equal(validateTrainingAdapterClosure(trainingRun, prematureMaterialized).valid, false);
});

test("Batch81 level matching is attenuation-only and mathematically closed", () => {
  const receipt = readJson("level-match-receipt.json");
  assert.equal(validateLevelMatchReceipt(receipt).valid, true);
  const amplified = clone(receipt);
  amplified.left.attenuationDb = 1;
  assert.equal(validateLevelMatchReceipt(amplified).valid, false);
  const bothAttenuated = clone(receipt);
  Object.assign(bothAttenuated.left, {
    outputWavSha256: "4".repeat(64),
    postRmsDbfs: -21,
    postPeakDbfs: -5,
    attenuationDb: -1,
  });
  assert.equal(validateLevelMatchReceipt(bothAttenuated).valid, false);
  const badMath = clone(receipt);
  badMath.right.postRmsDbfs = -19;
  assert.equal(validateLevelMatchReceipt(badMath).valid, false);
  const fakeDelta = clone(receipt);
  fakeDelta.postMatchDeltaDb = 0.4;
  assert.equal(validateLevelMatchReceipt(fakeDelta).valid, false);
  const wrongMember = clone(receipt);
  Object.assign(wrongMember.left, {
    outputWavSha256: "4".repeat(64),
    postRmsDbfs: -21,
    postPeakDbfs: -5,
    attenuationDb: -1,
  });
  Object.assign(wrongMember.right, {
    outputWavSha256: wrongMember.right.inputWavSha256,
    postRmsDbfs: -18,
    postPeakDbfs: -3,
    attenuationDb: 0,
  });
  wrongMember.postMatchDeltaDb = -3;
  assert.equal(validateLevelMatchReceipt(wrongMember).valid, false);
});

test("Batch81 human pass is derived only from all raw fields and completed playback", () => {
  const review = readJson("human-response.json").itemReviews[0];
  assert.deepEqual(deriveHumanHighQualityPass(review), {
    serverDerivedAllRequiredDomainFields: true,
    humanHighQualityPass: true,
    reasonCodes: [],
  });
  for (const mutation of [
    (value) => { value.productionUsable = false; },
    (value) => { value.qualityTier = "marginal"; },
    (value) => { value.decisionConfidence = "medium"; },
    (value) => { value.domainFields.uiEventLogicClear = false; },
    (value) => { value.playbackEvidence.requiredSequenceCompleted = false; },
  ]) {
    const invalid = clone(review);
    mutation(invalid);
    assert.equal(deriveHumanHighQualityPass(invalid).humanHighQualityPass, false);
  }
  const manualReplay = clone(review);
  manualReplay.playbackEvidence = {
    firstOnsetMs: 100,
    atLeastOnePlayCompleted: true,
    observedCompletedPlayCount: 1,
  };
  assert.equal(deriveHumanHighQualityPass(manualReplay).humanHighQualityPass, true);
  manualReplay.playbackEvidence.observedCompletedPlayCount = 10001;
  assert.equal(deriveHumanHighQualityPass(manualReplay).humanHighQualityPass, true);
});

test("Batch81 five-layer blind review DAG closes without leaking model identity", () => {
  const dag = fixtureDag();
  assert.deepEqual(validateReviewDag(dag), { valid: true, errors: [] });
  const cli = spawnSync(
    process.execPath,
    [toolPath, "--verify-review-fixture", fixtureDirectory],
    { cwd: repositoryRoot, encoding: "utf8" },
  );
  assert.equal(cli.status, 0, cli.stderr || cli.stdout);
  assert.equal(JSON.parse(cli.stdout).valid, true);
});

test("Batch81 review DAG rejects identity leaks, rebindings, duplicate rows, and level bypass", () => {
  const secretLeak = fixtureDag();
  secretLeak.documents.publicEnvelope.items[0].modelId = "hidden_model";
  assert.equal(validateReviewDag(secretLeak).valid, false);

  const reboundWav = fixtureDag();
  reboundWav.documents.humanResponse.itemReviews[0].servedWavSha256 = "f".repeat(64);
  assert.equal(validateReviewDag(reboundWav).valid, false);

  const nonceRebound = fixtureDag();
  nonceRebound.documents.humanResponse.reviewSessionNonce = "batch81_human_nonce_00000000000000000002";
  resealDag(nonceRebound);
  assert.equal(validateReviewDag(nonceRebound).valid, false);

  const orderCommitmentRebound = fixtureDag();
  orderCommitmentRebound.documents.publicEnvelope.orderPlanCommitmentSha256 = "e".repeat(64);
  resealDag(orderCommitmentRebound);
  assert.equal(validateReviewDag(orderCommitmentRebound).valid, false);

  const duplicate = fixtureDag();
  duplicate.documents.publicEnvelope.items.push(clone(duplicate.documents.publicEnvelope.items[0]));
  assert.equal(validateReviewDag(duplicate).valid, false);

  const pairRebound = fixtureDag();
  pairRebound.documents.sealedControl.pairs[0].leftBlindItemId = "blind_item_right";
  resealDag(pairRebound);
  assert.equal(validateReviewDag(pairRebound).valid, false);

  const revealRoleRebound = fixtureDag();
  revealRoleRebound.documents.postReveal.itemMappings[0].role = "adapter";
  assert.equal(validateReviewDag(revealRoleRebound).valid, false);

  const levelBypass = fixtureDag();
  levelBypass.documents.levelMatches[0].right.outputWavSha256 = "4".repeat(64);
  resealDag(levelBypass);
  const result = validateReviewDag(levelBypass);
  assert.equal(result.valid, false);
  assert.ok(
    result.errors.some((error) => error.includes("did not bind level-matched output")),
    result.errors.join("\n"),
  );
});

test("Batch81 unresolved level match cannot be revealed as an adapter win", () => {
  const dag = fixtureDag();
  Object.assign(dag.documents.levelMatches[0], {
    status: "unresolved_level_mismatch",
    pairDecisionEligible: false,
  });
  Object.assign(dag.documents.postReveal.pairAdjudications[0], {
    derivedWinner: "unresolved",
    levelMatchStatus: "unresolved_level_mismatch",
  });
  resealDag(dag);
  const unresolved = validateReviewDag(dag);
  assert.equal(unresolved.valid, true, unresolved.errors.join("\n"));
  dag.documents.postReveal.pairAdjudications[0].derivedWinner = "adapter";
  assert.equal(validateReviewDag(dag).valid, false);
});

test("Batch81 scope and training selection formulas are mechanical", () => {
  const a1 = ["select", "dismiss", "confirm", "error"].map((taskId, index) => ({
    scopeId: "ui_system_interaction",
    taskId,
    humanHighQualityPass: index < 3,
    unresolvedRuntimeOrNoSignal: false,
    systematicWrongClass: false,
  }));
  assert.equal(deriveA1ScopeDisposition(a1).disposition, "advance_to_a2");
  a1[0].systematicWrongClass = true;
  a1[1].systematicWrongClass = true;
  a1[2].systematicWrongClass = true;
  assert.equal(deriveA1ScopeDisposition(a1).disposition, "stop_scope_after_a1");
  assert.equal(deriveA1ScopeDisposition(a1).stopReason, "systematic_wrong_class_3_of_4");
  const wrongScopeTasks = clone(a1);
  wrongScopeTasks[3].taskId = "warning";
  assert.equal(deriveA1ScopeDisposition(wrongScopeTasks).disposition, "invalid_denominator");

  const candidate = (candidateId, counts) => ({
    candidateId,
    scopeId: "ui_system_interaction",
    taskPassCounts: Object.fromEntries(
      ["select", "dismiss", "confirm", "error"].map((taskId, index) => [taskId, counts[index]]),
    ),
    codecPassCount: 8,
    registeredParentHostPair: true,
  });
  assert.equal(
    deriveRoundBTrainingDisposition([candidate("candidate_a", [3, 3, 3, 3]), candidate("candidate_b", [2, 2, 2, 3])]).disposition,
    "advance_to_adapter",
  );
  assert.equal(
    deriveRoundBTrainingDisposition([candidate("candidate_a", [3, 2, 2, 2]), candidate("candidate_b", [2, 3, 2, 2])]).disposition,
    "awaiting_tied_candidate_budget",
  );
  assert.equal(
    deriveRoundBTrainingDisposition([candidate("candidate_a", [1, 1, 1, 1])]).disposition,
    "do_not_advance_no_training_parent",
  );
  const mismatched = candidate("candidate_b", [2, 2, 2, 2]);
  delete mismatched.taskPassCounts.error;
  mismatched.taskPassCounts.arcane = 2;
  assert.equal(
    deriveRoundBTrainingDisposition([candidate("candidate_a", [2, 2, 2, 2]), mismatched]).disposition,
    "invalid_candidate_denominator",
  );
});

test("Batch81 Round C requires exact 8x3 denominator, nonregression, and +5 pair margin", () => {
  const slots = Array.from({ length: 8 }, (_, specIndex) =>
    Array.from({ length: 3 }, (_, seedIndex) => ({
      slotId: `slot_${specIndex}_${seedIndex}`,
      specId: `spec_${specIndex}`,
      generationSeed: 2026082501 + seedIndex,
      adapterPass: true,
      plainPass: seedIndex === 0,
      plainPlayable: true,
      runtimeStatus: "playable",
      pairWinner: "adapter",
    })),
  ).flat();
  assert.equal(deriveRoundCQualification(slots).qualified, true);
  const duplicateSeed = clone(slots);
  duplicateSeed[1].generationSeed = duplicateSeed[0].generationSeed;
  assert.equal(deriveRoundCQualification(duplicateSeed).qualified, false);
  const unresolvedPass = clone(slots);
  unresolvedPass[0].runtimeStatus = "unresolved_level_mismatch";
  unresolvedPass[0].pairWinner = "unresolved";
  assert.equal(deriveRoundCQualification(unresolvedPass).qualified, false);
  const unplayableWrongWinner = clone(slots);
  unplayableWrongWinner[0].runtimeStatus = "unplayable";
  unplayableWrongWinner[0].adapterPass = false;
  assert.equal(deriveRoundCQualification(unplayableWrongWinner).qualified, false);
});
