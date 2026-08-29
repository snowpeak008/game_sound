import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import { buildPx057AudioQualityAuditPack } from "../../tools/reviews/audio-quality-audit-pack.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const fixedNow = () => new Date("2026-07-19T07:40:00.000Z");

test("PX-057 builds local audio audit with duplicate and blocked SFX evidence", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px057-audit-"));
  try {
    await mkdir(resolve(tempRoot, "audio"), { recursive: true });
    const duplicateWav = makeWavPcm24Stereo(48000 * 3, (frame) => Math.sin(frame / 19) * 0.16);
    const firstAudio = resolve(tempRoot, "audio/first.wav");
    const secondAudio = resolve(tempRoot, "audio/second.wav");
    await writeFile(firstAudio, duplicateWav);
    await writeFile(secondAudio, duplicateWav);
    const sha = sha256Bytes(duplicateWav);
    await writeStructurePack(tempRoot, [
      structureItem({ itemId: "a", task: "PX-047", trackId: "song-a", title: "Song A", audioPath: firstAudio, sha }),
      structureItem({
        itemId: "b",
        task: "PX-051",
        trackId: "loop-b",
        title: "Loop B",
        audioPath: secondAudio,
        sha,
        loopClassification: "machine_loop_proxy_risky_needs_edit"
      })
    ]);
    await writeSfxBatch(tempRoot);

    const manifest = await buildPx057AudioQualityAuditPack({
      projectRoot: tempRoot,
      outputDir: ".project-evidence/tests/PX-057-audio-quality-audit",
      now: fixedNow
    });

    assert.equal(manifest.task, "PX-057");
    assert.equal(manifest.status, "px057_audio_quality_audit_ready_partial_sfx_blocked");
    assert.equal(manifest.summary.music_item_count, 2);
    assert.equal(manifest.summary.exact_duplicate_group_count, 1);
    assert.equal(manifest.summary.high_similarity_pair_count, 1);
    assert.equal(manifest.summary.loop_proxy_risky_count, 1);
    assert.equal(manifest.sfx_audit.status, "blocked_no_real_sfx_audio_to_audit");
    assert.equal(manifest.sfx_audit.can_audit_audio, false);
    assert.equal(manifest.boundaries.network_required, false);
    assert.equal(manifest.boundaries.external_copyright_database_checked, false);
    assert.equal(manifest.boundaries.final_quality_claim, false);
    assert.ok(manifest.music_items.every((item) => item.fingerprint.hash.length === 64));
    assert.ok(manifest.music_items.some((item) => item.risk_flags.includes("loop_proxy_risky_needs_edit")));

    await stat(resolve(tempRoot, ".project-evidence/tests/PX-057-audio-quality-audit/manifest.json"));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-057-audio-quality-audit/README.md"));
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-057 source stays local-only and does not run workers, models or network calls", async () => {
  const source = await readFile(resolve(root, "tools/reviews/audio-quality-audit-pack.mjs"), "utf8");
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(source, /from_pretrained|run_acestep_spike/iu);
  assert.match(source, /external_copyright_database_checked: false/u);
  assert.match(source, /ffmpeg_invoked: false/u);
  assert.match(source, /final_quality_claim: false/u);
});

async function writeStructurePack(tempRoot, items) {
  const outputPath = resolve(tempRoot, ".project-evidence/tests/PX-052-structure-postprocess-pack/manifest.json");
  await mkdir(resolve(outputPath, ".."), { recursive: true });
  await writeFile(
    outputPath,
    JSON.stringify(
      {
        schema_version: 1,
        task: "PX-052",
        status: "px052_structure_postprocess_pack_ready",
        items,
        summary: { item_count: items.length }
      },
      null,
      2
    ),
    "utf8"
  );
}

async function writeSfxBatch(tempRoot) {
  const outputPath = resolve(tempRoot, ".project-evidence/tests/PX-056-sfx-modelpack-batch/manifest.json");
  await mkdir(resolve(outputPath, ".."), { recursive: true });
  await writeFile(
    outputPath,
    JSON.stringify(
      {
        schema_version: 1,
        task: "PX-056",
        status: "px056_sfx_batch_blocked_provider_not_ready",
        provider_slot: {
          probe: {
            ready: false,
            code: "SFX_PROVIDER_NOT_QUALIFIED",
            reason: "test blocked"
          }
        },
        summary: {
          generated_audio_count: 0
        },
        attempts: [
          {
            family_id: "object_impact",
            status: "blocked_provider_not_ready",
            output_audio_count: 0,
            validation: { brief: { extensions: { high_risk: null } } }
          }
        ]
      },
      null,
      2
    ),
    "utf8"
  );
}

function structureItem({ task, trackId, title, audioPath, sha, loopClassification = null }) {
  return {
    source_task: task,
    track_id: trackId,
    title,
    rank: 1,
    preset_id: `${trackId}-preset`,
    focus: "test",
    source_audio_path: audioPath,
    sha256: sha,
    audio: { sample_rate_hz: 48000, channels: 2, bits_per_sample: 24, frame_count: 48000 * 3 },
    structure: { kind: task === "PX-051" ? "intro_loop_outro_candidate" : "vocal_song_full_form_candidate" },
    structure_summary: {
      section_count: task === "PX-051" ? 3 : 5,
      section_motion_detected: true
    },
    loop_metrics: loopClassification ? { classification: loopClassification } : null,
    postprocess: {
      machine_checks_passed: true
    }
  };
}

function makeWavPcm24Stereo(frameCount, sampleForFrame) {
  const channels = 2;
  const sampleRate = 48000;
  const bitsPerSample = 24;
  const blockAlign = channels * (bitsPerSample / 8);
  const byteRate = sampleRate * blockAlign;
  const dataBytes = frameCount * blockAlign;
  const fmtOffset = 12;
  const dataOffset = fmtOffset + 8 + 16;
  const buffer = Buffer.alloc(dataOffset + 8 + dataBytes);
  buffer.write("RIFF", 0, "ascii");
  buffer.writeUInt32LE(buffer.byteLength - 8, 4);
  buffer.write("WAVE", 8, "ascii");
  buffer.write("fmt ", fmtOffset, "ascii");
  buffer.writeUInt32LE(16, fmtOffset + 4);
  buffer.writeUInt16LE(1, fmtOffset + 8);
  buffer.writeUInt16LE(channels, fmtOffset + 10);
  buffer.writeUInt32LE(sampleRate, fmtOffset + 12);
  buffer.writeUInt32LE(byteRate, fmtOffset + 16);
  buffer.writeUInt16LE(blockAlign, fmtOffset + 20);
  buffer.writeUInt16LE(bitsPerSample, fmtOffset + 22);
  buffer.write("data", dataOffset, "ascii");
  buffer.writeUInt32LE(dataBytes, dataOffset + 4);
  for (let frame = 0; frame < frameCount; frame += 1) {
    const sample = Math.round(Math.max(-0.95, Math.min(0.95, sampleForFrame(frame))) * 8_000_000);
    const offset = dataOffset + 8 + frame * blockAlign;
    buffer.writeIntLE(sample, offset, 3);
    buffer.writeIntLE(sample, offset + 3, 3);
  }
  return buffer;
}

function sha256Bytes(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}
