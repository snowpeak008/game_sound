import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import { buildPx052StructurePostprocessPack } from "../../tools/music/music-structure-postprocess-pack.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const fixedNow = () => new Date("2026-07-19T14:20:00.000+08:00");

test("PX-052 builds structure and postprocess evidence for vocal and instrumental candidates", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px-052-pack-"));
  try {
    const vocalAudio = resolve(tempRoot, "audio/vocal.wav");
    const instrumentalAudio = resolve(tempRoot, "audio/instrumental.wav");
    await mkdir(resolve(tempRoot, "audio"), { recursive: true });
    await writeFile(vocalAudio, makeWavPcm24ExtensibleStereo(48000 * 4, (ratio) => (ratio > 0.55 && ratio < 0.85 ? 0.22 : ratio > 0.85 ? 0.05 : 0.12)));
    await writeFile(
      instrumentalAudio,
      makeWavPcm24ExtensibleStereo(48000 * 4, (ratio) => (ratio > 0.15 && ratio < 0.85 ? 0.18 : ratio > 0.85 ? 0.04 : 0.1))
    );
    await writeScreening(tempRoot, {
      task: "PX-047",
      output: ".project-evidence/tests/PX-047-vocal-batch-screening/screening-report.json",
      track_id: "party",
      title: "Tonight Lights",
      audioPath: vocalAudio,
      sha256: await sha256File(vocalAudio)
    });
    await writeScreening(tempRoot, {
      task: "PX-051",
      output: ".project-evidence/tests/PX-051-instrumental-batch-screening/screening-report.json",
      track_id: "instrumental-town",
      title: "Town Loop",
      audioPath: instrumentalAudio,
      sha256: await sha256File(instrumentalAudio)
    });

    const manifest = await buildPx052StructurePostprocessPack({
      projectRoot: tempRoot,
      outputDir: ".project-evidence/tests/PX-052-structure-postprocess-pack",
      now: fixedNow
    });

    assert.equal(manifest.task, "PX-052");
    assert.equal(manifest.status, "px052_structure_postprocess_pack_ready");
    assert.equal(manifest.items.length, 2);
    assert.equal(manifest.summary.item_count, 2);
    assert.equal(manifest.boundaries.audio_rewrite_not_run_by_this_tool, true);
    assert.equal(manifest.boundaries.final_quality_claim, false);

    const vocal = manifest.items.find((item) => item.source_task === "PX-047");
    const instrumental = manifest.items.find((item) => item.source_task === "PX-051");
    assert.equal(vocal.structure.kind, "vocal_song_full_form_candidate");
    assert.equal(vocal.structure.sections.length, 5);
    assert.equal(vocal.structure_summary.section_motion_detected, true);
    assert.equal(vocal.postprocess.checks.sha256_match, true);
    assert.equal(vocal.postprocess.machine_checks_passed, true);
    assert.equal(instrumental.structure.kind, "intro_loop_outro_candidate");
    assert.equal(instrumental.structure.sections.length, 3);
    assert.ok(instrumental.loop_metrics);
    assert.match(instrumental.loop_metrics.classification, /^machine_loop_proxy_/u);

    await stat(resolve(tempRoot, ".project-evidence/tests/PX-052-structure-postprocess-pack/manifest.json"));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-052-structure-postprocess-pack/README.md"));
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-052 source does not run model inference, workers or network calls", async () => {
  const source = await readFile(resolve(root, "tools/music/music-structure-postprocess-pack.mjs"), "utf8");
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(source, /run_acestep_spike\.py/u);
  assert.match(source, /final_quality_claim: false/u);
});

async function writeScreening(tempRoot, { task, output, track_id, title, audioPath, sha256 }) {
  const outputPath = resolve(tempRoot, output);
  await mkdir(resolve(outputPath, ".."), { recursive: true });
  await writeFile(
    outputPath,
    JSON.stringify(
      {
        schema_version: 1,
        task,
        status: `${task.toLowerCase().replace(/[^a-z0-9]/gu, "")}_batch_screened`,
        tracks: [
          {
            track_id,
            title,
            selected_candidates: [
              {
                rank: 1,
                track_id,
                title,
                preset_id: `${track_id}-preset`,
                focus: "test_focus",
                seed: 123,
                score: 99,
                normalized_audio: { path: audioPath, bytes: 1, sha256 },
                qa: { duration_seconds: 4, sample_rate_hz: 48000, channels: 2, peak_dbfs: -3, rms_dbfs: -18 },
                human_review_required: true,
                final_quality_claim: false
              }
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

function makeWavPcm24ExtensibleStereo(frameCount, amplitudeForRatio) {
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
  for (let frame = 0; frame < frameCount; frame += 1) {
    const ratio = frame / frameCount;
    const sample = Math.round(Math.sin(frame / 15) * amplitudeForRatio(ratio) * 8_000_000);
    const offset = dataHeaderOffset + 8 + frame * blockAlign;
    buffer.writeIntLE(sample, offset, 3);
    buffer.writeIntLE(sample, offset + 3, 3);
  }
  return buffer;
}

async function sha256File(path) {
  const { createHash } = await import("node:crypto");
  return createHash("sha256").update(await readFile(path)).digest("hex");
}
