import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { TextDecoder } from "node:util";

import Ajv2020 from "ajv/dist/2020.js";

const repositoryRoot = resolve(fileURLToPath(new URL("../..", import.meta.url)));

const SCHEMA_PATHS = Object.freeze({
  attempt: "schemas/sfx/model-generated-sfx-attempt-ledger.v1.schema.json",
  inferenceStart: "schemas/sfx/model-generated-sfx-inference-start-record.v1.schema.json",
  result: "schemas/sfx/model-generated-sfx-result.v1.schema.json",
  trainingRun: "schemas/sfx/model-generated-sfx-training-run.v1.schema.json",
  adapterManifest: "schemas/sfx/model-generated-sfx-adapter-manifest.v1.schema.json",
  levelMatch: "schemas/sfx/model-generated-sfx-level-match-receipt.v1.schema.json",
  publicEnvelope: "schemas/sfx/model-generated-sfx-review-public-envelope.v1.schema.json",
  sealedControl: "schemas/sfx/model-generated-sfx-review-sealed-control.v1.schema.json",
  outerPackage: "schemas/sfx/model-generated-sfx-review-outer-package.v1.schema.json",
  humanResponse: "schemas/sfx/model-generated-sfx-review-human-response.v1.schema.json",
  postReveal: "schemas/sfx/model-generated-sfx-review-post-reveal.v1.schema.json",
});

const ajv = new Ajv2020({ allErrors: true, strict: true });
const validators = Object.freeze(
  Object.fromEntries(
    Object.entries(SCHEMA_PATHS).map(([name, path]) => [
      name,
      ajv.compile(JSON.parse(readFileSync(resolve(repositoryRoot, path), "utf8"))),
    ]),
  ),
);

const PRE_INFERENCE_RETRYABLE_CODES = new Set([
  "preflight_file_lock",
  "preflight_output_volume_unavailable",
  "preflight_worker_spawn_failed",
]);

const SCOPE_TASK_IDS = Object.freeze({
  ui_system_interaction: Object.freeze(["select", "dismiss", "confirm", "error"]),
  game_magic_skill: Object.freeze([
    "charge_release_impact",
    "launch_travel_impact",
    "activation_sustain_collapse",
    "summon_materialize_decay",
  ]),
});

const PUBLIC_SECRET_KEYS = new Set([
  "modelId",
  "modelIdentity",
  "adapterId",
  "adapterSha256",
  "prompt",
  "promptSha256",
  "seed",
  "path",
  "outputPath",
  "runtimeId",
  "runtimeSha256",
  "datasetId",
  "datasetSha256",
  "trainingRunId",
  "machineScore",
  "machineReceiptSha256",
]);

function canonicalize(value) {
  if (Array.isArray(value)) return value.map(canonicalize);
  if (value && typeof value === "object") {
    return Object.fromEntries(
      Object.keys(value)
        .sort()
        .map((key) => [key, canonicalize(value[key])]),
    );
  }
  return value;
}

export function sha256Canonical(value) {
  return createHash("sha256").update(JSON.stringify(canonicalize(value))).digest("hex");
}

export function sha256Raw(value) {
  return createHash("sha256").update(value).digest("hex");
}

export function parseStrictJson(raw) {
  const text = new TextDecoder("utf-8", { fatal: true }).decode(raw);
  if (text.startsWith("\uFEFF")) throw new SyntaxError("UTF-8 BOM is forbidden");
  let cursor = 0;
  const whitespace = /[\u0009\u000A\u000D\u0020]/;
  const skipWhitespace = () => {
    while (cursor < text.length && whitespace.test(text[cursor])) cursor += 1;
  };
  const parseStringToken = () => {
    if (text[cursor] !== '"') throw new SyntaxError(`expected JSON string at ${cursor}`);
    const start = cursor;
    cursor += 1;
    while (cursor < text.length) {
      if (text[cursor] === "\\") {
        cursor += 2;
        continue;
      }
      if (text[cursor] === '"') {
        cursor += 1;
        return JSON.parse(text.slice(start, cursor));
      }
      cursor += 1;
    }
    throw new SyntaxError("unterminated JSON string");
  };
  const parseScalar = () => {
    const start = cursor;
    while (cursor < text.length && !/[\u0009\u000A\u000D\u0020,\]}]/.test(text[cursor])) cursor += 1;
    if (start === cursor) throw new SyntaxError(`expected JSON value at ${cursor}`);
    JSON.parse(text.slice(start, cursor));
  };
  const parseValue = () => {
    skipWhitespace();
    if (text[cursor] === "{") {
      cursor += 1;
      skipWhitespace();
      const keys = new Set();
      if (text[cursor] === "}") {
        cursor += 1;
        return;
      }
      while (cursor < text.length) {
        const key = parseStringToken();
        if (keys.has(key)) throw new SyntaxError(`duplicate JSON key: ${key}`);
        keys.add(key);
        skipWhitespace();
        if (text[cursor] !== ":") throw new SyntaxError(`expected ':' at ${cursor}`);
        cursor += 1;
        parseValue();
        skipWhitespace();
        if (text[cursor] === "}") {
          cursor += 1;
          return;
        }
        if (text[cursor] !== ",") throw new SyntaxError(`expected ',' at ${cursor}`);
        cursor += 1;
        skipWhitespace();
      }
      throw new SyntaxError("unterminated JSON object");
    }
    if (text[cursor] === "[") {
      cursor += 1;
      skipWhitespace();
      if (text[cursor] === "]") {
        cursor += 1;
        return;
      }
      while (cursor < text.length) {
        parseValue();
        skipWhitespace();
        if (text[cursor] === "]") {
          cursor += 1;
          return;
        }
        if (text[cursor] !== ",") throw new SyntaxError(`expected ',' at ${cursor}`);
        cursor += 1;
      }
      throw new SyntaxError("unterminated JSON array");
    }
    if (text[cursor] === '"') {
      parseStringToken();
      return;
    }
    parseScalar();
  };
  parseValue();
  skipWhitespace();
  if (cursor !== text.length) throw new SyntaxError(`trailing JSON content at ${cursor}`);
  return JSON.parse(text);
}

