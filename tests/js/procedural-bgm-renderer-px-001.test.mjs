import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm } from "node:fs/promises";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";
import test from "node:test";

import { createMusicProviders } from "../../tools/music/music-provider.mjs";
import { createMusicMarkerSession, loadMusicMarkerSessionSchema } from "../../tools/music/music-marker-editor.mjs";
import { analyzeMusicLoopMetrics, loadMusicLoopMetricsReportSchema } from "../../tools/music/music-loop-metrics.mjs";
import { renderProceduralBgm } from "../../tools/music/procedural-bgm-renderer.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const readText = async (path) => readFile(resolve(root, path), "utf8");
const readJson = async (path) => JSON.parse(await readText(path));
const fixedNow = () => new Date("2026-07-17T06:00:00.000Z");

async function createCandidate() {
  const [brief, providers, markerSchema] = await Promise.all([
    readJson("tests/fixtures/music/audio-brief-bgm.v1.json"),
    createMusicProviders(),
    loadMusicMarkerSessionSchema()
  ]);
  const result = await providers.fake.run({ job_id: "px-001-bgm-job", brief, candidate_count: 1 });
  const candidate = result.candidates[0];
  return { candidate, markerSession: createMusicMarkerSession({ schema: markerSchema, candidate }) };
}

test("PX-001 procedural BGM renderer writes deterministic 48 kHz stereo PCM24 preview audio", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px-001-bgm-"));
  try {
    const { candidate, markerSession } = await createCandidate();
    const firstRoot = join(tempRoot, "first");
    const secondRoot = join(tempRoot, "second");
    await mkdir(firstRoot, { recursive: true });
    await mkdir(secondRoot, { recursive: true });

    const first = await renderProceduralBgm({
      candidate,
      markerSession,
      projectRoot: firstRoot,
      output_relative_path: "audio/bgm-loop.wav",
      now: fixedNow
    });
    const second = await renderProceduralBgm({
      candidate,
      markerSession,
      projectRoot: secondRoot,
      output_relative_path: "audio/bgm-loop.wav",
      now: fixedNow
    });

    const fullMix = first.outputs.find((output) => output.stem_id === "full_mix");
    assert.match(fullMix.sha256, /^[a-f0-9]{64}$/u);
    assert.equal(fullMix.sha256, second.outputs.find((output) => output.stem_id === "full_mix").sha256);
    assert.equal(first.audio_contract.sample_rate_hz, 48000);
    assert.equal(first.audio_contract.format, "wav_pcm24");
    assert.equal(first.audio_contract.network_required, false);
    assert.equal(first.audio_contract.modelpack_required, false);
    assert.equal(first.quality_proxy.preview_ready, true);
    assert.equal(first.quality_proxy.mg003_required, true);
    assert.equal(first.quality_proxy.can_replace_listening_review, false);
    assert.deepEqual(first.arrangement.instrument_groups, ["piano_pluck", "pizzicato_pulse", "soft_bass", "light_percussion"]);

    const header = await readFile(join(firstRoot, "audio", "bgm-loop.wav"));
    assert.equal(header.toString("ascii", 0, 4), "RIFF");
    assert.equal(header.toString("ascii", 8, 12), "WAVE");
    assert.equal(header.readUInt16LE(22), 2);
    assert.equal(header.readUInt32LE(24), 48000);
    assert.equal(header.readUInt16LE(34), 24);
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-001 procedural BGM preview passes existing loop metrics while preserving MG-003", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px-001-loop-"));
  try {
    const { candidate, markerSession } = await createCandidate();
    await renderProceduralBgm({
      candidate,
      markerSession,
      projectRoot: tempRoot,
      output_relative_path: "audio/bgm-loop.wav",
      now: fixedNow
    });
    const loopSchema = await loadMusicLoopMetricsReportSchema();
    const metrics = await analyzeMusicLoopMetrics({
      schema: loopSchema,
      sourcePath: join(tempRoot, "audio", "bgm-loop.wav"),
      projectRoot: tempRoot,
      markerSession,
      window_frames: 24000,
      spectral_bins: 32,
      now: fixedNow
    });
    assert.equal(metrics.classification, "likely_seamless");
    assert.equal(metrics.quality_gate.machine_metrics_passed, true);
    assert.equal(metrics.quality_gate.mg003_required, true);
    assert.equal(metrics.quality_gate.human_approved, false);
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-001 procedural BGM renderer stays offline and does not touch project documents or processes", async () => {
  const source = await readText("tools/music/procedural-bgm-renderer.mjs");
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(source, /@tauri|localStorage/u);
  assert.doesNotMatch(source, /saveProjectDocument/u);
});
