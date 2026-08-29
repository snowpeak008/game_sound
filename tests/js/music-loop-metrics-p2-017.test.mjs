import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";
import test from "node:test";

import {
  analyzeMusicLoopMetrics,
  loadMusicLoopMetricsReportSchema,
  MusicLoopMetricsError,
  MUSIC_LOOP_METRICS_CODES,
  validateMusicLoopMetricsReport
} from "../../tools/music/music-loop-metrics.mjs";
import { createMusicMarkerSession, loadMusicMarkerSessionSchema } from "../../tools/music/music-marker-editor.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const readText = async (path) => readFile(resolve(root, path), "utf8");
const fixedNow = () => new Date("2026-07-15T05:15:00.000Z");

async function createMarkerSession() {
  const schema = await loadMusicMarkerSessionSchema();
  const candidate = {
    candidate_id: "music-candidate-p2-017",
    descriptor_sha256: "7".repeat(64),
    duration_frames: 4096,
    channels: 2,
    structure: "seamless_loop",
    segments: [
      {
        segment_id: "loop",
        role: "loop",
        range: { start_frame: 0, end_frame: 4096 },
        playable_range: { start_frame: 0, end_frame: 4096 },
        handle_in_frames: 0,
        handle_out_frames: 0
      }
    ]
  };
  return createMusicMarkerSession({ schema, candidate });
}

test("P2-017 classifies known seamless and bad loop fixtures with waveform, energy and spectrum metrics", async () => {
  const projectRoot = await mkdtemp(join(tmpdir(), "p2-017-loop-"));
  try {
    await mkdir(join(projectRoot, "audio"), { recursive: true });
    const seamlessPath = join(projectRoot, "audio", "known-seamless.wav");
    const badPath = join(projectRoot, "audio", "known-bad.wav");
    await writeFile(seamlessPath, makeWavPcm16(repeatedPattern({ frames: 4096, channels: 2, periodFrames: 256, bad: false })));
    await writeFile(badPath, makeWavPcm16(repeatedPattern({ frames: 4096, channels: 2, periodFrames: 256, bad: true })));

    const [schema, markerSession] = await Promise.all([loadMusicLoopMetricsReportSchema(), createMarkerSession()]);
    const seamless = await analyzeMusicLoopMetrics({
      schema,
      sourcePath: seamlessPath,
      projectRoot,
      markerSession,
      window_frames: 256,
      spectral_bins: 32,
      now: fixedNow
    });
    const bad = await analyzeMusicLoopMetrics({
      schema,
      sourcePath: badPath,
      projectRoot,
      markerSession,
      window_frames: 256,
      spectral_bins: 32,
      now: fixedNow
    });

    assert.equal(validateMusicLoopMetricsReport(schema, seamless).valid, true);
    assert.equal(validateMusicLoopMetricsReport(schema, bad).valid, true);
    assert.equal(seamless.classification, "likely_seamless");
    assert.equal(seamless.quality_gate.machine_metrics_passed, true);
    assert.equal(bad.classification, "likely_bad");
    assert.equal(bad.quality_gate.machine_metrics_passed, false);
    assert.ok(seamless.metrics.waveform_rms_delta < 0.001);
    assert.ok(bad.metrics.waveform_rms_delta > 0.1);
    assert.ok(bad.metrics.energy_delta_db > 1.5);
    assert.equal(seamless.metrics.spectral_flux <= seamless.thresholds.spectral_flux_max, true);
    assert.equal(bad.metrics.spectral_flux > bad.thresholds.spectral_flux_max, true);
  } finally {
    await rm(projectRoot, { recursive: true, force: true });
  }
});

test("P2-017 loop metrics preserve MG-003 as a manual listening gate", async () => {
  const projectRoot = await mkdtemp(join(tmpdir(), "p2-017-gate-"));
  try {
    const sourcePath = join(projectRoot, "loop.wav");
    await writeFile(sourcePath, makeWavPcm16(repeatedPattern({ frames: 4096, channels: 1, periodFrames: 256, bad: false })));
    const [schema, markerSession] = await Promise.all([loadMusicLoopMetricsReportSchema(), createMarkerSession()]);
    const report = await analyzeMusicLoopMetrics({
      schema,
      sourcePath,
      projectRoot,
      markerSession,
      window_frames: 256,
      spectral_bins: 32,
      now: fixedNow
    });

    assert.equal(report.classification, "likely_seamless");
    assert.equal(report.quality_gate.mg003_required, true);
    assert.equal(report.quality_gate.can_replace_listening_review, false);
    assert.equal(report.quality_gate.human_approved, false);
  } finally {
    await rm(projectRoot, { recursive: true, force: true });
  }
});

