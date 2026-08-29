import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import {
  buildMusicStemAlignment,
  loadMusicStemAlignmentSchema,
  MusicStemAlignmentError,
  MUSIC_STEM_ALIGNMENT_CODES,
  validateMusicStemAlignment
} from "../../tools/music/music-stem-alignment.mjs";
import { createMusicMarkerSession, loadMusicMarkerSessionSchema } from "../../tools/music/music-marker-editor.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const readText = async (path) => readFile(resolve(root, path), "utf8");

async function alignmentContext(overrides = {}) {
  const markerSchema = await loadMusicMarkerSessionSchema();
  const candidate = {
    candidate_id: "music-candidate-p2-018",
    descriptor_sha256: "8".repeat(64),
    duration_frames: 96000,
    channels: 2,
    bpm: 120,
    key: "C major",
    time_signature: "4/4",
    structure: "seamless_loop",
    segments: [
      {
        segment_id: "loop",
        role: "loop",
        range: { start_frame: 0, end_frame: 96000 },
        playable_range: { start_frame: 0, end_frame: 96000 },
        handle_in_frames: 0,
        handle_out_frames: 0
      }
    ],
    ...overrides.candidate
  };
  const markerSession = createMusicMarkerSession({ schema: markerSchema, candidate });
  const stems = [
    stem("full", "full_mix", "1"),
    stem("drums", "drums", "2"),
    stem("bass", "bass", "3")
  ].map((item) => ({ ...item, ...overrides.stemPatch }));
  return {
    schema: await loadMusicStemAlignmentSchema(),
    candidate,
    markerSession: overrides.markerSession ?? markerSession,
    stems
  };
}

test("P2-018 builds a stem alignment spec when sample grid, BPM, meter, length and downbeat match", async () => {
  const { schema, candidate, markerSession, stems } = await alignmentContext();
  const alignment = buildMusicStemAlignment({ schema, candidate, markerSession, stems, downbeat_frame: 0 });
  const validation = validateMusicStemAlignment(schema, alignment);

  assert.equal(validation.valid, true, validation.errors.join("; "));
  assert.equal(alignment.source_candidate_id, candidate.candidate_id);
  assert.equal(alignment.marker_session_id, markerSession.session_id);
  assert.equal(alignment.frames_per_beat, 24000);
  assert.equal(alignment.frames_per_bar, 96000);
  assert.equal(alignment.bundle_gate.can_bundle, true);
  assert.deepEqual(alignment.bundle_gate.block_reasons, []);
  assert.deepEqual(alignment.marker_grid.segments[0], {
    segment_id: "loop",
    role: "loop",
    range: { start_frame: 0, end_frame: 96000 },
    playable_range: { start_frame: 0, end_frame: 96000 },
    range_start_beat: 0,
    range_end_beat: 4
  });
});

test("P2-018 blocks bundle alignment when stems disagree on sample grid, length, BPM, meter or downbeat", async () => {
  const cases = [
    {
      patch: { sample_rate_hz: 44100 },
      code: MUSIC_STEM_ALIGNMENT_CODES.SAMPLE_GRID_INVALID
    },
    {
      patch: { frame_count: 95999 },
      code: MUSIC_STEM_ALIGNMENT_CODES.LENGTH_MISMATCH
    },
    {
      patch: { bpm: 122 },
      code: MUSIC_STEM_ALIGNMENT_CODES.BPM_MISMATCH
    },
    {
      patch: { time_signature: "3/4" },
      code: MUSIC_STEM_ALIGNMENT_CODES.METER_MISMATCH
    },
    {
      patch: { downbeat_frame: 24000 },
      code: MUSIC_STEM_ALIGNMENT_CODES.DOWNBEAT_MISMATCH
    }
  ];

  for (const item of cases) {
    const { schema, candidate, markerSession, stems } = await alignmentContext({ stemPatch: item.patch });
    assert.throws(
      () => buildMusicStemAlignment({ schema, candidate, markerSession, stems, downbeat_frame: 0 }),
      (error) => error instanceof MusicStemAlignmentError && error.code === item.code,
      `expected ${item.code}`
    );
  }
});

test("P2-018 blocks BPM that cannot land exactly on the 48 kHz sample grid", async () => {
  const { schema, candidate, markerSession, stems } = await alignmentContext({
    candidate: { bpm: 127, duration_frames: 96000 }
  });
  const patchedStems = stems.map((item) => ({ ...item, bpm: 127 }));

  assert.throws(
    () => buildMusicStemAlignment({ schema, candidate, markerSession, stems: patchedStems, downbeat_frame: 0 }),
    (error) => error instanceof MusicStemAlignmentError && error.code === MUSIC_STEM_ALIGNMENT_CODES.BPM_GRID_INVALID
  );
});

test("P2-018 blocks marker sessions that do not match candidate identity or beat grid", async () => {
  const { schema, candidate, markerSession, stems } = await alignmentContext();
  const wrongIdentity = structuredClone(markerSession);
  wrongIdentity.source_candidate_id = "other-candidate";
  assert.throws(
    () => buildMusicStemAlignment({ schema, candidate, markerSession: wrongIdentity, stems, downbeat_frame: 0 }),
    (error) => error instanceof MusicStemAlignmentError && error.code === MUSIC_STEM_ALIGNMENT_CODES.MARKER_MISMATCH
  );

  const badGrid = structuredClone(markerSession);
  badGrid.segments[0].playable_range.end_frame = 95000;
  assert.throws(
    () => buildMusicStemAlignment({ schema, candidate, markerSession: badGrid, stems, downbeat_frame: 0 }),
    (error) => error instanceof MusicStemAlignmentError && error.code === MUSIC_STEM_ALIGNMENT_CODES.MARKER_GRID_MISMATCH
  );
});

test("P2-018 stem alignment source stays free of ProjectDocument writes, workers or network", async () => {
  const source = await readText("tools/music/music-stem-alignment.mjs");
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(source, /ProjectDocument|saveProjectDocument|writeFile/u);
});

function stem(stemId, role, hashDigit) {
  return {
    stem_id: stemId,
    role,
    source_audio_sha256: hashDigit.repeat(64),
    relative_path: `audio/stems/${stemId}.wav`,
    sample_rate_hz: 48000,
    channels: 2,
    frame_count: 96000,
    bpm: 120,
    time_signature: "4/4",
    downbeat_frame: 0
  };
}