export function validateDocument(name, value) {
  const validator = validators[name];
  if (!validator) return { valid: false, errors: [`unknown contract document: ${name}`] };
  const schemaValid = validator(value);
  const errors = schemaValid
    ? []
    : validator.errors.map((error) => `${error.instancePath || "/"} ${error.message}`);
  const inspectTimestamps = (entry, path = "$") => {
    if (Array.isArray(entry)) {
      entry.forEach((child, index) => inspectTimestamps(child, `${path}[${index}]`));
      return;
    }
    if (!entry || typeof entry !== "object") return;
    for (const [key, child] of Object.entries(entry)) {
      const childPath = `${path}.${key}`;
      if (key.endsWith("AtUtc") && typeof child === "string") {
        const normalized = child.includes(".") ? child : child.replace(/Z$/, ".000Z");
        const parsed = new Date(child);
        if (Number.isNaN(parsed.getTime()) || parsed.toISOString() !== normalized) {
          errors.push(`${childPath} is not a real UTC timestamp`);
        }
      }
      inspectTimestamps(child, childPath);
    }
  };
  if (schemaValid) inspectTimestamps(value);
  return {
    valid: errors.length === 0,
    errors,
  };
}

function sameJson(left, right) {
  return JSON.stringify(canonicalize(left)) === JSON.stringify(canonicalize(right));
}

function unique(values) {
  return new Set(values).size === values.length;
}

function assertUniqueIds(entries, field, label, errors) {
  const values = entries.map((entry) => entry[field]);
  if (!unique(values)) errors.push(`${label} contains duplicate ${field}`);
  return values;
}

function collectSecretPaths(value, path = "$") {
  if (Array.isArray(value)) {
    return value.flatMap((entry, index) => collectSecretPaths(entry, `${path}[${index}]`));
  }
  if (!value || typeof value !== "object") return [];
  const found = [];
  for (const [key, entry] of Object.entries(value)) {
    if (PUBLIC_SECRET_KEYS.has(key)) found.push(`${path}.${key}`);
    found.push(...collectSecretPaths(entry, `${path}.${key}`));
  }
  return found;
}

export function validateInferenceStartEvidence(attempt, record, rawRecord) {
  const errors = [];
  const attemptValidation = validateDocument("attempt", attempt);
  const recordValidation = validateDocument("inferenceStart", record);
  errors.push(...attemptValidation.errors.map((error) => `attempt: ${error}`));
  errors.push(...recordValidation.errors.map((error) => `inferenceStart: ${error}`));
  if (errors.length) return { valid: false, errors };
  try {
    if (!sameJson(parseStrictJson(rawRecord), record)) errors.push("inference-start raw bytes decode to different content");
  } catch (error) {
    errors.push(`inference-start raw bytes are invalid: ${error.message}`);
  }
  for (const field of [
    "attemptId",
    "benchmarkRunId",
    "scopeId",
    "denominatorPosition",
    "requestFingerprint",
    "requestClosureSha256",
    "runtimeClosureSha256",
    "seed",
    "outputDirectoryId",
  ]) {
    if (!sameJson(attempt[field], record[field])) errors.push(`inference-start record rebound ${field}`);
  }
  if (!attempt.inferenceStartedDurable || !attempt.fsyncReceipt) errors.push("attempt does not carry durable inference-start state");
  if (attempt.fsyncReceipt?.writeAheadRecordRawSha256 !== sha256Raw(rawRecord)) {
    errors.push("attempt fsync receipt rebound inference-start raw bytes");
  }
  if (attempt.fsyncReceipt?.persistedAtUtc !== record.persistedAtUtc) {
    errors.push("attempt fsync receipt rebound inference-start timestamp");
  }
  return { valid: errors.length === 0, errors };
}

export function validateAttemptTransition(previous, next, evidence = {}) {
  const errors = [];
  for (const [label, value] of [
    ["previous", previous],
    ["next", next],
  ]) {
    const validation = validateDocument("attempt", value);
    errors.push(...validation.errors.map((error) => `${label}: ${error}`));
  }
  if (errors.length) return { valid: false, errors };

  const immutableFields = [
    "benchmarkRunId",
    "scopeId",
    "denominatorPosition",
    "requestFingerprint",
    "requestClosureSha256",
    "runtimeClosureSha256",
    "seed",
  ];
  const sameAttempt = previous.attemptId === next.attemptId;
  const transition = `${previous.state}->${next.state}`;

  if (sameAttempt) {
    if (![
      "prepared->inference_started",
      "prepared->failed_pre_inference_retryable",
      "prepared->failed_non_retryable",
      "inference_started->succeeded",
      "inference_started->failed_non_retryable",
    ].includes(transition)) {
      errors.push(`forbidden same-attempt transition: ${transition}`);
    }
    if (next.predecessorAttemptId !== previous.predecessorAttemptId) {
      errors.push("same-attempt transition changed predecessorAttemptId");
    }
  } else {
    if (previous.state !== "failed_pre_inference_retryable" || next.state !== "prepared") {
      errors.push("new attempt is allowed only after a retryable pre-inference failure");
    }
    if (next.predecessorAttemptId !== previous.attemptId) {
      errors.push("retry must bind the previous attemptId");
    }
    if (next.outputDirectoryId === previous.outputDirectoryId) {
      errors.push("retry must use a new write-once output directory");
    }
    if (!PRE_INFERENCE_RETRYABLE_CODES.has(previous.failure?.code)) {
      errors.push("retry source failure is not in the pre-inference whitelist");
    }
  }

  for (const field of immutableFields) {
    if (!sameJson(previous[field], next[field])) errors.push(`attempt transition rebound ${field}`);
  }
  if (previous.inferenceStartedDurable || previous.audioBytesObserved) {
    if (!sameAttempt || next.state === "prepared") errors.push("inference-started or audio-bearing attempt cannot retry");
  }
  if (previous.inferenceStartedDurable) {
    if (!next.inferenceStartedDurable) errors.push("attempt lost its durable inference-start state");
    if (!sameJson(previous.fsyncReceipt, next.fsyncReceipt)) errors.push("attempt rebound its inference-start fsync receipt");
  }
  if (transition === "prepared->inference_started" && (!next.inferenceStartedDurable || !next.fsyncReceipt)) {
    errors.push("inference_started must already have a durable fsync receipt");
  }
  if (transition === "prepared->inference_started") {
    if (!evidence.inferenceStartRecord || !evidence.inferenceStartRaw) {
      errors.push("inference_started transition lacks its strict write-ahead record evidence");
    } else {
      const startValidation = validateInferenceStartEvidence(
        next,
        evidence.inferenceStartRecord,
        evidence.inferenceStartRaw,
      );
      errors.push(...startValidation.errors);
    }
  }
  if (next.inferenceStartedDurable && !next.fsyncReceipt) errors.push("durable inference start lacks fsync receipt");
  if (next.audioBytesObserved && !next.inferenceStartedDurable) {
    errors.push("audio bytes cannot precede the durable inference-start record");
  }
  return { valid: errors.length === 0, errors };
}

