import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  applyPx048VocalListeningReview,
  buildPx048VocalListeningPack,
  PX048_REVIEW_ERROR,
  Px048VocalListeningReviewError
} from "../../tools/music/vocal-listening-pack.mjs";

const repoRoot = resolve(import.meta.dirname, "..", "..");
const fixedNow = () => new Date("2026-07-19T14:30:00.000+08:00");

test("PX-048 builds a vocal listening pack from PX-047 top candidates", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px-048-pack-"));
  try {
    await writeScreeningFixture(tempRoot);
    const result = await buildPx048VocalListeningPack({
      projectRoot: tempRoot,
      screeningReportPath: ".project-evidence/tests/PX-047-vocal-batch-screening/screening-report.json",
      outputDir: ".project-evidence/tests/PX-048-vocal-listening-pack",
      now: fixedNow
    });

    assert.equal(result.status, "blocked_pending_human_listening_review");
    assert.equal(result.pack.task, "PX-048");
    assert.equal(result.pack.manual_gate.id, "MG-003");
    assert.equal(result.pack.manual_gate.ai_may_approve, false);
    assert.equal(result.pack.boundaries.final_quality_claim, false);
    assert.equal(result.pack.items.length, 4);
    assert.equal(result.reviewTemplate.decisions.length, 4);
    assert.equal(await exists(result.manifestPath), true);
    assert.equal(await exists(result.reviewTemplatePath), true);
    assert.equal(await exists(result.scoreSheetPath), true);
    assert.equal(await exists(result.readmePath), true);

    const copied = result.pack.items.map((item) => item.relative_path);
    assert.deepEqual(copied, [
      "audio/party-rank-01-hook-and-groove-seed-101.wav",
      "audio/party-rank-02-vocal-clarity-seed-102.wav",
      "audio/sad-rank-01-emotional-vocal-seed-201.wav",
      "audio/sad-rank-02-emotional-vocal-seed-202.wav"
    ]);
    for (const item of result.pack.items) {
      assert.equal(item.review_state, "pending_human_review");
      assert.equal(item.human_review_required, true);
      assert.equal(item.audio.sample_rate_hz, 48000);
      assert.equal(item.audio.channels, 2);
      assert.match(item.sha256, /^[a-f0-9]{64}$/u);
      assert.equal(await exists(resolve(result.packRoot, item.relative_path)), true);
      assert.ok(item.required_review_fields.includes("asset/model/hash link"));
    }
    assert.equal(result.pack.items[1].audio.codec, "pcm_s24le");

    const scoreSheet = await readFile(result.scoreSheetPath, "utf8");
    assert.match(scoreSheet, /overall_music_quality_1_to_5/u);
    assert.match(scoreSheet, /lyrics_intelligibility_1_to_5/u);
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-048 accepts only human listening decisions and never grants final quality", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px-048-review-"));
  try {
    await writeScreeningFixture(tempRoot);
    const { pack } = await buildPx048VocalListeningPack({
      projectRoot: tempRoot,
      screeningReportPath: ".project-evidence/tests/PX-047-vocal-batch-screening/screening-report.json",
      outputDir: ".project-evidence/tests/PX-048-vocal-listening-pack",
      now: fixedNow
    });

    assert.throws(
      () =>
        applyPx048VocalListeningReview({
          pack,
          reviewer: { kind: "ai", id: "codex" },
          decisions: [
            {
              item_id: pack.items[0].item_id,
              decision: "promote_for_next_iteration",
              scores: goodScores(),
              notes: "not allowed"
            }
          ]
        }),
      (error) =>
        error instanceof Px048VocalListeningReviewError &&
        error.code === PX048_REVIEW_ERROR.AI_APPROVAL_BLOCKED &&
        error.details.reviewer_kind === "ai"
    );

    const reviewed = applyPx048VocalListeningReview({
      pack,
      reviewer: { kind: "human", id: "manual-vocal-reviewer" },
      decisions: [
        {
          item_id: pack.items[0].item_id,
          decision: "promote_for_next_iteration",
          scores: goodScores(),
          notes: "best source-stage candidate so far",
          reviewed_at: "2026-07-19T14:40:00.000+08:00"
        },
        {
          item_id: pack.items[1].item_id,
          decision: "needs_remediation",
          scores: goodScores({ arrangement_timbre_1_to_5: 2 }),
          notes: "clearer vocal but weaker music",
          reviewed_at: "2026-07-19T14:41:00.000+08:00"
        }
      ]
    });

    assert.equal(reviewed.status, "human_source_review_recorded");
    assert.equal(reviewed.manual_gate.status, "pending");
    assert.equal(reviewed.review_summary.reviewed_count, 2);
    assert.equal(reviewed.review_summary.promoted_for_next_iteration_count, 1);
    assert.equal(reviewed.review_summary.final_quality_claim, false);
    assert.equal(reviewed.review_summary.provider_green, false);
    assert.equal(reviewed.items[0].review.asset_model_hash_linked, pack.items[0].sha256);
    assert.equal(reviewed.items[0].can_claim_final_quality, false);
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-048 rejects invalid decisions, missing notes and out-of-range scores", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px-048-invalid-"));
  try {
    await writeScreeningFixture(tempRoot);
    const { pack } = await buildPx048VocalListeningPack({
      projectRoot: tempRoot,
      screeningReportPath: ".project-evidence/tests/PX-047-vocal-batch-screening/screening-report.json",
      outputDir: ".project-evidence/tests/PX-048-vocal-listening-pack",
      now: fixedNow
    });
    const base = {
      pack,
      reviewer: { kind: "human", id: "manual-vocal-reviewer" }
    };
    assert.throws(
      () =>
        applyPx048VocalListeningReview({
          ...base,
          decisions: [{ item_id: pack.items[0].item_id, decision: "pass", scores: goodScores(), notes: "bad enum" }]
        }),
      (error) => error instanceof Px048VocalListeningReviewError && error.code === PX048_REVIEW_ERROR.INVALID_DECISION
    );
    assert.throws(
      () =>
        applyPx048VocalListeningReview({
          ...base,
          decisions: [{ item_id: pack.items[0].item_id, decision: "reject", scores: goodScores(), notes: "" }]
        }),
      (error) => error instanceof Px048VocalListeningReviewError && error.code === PX048_REVIEW_ERROR.MISSING_NOTES
    );
    assert.throws(
      () =>
        applyPx048VocalListeningReview({
          ...base,
          decisions: [
            {
              item_id: pack.items[0].item_id,
              decision: "reject",
              scores: goodScores({ vocal_clarity_1_to_5: 6 }),
              notes: "score too high"
            }
          ]
        }),
      (error) => error instanceof Px048VocalListeningReviewError && error.code === PX048_REVIEW_ERROR.INVALID_SCORE
    );
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-048 source stays local-only and cannot self-approve", async () => {
  const source = await readFile(resolve(repoRoot, "tools/music/vocal-listening-pack.mjs"), "utf8");
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(source, /run_acestep_spike\.py/u);
  assert.doesNotMatch(source, /ai_may_approve:\s*true/u);
  assert.match(source, /final_quality_claim: false/u);
  assert.match(source, /can_replace_mg003: false/u);
});

