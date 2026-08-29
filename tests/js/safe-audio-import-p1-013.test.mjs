import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

import { openBlobStore } from "../../tools/project-document/blob-store.mjs";
import {
  importAudioToWorkcopy,
  SAFE_AUDIO_IMPORT_ERROR,
  SafeAudioImportError,
} from "../../tools/project-document/safe-audio-import.mjs";

const rightsRecordId = "877c4475-6380-41ef-9056-259657496c91";

async function withImportFixture(testBody) {
  const directory = await mkdtemp(join(tmpdir(), "timbre-p1-013-"));
  const importRoot = join(directory, "incoming");
  const projectRoot = join(directory, "project");
  await mkdir(importRoot, { recursive: true });
  await mkdir(projectRoot, { recursive: true });
  const blobStore = await openBlobStore({ root: join(projectRoot, "blob-store"), now: () => new Date("2026-07-14T16:00:00Z") });
  try {
    return await testBody({ directory, importRoot, projectRoot, blobStore });
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}

test("P1-013 imports Chinese and space named WAV as a read-only source workcopy", async () => {
  await withImportFixture(async ({ importRoot, projectRoot, blobStore }) => {
    const sourcePath = join(importRoot, "角色 台词.wav");
    const wav = makeWav({ frames: 12, channels: 1, sampleRateHz: 48_000 });
    await writeFile(sourcePath, wav);
    const before = await stat(sourcePath);

    const imported = await importAudioToWorkcopy({
      sourcePath,
      allowedRoots: [importRoot],
      projectRoot,
      blobStore,
      assetId: "asset-dialogue-001",
      rightsRecordId,
    });

    const after = await stat(sourcePath);
    assert.equal(after.size, before.size);
    assert.equal(after.mtimeMs, before.mtimeMs);
    assert.equal(imported.probe.sample_rate_hz, 48_000);
    assert.equal(imported.probe.frame_count, 12);
    assert.match(imported.workcopy.relativePath, /assets\/source\/asset-dialogue-001\/角色 台词\.wav/u);
    assert.deepEqual(await readFile(imported.workcopy.path), wav);
    assert.equal(blobStore.listBlobs().at(0).rights_record_ids.at(0), rightsRecordId);
    assert.equal(imported.assetDraft.media_sha256, imported.blob.hash);
  });
});

test("P1-013 accepts long allowed paths and keeps workcopy inside the project", async () => {
  await withImportFixture(async ({ importRoot, projectRoot, blobStore }) => {
    const longDir = join(importRoot, "很长的目录名".repeat(8));
    await mkdir(longDir, { recursive: true });
    const sourcePath = join(longDir, "long name with spaces.wav");
    await writeFile(sourcePath, makeWav({ frames: 4, channels: 2, sampleRateHz: 48_000 }));

    const imported = await importAudioToWorkcopy({
      sourcePath,
      allowedRoots: [importRoot],
      projectRoot,
      blobStore,
      assetId: "asset-long-001",
      rightsRecordId,
    });

    assert.equal(imported.probe.channels, 2);
    assert.match(imported.workcopy.path, /asset-long-001/u);
    assert.equal(imported.workcopy.relativePath.includes(".."), false);
  });
});

test("P1-013 blocks traversal outside allowed import roots", async () => {
  await withImportFixture(async ({ directory, importRoot, projectRoot, blobStore }) => {
    const outsidePath = join(directory, "outside.wav");
    await writeFile(outsidePath, makeWav({ frames: 1, channels: 1, sampleRateHz: 48_000 }));

    await assert.rejects(
      () =>
        importAudioToWorkcopy({
          sourcePath: join(importRoot, "..", "outside.wav"),
          allowedRoots: [importRoot],
          projectRoot,
          blobStore,
          assetId: "asset-outside-001",
          rightsRecordId,
        }),
      (error) =>
        error instanceof SafeAudioImportError &&
        error.code === SAFE_AUDIO_IMPORT_ERROR.SOURCE_OUTSIDE_ALLOWED_ROOT,
    );
  });
});

test("P1-013 rejects bad audio without creating a blob", async () => {
  await withImportFixture(async ({ importRoot, projectRoot, blobStore }) => {
    const sourcePath = join(importRoot, "坏音频.wav");
    await writeFile(sourcePath, Buffer.from("not audio"));

    await assert.rejects(
      () =>
        importAudioToWorkcopy({
          sourcePath,
          allowedRoots: [importRoot],
          projectRoot,
          blobStore,
          assetId: "asset-bad-001",
          rightsRecordId,
        }),
      (error) => error instanceof SafeAudioImportError && error.code === SAFE_AUDIO_IMPORT_ERROR.BAD_AUDIO,
    );

    assert.equal(blobStore.listBlobs().length, 0);
  });
});

test("P1-013 rejects unsupported non-48k WAV before writing workcopy", async () => {
  await withImportFixture(async ({ importRoot, projectRoot, blobStore }) => {
    const sourcePath = join(importRoot, "wrong-rate.wav");
    await writeFile(sourcePath, makeWav({ frames: 4, channels: 1, sampleRateHz: 44_100 }));

    await assert.rejects(
      () =>
        importAudioToWorkcopy({
          sourcePath,
          allowedRoots: [importRoot],
          projectRoot,
          blobStore,
          assetId: "asset-44k-001",
          rightsRecordId,
        }),
      (error) =>
        error instanceof SafeAudioImportError &&
        error.code === SAFE_AUDIO_IMPORT_ERROR.UNSUPPORTED_AUDIO,
    );

    assert.equal(blobStore.listBlobs().length, 0);
  });
});

function makeWav({ frames, channels, sampleRateHz }) {
  const bitsPerSample = 16;
  const blockAlign = channels * (bitsPerSample / 8);
  const dataBytes = frames * blockAlign;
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
  return buffer;
}