export function validateResultClosure(attempt, result) {
  const errors = [];
  const attemptValidation = validateDocument("attempt", attempt);
  const resultValidation = validateDocument("result", result);
  errors.push(...attemptValidation.errors.map((error) => `attempt: ${error}`));
  errors.push(...resultValidation.errors.map((error) => `result: ${error}`));
  if (errors.length) return { valid: false, errors };

  const bindings = [
    ["attemptId", attempt.attemptId],
    ["requestFingerprint", attempt.requestFingerprint],
    ["requestClosureSha256", attempt.requestClosureSha256],
    ["runtimeClosureSha256", attempt.runtimeClosureSha256],
    ["seed", attempt.seed],
    ["denominatorPosition", attempt.denominatorPosition],
  ];
  for (const [field, expected] of bindings) {
    if (!sameJson(result[field], expected)) errors.push(`result rebound ${field}`);
  }
  if (attempt.state !== "succeeded") errors.push("technical result requires a succeeded attempt");
  if (result.stages[0]?.sha256 === result.stages[1]?.sha256) {
    errors.push("model-native raw and delivery input identities were collapsed");
  }
  if (result.stages[1]?.sha256 === result.stages[2]?.sha256) {
    errors.push("delivery input and delivery final identities were collapsed");
  }
  for (const stage of result.stages) {
    if (stage.frames * 1000 !== result.durationMs * stage.sampleRateHz) {
      errors.push(`${stage.stage} frame count does not match requested duration`);
    }
  }
  const deliveryFormat = ({ frames, sampleRateHz, channels, bitsPerSample, encoding }) => ({
    frames,
    sampleRateHz,
    channels,
    bitsPerSample,
    encoding,
  });
  if (!sameJson(deliveryFormat(result.stages[1]), deliveryFormat(result.stages[2]))) {
    errors.push("delivery input and final PCM formats diverged");
  }
  return { valid: errors.length === 0, errors };
}

export function validateTrainingAdapterClosure(trainingRun, adapterManifest) {
  const errors = [];
  for (const [name, value] of [
    ["trainingRun", trainingRun],
    ["adapterManifest", adapterManifest],
  ]) {
    const validation = validateDocument(name, value);
    errors.push(...validation.errors.map((error) => `${name}: ${error}`));
  }
  if (errors.length) return { valid: false, errors };
  if (adapterManifest.trainingRunId !== trainingRun.trainingRunId) errors.push("adapter rebound trainingRunId");
  if (adapterManifest.trainingRunSha256 !== sha256Canonical(trainingRun)) errors.push("adapter rebound trainingRunSha256");
  if (adapterManifest.scopeId !== trainingRun.scopeId) errors.push("adapter rebound scopeId");
  if (adapterManifest.configId !== trainingRun.configId) errors.push("adapter rebound configId");
  if (adapterManifest.trainingSeedId !== trainingRun.trainingSeedId) errors.push("adapter rebound trainingSeedId");
  for (const field of ["trainingParent", "inferenceHost"]) {
    const left = adapterManifest[field];
    const right = trainingRun[field];
    if (left.checkpointId !== right.checkpointId || left.revision !== right.revision || left.weightsSha256 !== right.weightsSha256 || left.configSha256 !== right.configSha256) {
      errors.push(`adapter rebound ${field}`);
    }
  }
  if (trainingRun.trainingParent.checkpointId === trainingRun.inferenceHost.checkpointId) {
    errors.push("training parent and inference host identities were collapsed");
  }
  if (adapterManifest.datasetManifestSha256 !== trainingRun.datasetManifestSha256) {
    errors.push("adapter rebound datasetManifestSha256");
  }
  if (!unique(adapterManifest.targetModules.map((module) => module.name))) {
    errors.push("adapter targetModules contain duplicate module names");
  }
  if (!unique(adapterManifest.files.map((file) => file.relativePath))) {
    errors.push("adapter files contain duplicate relative paths");
  }
  if (adapterManifest.manifestState === "planned_unmaterialized" && trainingRun.state !== "planned_not_executed") {
    errors.push("planned adapter manifest must bind a planned_not_executed training run");
  }
  if (adapterManifest.manifestState === "materialized_unqualified") {
    if (trainingRun.state !== "completed" || !trainingRun.adapterOutput) {
      errors.push("materialized adapter requires a completed training run output");
    } else {
      if (trainingRun.adapterOutput.adapterId !== adapterManifest.adapterId) {
        errors.push("adapter rebound completed output adapterId");
      }
      const outputFile = adapterManifest.files.find(
        (file) => file.sha256 === trainingRun.adapterOutput.sha256 && file.bytes === trainingRun.adapterOutput.bytes,
      );
      if (!outputFile) errors.push("adapter files do not contain the completed training output bytes");
    }
  }
  if (adapterManifest.externalQualificationReceiptSha256 !== null) {
    errors.push("adapter manifest cannot self-attach a qualification receipt");
  }
  return { valid: errors.length === 0, errors };
}