async function writeScreeningFixture(tempRoot) {
  const sourceRoot = resolve(tempRoot, "source-audio");
  const reportRoot = resolve(tempRoot, ".project-evidence/tests/PX-047-vocal-batch-screening");
  await mkdir(sourceRoot, { recursive: true });
  await mkdir(reportRoot, { recursive: true });
  const audio = {
    party1: join(sourceRoot, "party1.wav"),
    party2: join(sourceRoot, "party2.wav"),
    sad1: join(sourceRoot, "sad1.wav"),
    sad2: join(sourceRoot, "sad2.wav")
  };
  await writeFile(audio.party1, makeWavPcm16Stereo(48000));
  await writeFile(audio.party2, makeWavPcm24ExtensibleStereo(48000));
  await writeFile(audio.sad1, makeWavPcm16Stereo(48000));
  await writeFile(audio.sad2, makeWavPcm16Stereo(48000));

  await writeFile(
    join(reportRoot, "screening-report.json"),
    JSON.stringify(
      {
        schema_version: 1,
        task: "PX-047",
        status: "px047_batch_screened",
        generated_at: "2026-07-19T14:00:00.000+08:00",
        tracks: [
          {
            track_id: "party",
            title: "Tonight Lights",
            selected_candidates: [
              selected(1, "party-hook", "hook_and_groove", 101, 99.5, audio.party1),
              selected(2, "party-vocal", "vocal_clarity", 102, 99.4, audio.party2)
            ]
          },
          {
            track_id: "sad",
            title: "Rain After Goodbye",
            selected_candidates: [
              selected(1, "sad-emotion", "emotional_vocal", 201, 99.8, audio.sad1),
              selected(2, "sad-emotion", "emotional_vocal", 202, 99.7, audio.sad2)
            ]
          }
        ]
      },
      null,
      2
    ),
    "utf8"
  );
}

