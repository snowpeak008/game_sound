import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";
import test from "node:test";

import { createDefaultExportProfile } from "../../tools/export/export-profile.mjs";
import {
  buildMusicGraphBundle,
  loadMusicGraphBundleSchema,
  MusicGraphBundleError,
  MUSIC_GRAPH_BUNDLE_CODES,
  validateMusicGraphBundle
} from "../../tools/music/music-graph-bundle.mjs";
import { analyzeMusicLoopMetrics, loadMusicLoopMetricsReportSchema } from "../../tools/music/music-loop-metrics.mjs";
import { createMusicMarkerSession, loadMusicMarkerSessionSchema } from "../../tools/music/music-marker-editor.mjs";
import { buildMusicStemAlignment, loadMusicStemAlignmentSchema } from "../../tools/music/music-stem-alignment.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const readText = async (path) => readFile(resolve(root, path), "utf8");
const fixedNow = () => new Date("2026-07-15T06:00:00.000Z");

async function graphContext() {
  const projectRoot = await mkdtemp(join(tmpdir(), "p2-019-graph-"));
  await mkdir(join(projectRoot, "audio"), { recursive: true });
  const sourcePath = join(projectRoot, "audio", "loop.wav");
  await writeFile(sourcePath, makeWavPcm16(repeatedPattern({ frames: 96000, channels: 2, periodFrames: 24000 })));
  const [markerSchema, loopSchema, stemSchema, graphSchema] = await Promise.all([
    loadMusicMarkerSessionSchema(),
    loadMusicLoopMetricsReportSchema(),
    loadMusicStemAlignmentSchema(),
    loadMusicGraphBundleSchema()
  ]);
  const candidate = {
    candidate_id: "music-candidate-p2-019",
    descriptor_sha256: "9".repeat(64),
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
    ]
  };
  const markerSession = createMusicMarkerSession({ schema: markerSchema, candidate });
  const loopMetricsReport = await analyzeMusicLoopMetrics({
    schema: loopSchema,
    sourcePath,
    projectRoot,
    markerSession,
    window_frames: 24000,
    spectral_bins: 32,
    now: fixedNow
  });
  const stemAlignment = buildMusicStemAlignment({
    schema: stemSchema,
    candidate,
    markerSession,
    stems: [
      stem("full", "full_mix", "a"),
      stem("drums", "drums", "b")
    ],
    downbeat_frame: 0
  });
  return {
    projectRoot,
    graphSchema,
    candidate,
    markerSession,
    loopMetricsReport,
    stemAlignment,
    exportProfile: createDefaultExportProfile("bgm"),
    audioVariants: audioVariants()
  };
}

test("P2-019 builds MusicGraph bundle data with consistent PCM and Vorbis fixture metadata", async () => {
  const context = await graphContext();
  try {
    const bundle = buildMusicGraphBundle({
      schema: context.graphSchema,
      candidate: context.candidate,
      markerSession: context.markerSession,
      loopMetricsReport: context.loopMetricsReport,
      stemAlignment: context.stemAlignment,
      exportProfile: context.exportProfile,
      audioVariants: context.audioVariants,
      created_at: "2026-07-15T06:00:00.000Z"
    });
    const validation = validateMusicGraphBundle(context.graphSchema, bundle);

    assert.equal(validation.valid, true, validation.errors.join("; "));
    assert.equal(bundle.audio_metadata.metadata_consistent, true);
    assert.equal(bundle.audio_metadata.sample_rate_hz, 48000);
    assert.equal(bundle.audio_metadata.channels, 2);
    assert.equal(bundle.audio_metadata.frame_count, context.candidate.duration_frames);
    assert.equal(bundle.audio_variants.find((item) => item.format === "pcm").codec, "pcm_s24le");
    assert.equal(bundle.audio_variants.find((item) => item.format === "vorbis").codec, "vorbis");
    assert.deepEqual(bundle.music_graph.edges, [{ from: "loop", to: "loop", edge_type: "loop" }]);
    assert.equal(bundle.music_graph.loop_metrics_report_id, context.loopMetricsReport.report_id);
    assert.equal(bundle.music_graph.stem_alignment_id, context.stemAlignment.alignment_id);
  } finally {
    await rm(context.projectRoot, { recursive: true, force: true });
  }
});

test("P2-019 blocks bundle data when PCM and Vorbis metadata disagree", async () => {
  const context = await graphContext();
  try {
    const badVariants = context.audioVariants.map((variant) =>
      variant.format === "vorbis" ? { ...variant, frame_count: variant.frame_count - 1 } : variant
    );
    assert.throws(
      () =>
        buildMusicGraphBundle({
          schema: context.graphSchema,
          candidate: context.candidate,
          markerSession: context.markerSession,
          loopMetricsReport: context.loopMetricsReport,
          stemAlignment: context.stemAlignment,
          exportProfile: context.exportProfile,
          audioVariants: badVariants
        }),
      (error) => error instanceof MusicGraphBundleError && error.code === MUSIC_GRAPH_BUNDLE_CODES.AUDIO_VARIANT_MISMATCH
    );
  } finally {
    await rm(context.projectRoot, { recursive: true, force: true });
  }
});