export function validateLevelMatchReceipt(receipt) {
  const validation = validateDocument("levelMatch", receipt);
  const errors = [...validation.errors];
  if (errors.length) return { valid: false, errors };
  for (const side of ["left", "right"]) {
    const entry = receipt[side];
    if (entry.attenuationDb > 0) errors.push(`${side} used forbidden amplification`);
    if (Math.abs(entry.postRmsDbfs - (entry.preRmsDbfs + entry.attenuationDb)) > 0.05) {
      errors.push(`${side} RMS does not close attenuation math`);
    }
    if (Math.abs(entry.postPeakDbfs - (entry.prePeakDbfs + entry.attenuationDb)) > 0.05) {
      errors.push(`${side} peak does not close attenuation math`);
    }
    if (entry.attenuationDb === 0 && entry.inputWavSha256 !== entry.outputWavSha256) {
      errors.push(`${side} zero-attenuation output changed bytes`);
    }
    if (entry.attenuationDb < 0 && entry.inputWavSha256 === entry.outputWavSha256) {
      errors.push(`${side} attenuated output reused input hash`);
    }
  }
  if (Math.max(receipt.left.attenuationDb, receipt.right.attenuationDb) !== 0) {
    errors.push("level match attenuated both members instead of only the louder member");
  }
  if (receipt.status === "resolved") {
    const derivedDelta = receipt.left.postRmsDbfs - receipt.right.postRmsDbfs;
    if (Math.abs(receipt.postMatchDeltaDb - derivedDelta) > 0.05) {
      errors.push("postMatchDeltaDb does not equal the post-match RMS difference");
    }
    if (Math.abs(receipt.postMatchDeltaDb) > receipt.algorithm.toleranceDb) {
      errors.push("resolved level match exceeds tolerance");
    }
    if (receipt.left.preRmsDbfs < receipt.algorithm.audibleFloorDbfs || receipt.right.preRmsDbfs < receipt.algorithm.audibleFloorDbfs) {
      errors.push("resolved level match contains a member below audible floor");
    }
    if (receipt.left.postPeakDbfs > receipt.algorithm.peakGuardDbfs || receipt.right.postPeakDbfs > receipt.algorithm.peakGuardDbfs) {
      errors.push("resolved level match violates the peak guard");
    }
    if (receipt.left.preRmsDbfs > receipt.right.preRmsDbfs && receipt.right.attenuationDb !== 0) {
      errors.push("level match attenuated the quieter right member");
    }
    if (receipt.right.preRmsDbfs > receipt.left.preRmsDbfs && receipt.left.attenuationDb !== 0) {
      errors.push("level match attenuated the quieter left member");
    }
    if (receipt.left.preRmsDbfs === receipt.right.preRmsDbfs && (receipt.left.attenuationDb !== 0 || receipt.right.attenuationDb !== 0)) {
      errors.push("level match attenuated an already matched pair");
    }
  }
  return { valid: errors.length === 0, errors };
}

export function deriveHumanHighQualityPass(review, expectedScope = review.scopeId) {
  const reasons = [];
  const common = [
    ["eventClarity", "event_clarity"],
    ["causalCoherence", "causal_coherence"],
    ["themeIdentityClear", "theme_identity_clear"],
    ["comfort", "comfort"],
    ["repetitionSuitable", "repetition_suitable"],
    ["productionUsable", "production_usable"],
  ];
  for (const [field, reason] of common) if (review[field] !== true) reasons.push(reason);
  const expectedKind = expectedScope === "ui_system_interaction" ? "ui" : "magic";
  const domainFields = review.domainFields;
  const domainFieldNames =
    expectedKind === "ui"
      ? ["uiEventLogicClear", "singleContinuousObject", "endingBoundaryClear", "repeatProtocolSuitable"]
      : ["phaseOrderClear", "energyArcClear", "skillIdentityClear", "terminalTransitionCoherent"];
  const serverDerivedAllRequiredDomainFields =
    domainFields?.kind === expectedKind && domainFieldNames.every((field) => domainFields[field] === true);
  if (!serverDerivedAllRequiredDomainFields) reasons.push("required_domain_fields");
  if (!new Set(["solid", "exceptional"]).has(review.qualityTier)) reasons.push("quality_tier");
  if (review.decisionConfidence !== "high") reasons.push("decision_confidence");
  const playback = review.playbackEvidence;
  const legacySequenceComplete =
    playback?.requiredSequenceCompleted === true &&
    playback?.requiredSequenceOnsetsMs?.length === (expectedKind === "ui" ? 8 : 3);
  const historicalSinglePlayComplete =
    playback?.singlePlayCompleted === true && playback?.observedPlayCount === 1;
  const manualReplayComplete =
    playback?.atLeastOnePlayCompleted === true &&
    Number.isInteger(playback?.observedCompletedPlayCount) &&
    playback.observedCompletedPlayCount >= 1;
  if (!legacySequenceComplete && !historicalSinglePlayComplete && !manualReplayComplete) {
    reasons.push("required_playback");
  }
  return {
    serverDerivedAllRequiredDomainFields,
    humanHighQualityPass: reasons.length === 0,
    reasonCodes: reasons,
  };
}

function validatePlayback(publicItem, review, scopeId, errors) {
  const expectedCount = scopeId === "ui_system_interaction" ? 8 : 3;
  const expectedFormula = scopeId === "ui_system_interaction" ? "max_duration_plus_200_700" : "max_duration_plus_500_2500";
  const expectedInterval =
    scopeId === "ui_system_interaction"
      ? Math.max(publicItem.audioDurationMs + 200, 700)
      : Math.max(publicItem.audioDurationMs + 500, 2500);
  const protocol = publicItem.playbackProtocol;
  if (protocol.requiredRepeatCount !== expectedCount) errors.push(`${publicItem.blindItemId} wrong repeat count`);
  if (protocol.repeatIntervalFormula !== expectedFormula) errors.push(`${publicItem.blindItemId} wrong repeat formula`);
  if (protocol.repeatIntervalMs !== expectedInterval) errors.push(`${publicItem.blindItemId} wrong repeat interval`);
  const onsets = review.playbackEvidence.requiredSequenceOnsetsMs;
  if (onsets.length !== expectedCount) errors.push(`${publicItem.blindItemId} incomplete required onset sequence`);
  if (onsets.length && onsets[0] < review.playbackEvidence.singleOnsetMs + publicItem.audioDurationMs) {
    errors.push(`${publicItem.blindItemId} required sequence began before the single play ended`);
  }
  for (let index = 1; index < onsets.length; index += 1) {
    if (Math.abs(onsets[index] - onsets[index - 1] - expectedInterval) > protocol.onsetToleranceMs) {
      errors.push(`${publicItem.blindItemId} onset interval outside tolerance`);
    }
  }
  if (review.repetitionSuitable && !review.playbackEvidence.requiredSequenceCompleted) {
    errors.push(`${publicItem.blindItemId} repetitionSuitable lacks completed required sequence`);
  }
}