function selected(rank, presetId, focus, seed, score, path) {
  return {
    rank,
    preset_id: presetId,
    focus,
    seed,
    score,
    normalized_audio: {
      path,
      bytes: 192044,
      sha256: "a".repeat(64)
    },
    qa: {
      duration_seconds: 1,
      sample_rate_hz: 48000,
      channels: 2,
      peak_dbfs: -3,
      rms_dbfs: -18
    }
  };
}

function goodScores(overrides = {}) {
  return {
    overall_music_quality_1_to_5: 4,
    vocal_clarity_1_to_5: 4,
    lyrics_intelligibility_1_to_5: 4,
    melody_memory_1_to_5: 4,
    rhythm_groove_1_to_5: 4,
    arrangement_timbre_1_to_5: 4,
    emotion_match_1_to_5: 4,
    ...overrides
  };
}

function makeWavPcm16Stereo(frameCount) {
  const channels = 2;
  const sampleRate = 48000;
  const bitsPerSample = 16;
  const blockAlign = channels * (bitsPerSample / 8);
  const byteRate = sampleRate * blockAlign;
  const dataBytes = frameCount * blockAlign;
  const buffer = Buffer.alloc(44 + dataBytes);
  buffer.write("RIFF", 0, "ascii");
  buffer.writeUInt32LE(36 + dataBytes, 4);
  buffer.write("WAVE", 8, "ascii");
  buffer.write("fmt ", 12, "ascii");
  buffer.writeUInt32LE(16, 16);
  buffer.writeUInt16LE(1, 20);
  buffer.writeUInt16LE(channels, 22);
  buffer.writeUInt32LE(sampleRate, 24);
  buffer.writeUInt32LE(byteRate, 28);
  buffer.writeUInt16LE(blockAlign, 32);
  buffer.writeUInt16LE(bitsPerSample, 34);
  buffer.write("data", 36, "ascii");
  buffer.writeUInt32LE(dataBytes, 40);
  for (let index = 0; index < frameCount; index += 1) {
    const sample = Math.round(Math.sin(index / 32) * 12000);
    buffer.writeInt16LE(sample, 44 + index * blockAlign);
    buffer.writeInt16LE(-sample, 44 + index * blockAlign + 2);
  }
  return buffer;
}

function makeWavPcm24ExtensibleStereo(frameCount) {
  const channels = 2;
  const sampleRate = 48000;
  const bitsPerSample = 24;
  const blockAlign = channels * (bitsPerSample / 8);
  const byteRate = sampleRate * blockAlign;
  const dataBytes = frameCount * blockAlign;
  const fmtChunkBytes = 40;
  const dataHeaderOffset = 12 + 8 + fmtChunkBytes;
  const buffer = Buffer.alloc(dataHeaderOffset + 8 + dataBytes);
  buffer.write("RIFF", 0, "ascii");
  buffer.writeUInt32LE(buffer.byteLength - 8, 4);
  buffer.write("WAVE", 8, "ascii");
  buffer.write("fmt ", 12, "ascii");
  buffer.writeUInt32LE(fmtChunkBytes, 16);
  buffer.writeUInt16LE(65534, 20);
  buffer.writeUInt16LE(channels, 22);
  buffer.writeUInt32LE(sampleRate, 24);
  buffer.writeUInt32LE(byteRate, 28);
  buffer.writeUInt16LE(blockAlign, 32);
  buffer.writeUInt16LE(bitsPerSample, 34);
  buffer.writeUInt16LE(22, 36);
  buffer.writeUInt16LE(bitsPerSample, 38);
  buffer.writeUInt32LE(3, 40);
  Buffer.from([0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71]).copy(buffer, 44);
  buffer.write("data", dataHeaderOffset, "ascii");
  buffer.writeUInt32LE(dataBytes, dataHeaderOffset + 4);
  for (let index = 0; index < frameCount; index += 1) {
    const sample = Math.round(Math.sin(index / 32) * 2_000_000);
    const offset = dataHeaderOffset + 8 + index * blockAlign;
    buffer.writeIntLE(sample, offset, 3);
    buffer.writeIntLE(-sample, offset + 3, 3);
  }
  return buffer;
}

async function exists(path) {
  try {
    await stat(path);
    return true;
  } catch (error) {
    if (error?.code === "ENOENT") return false;
    throw error;
  }
}
