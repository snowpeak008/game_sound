import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import test from "node:test";

import {
  loadSfxPostprocessBatchSchema,
  runSfxPostprocessBatch,
  SfxPostprocessError,
  SFX_POSTPROCESS_CODES,
  validateSfxPostprocessBatchReport
} from "../../tools/sfx/sfx-postprocess-batch.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const readText = async (path) => readFile(resolve(root, path), "utf8");

async function withProject(testBody) {
  const directory = await mkdtemp(join(tmpdir(), "timbre-p2-012-"));
  const projectRoot = join(directory, "project");
  await mkdir(join(projectRoot, "assets", "source"), { recursive: true });
  try {
    return await testBody({ directory, projectRoot });
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}

test("P2-012 trims, fades and peak-normalizes a UI SFX golden fixture", async () => {
  await withProject(async ({ projectRoot }) => {
    const schema = await loadSfxPostprocessBatchSchema();
    const sourcePath = join(projectRoot, "assets", "source", "ui-confirm.wav");
    await writeFile(sourcePath, makeWavFromSamples([0.5, -0.5, 1, -1, 0.25, -0.25]));

    const report = await runSfxPostprocessBatch({
      schema,
      projectRoot,
      items: [
        {
          item_id: "ui-confirm-01",
          candidate_id: "sfx-ui.confirm.01-v01",
          composition_id: "sfx-comp-ui-confirm-01",
          category: "ui",
          source_path: sourcePath,
          output_relative_path: "exports/sfx/ui-confirm-01.wav",
          trim: { start_frame: 1, end_frame: 5 },
          fade: { in_frames: 1, out_frames: 1 }
        }
      ],
      now: () => new Date("2026-07-15T03:40:00.000Z")
    });

    const validation = validateSfxPostprocessBatchReport(schema, report);
    assert.equal(validation.valid, true, validation.errors.join("; "));
    assert.equal(report.status, "succeeded");
    assert.equal(report.outputs.length, 1);
    const output = report.outputs[0];
    assert.equal(output.category, "ui");
    assert.equal(output.audio.codec, "pcm_s24le");
    assert.equal(output.audio.frame_count, 4);
    assert.deepEqual(output.trim, { start_frame: 1, end_frame: 5 });
    assert.deepEqual(output.fade, { in_frames: 1, out_frames: 1 });
    assert.equal(output.loudness_policy.target_dbfs, -6);
    assert.equal(output.analysis.output_peak_dbfs, -6);
    assert.equal(output.analysis.applied_gain_db, -6);

    const outputPath = join(projectRoot, output.output_relative_path);
    const outputBytes = await readFile(outputPath);
    assert.equal(sha256(outputBytes), output.output_sha256);
    const decoded = decodePcm24Wav(outputBytes);
    assert.equal(decoded.frame_count, 4);
    assert.deepEqual(decoded.samples.map(round6), [0, 0.501172, -0.501187, 0]);
  });
});

test("P2-012 applies category-specific loudness policies for impact and ambience", async () => {
  await withProject(async ({ projectRoot }) => {
    const schema = await loadSfxPostprocessBatchSchema();
    const impactPath = join(projectRoot, "assets", "source", "impact.wav");
    const ambiencePath = join(projectRoot, "assets", "source", "ambience.wav");
    await writeFile(impactPath, makeWavFromSamples([0.25, -0.25, 0.5, -0.5]));
    await writeFile(ambiencePath, makeWavFromSamples([0.5, -0.5, 0.5, -0.5]));

    const report = await runSfxPostprocessBatch({
      schema,
      projectRoot,
      items: [
        {
          item_id: "impact-01",
          candidate_id: "sfx-impact-v01",
          composition_id: "sfx-comp-impact",
          category: "impact",
          source_path: impactPath,
          output_relative_path: "exports/sfx/impact-01.wav"
        },
        {
          item_id: "ambience-01",
          candidate_id: "sfx-ambience-v01",
          composition_id: "sfx-comp-ambience",
          category: "ambience",
          source_path: ambiencePath,
          output_relative_path: "exports/sfx/ambience-01.wav"
        }
      ]
    });

    const impact = report.outputs.find((item) => item.category === "impact");
    const ambience = report.outputs.find((item) => item.category === "ambience");
    assert.equal(impact.loudness_policy.mode, "peak_dbfs");
    assert.equal(impact.analysis.output_peak_dbfs, -3);
    assert.equal(ambience.loudness_policy.mode, "rms_dbfs");
    assert.equal(ambience.analysis.output_peak_dbfs, -24);
    assert.equal(ambience.analysis.output_rms_dbfs, -24);
  });
});

test("P2-012 rolls back the entire batch when an item fails validation", async () => {
  await withProject(async ({ projectRoot }) => {
    const schema = await loadSfxPostprocessBatchSchema();
    const goodPath = join(projectRoot, "assets", "source", "good.wav");
    const badPath = join(projectRoot, "assets", "source", "bad.wav");
    await writeFile(goodPath, makeWavFromSamples([0.25, -0.25]));
    await writeFile(badPath, Buffer.from("not a wav"));
    const firstOutput = join(projectRoot, "exports", "sfx", "good.wav");
    const secondOutput = join(projectRoot, "exports", "sfx", "bad.wav");

    await assert.rejects(
      () =>
        runSfxPostprocessBatch({
          schema,
          projectRoot,
          items: [
            {
              item_id: "good",
              candidate_id: "sfx-good-v01",
              composition_id: "sfx-comp-good",
              category: "ui",
              source_path: goodPath,
              output_relative_path: "exports/sfx/good.wav"
            },
            {
              item_id: "bad",
              candidate_id: "sfx-bad-v01",
              composition_id: "sfx-comp-bad",
              category: "ui",
              source_path: badPath,
              output_relative_path: "exports/sfx/bad.wav"
            }
          ]
        }),
      (error) => error instanceof SfxPostprocessError && error.code === SFX_POSTPROCESS_CODES.AUDIO_INVALID
    );

    await assert.rejects(() => stat(firstOutput), { code: "ENOENT" });
    await assert.rejects(() => stat(secondOutput), { code: "ENOENT" });
  });
});

test("P2-012 restores already promoted outputs if promotion fails mid-batch", async () => {
  await withProject(async ({ projectRoot }) => {
    const schema = await loadSfxPostprocessBatchSchema();
    const sourceA = join(projectRoot, "assets", "source", "a.wav");
    const sourceB = join(projectRoot, "assets", "source", "b.wav");
    const outputA = join(projectRoot, "exports", "sfx", "a.wav");
    await writeFile(sourceA, makeWavFromSamples([0.25, -0.25]));
    await writeFile(sourceB, makeWavFromSamples([0.125, -0.125]));
    await mkdir(dirname(outputA), { recursive: true });
    await writeFile(outputA, Buffer.from("previous output"));

    await assert.rejects(
      () =>
        runSfxPostprocessBatch({
          schema,
          projectRoot,
          replace_output: true,
          faultInjection: { failAfterPromoted: 1 },
          items: [
            {
              item_id: "a",
              candidate_id: "sfx-a-v01",
              composition_id: "sfx-comp-a",
              category: "ui",
              source_path: sourceA,
              output_relative_path: "exports/sfx/a.wav"
            },
            {
              item_id: "b",
              candidate_id: "sfx-b-v01",
              composition_id: "sfx-comp-b",
              category: "ui",
              source_path: sourceB,
              output_relative_path: "exports/sfx/b.wav"
            }
          ]
        }),
      (error) => error instanceof SfxPostprocessError && error.code === SFX_POSTPROCESS_CODES.OUTPUT_PROMOTE_FAILED
    );

    assert.equal((await readFile(outputA, "utf8")), "previous output");
    await assert.rejects(() => stat(join(projectRoot, "exports", "sfx", "b.wav")), { code: "ENOENT" });
  });
});

test("P2-012 rejects unsafe paths, unknown categories and invalid trim ranges", async () => {
  await withProject(async ({ projectRoot }) => {
    const schema = await loadSfxPostprocessBatchSchema();
    const sourcePath = join(projectRoot, "assets", "source", "safe.wav");
    await writeFile(sourcePath, makeWavFromSamples([0.25, -0.25]));
    const base = {
      item_id: "safe",
      candidate_id: "sfx-safe-v01",
      composition_id: "sfx-comp-safe",
      category: "ui",
      source_path: sourcePath,
      output_relative_path: "exports/sfx/safe.wav"
    };

    await assert.rejects(
      () => runSfxPostprocessBatch({ schema, projectRoot, items: [{ ...base, output_relative_path: "../escape.wav" }] }),
      (error) => error instanceof SfxPostprocessError && error.code === SFX_POSTPROCESS_CODES.PATH_INVALID
    );
    await assert.rejects(
      () => runSfxPostprocessBatch({ schema, projectRoot, items: [{ ...base, category: "unknown" }] }),
      (error) => error instanceof SfxPostprocessError && error.code === SFX_POSTPROCESS_CODES.CATEGORY_UNKNOWN
    );
    await assert.rejects(
      () => runSfxPostprocessBatch({ schema, projectRoot, items: [{ ...base, trim: { start_frame: 2, end_frame: 1 } }] }),
      (error) => error instanceof SfxPostprocessError && error.code === SFX_POSTPROCESS_CODES.TRIM_INVALID
    );
  });
});

test("P2-012 postprocess source stays free of workers, network and shell execution", async () => {
  const source = await readText("tools/sfx/sfx-postprocess-batch.mjs");
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(source, /ProjectDocument|saveProjectDocument/u);
});

function makeWavFromSamples(samples, { channels = 1, sampleRateHz = 48000 } = {}) {
  const bitsPerSample = 16;
  const blockAlign = channels * 2;
  const dataBytes = samples.length * 2;
  const buffer = Buffer.alloc(44 + dataBytes);
  buffer.write("RIFF", 0, "ascii");
  buffer.writeUInt32LE(36 + dataBytes, 4);
  buffer.write("WAVE", 8, "ascii");
  buffer.write("fmt ", 12, "ascii");
  buffer.writeUInt32LE(16, 16);
  buffer.writeUInt16LE(1, 20);
  buffer.writeUInt16LE(channels, 22);
  buffer.writeUInt32LE(sampleRateHz, 24);
  buffer.writeUInt32LE(sampleRateHz * blockAlign, 28);
  buffer.writeUInt16LE(blockAlign, 32);
  buffer.writeUInt16LE(bitsPerSample, 34);
  buffer.write("data", 36, "ascii");
  buffer.writeUInt32LE(dataBytes, 40);
  for (let index = 0; index < samples.length; index += 1) {
    const clamped = Math.max(-1, Math.min(1, samples[index]));
    const value = clamped <= -1 ? -32768 : Math.round(clamped * 32767);
    buffer.writeInt16LE(value, 44 + index * 2);
  }
  return buffer;
}

function decodePcm24Wav(buffer) {
  assert.equal(buffer.toString("ascii", 0, 4), "RIFF");
  assert.equal(buffer.readUInt16LE(34), 24);
  const channels = buffer.readUInt16LE(22);
  const dataBytes = buffer.readUInt32LE(40);
  const frameCount = dataBytes / (channels * 3);
  const samples = [];
  for (let offset = 44; offset < 44 + dataBytes; offset += 3) {
    let value = buffer[offset] | (buffer[offset + 1] << 8) | (buffer[offset + 2] << 16);
    if (value & 0x800000) value |= 0xff000000;
    samples.push(value / 8388608);
  }
  return { channels, frame_count: frameCount, samples };
}

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function round6(value) {
  return Number(value.toFixed(6));
}