function derivePairWinner(pairDecision, controlPair, levelReceipt) {
  if (levelReceipt.status !== "resolved") return "unresolved";
  if (pairDecision === "tie" || pairDecision === "both_reject") return pairDecision;
  const selectedRole = pairDecision === "blind_left" ? controlPair.leftRole : controlPair.rightRole;
  return selectedRole;
}

export function validateReviewDag({ documents, rawDocuments }) {
  const errors = [];
  const names = ["publicEnvelope", "sealedControl", "outerPackage", "humanResponse", "postReveal"];
  for (const name of names) {
    const validation = validateDocument(name, documents[name]);
    errors.push(...validation.errors.map((error) => `${name}: ${error}`));
  }
  for (const receipt of documents.levelMatches) {
    const validation = validateLevelMatchReceipt(receipt);
    errors.push(...validation.errors.map((error) => `levelMatch: ${error}`));
  }
  try {
    if (!sameJson(JSON.parse(rawDocuments.sealedControl.toString("utf8")), documents.sealedControl)) {
      errors.push("sealed control raw bytes decode to different content");
    }
    if (!sameJson(JSON.parse(rawDocuments.humanResponse.toString("utf8")), documents.humanResponse)) {
      errors.push("human response raw bytes decode to different content");
    }
    if (rawDocuments.levelMatches.length !== documents.levelMatches.length) {
      errors.push("level-match raw/document denominator mismatch");
    } else {
      rawDocuments.levelMatches.forEach((raw, index) => {
        if (!sameJson(JSON.parse(raw.toString("utf8")), documents.levelMatches[index])) {
          errors.push(`level-match raw bytes ${index} decode to different content`);
        }
      });
    }
  } catch (error) {
    errors.push(`raw review artifact is not strict JSON: ${error.message}`);
  }
  if (errors.length) return { valid: false, errors };

  const publicEnvelope = documents.publicEnvelope;
  const sealedControl = documents.sealedControl;
  const outerPackage = documents.outerPackage;
  const humanResponse = documents.humanResponse;
  const postReveal = documents.postReveal;
  const sessionValues = [publicEnvelope, sealedControl, outerPackage, humanResponse, postReveal].map(
    (value) => value.reviewSessionId,
  );
  if (new Set(sessionValues).size !== 1) errors.push("review session rebound across DAG");
  const benchmarkValues = [publicEnvelope, sealedControl, outerPackage].map((value) => value.benchmarkManifestSha256);
  if (new Set(benchmarkValues).size !== 1) errors.push("benchmark manifest rebound across DAG");
  if (publicEnvelope.orderPlanCommitmentSha256 !== sealedControl.balancePlan.planSha256) {
    errors.push("public order commitment does not bind the sealed balance plan");
  }

  const publicCanonical = sha256Canonical(publicEnvelope);
  const controlCanonical = sha256Canonical(sealedControl);
  const outerCanonical = sha256Canonical(outerPackage);
  const humanCanonical = sha256Canonical(humanResponse);
  const controlRaw = sha256Raw(rawDocuments.sealedControl);
  const humanRaw = sha256Raw(rawDocuments.humanResponse);
  const secretPaths = collectSecretPaths(publicEnvelope);
  if (secretPaths.length) errors.push(`public envelope leaked secrets: ${secretPaths.join(", ")}`);

  if (outerPackage.publicEnvelopeCanonicalSha256 !== publicCanonical) errors.push("outer package rebound public envelope");
  if (outerPackage.sealedControlCanonicalSha256 !== controlCanonical) errors.push("outer package rebound sealed control canonical hash");
  if (outerPackage.sealedControlRawCommitmentSha256 !== controlRaw) errors.push("outer package rebound sealed control raw commitment");
  if (humanResponse.outerPackageCanonicalSha256 !== outerCanonical) errors.push("human response rebound outer package");
  if (humanResponse.publicEnvelopeCanonicalSha256 !== publicCanonical) errors.push("human response rebound public envelope");
  if (humanResponse.sealedControlRawCommitmentSha256 !== controlRaw) errors.push("human response rebound sealed control commitment");
  if (outerPackage.reviewSessionNonceSha256 !== sha256Raw(Buffer.from(humanResponse.reviewSessionNonce, "utf8"))) {
    errors.push("human response rebound the server-issued review-session nonce");
  }
  if (postReveal.outerPackageCanonicalSha256 !== outerCanonical) errors.push("post reveal rebound outer package");
  if (postReveal.humanResponseRawSha256 !== humanRaw) errors.push("post reveal rebound human response raw bytes");
  if (postReveal.humanResponseCanonicalSha256 !== humanCanonical) errors.push("post reveal rebound human response canonical hash");
  if (postReveal.revealedControlRawSha256 !== controlRaw || postReveal.sealedControlRawCommitmentSha256 !== controlRaw) {
    errors.push("post reveal control bytes do not equal pre-review commitment");
  }
  if (postReveal.revealedControlCanonicalSha256 !== controlCanonical) errors.push("post reveal rebound control canonical hash");

  const publicItems = new Map(publicEnvelope.items.map((item) => [item.blindItemId, item]));
  const controlItems = new Map(sealedControl.items.map((item) => [item.blindItemId, item]));
  const responseItems = new Map(humanResponse.itemReviews.map((item) => [item.blindItemId, item]));
  const revealMappings = new Map(postReveal.itemMappings.map((item) => [item.blindItemId, item]));
  const revealOutcomes = new Map(postReveal.derivedItemOutcomes.map((item) => [item.blindItemId, item]));
  assertUniqueIds(publicEnvelope.items, "blindItemId", "public items", errors);
  assertUniqueIds(sealedControl.items, "blindItemId", "control items", errors);
  assertUniqueIds(humanResponse.itemReviews, "blindItemId", "response items", errors);
  assertUniqueIds(postReveal.itemMappings, "blindItemId", "reveal mappings", errors);
  assertUniqueIds(postReveal.derivedItemOutcomes, "blindItemId", "reveal outcomes", errors);
  if (!unique(sealedControl.items.map((item) => item.slotId))) errors.push("control items contain duplicate slotId");
  if (!unique(sealedControl.items.map((item) => item.attemptId))) errors.push("control items contain duplicate attemptId");
  if (!unique(sealedControl.items.map((item) => item.resultSha256))) errors.push("control items contain duplicate resultSha256");
  const expectedIds = [...publicItems.keys()];
  publicEnvelope.items.forEach((item, index) => {
    if (item.order !== index + 1) errors.push(`${item.blindItemId} public item order is not contiguous`);
  });
  humanResponse.itemReviews.forEach((item, index) => {
    if (item.order !== index + 1) errors.push(`${item.blindItemId} response item order is not contiguous`);
  });
  for (const [label, map] of [
    ["control", controlItems],
    ["response", responseItems],
    ["reveal mapping", revealMappings],
    ["reveal outcome", revealOutcomes],
  ]) {
    if (!sameJson([...map.keys()], expectedIds)) errors.push(`${label} item order or denominator mismatch`);
  }
  if (outerPackage.itemCount !== expectedIds.length || sealedControl.fixedDenominator.expectedSlotCount !== expectedIds.length) {
    errors.push("outer/control item denominator mismatch");
  }
  if (!sameJson(sealedControl.fixedDenominator.slotIds, sealedControl.items.map((item) => item.slotId))) {
    errors.push("sealed control slot denominator mismatch");
  }

  for (const blindItemId of expectedIds) {
    const publicItem = publicItems.get(blindItemId);
    const controlItem = controlItems.get(blindItemId);
    const responseItem = responseItems.get(blindItemId);
    const mapping = revealMappings.get(blindItemId);
    const outcome = revealOutcomes.get(blindItemId);
    if (controlItem.finalWavSha256 !== publicItem.servedWavSha256 || responseItem.servedWavSha256 !== publicItem.servedWavSha256) {
      errors.push(`${blindItemId} served WAV rebound`);
    }
    if (responseItem.scopeId !== publicEnvelope.scopeId) errors.push(`${blindItemId} response scope rebound`);
    if (mapping.attemptId !== controlItem.attemptId || mapping.modelIdentitySha256 !== controlItem.modelIdentitySha256 || mapping.adapterSha256 !== controlItem.adapterSha256) {
      errors.push(`${blindItemId} reveal mapping rebound control identity`);
    }
    validatePlayback(publicItem, responseItem, publicEnvelope.scopeId, errors);
    const derived = deriveHumanHighQualityPass(responseItem, publicEnvelope.scopeId);
    if (outcome.serverDerivedAllRequiredDomainFields !== derived.serverDerivedAllRequiredDomainFields || outcome.humanHighQualityPass !== derived.humanHighQualityPass || !sameJson(outcome.reasonCodes, derived.reasonCodes)) {
      errors.push(`${blindItemId} reveal outcome does not match raw human fields`);
    }
  }

  const publicPairs = new Map(publicEnvelope.pairs.map((pair) => [pair.blindPairId, pair]));
  const controlPairs = new Map(sealedControl.pairs.map((pair) => [pair.blindPairId, pair]));
  const responsePairs = new Map(humanResponse.pairDecisions.map((pair) => [pair.blindPairId, pair]));
  const revealPairs = new Map(postReveal.pairAdjudications.map((pair) => [pair.blindPairId, pair]));
  assertUniqueIds(publicEnvelope.pairs, "blindPairId", "public pairs", errors);
  assertUniqueIds(sealedControl.pairs, "blindPairId", "control pairs", errors);
  assertUniqueIds(humanResponse.pairDecisions, "blindPairId", "response pairs", errors);
  assertUniqueIds(postReveal.pairAdjudications, "blindPairId", "reveal pairs", errors);
  const levelBySha = new Map(
    documents.levelMatches.map((receipt, index) => [sha256Raw(rawDocuments.levelMatches[index]), receipt]),
  );
  if (!unique(documents.levelMatches.map((receipt) => receipt.blindPairId))) {
    errors.push("level-match receipts contain duplicate blindPairId");
  }
  if (levelBySha.size !== documents.levelMatches.length) errors.push("level-match receipts contain duplicate raw bytes");
  if (outerPackage.pairCount !== publicPairs.size) errors.push("outer pair denominator mismatch");
  if (documents.levelMatches.length !== publicPairs.size) errors.push("level-match receipt denominator mismatch");
  for (const [label, map] of [
    ["control", controlPairs],
    ["response", responsePairs],
    ["reveal", revealPairs],
  ]) {
    if (!sameJson([...map.keys()], [...publicPairs.keys()])) errors.push(`${label} pair order or denominator mismatch`);
  }
  const pairedBlindItems = new Set();
  for (const [blindPairId, publicPair] of publicPairs) {
    const controlPair = controlPairs.get(blindPairId);
    const responsePair = responsePairs.get(blindPairId);
    const revealPair = revealPairs.get(blindPairId);
    if (!controlPair || !responsePair || !revealPair) {
      errors.push(`${blindPairId} missing pair layer`);
      continue;
    }
    if (publicPair.leftBlindItemId === publicPair.rightBlindItemId) {
      errors.push(`${blindPairId} paired an item with itself`);
    }
    for (const blindItemId of [publicPair.leftBlindItemId, publicPair.rightBlindItemId]) {
      if (!publicItems.has(blindItemId)) errors.push(`${blindPairId} references an unknown public item`);
      if (pairedBlindItems.has(blindItemId)) errors.push(`${blindItemId} appears in more than one blind pair`);
      pairedBlindItems.add(blindItemId);
    }
    if (
      publicPair.leftBlindItemId !== controlPair.leftBlindItemId ||
      publicPair.rightBlindItemId !== controlPair.rightBlindItemId
    ) {
      errors.push(`${blindPairId} control pair membership rebound`);
    }
    if (
      new Set([controlPair.leftRole, controlPair.rightRole]).size !== 2 ||
      !new Set([controlPair.leftRole, controlPair.rightRole]).has("plain") ||
      !new Set([controlPair.leftRole, controlPair.rightRole]).has("adapter")
    ) {
      errors.push(`${blindPairId} must contain exactly one plain and one adapter role`);
    }
    for (const [side, blindItemId] of [
      ["left", controlPair.leftBlindItemId],
      ["right", controlPair.rightBlindItemId],
    ]) {
      const expectedRole = controlPair[`${side}Role`];
      const mapping = revealMappings.get(blindItemId);
      const controlItem = controlItems.get(blindItemId);
      if (mapping?.role !== expectedRole) errors.push(`${blindItemId} reveal role rebound sealed control`);
      if (expectedRole === "plain") {
        if (controlItem?.adapterSha256 !== null || mapping?.adapterSha256 !== null) {
          errors.push(`${blindItemId} plain role carried an adapter identity`);
        }
      } else if (!controlItem?.adapterSha256 || mapping?.adapterSha256 !== controlItem.adapterSha256) {
        errors.push(`${blindItemId} adapter role lacks its sealed adapter identity`);
      }
    }
    if (publicPair.levelMatchTransformReceiptSha256 !== controlPair.levelMatchTransformReceiptSha256 || publicPair.levelMatchTransformReceiptSha256 !== responsePair.levelMatchTransformReceiptSha256) {
      errors.push(`${blindPairId} level-match receipt rebound`);
    }
    const levelReceipt = levelBySha.get(publicPair.levelMatchTransformReceiptSha256);
    if (!levelReceipt || levelReceipt.blindPairId !== blindPairId) {
      errors.push(`${blindPairId} level-match receipt missing or rebound`);
      continue;
    }
    if (
      levelReceipt.left.inputWavSha256 !== publicItems.get(publicPair.leftBlindItemId)?.servedWavSha256 ||
      levelReceipt.right.inputWavSha256 !== publicItems.get(publicPair.rightBlindItemId)?.servedWavSha256
    ) {
      errors.push(`${blindPairId} level match did not originate from individual delivery-final WAVs`);
    }
    if (
      levelReceipt.left.outputWavSha256 !== publicPair.leftLevelMatchedWavSha256 ||
      levelReceipt.right.outputWavSha256 !== publicPair.rightLevelMatchedWavSha256
    ) {
      errors.push(`${blindPairId} public pair playback did not bind level-matched output WAVs`);
    }
    if (
      responsePair.leftLevelMatchedWavSha256 !== publicPair.leftLevelMatchedWavSha256 ||
      responsePair.rightLevelMatchedWavSha256 !== publicPair.rightLevelMatchedWavSha256
    ) {
      errors.push(`${blindPairId} human pair decision rebound level-matched WAVs`);
    }
    const winner = derivePairWinner(responsePair.decision, controlPair, levelReceipt);
    const adapterRole = controlPair.leftRole === "adapter" ? "left" : "right";
    const plainRole = controlPair.leftRole === "plain" ? "left" : "right";
    if (revealPair.blindDecision !== responsePair.decision || revealPair.adapterRole !== adapterRole || revealPair.plainRole !== plainRole || revealPair.derivedWinner !== winner || revealPair.levelMatchStatus !== levelReceipt.status) {
      errors.push(`${blindPairId} reveal pair adjudication mismatch`);
    }
  }
  for (const blindItemId of expectedIds) {
    if (!pairedBlindItems.has(blindItemId) && revealMappings.get(blindItemId)?.role !== "unpaired") {
      errors.push(`${blindItemId} unpaired item was revealed as a pair role`);
    }
  }
  return { valid: errors.length === 0, errors };
}

