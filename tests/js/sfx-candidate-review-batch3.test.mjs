import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

import { canonicalJson } from "../../tools/jobs/generation-job-ledger.mjs";
import { hasMinimumTrimmedScalars, isSafeHumanNotes, unicodeScalarLength } from "../../apps/desktop/src/sfx-review/contracts.ts";
import {
  bindBlindPlayer, buildBlindPlaybackModel, buildPcm24Waveform, createBlindPlayerState,
  reduceBlindPlayer,
} from "../../apps/desktop/src/sfx-review/waveform.ts";

const root = resolve(import.meta.dirname, "..", "..");
const contractNames = [
  "sfx-technical-qa-policy",
  "sfx-candidate-review-extension",
  "sfx-blind-review-package",
  "sfx-human-review-submission",
];

async function loadContract(name) {
  const [schema, fixture] = await Promise.all([
    readFile(resolve(root, `schemas/sfx/${name}.v1.schema.json`), "utf8").then(JSON.parse),
    readFile(resolve(root, `tests/fixtures/sfx/${name}.v1.json`), "utf8").then(JSON.parse),
  ]);
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  assert.equal(validate(fixture), true, JSON.stringify(validate.errors));
  return { fixture, schema, validate };
}

function clone(value) {
  return structuredClone(value);
}

test("Batch 3 canonical fixtures pass strict Ajv 2020 and frozen policy hash", async () => {
  const loaded = await Promise.all(contractNames.map(loadContract));
  const policy = loaded[0].fixture;
  const digest = createHash("sha256").update(canonicalJson(policy), "utf8").digest("hex");
  assert.equal(digest, "9c79700e8942642f8685d6af5868faf6165c14ff377c8776d79eb32cf75bc815");
  assert.equal(loaded[1].fixture.policySha256, digest);
});

test("Batch 3 schemas reject unknown, missing, null, numeric, casing, and future-version tampering", async () => {
  for (const name of contractNames) {
    const { fixture, validate } = await loadContract(name);
    const unknown = { ...clone(fixture), injected: true };
    assert.equal(validate(unknown), false, `${name}: unknown property`);
    const missing = clone(fixture);
    delete missing.schemaVersion;
    assert.equal(validate(missing), false, `${name}: missing required`);
    const nulled = clone(fixture);
    nulled.schemaVersion = null;
    assert.equal(validate(nulled), false, `${name}: null required scalar`);
    const numeric = clone(fixture);
    numeric.schemaVersion = 1;
    assert.equal(validate(numeric), false, `${name}: numeric coercion`);
    const future = clone(fixture);
    future.schemaVersion = "2.0.0";
    assert.equal(validate(future), false, `${name}: future version`);
  }
  const { fixture, validate } = await loadContract("sfx-blind-review-package");
  const uppercase = clone(fixture);
  uppercase.packageSha256 = uppercase.packageSha256.toUpperCase().replaceAll("1", "A");
  assert.equal(validate(uppercase), false);
});

test("Batch 3 blind DTO is path/provider/model/prompt/seed/job-free and tokens stay package-bound", async () => {
  const { fixture, validate } = await loadContract("sfx-blind-review-package");
  const encoded = JSON.stringify(fixture);
  for (const sensitive of ["provider", "model", "prompt", "seed", "jobId", "candidateIndex", "relativePath", "answerKey"]) {
    assert.equal(encoded.includes(sensitive), false, sensitive);
  }
  const swapped = clone(fixture);
  swapped.slots[0].variantA.label = "B";
  assert.equal(validate(swapped), false);
  const missingLoopApplicability = clone(fixture);
  delete missingLoopApplicability.slots[0].loopExpected;
  assert.equal(validate(missingLoopApplicability), false);
  const traversal = clone(fixture);
  traversal.slots[0].variantA.artifactToken = "../../managed.wav";
  assert.equal(validate(traversal), false);
  const arbitraryOpaqueToken = clone(fixture);
  arbitraryOpaqueToken.slots[0].variantA.artifactToken = "AAAAAAAAAAAAAAAA";
  assert.equal(validate(arbitraryOpaqueToken), false, "token grammar must equal the Rust package-bound token grammar");
  const qualified = clone(fixture);
  qualified.qualificationGranted = true;
  assert.equal(validate(qualified), false);
});