test("P2-019 requires passed loop metrics and stem alignment but still does not approve listening quality", async () => {
  const context = await graphContext();
  try {
    const failedLoopMetrics = structuredClone(context.loopMetricsReport);
    failedLoopMetrics.quality_gate.machine_metrics_passed = false;
    assert.throws(
      () =>
        buildMusicGraphBundle({
          schema: context.graphSchema,
          candidate: context.candidate,
          markerSession: context.markerSession,
          loopMetricsReport: failedLoopMetrics,
          stemAlignment: context.stemAlignment,
          exportProfile: context.exportProfile,
          audioVariants: context.audioVariants
        }),
      (error) => error instanceof MusicGraphBundleError && error.code === MUSIC_GRAPH_BUNDLE_CODES.LOOP_METRICS_BLOCKED
    );

    const blockedAlignment = structuredClone(context.stemAlignment);
    blockedAlignment.bundle_gate.can_bundle = false;
    assert.throws(
      () =>
        buildMusicGraphBundle({
          schema: context.graphSchema,
          candidate: context.candidate,
          markerSession: context.markerSession,
          loopMetricsReport: context.loopMetricsReport,
          stemAlignment: blockedAlignment,
          exportProfile: context.exportProfile,
          audioVariants: context.audioVariants
        }),
      (error) => error instanceof MusicGraphBundleError && error.code === MUSIC_GRAPH_BUNDLE_CODES.STEM_ALIGNMENT_BLOCKED
    );

    const bundle = buildMusicGraphBundle({
      schema: context.graphSchema,
      candidate: context.candidate,
      markerSession: context.markerSession,
      loopMetricsReport: context.loopMetricsReport,
      stemAlignment: context.stemAlignment,
      exportProfile: context.exportProfile,
      audioVariants: context.audioVariants
    });
    assert.equal(bundle.quality_gate.mg003_required, true);
    assert.equal(bundle.quality_gate.human_approved, false);
    assert.equal(bundle.quality_gate.can_replace_listening_review, false);
  } finally {
    await rm(context.projectRoot, { recursive: true, force: true });
  }
});

test("P2-019 keeps Unity runtime behavior deferred to Phase 4", async () => {
  const context = await graphContext();
  try {
    const bundle = buildMusicGraphBundle({
      schema: context.graphSchema,
      candidate: context.candidate,
      markerSession: context.markerSession,
      loopMetricsReport: context.loopMetricsReport,
      stemAlignment: context.stemAlignment,
      exportProfile: context.exportProfile,
      audioVariants: context.audioVariants
    });
    const source = await readText("tools/music/music-graph-bundle.mjs");

    assert.equal(bundle.runtime_scope.unity_runtime_status, "not_implemented");
    assert.equal(bundle.runtime_scope.runtime_phase, "phase4_pending");
    assert.doesNotMatch(source, /UnityEngine|AudioSource|PlayableGraph/u);
    assert.doesNotMatch(source, /\bfetch\s*\(/u);
    assert.doesNotMatch(source, /node:child_process/u);
    assert.doesNotMatch(source, /\bspawn\s*\(/u);
    assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
    assert.doesNotMatch(source, /ProjectDocument|saveProjectDocument|writeFile/u);
  } finally {
    await rm(context.projectRoot, { recursive: true, force: true });
  }
});

function audioVariants() {
  return [
    {
      variant_id: "bgm-pcm",
      format: "pcm",
      relative_path: "exports/unity/bgm/loop.pcm.wav",
      sha256: "c".repeat(64),
      bytes: 288000,
      codec: "pcm_s24le",
      sample_rate_hz: 48000,
      channels: 2,
      frame_count: 96000,
      bit_depth: 24,
      bitrate_kbps: null
    },
    {
      variant_id: "bgm-vorbis",
      format: "vorbis",
      relative_path: "exports/unity/bgm/loop.ogg",
      sha256: "d".repeat(64),
      bytes: 64000,
      codec: "vorbis",
      sample_rate_hz: 48000,
      channels: 2,
      frame_count: 96000,
      bit_depth: null,
      bitrate_kbps: 160
    }
  ];
}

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

function repeatedPattern({ frames, channels, periodFrames }) {
  const samples = new Float64Array(frames * channels);
  for (let frame = 0; frame < frames; frame += 1) {
    const phaseFrame = frame % periodFrames;
    const value = 0.2 * Math.sin((2 * Math.PI * phaseFrame) / periodFrames);
    for (let channel = 0; channel < channels; channel += 1) samples[frame * channels + channel] = value;
  }
  return { samples, frames, channels };
}

function makeWavPcm16(audio) {
  const blockAlign = audio.channels * 2;
  const dataBytes = audio.frames * blockAlign;
  const buffer = Buffer.alloc(44 + dataBytes);
  buffer.write("RIFF", 0, "ascii");
  buffer.writeUInt32LE(36 + dataBytes, 4);
  buffer.write("WAVE", 8, "ascii");
  buffer.write("fmt ", 12, "ascii");
  buffer.writeUInt32LE(16, 16);
  buffer.writeUInt16LE(1, 20);
  buffer.writeUInt16LE(audio.channels, 22);
  buffer.writeUInt32LE(48000, 24);
  buffer.writeUInt32LE(48000 * blockAlign, 28);
  buffer.writeUInt16LE(blockAlign, 32);
  buffer.writeUInt16LE(16, 34);
  buffer.write("data", 36, "ascii");
  buffer.writeUInt32LE(dataBytes, 40);
  for (let index = 0; index < audio.samples.length; index += 1) {
    const sample = Math.max(-1, Math.min(1, audio.samples[index]));
    const value = sample <= -1 ? -32768 : Math.round(sample * 32767);
    buffer.writeInt16LE(value, 44 + index * 2);
  }
  return buffer;
}