test("P2-017 rejects invalid marker ranges, missing loops, unsafe paths and bad windows", async () => {
  const projectRoot = await mkdtemp(join(tmpdir(), "p2-017-invalid-"));
  const outsideRoot = await mkdtemp(join(tmpdir(), "p2-017-outside-"));
  try {
    const sourcePath = join(projectRoot, "loop.wav");
    const outsidePath = join(outsideRoot, "outside.wav");
    const wav = makeWavPcm16(repeatedPattern({ frames: 4096, channels: 1, periodFrames: 256, bad: false }));
    await writeFile(sourcePath, wav);
    await writeFile(outsidePath, wav);
    const [schema, markerSession] = await Promise.all([loadMusicLoopMetricsReportSchema(), createMarkerSession()]);

    const noLoop = structuredClone(markerSession);
    noLoop.segments[0].role = "full";
    assert.rejects(
      () => analyzeMusicLoopMetrics({ schema, sourcePath, projectRoot, markerSession: noLoop, window_frames: 256 }),
      (error) => error instanceof MusicLoopMetricsError && error.code === MUSIC_LOOP_METRICS_CODES.LOOP_NOT_FOUND
    );

    const badRange = structuredClone(markerSession);
    badRange.segments[0].playable_range.end_frame = 5000;
    assert.rejects(
      () => analyzeMusicLoopMetrics({ schema, sourcePath, projectRoot, markerSession: badRange, window_frames: 256 }),
      (error) => error instanceof MusicLoopMetricsError && error.code === MUSIC_LOOP_METRICS_CODES.RANGE_INVALID
    );

    assert.rejects(
      () => analyzeMusicLoopMetrics({ schema, sourcePath, projectRoot, markerSession, window_frames: 3000 }),
      (error) => error instanceof MusicLoopMetricsError && error.code === MUSIC_LOOP_METRICS_CODES.WINDOW_INVALID
    );

    assert.rejects(
      () => analyzeMusicLoopMetrics({ schema, sourcePath: outsidePath, projectRoot, markerSession, window_frames: 256 }),
      (error) => error instanceof MusicLoopMetricsError && error.code === MUSIC_LOOP_METRICS_CODES.PATH_INVALID
    );
  } finally {
    await rm(projectRoot, { recursive: true, force: true });
    await rm(outsideRoot, { recursive: true, force: true });
  }
});

test("P2-017 loop metrics source stays free of ProjectDocument writes, workers or network", async () => {
  const source = await readText("tools/music/music-loop-metrics.mjs");
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(source, /ProjectDocument|saveProjectDocument|writeFile/u);
});

function repeatedPattern({ frames, channels, periodFrames, bad }) {
  const samples = new Float64Array(frames * channels);
  for (let frame = 0; frame < frames; frame += 1) {
    const phaseFrame = frame % periodFrames;
    let value =
      0.22 * Math.sin((2 * Math.PI * phaseFrame) / periodFrames) +
      0.08 * Math.sin((2 * Math.PI * phaseFrame * 5) / periodFrames);
    if (bad && frame >= frames - periodFrames) {
      value =
        0.62 * Math.sin((2 * Math.PI * phaseFrame * 3) / periodFrames + Math.PI / 5) +
        0.18 * Math.sin((2 * Math.PI * phaseFrame * 11) / periodFrames);
    }
    for (let channel = 0; channel < channels; channel += 1) {
      const channelTrim = channel === 0 ? 1 : 0.92;
      samples[frame * channels + channel] = value * channelTrim;
    }
  }
  return { samples, frames, channels };
}

function makeWavPcm16(audio) {
  const bitsPerSample = 16;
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
  buffer.writeUInt16LE(bitsPerSample, 34);
  buffer.write("data", 36, "ascii");
  buffer.writeUInt32LE(dataBytes, 40);
  for (let index = 0; index < audio.samples.length; index += 1) {
    const sample = Math.max(-1, Math.min(1, audio.samples[index]));
    const value = sample <= -1 ? -32768 : Math.round(sample * 32767);
    buffer.writeInt16LE(value, 44 + index * 2);
  }
  return buffer;
}
