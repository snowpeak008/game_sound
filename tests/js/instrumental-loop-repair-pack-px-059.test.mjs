import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import { buildPx059InstrumentalLoopRepairPack } from "../../tools/music/instrumental-loop-repair-pack.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const fixedNow = () => new Date("2026-07-19T08:30:00.000Z");

test("PX-059 rewrites risky instrumental playable loops into PCM24 repair candidates", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px059-loop-repair-"));
  try {
    await mkdir(resolve(tempRoot, "audio"), { recursive: true });
    const sourceAudioPath = resolve(tempRoot, "audio/risky-loop.wav");
    const frameCount = 48000 * 3;
    await writeFile(sourceAudioPath, makeRiskyWavPcm24Stereo(frameCount));
    const sourceSha256 = await sha256File(sourceAudioPath);
    await writeStructurePack(tempRoot, {
      sourceAudioPath,
      sourceSha256,
      frameCount
    });

    const manifest = await buildPx059InstrumentalLoopRepairPack({
      projectRoot: tempRoot,
      outputDir: ".project-evidence/tests/PX-059-instrumental-loop-repair",
      now: fixedNow
    });

    assert.equal(manifest.task, "PX-059");
    assert.equal(manifest.status, "px059_instrumental_loop_repair_pack_ready_needs_listening");
    assert.equal(manifest.items.length, 1);
    assert.equal(manifest.summary.source_loop_proxy_risky_count, 1);
    assert.equal(manifest.summary.repaired_audio_count, 1);
    assert.equal(manifest.summary.repaired_loop_proxy_ok_count, 1);
    assert.equal(manifest.summary.listening_audio_count, 1);
    assert.equal(manifest.summary.wrapped_crossfade_boundary_ok_count, 1);
    assert.equal(manifest.boundaries.active_model_inference_run, false);
    assert.equal(manifest.boundaries.worker_spawned, false);
    assert.equal(manifest.boundaries.ffmpeg_invoked, false);
    assert.equal(manifest.boundaries.audio_rewrite_run_by_this_tool, true);
    assert.equal(manifest.boundaries.final_quality_claim, false);

    const item = manifest.items[0];
    assert.equal(item.source_loop_metrics.classification, "machine_loop_proxy_risky_needs_edit");
    assert.equal(item.repaired_loop_metrics.classification, "machine_loop_proxy_ok_needs_listening");
    assert.equal(item.wrapped_crossfade_metrics.classification, "loop_boundary_crossfade_ok_needs_listening");
    assert.equal(item.quality_gate.machine_loop_proxy_repaired, true);
    assert.equal(item.quality_gate.wrapped_crossfade_boundary_ready, true);
    assert.equal(item.quality_gate.final_quality_claim, false);
    const outputPath = resolve(tempRoot, item.output_audio_path);
    const listeningOutputPath = resolve(tempRoot, item.listening_audio_path);
    await stat(outputPath);
    await stat(listeningOutputPath);
    const wav = await readFile(outputPath);
    assert.equal(wav.toString("ascii", 0, 4), "RIFF");
    assert.equal(wav.toString("ascii", 8, 12), "WAVE");
    assert.equal(wav.readUInt16LE(20), 1);
    assert.equal(wav.readUInt16LE(22), 2);
    assert.equal(wav.readUInt32LE(24), 48000);
    assert.equal(wav.readUInt16LE(34), 24);
    const listeningWav = await readFile(listeningOutputPath);
    assert.equal(listeningWav.readUInt16LE(20), 1);
    assert.equal(listeningWav.readUInt16LE(22), 2);
    assert.equal(listeningWav.readUInt32LE(24), 48000);
    assert.equal(listeningWav.readUInt16LE(34), 24);
    assert.ok(listeningWav.byteLength < wav.byteLength);

    await stat(resolve(tempRoot, ".project-evidence/tests/PX-059-instrumental-loop-repair/manifest.json"));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-059-instrumental-loop-repair/README.md"));
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-059 source stays local-only and does not run workers, models, FFmpeg or network calls", async () => {
  const source = await readFile(resolve(root, "tools/music/instrumental-loop-repair-pack.mjs"), "utf8");
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(source, /from_pretrained|run_acestep_spike/iu);
  assert.match(source, /active_model_inference_run: false/u);
  assert.match(source, /ffmpeg_invoked: false/u);
  assert.match(source, /audio_rewrite_run_by_this_tool/u);
  assert.match(source, /final_quality_claim: false/u);
});

async function writeStructurePack(tempRoot, { sourceAudioPath, sourceSha256, frameCount }) {
  const outputPath = resolve(tempRoot, ".project-evidence/tests/PX-052-structure-postprocess-pack/manifest.json");
  await mkdir(resolve(outputPath, ".."), { recursive: true });
  await writeFile(
    outputPath,
    JSON.stringify(
      {
        schema_version: 1,
        task: "PX-052",
        status: "px052_structure_postprocess_pack_ready",
        items: [
          {
            item_id: "px-051-test-loop-rank-1",
            source_task: "PX-051",
            track_id: "test-loop",
            title: "Test Loop",
            rank: 1,
            preset_id: "test-loop-preset",
            focus: "instrumental_bgm",
            seed: 123,
            source_audio_path: sourceAudioPath,
            sha256: sourceSha256,
            audio: {
              sample_rate_hz: 48000,
              channels: 2,
              bits_per_sample: 24,
              frame_count: frameCount,
              duration_seconds: 3,
              codec: "pcm_s24le"
            },
            structure: {
              kind: "intro_loop_outro_candidate",
              loop_segment: {
                segment_id: "loop",
                role: "loop",
                start_frame: 0,
                end_frame: frameCount,
                playable_start_frame: 0,
                playable_end_frame: frameCount,
                handle_in_frames: 0,
                handle_out_frames: 0
              }
            },
            loop_metrics: {
              window_frames: 4096,
              waveform_rms_delta: 0.15,
              energy_delta_db: 12,
              classification: "machine_loop_proxy_risky_needs_edit"
            },
            postprocess: {
              machine_checks_passed: true
            }
          }
        ]
      },
      null,
      2
    ),
    "utf8"
  );
}

function makeRiskyWavPcm24Stereo(frameCount) {
  const channels = 2;
  const sampleRate = 48000;
  const bitsPerSample = 24;
  const blockAlign = channels * (bitsPerSample / 8);
  const byteRate = sampleRate * blockAlign;
  const dataBytes = frameCount * blockAlign;
  const buffer = Buffer.alloc(44 + dataBytes);
  buffer.write("RIFF", 0, "ascii");
  buffer.writeUInt32LE(buffer.byteLength - 8, 4);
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
  for (let frame = 0; frame < frameCount; frame += 1) {
    const ratio = frame / frameCount;
    const amplitude = ratio < 0.08 ? 0.22 : ratio > 0.92 ? 0.025 : 0.12;
    const value = Math.round(Math.sin(frame / 13) * amplitude * 8_000_000);
    const offset = 44 + frame * blockAlign;
    buffer.writeIntLE(value, offset, 3);
    buffer.writeIntLE(value, offset + 3, 3);
  }
  return buffer;
}

async function sha256File(path) {
  return createHash("sha256").update(await readFile(path)).digest("hex");
}
