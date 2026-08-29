import assert from "node:assert/strict";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  analyzeMusicTechnicalQuality,
  appendAttemptEvent,
  buildCandidateBudget,
  buildPx091MusicGenerationDryRun,
  buildRepairProposal,
  createAudioDerivative,
  makeDryRunAttempt,
  verifyBoundAudioInput
} from "../../tools/music/music-generation-dry-run.mjs";

const root = resolve(import.meta.dirname, "..", "..");

test("PX-091 creates a blocked-only candidate budget and append-only dry-run ledger", async () => {
  const output = await mkdtemp(join(tmpdir(), "px091-dry-run-"));
  try {
    const result = await buildPx091MusicGenerationDryRun({ projectRoot: root, outputDir: output });
    assert.equal(result.manifest.status, "px091_music_generation_dry_run_blocked_generation_admission");
    assert.equal(result.ledger.attempts.length, 6);
    assert.ok(result.ledger.attempts.every((attempt) => attempt.output.kind === "none" && attempt.disposition === "blocked"));
    const source = await readFile(resolve(root, "tools/music/music-generation-dry-run.mjs"), "utf8");
    assert.doesNotMatch(source, /https?:|fetch\s*\(|node:child_process|["']ffmpeg["']|ffmpeg\.exe|run_acestep/iu);
  } finally { await rm(output, { recursive: true, force: true }); }
});

test("PX-091 enforces the 6+4+2 maximum and preserves timeout/OOM/cancel/quarantine/supersede history", () => {
  const budget = buildCandidateBudget({ themeId: "party-reunion-60s-zh", selectedLyricCandidateId: "lyric-party-reunion-60s-zh-r1", humanRemediationSelections: [{ attempt_id: "a" }, { attempt_id: "b" }] });
  assert.equal(budget.queue.length, 12);
  assert.equal(budget.status, "candidate_budget_exhausted");
  let ledger = null;
  for (const event of ["timeout", "oom", "cancelled", "quarantined", "superseded"]) ledger = appendAttemptEvent({ ledger, attempt: makeDryRunAttempt({ queueItem: { seed: ledger?.attempts.length ?? 1 }, event }) });
  assert.deepEqual(ledger.attempts.map((item) => item.event), ["timeout", "oom", "cancelled", "quarantined", "superseded"]);
  assert.throws(() => appendAttemptEvent({ ledger, attempt: ledger.attempts[0] }), /append-only/u);
});

test("PX-091 keeps raw and derived provenance distinct and quarantines replaced audio input", () => {
  const raw = "a".repeat(64);
  const derived = "b".repeat(64);
  const artifact = createAudioDerivative({ kind: "normalize", parentSha256s: [raw], outputSha256: derived, tool: { name: "normalizer", version: "dry-run", argv: ["normalizer", "--dry-run"] } });
  assert.equal(artifact.raw_audio_overwritten, false);
  assert.throws(() => createAudioDerivative({ kind: "normalize", parentSha256s: [], outputSha256: derived, tool: { name: "x", version: "1", argv: ["x"] } }), /parent SHA/u);
  assert.throws(() => createAudioDerivative({ kind: "normalize", parentSha256s: [raw], outputSha256: raw, tool: { name: "x", version: "1", argv: ["x"] } }), /must not overwrite/u);
  const audio = wav({ seconds: 1, amplitude: 0.1 });
  const bound = verifyBoundAudioInput({ expectedSha256: analyzeMusicTechnicalQuality({ wavBytes: audio }).input_sha256, wavBytes: audio });
  assert.equal(bound.matched, true);
  const replaced = Buffer.from(audio); replaced[replaced.length - 1] ^= 1;
  assert.throws(() => verifyBoundAudioInput({ expectedSha256: bound.expected_sha256, wavBytes: replaced }), /hash changed/u);
});

test("PX-091 technical QA blocks clipping, loudness jumps, silence, channels and transition anomalies without judging voice or emotion", () => {
  const pass = analyzeMusicTechnicalQuality({ wavBytes: wav({ seconds: 4, amplitude: 0.15 }) });
  assert.equal(pass.machine_passed, true);
  const clipped = analyzeMusicTechnicalQuality({ wavBytes: wav({ seconds: 1, amplitude: 1 }) });
  assert.ok(clipped.issues.includes("true_peak_clipping"));
  const jumping = analyzeMusicTechnicalQuality({ wavBytes: wav({ seconds: 4, amplitude: (frame, sampleRate) => frame < sampleRate * 2 ? 0.02 : 0.8 }) });
  assert.ok(jumping.issues.includes("short_term_loudness_jump"));
  assert.ok(jumping.issues.includes("transition_anomaly"));
  const silent = analyzeMusicTechnicalQuality({ wavBytes: wav({ seconds: 4, amplitude: 0 }) });
  assert.ok(silent.issues.includes("long_near_silence"));
  const imbalance = analyzeMusicTechnicalQuality({ wavBytes: wav({ seconds: 2, amplitude: 0.3, rightAmplitude: 0.01 }) });
  assert.ok(imbalance.issues.includes("channel_imbalance"));
  assert.equal(pass.human_only_observations.length, 3);
  const repair = buildRepairProposal({ issue: "true_peak_clipping", repaintAdmission: { status: "blocked_missing_local_modelpack" }, localizedRange: { start_frame: 1, end_frame: 2 }, parentSha256: pass.input_sha256 });
  assert.equal(repair.status, "recommend_regeneration_repaint_unavailable");
  assert.equal(repair.repaint_invoked, false);
  assert.equal(buildRepairProposal({ issue: "artifact", localizedRange: null, parentSha256: pass.input_sha256 }).status, "recommend_regeneration_unlocalized_issue");
});

function wav({ seconds, amplitude, rightAmplitude = amplitude }) {
  const sampleRate = 48000;
  const frames = Math.floor(seconds * sampleRate);
  const buffer = Buffer.alloc(44 + frames * 4);
  buffer.write("RIFF", 0, "ascii"); buffer.writeUInt32LE(36 + frames * 4, 4); buffer.write("WAVE", 8, "ascii"); buffer.write("fmt ", 12, "ascii"); buffer.writeUInt32LE(16, 16); buffer.writeUInt16LE(1, 20); buffer.writeUInt16LE(2, 22); buffer.writeUInt32LE(sampleRate, 24); buffer.writeUInt32LE(sampleRate * 4, 28); buffer.writeUInt16LE(4, 32); buffer.writeUInt16LE(16, 34); buffer.write("data", 36, "ascii"); buffer.writeUInt32LE(frames * 4, 40);
  for (let frame = 0; frame < frames; frame += 1) {
    const left = typeof amplitude === "function" ? amplitude(frame, sampleRate) : amplitude;
    const right = typeof rightAmplitude === "function" ? rightAmplitude(frame, sampleRate) : rightAmplitude;
    buffer.writeInt16LE(Math.round(Math.sin(frame / 20) * Math.min(1, left) * 32767), 44 + frame * 4);
    buffer.writeInt16LE(Math.round(Math.sin(frame / 20) * Math.min(1, right) * 32767), 46 + frame * 4);
  }
  return buffer;
}
