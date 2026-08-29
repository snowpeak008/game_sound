import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import {
  generateMusicCandidateBatch,
  loadMusicCandidateBatchSchema,
  MusicCandidateWorkflowError,
  MUSIC_CANDIDATE_CODES,
  validateMusicCandidateBatch
} from "../../tools/music/music-candidate-workflow.mjs";
import { loadAudioBriefSchema, loadMusicBriefIntentSchema } from "../../tools/music/music-brief-parser.mjs";
import { createMusicProviders } from "../../tools/music/music-provider.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const readText = async (path) => readFile(resolve(root, path), "utf8");
const readJson = async (path) => JSON.parse(await readText(path));
const bgmBrief = await readJson("tests/fixtures/music/audio-brief-bgm.v1.json");
const fixedNow = () => new Date("2026-07-15T04:20:00.000Z");

async function context() {
  const [audioBriefSchema, intentSchema, batchSchema, providers] = await Promise.all([
    loadAudioBriefSchema(),
    loadMusicBriefIntentSchema(),
    loadMusicCandidateBatchSchema(),
    createMusicProviders()
  ]);
  return { audioBriefSchema, intentSchema, batchSchema, provider: providers.fixture };
}

test("P2-015 generates BGM candidates with playable ranges, handles, seed and provenance", async () => {
  const { audioBriefSchema, intentSchema, batchSchema, provider } = await context();
  const batch = await generateMusicCandidateBatch({
    audioBriefSchema,
    intentSchema,
    batchSchema,
    provider,
    brief: bgmBrief,
    candidate_count: 2,
    declaredProviderCapabilities: ["intro_loop_outro", "loopable_music"],
    job_id: "music-job-p2-015",
    now: fixedNow
  });

  const validation = validateMusicCandidateBatch(batchSchema, batch);
  assert.equal(validation.valid, true, validation.errors.join("; "));
  assert.equal(batch.status, "needs_review");
  assert.equal(batch.candidate_count, 2);
  assert.equal(batch.events[0].event_type, "generated");
  assert.equal(batch.events[0].payload.auto_approved, false);
  assert.ok(batch.candidates.every((candidate) => Number.isSafeInteger(candidate.seed)));
  assert.ok(batch.candidates.every((candidate) => /^[a-f0-9]{64}$/u.test(candidate.provenance.intent_sha256)));
  assert.ok(batch.candidates.every((candidate) => /^[a-f0-9]{64}$/u.test(candidate.provenance.provider_result_sha256)));

  for (const candidate of batch.candidates) {
    assert.equal(candidate.approval.status, "candidate");
    assert.equal(candidate.approval.human_approved, false);
    assert.deepEqual(candidate.segments.map((segment) => segment.role), ["intro", "loop", "outro"]);
    const loop = candidate.segments.find((segment) => segment.role === "loop");
    assert.equal(loop.handle_in_frames, 96000);
    assert.equal(loop.handle_out_frames, 96000);
    assert.equal(loop.playable_range.start_frame, loop.range.start_frame + loop.handle_in_frames);
    assert.equal(loop.playable_range.end_frame, loop.range.end_frame - loop.handle_out_frames);
  }
});

test("P2-015 enforces 1-4 music candidate count before provider run", async () => {
  const { audioBriefSchema, intentSchema, batchSchema, provider } = await context();
  for (const candidate_count of [0, 5, Number.NaN]) {
    await assert.rejects(
      () =>
        generateMusicCandidateBatch({
          audioBriefSchema,
          intentSchema,
          batchSchema,
          provider,
          brief: bgmBrief,
          candidate_count,
          declaredProviderCapabilities: ["intro_loop_outro", "loopable_music"]
        }),
      (error) => error instanceof MusicCandidateWorkflowError && error.code === MUSIC_CANDIDATE_CODES.CANDIDATE_COUNT_INVALID
    );
  }
});

test("P2-015 rejects provider candidates with invalid handles or playable ranges", async () => {
  const { audioBriefSchema, intentSchema, batchSchema, provider } = await context();
  const badProvider = {
    ...provider,
    run: async (request) => {
      const result = await provider.run(request);
      result.candidates[0].segments[1].playable_range.start_frame += 1;
      return result;
    }
  };

  await assert.rejects(
    () =>
      generateMusicCandidateBatch({
        audioBriefSchema,
        intentSchema,
        batchSchema,
        provider: badProvider,
        brief: bgmBrief,
        candidate_count: 1,
        declaredProviderCapabilities: ["intro_loop_outro", "loopable_music"]
      }),
    (error) => error instanceof MusicCandidateWorkflowError && error.code === MUSIC_CANDIDATE_CODES.HANDLE_INVALID
  );
});

test("P2-015 rejects invalid MusicBriefIntent instead of asking provider to guess", async () => {
  const { audioBriefSchema, intentSchema, batchSchema, provider } = await context();
  const conflict = structuredClone(bgmBrief);
  conflict.content.bgm.bpm = { target: 100, min: 130, max: 110 };

  await assert.rejects(
    () =>
      generateMusicCandidateBatch({
        audioBriefSchema,
        intentSchema,
        batchSchema,
        provider,
        brief: conflict,
        candidate_count: 1
      }),
    (error) => error instanceof MusicCandidateWorkflowError && error.code === MUSIC_CANDIDATE_CODES.INTENT_INVALID
  );
});

test("P2-015 music candidate workflow stays free of ProjectDocument writes, workers or network", async () => {
  const source = await readText("tools/music/music-candidate-workflow.mjs");
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(source, /ProjectDocument|saveProjectDocument|writeFile/u);
});