export function deriveA1ScopeDisposition(taskRows) {
  const taskIds = taskRows.map((row) => row.taskId);
  const scopeIds = taskRows.map((row) => row.scopeId);
  const expectedTaskIds = scopeIds.length && new Set(scopeIds).size === 1 ? SCOPE_TASK_IDS[scopeIds[0]] : undefined;
  if (taskRows.length !== 4 || !unique(taskIds) || !expectedTaskIds || !sameJson([...taskIds].sort(), [...expectedTaskIds].sort())) {
    return { valid: false, disposition: "invalid_denominator", passCount: 0 };
  }
  if (
    taskRows.some(
      (row) =>
        typeof row.unresolvedRuntimeOrNoSignal !== "boolean" ||
        typeof row.systematicWrongClass !== "boolean",
    )
  ) {
    return { valid: false, disposition: "invalid_denominator", passCount: 0 };
  }
  const passCount = taskRows.filter((row) => row.humanHighQualityPass === true).length;
  const unresolvedRuntimeOrNoSignalCount = taskRows.filter(
    (row) => row.unresolvedRuntimeOrNoSignal === true,
  ).length;
  const systematicWrongClassCount = taskRows.filter(
    (row) => row.systematicWrongClass === true,
  ).length;
  const stopped = unresolvedRuntimeOrNoSignalCount >= 3 || systematicWrongClassCount >= 3;
  let stopReason = null;
  if (unresolvedRuntimeOrNoSignalCount >= 3 && systematicWrongClassCount >= 3) {
    stopReason = "unresolved_and_systematic_wrong_class";
  } else if (unresolvedRuntimeOrNoSignalCount >= 3) {
    stopReason = "unresolved_runtime_or_no_signal_3_of_4";
  } else if (systematicWrongClassCount >= 3) {
    stopReason = "systematic_wrong_class_3_of_4";
  }
  return {
    valid: true,
    passCount,
    unresolvedRuntimeOrNoSignalCount,
    systematicWrongClassCount,
    stopReason,
    disposition: stopped ? "stop_scope_after_a1" : "advance_to_a2",
  };
}