test("Batch 3 human contract rejects machine identity and judgment contradictions", async () => {
  const { fixture, validate } = await loadContract("sfx-human-review-submission");
  const machine = clone(fixture);
  machine.reviewerKind = "ai";
  assert.equal(validate(machine), false);
  const incompatibleId = clone(fixture);
  incompatibleId.reviewerId = "Reviewer:01";
  assert.equal(validate(incompatibleId), false);
  const failedWithoutCode = clone(fixture);
  failedWithoutCode.recognizableEvent = false;
  failedWithoutCode.commercialReadiness = "not_ready";
  assert.equal(validate(failedWithoutCode), false);
  const failedClaimingReady = clone(fixture);
  failedClaimingReady.pleasantAndSafe = false;
  failedClaimingReady.rejectionCodes = ["piercing_or_harsh"];
  assert.equal(validate(failedClaimingReady), false);
  const bothUnusable = clone(fixture);
  bothUnusable.preferredVariant = "both_unusable";
  bothUnusable.commercialReadiness = "not_ready";
  assert.equal(validate(bothUnusable), false);
  const otherWithoutExplanation = clone(fixture);
  otherWithoutExplanation.recognizableEvent = false;
  otherWithoutExplanation.commercialReadiness = "not_ready";
  otherWithoutExplanation.rejectionCodes = ["other_described"];
  otherWithoutExplanation.notes = "short";
  assert.equal(validate(otherWithoutExplanation), false);
  const whitespaceExplanation = clone(otherWithoutExplanation);
  whitespaceExplanation.notes = "        ";
  assert.equal(validate(whitespaceExplanation), false);
  const optionalNotes = clone(fixture);
  optionalNotes.notes = "";
  assert.equal(validate(optionalNotes), true, JSON.stringify(validate.errors));
  for (const control of ["\t", "\n", "\r", "\u007f", "\u0085"]) {
    const unsafeNotes = clone(fixture);
    unsafeNotes.notes = `unsafe${control}notes`;
    assert.equal(validate(unsafeNotes), false, `standalone notes must reject U+${control.codePointAt(0).toString(16)}`);
    assert.equal(isSafeHumanNotes(unsafeNotes.notes), false, "Desktop must share the Rust/Ajv control boundary");
  }
  assert.equal(isSafeHumanNotes("ordinary human notes 🥁"), true);
  const thousandEmoji = "🥁".repeat(1_000);
  const thousandAndOneEmoji = `${thousandEmoji}🥁`;
  assert.equal(unicodeScalarLength(thousandEmoji), 1_000);
  assert.equal(isSafeHumanNotes(thousandEmoji), true, "Desktop accepts exactly 1000 Unicode scalars");
  assert.equal(isSafeHumanNotes(thousandAndOneEmoji), false, "Desktop rejects 1001 Unicode scalars");
  const standaloneThousand = clone(fixture);
  standaloneThousand.notes = thousandEmoji;
  assert.equal(validate(standaloneThousand), true, JSON.stringify(validate.errors));
  standaloneThousand.notes = thousandAndOneEmoji;
  assert.equal(validate(standaloneThousand), false, "standalone Ajv rejects 1001 emoji scalars");
  assert.equal(unicodeScalarLength("🥁".repeat(4)), 4, "other_described counts scalars, not UTF-16 units");
  assert.equal(hasMinimumTrimmedScalars("🥁".repeat(4), 8), false);
  assert.equal(hasMinimumTrimmedScalars("🥁".repeat(8), 8), true);
  const otherEmoji = clone(otherWithoutExplanation);
  otherEmoji.notes = "🥁".repeat(4);
  assert.equal(validate(otherEmoji), false, "standalone other_described rejects four emoji scalars");
  otherEmoji.notes = "🥁".repeat(8);
  assert.equal(validate(otherEmoji), true, JSON.stringify(validate.errors));
});

