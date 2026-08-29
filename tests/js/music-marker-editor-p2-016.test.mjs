import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import {
  createMusicMarkerSession,
  editMusicMarkers,
  loadMusicMarkerSessionSchema,
  MusicMarkerEditorError,
  MUSIC_MARKER_CODES,
  undoMusicMarkerEdit,
  validateMusicMarkerSession
} from "../../tools/music/music-marker-editor.mjs";
import { generateMusicCandidateBatch, loadMusicCandidateBatchSchema } from "../../tools/music/music-candidate-workflow.mjs";
import { loadAudioBriefSchema, loadMusicBriefIntentSchema } from "../../tools/music/music-brief-parser.mjs";
import { createMusicProviders } from "../../tools/music/music-provider.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const readText = async (path) => readFile(resolve(root, path), "utf8");
const readJson = async (path) => JSON.parse(await readText(path));
const bgmBrief = await readJson("tests/fixtures/music/audio-brief-bgm.v1.json");
const fixedNow = () => new Date("2026-07-15T04:45:00.000Z");

async function markerContext() {
  const [markerSchema, audioBriefSchema, intentSchema, batchSchema, providers] = await Promise.all([
    loadMusicMarkerSessionSchema(),
    loadAudioBriefSchema(),
    loadMusicBriefIntentSchema(),
    loadMusicCandidateBatchSchema(),
    createMusicProviders()
  ]);
  const batch = await generateMusicCandidateBatch({
    audioBriefSchema,
    intentSchema,
    batchSchema,
    provider: providers.fixture,
    brief: bgmBrief,
    candidate_count: 1,
    declaredProviderCapabilities: ["intro_loop_outro", "loopable_music"],
    job_id: "music-job-p2-016",
    now: fixedNow
  });
  return { markerSchema, candidate: batch.candidates[0] };
}

test("P2-016 edits intro/loop/outro markers non-destructively with integer frames", async () => {
  const { markerSchema, candidate } = await markerContext();
  const before = structuredClone(candidate);
  const session = createMusicMarkerSession({ schema: markerSchema, candidate });
  const edited = editMusicMarkers({
    schema: markerSchema,
    session,
    base_revision: session.revision,
    segmentEdits: [
      { segment_id: "loop", start_frame: 400000, end_frame: 1760000, handle_in_frames: 48000, handle_out_frames: 48000 }
    ],
    now: fixedNow
  });

  const validation = validateMusicMarkerSession(markerSchema, edited);
  assert.equal(validation.valid, true, validation.errors.join("; "));
  assert.deepEqual(candidate, before, "marker edits must not mutate the source candidate");
  assert.equal(edited.revision, 2);
  assert.equal(edited.source_candidate_id, candidate.candidate_id);
  assert.equal(edited.source_descriptor_sha256, candidate.descriptor_sha256);
  const loop = edited.segments.find((segment) => segment.segment_id === "loop");
  assert.deepEqual(loop.range, { start_frame: 400000, end_frame: 1760000 });
  assert.deepEqual(loop.playable_range, { start_frame: 448000, end_frame: 1712000 });
  assert.equal(edited.history[0].operation, "edit_segments");
});

test("P2-016 rejects stale revisions, non-integer frames, overlaps and invalid handles", async () => {
  const { markerSchema, candidate } = await markerContext();
  const session = createMusicMarkerSession({ schema: markerSchema, candidate });

  assert.throws(
    () =>
      editMusicMarkers({
        schema: markerSchema,
        session,
        base_revision: 0,
        segmentEdits: [{ segment_id: "loop", start_frame: 400000 }]
      }),
    (error) => error instanceof MusicMarkerEditorError && error.code === MUSIC_MARKER_CODES.REVISION_STALE
  );
  assert.throws(
    () =>
      editMusicMarkers({
        schema: markerSchema,
        session,
        base_revision: 1,
        segmentEdits: [{ segment_id: "loop", start_frame: 1.5 }]
      }),
    (error) => error instanceof MusicMarkerEditorError && error.code === MUSIC_MARKER_CODES.EDIT_INVALID
  );
  assert.throws(
    () =>
      editMusicMarkers({
        schema: markerSchema,
        session,
        base_revision: 1,
        segmentEdits: [{ segment_id: "loop", start_frame: 1, end_frame: 500000 }]
      }),
    (error) => error instanceof MusicMarkerEditorError && error.code === MUSIC_MARKER_CODES.EDIT_INVALID
  );
  assert.throws(
    () =>
      editMusicMarkers({
        schema: markerSchema,
        session,
        base_revision: 1,
        segmentEdits: [{ segment_id: "loop", handle_in_frames: 2000000 }]
      }),
    (error) => error instanceof MusicMarkerEditorError && error.code === MUSIC_MARKER_CODES.EDIT_INVALID
  );
});

test("P2-016 undo restores marker segments without changing source audio identity", async () => {
  const { markerSchema, candidate } = await markerContext();
  const session = createMusicMarkerSession({ schema: markerSchema, candidate });
  const edited = editMusicMarkers({
    schema: markerSchema,
    session,
    base_revision: session.revision,
    segmentEdits: [
      { segment_id: "loop", start_frame: 420000, end_frame: 1740000, handle_in_frames: 24000, handle_out_frames: 24000 }
    ],
    now: fixedNow
  });
  const undone = undoMusicMarkerEdit({ schema: markerSchema, session: edited, now: fixedNow });

  assert.equal(undone.revision, 3);
  assert.deepEqual(undone.segments, session.segments);
  assert.equal(undone.source_candidate_id, session.source_candidate_id);
  assert.equal(undone.source_descriptor_sha256, session.source_descriptor_sha256);
  assert.equal(undone.history.at(-1).operation, "undo");
});

test("P2-016 marker editor source stays free of ProjectDocument writes, workers or network", async () => {
  const source = await readText("tools/music/music-marker-editor.mjs");
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(source, /ProjectDocument|saveProjectDocument|writeFile/u);
});