export function deriveRoundBTrainingDisposition(candidates) {
  if (!unique(candidates.map((candidate) => candidate.candidateId))) {
    return { disposition: "invalid_candidate_denominator", candidateIds: [] };
  }
  const scopeIds = candidates.map((candidate) => candidate.scopeId);
  const expectedTaskIds = scopeIds.length && new Set(scopeIds).size === 1 ? SCOPE_TASK_IDS[scopeIds[0]] : undefined;
  const taskSets = candidates.map((candidate) => Object.keys(candidate.taskPassCounts).sort());
  if (
    taskSets.length > 0 &&
    (!expectedTaskIds || taskSets.some((taskIds) => taskIds.length !== 4 || !sameJson(taskIds, [...expectedTaskIds].sort())))
  ) {
    return { disposition: "invalid_candidate_denominator", candidateIds: [] };
  }
  const eligible = candidates.filter((candidate) => {
    const counts = Object.values(candidate.taskPassCounts);
    return counts.length === 4 && counts.every((count) => Number.isInteger(count) && count >= 2 && count <= 3) && counts.reduce((sum, count) => sum + count, 0) >= 8 && candidate.codecPassCount === 8 && candidate.registeredParentHostPair === true;
  });
  if (eligible.length === 0) return { disposition: "do_not_advance_no_training_parent", candidateIds: [] };
  const dominates = (left, right) => {
    const taskIds = Object.keys(left.taskPassCounts);
    const leftTotal = taskIds.reduce((sum, taskId) => sum + left.taskPassCounts[taskId], 0);
    const rightTotal = taskIds.reduce((sum, taskId) => sum + right.taskPassCounts[taskId], 0);
    return taskIds.every((taskId) => left.taskPassCounts[taskId] >= right.taskPassCounts[taskId]) && leftTotal >= rightTotal + 3;
  };
  const nondominated = eligible.filter((candidate) => !eligible.some((other) => other !== candidate && dominates(other, candidate)));
  if (nondominated.length === 1) {
    return { disposition: "advance_to_adapter", candidateIds: [nondominated[0].candidateId] };
  }
  return {
    disposition: "awaiting_tied_candidate_budget",
    candidateIds: nondominated.map((candidate) => candidate.candidateId).sort(),
  };
}