test("Batch 3 extension schema does not accept legacy candidate or qualification manifests", async () => {
  const { fixture, schema, validate } = await loadContract("sfx-candidate-review-extension");
  const forgedEventCount = clone(fixture);
  forgedEventCount.eventCount = 1;
  forgedEventCount.eventHeadSha256 = "1".repeat(64);
  assert.equal(validate(forgedEventCount), false, "event count/head cannot claim a missing event");
  const assessmentValidator = new Ajv2020({ allErrors: true, strict: true })
    .addSchema(schema)
    .compile({ $ref: `${schema.$id}#/$defs/assessment` });
  const embeddedSubmissionValidator = new Ajv2020({ allErrors: true, strict: true })
    .addSchema(schema)
    .compile({ $ref: `${schema.$id}#/$defs/submission` });
  const humanFixture = JSON.parse(await readFile(resolve(root, "tests/fixtures/sfx/sfx-human-review-submission.v1.json"), "utf8"));
  for (const control of ["\t", "\n", "\r", "\u007f", "\u0085"]) {
    const unsafeNotes = clone(humanFixture);
    unsafeNotes.notes = `unsafe${control}notes`;
    assert.equal(embeddedSubmissionValidator(unsafeNotes), false, "embedded notes control boundary");
  }
  const embeddedThousand = clone(humanFixture);
  embeddedThousand.notes = "🥁".repeat(1_000);
  assert.equal(embeddedSubmissionValidator(embeddedThousand), true, JSON.stringify(embeddedSubmissionValidator.errors));
  embeddedThousand.notes = "🥁".repeat(1_001);
  assert.equal(embeddedSubmissionValidator(embeddedThousand), false, "embedded Ajv rejects 1001 emoji scalars");
  const embeddedOtherEmoji = clone(humanFixture);
  embeddedOtherEmoji.recognizableEvent = false;
  embeddedOtherEmoji.commercialReadiness = "not_ready";
  embeddedOtherEmoji.rejectionCodes = ["other_described"];
  embeddedOtherEmoji.notes = "🥁".repeat(4);
  assert.equal(embeddedSubmissionValidator(embeddedOtherEmoji), false, "embedded other_described rejects four emoji scalars");
  embeddedOtherEmoji.notes = "🥁".repeat(8);
  assert.equal(embeddedSubmissionValidator(embeddedOtherEmoji), true, JSON.stringify(embeddedSubmissionValidator.errors));
  const checkIds = [
    "artifact_closure", "format", "sample_rate", "sample_width", "channels", "duration", "silence", "clipping",
    "peak", "loudness", "finite_metrics", "duplicate", "tail", "loop_boundary", "loop_energy",
  ];
  const sha = "1".repeat(64);
  const fixedMetrics = {
    peakDbfsMilli: -6000, rmsDbfsMilli: -18000, subBassRatioPpm: 100000, bodyRatioPpm: 300000,
    presenceRatioPpm: 250000, harshBandRatioPpm: 50000, harshCenterHzMilli: 3000000,
    dominantFrequencyHzMilli: 440000,
  };
  const assessment = {
    schemaVersion: "1.0.0", policyId: "timbre-sfx-technical-qa-v1", policySha256: sha,
    candidateFingerprintSha256: sha,
    checks: checkIds.map((checkId) => ({
      checkId,
      status: ["loop_boundary", "loop_energy"].includes(checkId) ? "not_applicable" : "passed",
      failureCode: null,
      detail: "fixture",
    })),
    failureCodes: [], passed: true,
    metrics: { durationMs: 1000, peakDbfsMilli: -6000, rmsDbfsMilli: -18000, clippedSampleRatioPpm: 0, tailRmsDbfsMilli: -60000, loopBoundaryRmsDbfsMilli: null, loopEnergyDriftDbMilli: null, perceptualFingerprintSha256: sha },
    artifactClosure: {
      raw: { relativePath: "candidate.raw.wav", sha256: sha },
      mastered: { relativePath: "candidate.wav", sha256: "2".repeat(64), bytes: 144044, frames: 48000, sampleRateHz: 48000, channels: 1, sampleWidthBits: 24 },
      audit: { relativePath: "candidate.mastering.json", sha256: "3".repeat(64) },
      masteringPolicyVersion: "timbre-sfx-mastering-v1", masteringProfile: "general_transparent",
      masteringProfileFingerprintSha256: "4".repeat(64), rawMetrics: fixedMetrics, finalMetrics: fixedMetrics,
      actionCount: 1, passed: true,
    },
    assessmentSha256: "5".repeat(64),
  };
  assert.equal(assessmentValidator(assessment), true, JSON.stringify(assessmentValidator.errors));
  const passedWithFailure = clone(assessment);
  passedWithFailure.checks[0].status = "failed";
  passedWithFailure.checks[0].failureCode = "format_invalid";
  assert.equal(assessmentValidator(passedWithFailure), false, "pass cannot hide a failed check");
  const passedWithMandatoryNotApplicable = clone(assessment);
  passedWithMandatoryNotApplicable.checks[1].status = "not_applicable";
  assert.equal(assessmentValidator(passedWithMandatoryNotApplicable), false, "pass cannot skip format");
  const failedWithoutFailure = clone(assessment);
  failedWithoutFailure.passed = false;
  failedWithoutFailure.metrics = null;
  failedWithoutFailure.artifactClosure = null;
  assert.equal(assessmentValidator(failedWithoutFailure), false, "failure requires one failed check and code");
  const mismatchedProjection = clone(assessment);
  mismatchedProjection.passed = false;
  mismatchedProjection.checks[0].status = "failed";
  mismatchedProjection.checks[0].failureCode = "artifact_missing";
  mismatchedProjection.failureCodes = ["format_invalid"];
  assert.equal(assessmentValidator(mismatchedProjection), false, "failureCodes must equal failed check codes");
  [assessment.checks[0], assessment.checks[1]] = [assessment.checks[1], assessment.checks[0]];
  assert.equal(assessmentValidator(assessment), false, "technical check order");
  for (const legacyName of [
    "sfx-production-request.valid.v1.json",
    "stable-audio-3-small-sfx-planning-profile.v1.json",
  ]) {
    const path = resolve(root, `tests/fixtures/sfx/${legacyName}`);
    const legacy = JSON.parse(await readFile(path, "utf8"));
    assert.equal(validate(legacy), false, legacyName);
  }
  assert.equal(schema.properties.batches.maxProperties, 1024, "Ajv and Rust share one batch budget");
});

