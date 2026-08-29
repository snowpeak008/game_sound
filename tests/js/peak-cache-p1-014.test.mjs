import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, open, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

import {
  generatePeakCache,
  PEAK_CACHE_ALGORITHM_VERSION,
  PEAK_CACHE_ERROR,
  PeakCacheError,
  readPeakCache,
} from "../../tools/project-document/peak-cache.mjs";

async function withPeakFixture(testBody) {
  const directory = await mkdtemp(join(tmpdir(), "timbre-p1-014-"));
  const projectRoot = join(directory, "project");
  const sourceRoot = join(projectRoot, "assets", "source", "asset-wave-001");
  await mkdir(sourceRoot, { recursive: true });
  try {
    return await testBody({ directory, projectRoot, sourceRoot });
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}

test("P1-014 generates deterministic multi-level peaks from a project workcopy", async () => {
  await withPeakFixture(async ({ projectRoot, sourceRoot }) => {
    const sourcePath = join(sourceRoot, "short.wav");
    const wav = makeWavFromSamples([-32768, -16384, 0, 32767, 1000, -1000, 2000, -2000]);
    await writeFile(sourcePath, wav);

    const cache = await generatePeakCache({
      sourcePath,
      projectRoot,
      assetId: "asset-wave-001",
      mediaSha256: sha256(wav),
      levels: [4, 2],
      chunkBytes: 5,
      now: () => new Date("2026-07-14T17:00:00Z"),
    });

    assert.equal(cache.cacheHit, false);
    assert.match(cache.relativePath, /^cache\/peaks\/p1-014-streaming-wav-peaks-v1\/[0-9a-f]{64}\.peaks\.v1\.json$/u);
    assert.equal(cache.manifest.source.frame_count, 8);
    assert.equal(cache.manifest.levels[0].frames_per_peak, 2);
    assert.deepEqual(cache.manifest.levels[0].channels[0].min, [-1, 0, -0.030518, -0.061035]);
    assert.deepEqual(cache.manifest.levels[0].channels[0].max, [-0.5, 0.999969, 0.030518, 0.061035]);
    assert.equal(cache.manifest.levels[1].frames_per_peak, 4);
    assert.deepEqual(cache.manifest.levels[1].channels[0].min, [-1, -0.061035]);
    assert.deepEqual(cache.manifest.levels[1].channels[0].max, [0.999969, 0.061035]);
    assert.equal(cache.manifest.stats.frames_processed, 8);
    assert.equal(cache.manifest.stats.max_read_bytes <= 5, true);

    const hit = await generatePeakCache({
      sourcePath,
      projectRoot,
      assetId: "asset-wave-001",
      mediaSha256: sha256(wav),
      levels: [2, 4],
      chunkBytes: 5,
    });
    assert.equal(hit.cacheHit, true);
    assert.equal(hit.path, cache.path);
    assert.deepEqual(hit.manifest.levels, cache.manifest.levels);
  });
});

test("P1-014 scans a logical 30 minute source in chunks without full decoded buffering", async () => {
  await withPeakFixture(async ({ projectRoot, sourceRoot }) => {
    const sourcePath = join(sourceRoot, "thirty-minutes.wav");
    const frameCount = 48_000 * 60 * 30;
    await writeSparseWav({
      path: sourcePath,
      frames: frameCount,
      sampleWrites: [
        { frame: 48_000 * 60 * 10, sample: 32767 },
        { frame: 48_000 * 60 * 20, sample: -32768 },
      ],
    });

    const cache = await generatePeakCache({
      sourcePath,
      projectRoot,
      assetId: "asset-long-bgm-001",
      mediaSha256: "a".repeat(64),
      levels: [48_000 * 60, 48_000 * 60 * 5],
      chunkBytes: 64 * 1024,
      now: () => new Date("2026-07-14T17:30:00Z"),
    });

    assert.equal(cache.manifest.source.frame_count, frameCount);
    assert.equal(cache.manifest.stats.data_bytes_read, frameCount * 2);
    assert.equal(cache.manifest.stats.max_read_bytes <= 64 * 1024, true);
    assert.equal(cache.manifest.stats.max_decoded_frames_buffered < frameCount / 100, true);
    assert.equal(cache.manifest.levels[0].points_per_channel, 30);
    assert.equal(cache.manifest.levels[1].points_per_channel, 6);
    assert.equal(cache.manifest.levels[0].channels[0].max[10], 0.999969);
    assert.equal(cache.manifest.levels[0].channels[0].min[20], -1);
  });
});

test("P1-014 invalidates precisely when source hash or algorithm version changes", async () => {
  await withPeakFixture(async ({ projectRoot, sourceRoot }) => {
    const sourcePath = join(sourceRoot, "invalidate.wav");
    const wav = makeWavFromSamples([0, 1000, -1000, 0]);
    await writeFile(sourcePath, wav);

    const first = await generatePeakCache({
      sourcePath,
      projectRoot,
      assetId: "asset-wave-001",
      mediaSha256: "1".repeat(64),
      algorithmVersion: "p1-014-test-a",
      levels: [2],
    });
    const changedHash = await generatePeakCache({
      sourcePath,
      projectRoot,
      assetId: "asset-wave-001",
      mediaSha256: "2".repeat(64),
      algorithmVersion: "p1-014-test-a",
      levels: [2],
    });
    const changedAlgorithm = await generatePeakCache({
      sourcePath,
      projectRoot,
      assetId: "asset-wave-001",
      mediaSha256: "1".repeat(64),
      algorithmVersion: "p1-014-test-b",
      levels: [2],
    });

    assert.notEqual(changedHash.path, first.path);
    assert.notEqual(changedAlgorithm.path, first.path);
    assert.notEqual(changedHash.cacheKey, first.cacheKey);
    assert.notEqual(changedAlgorithm.cacheKey, first.cacheKey);
  });
});

test("P1-014 rebuilds a deleted peak cache at the same versioned path", async () => {
  await withPeakFixture(async ({ projectRoot, sourceRoot }) => {
    const sourcePath = join(sourceRoot, "rebuild.wav");
    const wav = makeWavFromSamples([1000, -1000, 2000, -2000]);
    await writeFile(sourcePath, wav);
    const input = {
      sourcePath,
      projectRoot,
      assetId: "asset-wave-001",
      mediaSha256: sha256(wav),
      levels: [2],
      now: () => new Date("2026-07-14T18:00:00Z"),
    };

    const first = await generatePeakCache(input);
    assert.equal((await stat(first.path)).isFile(), true);
    const cached = await generatePeakCache(input);
    assert.equal(cached.cacheHit, true);

    await rm(first.path);
    const rebuilt = await generatePeakCache(input);
    assert.equal(rebuilt.cacheHit, false);
    assert.equal(rebuilt.path, first.path);
    assert.deepEqual(await readPeakCache(rebuilt.path), first.manifest);
  });
});

test("P1-014 rejects peak generation for sources outside the project workcopy", async () => {
  await withPeakFixture(async ({ directory, projectRoot }) => {
    const sourcePath = join(directory, "outside.wav");
    await writeFile(sourcePath, makeWavFromSamples([0, 0]));

    await assert.rejects(
      () =>
        generatePeakCache({
          sourcePath,
          projectRoot,
          assetId: "asset-outside-001",
          mediaSha256: "3".repeat(64),
        }),
      (error) => error instanceof PeakCacheError && error.code === PEAK_CACHE_ERROR.SOURCE_OUTSIDE_PROJECT,
    );
  });
});

function makeWavFromSamples(samples, { channels = 1, sampleRateHz = 48_000 } = {}) {
  const bitsPerSample = 16;
  const blockAlign = channels * (bitsPerSample / 8);
  const dataBytes = samples.length * 2;
  const buffer = makeWavHeader({ dataBytes, channels, sampleRateHz, bitsPerSample });
  const wav = Buffer.concat([buffer, Buffer.alloc(dataBytes)]);
  for (let index = 0; index < samples.length; index += 1) wav.writeInt16LE(samples[index], 44 + index * 2);
  return wav;
}

async function writeSparseWav({ path, frames, sampleWrites }) {
  const channels = 1;
  const bitsPerSample = 16;
  const blockAlign = channels * (bitsPerSample / 8);
  const dataBytes = frames * blockAlign;
  const file = await open(path, "w");
  try {
    await file.write(makeWavHeader({ dataBytes, channels, sampleRateHz: 48_000, bitsPerSample }), 0, 44, 0);
    await file.truncate(44 + dataBytes);
    for (const write of sampleWrites) {
      const sample = Buffer.alloc(2);
      sample.writeInt16LE(write.sample);
      await file.write(sample, 0, sample.length, 44 + write.frame * blockAlign);
    }
  } finally {
    await file.close();
  }
}

function makeWavHeader({ dataBytes, channels, sampleRateHz, bitsPerSample }) {
  const blockAlign = channels * (bitsPerSample / 8);
  const buffer = Buffer.alloc(44);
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
  return buffer;
}

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

assert.equal(typeof PEAK_CACHE_ALGORITHM_VERSION, "string");