export function deriveRoundCQualification(slots) {
  const errors = [];
  if (slots.length !== 24) errors.push("round C denominator must contain exactly 24 slots");
  const slotIds = slots.map((slot) => slot.slotId);
  if (!unique(slotIds)) errors.push("round C slot IDs must be unique");
  const bySpec = new Map();
  for (const slot of slots) {
    if (!bySpec.has(slot.specId)) bySpec.set(slot.specId, []);
    bySpec.get(slot.specId).push(slot);
  }
  if (bySpec.size !== 8 || [...bySpec.values()].some((rows) => rows.length !== 3)) {
    errors.push("round C must contain eight family-specific specs with three seeds each");
  }
  let adapterPassTotal = 0;
  let adapterWins = 0;
  let plainWins = 0;
  const validRuntimeStatuses = new Set(["playable", "unplayable", "unresolved_level_mismatch"]);
  const validPairWinners = new Set(["adapter", "plain", "tie", "both_reject", "unresolved"]);
  for (const rows of bySpec.values()) {
    if (!unique(rows.map((row) => row.generationSeed))) errors.push("family-specific spec reused a generation seed");
    const adapterPasses = rows.filter((row) => row.adapterPass).length;
    const plainPasses = rows.filter((row) => row.plainPass).length;
    adapterPassTotal += adapterPasses;
    if (adapterPasses < 2) errors.push("family-specific spec is below adapter 2/3");
    if (adapterPasses < plainPasses) errors.push("family-specific spec regressed against plain host");
  }
  for (const slot of slots) {
    if (!Number.isInteger(slot.generationSeed) || slot.generationSeed < 0) errors.push("invalid generation seed");
    if (typeof slot.adapterPass !== "boolean" || typeof slot.plainPass !== "boolean" || typeof slot.plainPlayable !== "boolean") {
      errors.push("round C slot is missing boolean pass/playability fields");
    }
    if (!validRuntimeStatuses.has(slot.runtimeStatus)) errors.push("invalid runtime status");
    if (!validPairWinners.has(slot.pairWinner)) errors.push("invalid pair winner");
    if (slot.runtimeStatus === "unplayable" && slot.adapterPass) errors.push("unplayable adapter slot cannot pass");
    if (slot.runtimeStatus === "unplayable" && slot.plainPlayable && slot.pairWinner !== "plain") {
      errors.push("unplayable adapter must yield the pair win to a playable plain host");
    }
    if (slot.runtimeStatus === "unresolved_level_mismatch" && slot.adapterPass) {
      errors.push("unresolved level mismatch cannot produce an adapter pass");
    }
    if (slot.runtimeStatus === "unresolved_level_mismatch" && slot.pairWinner !== "unresolved") {
      errors.push("unresolved level mismatch cannot assign pair winner");
    }
    if (slot.pairWinner === "adapter") adapterWins += 1;
    if (slot.pairWinner === "plain") plainWins += 1;
  }
  if (adapterPassTotal < 16) errors.push("adapter total is below 16/24");
  if (adapterWins - plainWins < 5) errors.push("adapter pair-win margin is below +5");
  return {
    qualified: errors.length === 0,
    adapterPassTotal,
    adapterWins,
    plainWins,
    errors,
  };
}

function readStrictJson(path) {
  return parseStrictJson(readFileSync(path));
}

export function loadReviewDagFixture(directory) {
  const names = {
    publicEnvelope: "public-listener-envelope.json",
    sealedControl: "sealed-pre-review-control.json",
    outerPackage: "outer-review-package.json",
    humanResponse: "human-response.json",
    postReveal: "post-review-reveal.json",
  };
  const documents = Object.fromEntries(
    Object.entries(names).map(([name, file]) => [name, readStrictJson(resolve(directory, file))]),
  );
  const levelPath = resolve(directory, "level-match-receipt.json");
  documents.levelMatches = [readStrictJson(levelPath)];
  return {
    documents,
    rawDocuments: {
      sealedControl: readFileSync(resolve(directory, names.sealedControl)),
      humanResponse: readFileSync(resolve(directory, names.humanResponse)),
      levelMatches: [readFileSync(levelPath)],
    },
  };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [command, fixtureDirectory] = process.argv.slice(2);
  if (command !== "--verify-review-fixture" || !fixtureDirectory) {
    process.stderr.write("usage: node tools/sfx/model-generated-sfx-phase-b-contract.mjs --verify-review-fixture <directory>\n");
    process.exitCode = 2;
  } else {
    const result = validateReviewDag(loadReviewDagFixture(resolve(fixtureDirectory)));
    process.stdout.write(`${JSON.stringify(result)}\n`);
    if (!result.valid) process.exitCode = 1;
  }
}