test("Batch 3 IPC and Desktop expose only blind review commands with explicit human decisions", async () => {
  const [ipcSource, tauriSource, panelSource, contractsSource, generationSource] = await Promise.all([
    readFile(resolve(root, "crates/ipc/src/lib.rs"), "utf8"),
    readFile(resolve(root, "apps/desktop/src-tauri/src/lib.rs"), "utf8"),
    readFile(resolve(root, "apps/desktop/src/sfx-review/SfxReviewPanel.tsx"), "utf8"),
    readFile(resolve(root, "apps/desktop/src/sfx-review/contracts.ts"), "utf8"),
    readFile(resolve(root, "apps/desktop/src/App.tsx"), "utf8"),
  ]);
  for (const command of [
    "list_sfx_review_batches", "get_sfx_review_batch", "sync_sfx_review_batch",
    "get_sfx_blind_review_package", "get_sfx_review_audio", "submit_sfx_human_review",
  ]) {
    assert.ok(ipcSource.includes(command), command);
    assert.ok(tauriSource.includes(command), command);
  }
  assert.match(panelSource, /recognizableEvent: null/);
  assert.match(panelSource, /matchesDesignSpec: null/);
  assert.match(panelSource, /pleasantAndSafe: null/);
  assert.match(panelSource, /usableAsLayer: null/);
  assert.match(panelSource, /usableAsFinishedEffect: null/);
  assert.match(panelSource, /reviewerKind: "human"/);
  assert.match(panelSource, /<audio controls/);
  assert.match(panelSource, /bindBlindPlayer/);
  assert.match(panelSource, /isSafeHumanNotes/);
  assert.match(panelSource, /hasMinimumTrimmedScalars\(notes, 8\)/);
  assert.match(panelSource, /aria-invalid={!notesAreSafe}/);
  assert.match(panelSource, /playback\.loopControlAvailable &&/);
  assert.match(panelSource, /波形定位/);
  assert.match(panelSource, /qualification|Qualification/);
  assert.match(contractsSource, /qualificationGranted: false/);
  assert.equal(panelSource.includes("model.generate"), false);
  assert.equal(panelSource.includes("seed"), false);
  assert.match(generationSource, /<SfxReviewPanel \/>/);
});

