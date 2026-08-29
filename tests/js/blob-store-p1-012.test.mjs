import assert from "node:assert/strict";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

import { openBlobStore } from "../../tools/project-document/blob-store.mjs";

const rightsA = "877c4475-6380-41ef-9056-259657496c91";
const rightsB = "4dbb8e9b-5939-47a0-9852-9a5c9f3bbd15";

async function withTempStore(testBody) {
  const directory = await mkdtemp(join(tmpdir(), "timbre-p1-012-"));
  try {
    return await testBody({ directory });
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}

function clockAt(iso) {
  return () => new Date(iso);
}

test("P1-012 deduplicates identical bytes while preserving per-reference rights", async () => {
  await withTempStore(async ({ directory }) => {
    const store = await openBlobStore({ root: directory, now: clockAt("2026-07-14T15:00:00Z") });
    const bytes = Buffer.from("same audio bytes");

    const first = await store.putBytes(bytes, {
      reference: { assetId: "asset-a", rightsRecordId: rightsA, purpose: "source", displayName: "confirm A" },
    });
    const second = await store.putBytes(bytes, {
      reference: { assetId: "asset-b", rightsRecordId: rightsB, purpose: "generated", displayName: "confirm B" },
    });

    assert.equal(second.hash, first.hash);
    assert.equal(second.deduplicated, true);
    assert.equal(store.listBlobs().length, 1);
    assert.deepEqual(store.describe(first.hash).rights_record_ids, [rightsB, rightsA].sort());
    assert.deepEqual(Object.keys(store.describe(first.hash).references).sort(), ["asset-a", "asset-b"]);
  });
});

test("P1-012 referenced blobs are not deleted by cleanup", async () => {
  await withTempStore(async ({ directory }) => {
    const store = await openBlobStore({ root: directory, now: clockAt("2026-07-14T15:00:00Z") });
    const { hash } = await store.putBytes("shared", {
      reference: { assetId: "asset-a", rightsRecordId: rightsA },
    });
    await store.putBytes("shared", {
      reference: { assetId: "asset-b", rightsRecordId: rightsB },
    });

    await store.removeReference(hash, "asset-a", { trashDelayMs: 0 });
    const cleanup = await store.cleanupTrash();

    assert.deepEqual(cleanup.removed, []);
    assert.equal((await store.readBytes(hash)).toString("utf8"), "shared");
    assert.deepEqual(Object.keys(store.describe(hash).references), ["asset-b"]);
  });
});

test("P1-012 trash is delayed and recoverable before cleanup", async () => {
  await withTempStore(async ({ directory }) => {
    let now = "2026-07-14T15:00:00Z";
    const store = await openBlobStore({ root: directory, now: () => new Date(now) });
    const { hash } = await store.putBytes("recoverable", {
      reference: { assetId: "asset-a", rightsRecordId: rightsA },
    });

    await store.removeReference(hash, "asset-a", { trashDelayMs: 60_000 });
    assert.equal(store.describe(hash).trash.recoverable_until, "2026-07-14T15:01:00.000Z");

    now = "2026-07-14T15:00:30Z";
    assert.deepEqual((await store.cleanupTrash()).removed, []);
    await store.restoreReference(hash, { assetId: "asset-a", rightsRecordId: rightsA });
    assert.equal(store.describe(hash).trash, null);

    now = "2026-07-14T15:02:00Z";
    assert.deepEqual((await store.cleanupTrash()).removed, []);
    assert.equal((await store.readBytes(hash)).toString("utf8"), "recoverable");
  });
});

test("P1-012 expired unreferenced trash is deleted only after the recovery delay", async () => {
  await withTempStore(async ({ directory }) => {
    let now = "2026-07-14T15:00:00Z";
    const store = await openBlobStore({ root: directory, now: () => new Date(now) });
    const { hash } = await store.putBytes("delete later", {
      reference: { assetId: "asset-a", rightsRecordId: rightsA },
    });

    await store.removeReference(hash, "asset-a", { trashDelayMs: 60_000 });
    now = "2026-07-14T15:00:59Z";
    assert.deepEqual((await store.cleanupTrash()).removed, []);
    now = "2026-07-14T15:01:01Z";
    assert.deepEqual((await store.cleanupTrash()).removed, [hash]);
    assert.equal(store.listBlobs().length, 0);
  });
});

test("P1-012 protected hashes survive cleanup even without active references", async () => {
  await withTempStore(async ({ directory }) => {
    let now = "2026-07-14T15:00:00Z";
    const store = await openBlobStore({ root: directory, now: () => new Date(now) });
    const { hash } = await store.putBytes("published", {
      reference: { assetId: "asset-a", rightsRecordId: rightsA },
    });

    await store.removeReference(hash, "asset-a", { trashDelayMs: 0 });
    now = "2026-07-14T15:10:00Z";
    const cleanup = await store.cleanupTrash({ protectedHashes: new Set([hash]) });

    assert.deepEqual(cleanup.removed, []);
    assert.deepEqual(cleanup.retained, [{ hash, reason: "protected_reference" }]);
    assert.equal((await store.readBytes(hash)).toString("utf8"), "published");
  });
});