test("Batch 3 token-bound PCM24 bytes drive two independent player state machines", () => {
  const frames = 480;
  const data = Buffer.alloc(frames * 3);
  for (let frame = 0; frame < frames; frame += 1) {
    const sample = Math.round(Math.sin(frame / 12) * 4_000_000);
    data[frame * 3] = sample & 0xff;
    data[frame * 3 + 1] = (sample >> 8) & 0xff;
    data[frame * 3 + 2] = (sample >> 16) & 0xff;
  }
  const wav = Buffer.alloc(44 + data.length);
  wav.write("RIFF", 0); wav.writeUInt32LE(wav.length - 8, 4); wav.write("WAVEfmt ", 8);
  wav.writeUInt32LE(16, 16); wav.writeUInt16LE(1, 20); wav.writeUInt16LE(1, 22);
  wav.writeUInt32LE(48_000, 24); wav.writeUInt32LE(144_000, 28); wav.writeUInt16LE(3, 32); wav.writeUInt16LE(24, 34);
  wav.write("data", 36); wav.writeUInt32LE(data.length, 40); data.copy(wav, 44);
  const waveform = buildPcm24Waveform(wav);
  assert.equal(waveform.peaks.length, 96);
  assert.equal(waveform.durationSeconds, 0.01);
  assert.ok(Math.max(...waveform.peaks) > 0.4);
  const playback = buildBlindPlaybackModel(
    { token: "bound-token", sha256: "1".repeat(64), mimeType: "audio/wav", bytes: wav },
    { token: "bound-token", sha256: "1".repeat(64), loopExpected: true },
  );
  assert.equal(playback.loopControlAvailable, true);
  assert.throws(() => buildBlindPlaybackModel(
    { token: "substituted", sha256: "1".repeat(64), mimeType: "audio/wav", bytes: wav },
    { token: "bound-token", sha256: "1".repeat(64), loopExpected: true },
  ), /SFX_REVIEW_AUDIO_BINDING_INVALID/);
  const badHeader = Buffer.from(wav);
  badHeader.writeUInt16LE(1, 32);
  assert.throws(() => buildPcm24Waveform(badHeader), /SFX_REVIEW_WAVEFORM_FORMAT_INVALID/);

  let playerA = bindBlindPlayer(
    { token: "a", sha256: "1".repeat(64), mimeType: "audio/wav", bytes: wav },
    { token: "a", sha256: "1".repeat(64), loopExpected: true },
  );
  const playerB = bindBlindPlayer(
    { token: "b", sha256: "2".repeat(64), mimeType: "audio/wav", bytes: wav },
    { token: "b", sha256: "2".repeat(64), loopExpected: false },
  );
  playerA = reduceBlindPlayer(playerA, { type: "seek", seconds: waveform.durationSeconds / 2 });
  playerA = reduceBlindPlayer(playerA, { type: "set_loop", enabled: true });
  assert.equal(playerA.currentTime, waveform.durationSeconds / 2);
  assert.equal(playerA.loopEnabled, true);
  assert.equal(playerB.currentTime, 0, "seeking A must not change B");
  assert.equal(playerB.loopEnabled, false, "looping A must not change B");
  assert.equal(playerB.playback?.loopControlAvailable, false, "one-shot has no loop control");
  assert.equal(reduceBlindPlayer(playerB, { type: "set_loop", enabled: true }).loopEnabled, false);

  let rejected = createBlindPlayerState();
  assert.throws(() => {
    rejected = bindBlindPlayer(
      { token: "wrong", sha256: "1".repeat(64), mimeType: "audio/wav", bytes: wav },
      { token: "expected", sha256: "1".repeat(64), loopExpected: true },
    );
  }, /SFX_REVIEW_AUDIO_BINDING_INVALID/);
  assert.deepEqual(rejected, createBlindPlayerState(), "rejected binding creates no playable waveform state");

  const padded = Buffer.concat([wav.subarray(0, 36), Buffer.from("JUNK\x01\0\0\0\x7f\0", "binary"), wav.subarray(36)]);
  padded.writeUInt32LE(padded.length - 8, 4);
  assert.equal(buildPcm24Waveform(padded).durationSeconds, waveform.durationSeconds);
  const nonCanonicalPad = Buffer.from(padded);
  nonCanonicalPad[45] = 1;
  assert.throws(() => buildPcm24Waveform(nonCanonicalPad), /SFX_REVIEW_WAVEFORM_FORMAT_INVALID/);
});
