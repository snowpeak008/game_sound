import assert from "node:assert/strict";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

import {
  openProjectDerivedDatabase,
  PROJECT_DERIVED_DB_ERROR,
  ProjectDerivedDatabaseError,
} from "../../tools/project-document/project-derived-db.mjs";

const root = join(import.meta.dirname, "..", "..");
const readJson = async (relativePath) => JSON.parse(await readFile(join(root, relativePath), "utf8"));
const validFixture = await readJson("tests/fixtures/project-document/valid-minimal.json");
const fixedNow = () => new Date("2026-07-14T13:00:00Z");

async function withTempDb(testBody) {
  const directory = await mkdtemp(join(tmpdir(), "timbre-p1-010-"));
  try {
    return await testBody({
      directory,
      dbPath: join(directory, "derived.sqlite3"),
    });
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}

test("P1-010 migrates derived SQLite with WAL, foreign keys, busy timeout, and version table", async () => {
  await withTempDb(async ({ dbPath }) => {
    const db = await openProjectDerivedDatabase({ dbPath, now: fixedNow });
    try {
      const pragmas = db.pragmas();
      assert.equal(pragmas.journalMode, "wal");
      assert.equal(pragmas.foreignKeys, 1);
      assert.equal(pragmas.busyTimeoutMs, 5000);
      assert.equal(pragmas.userVersion, 1);
      assert.deepEqual(db.listMigrations(), [
        {
          version: 1,
          name: "p1_010_initial_derived_index",
          applied_at: "2026-07-14T13:00:00.000Z",
        },
      ]);
    } finally {
      db.close();
    }

    const reopened = await openProjectDerivedDatabase({ dbPath, now: fixedNow });
    try {
      assert.equal(reopened.listMigrations().length, 1, "migration must be idempotent");
      assert.equal(reopened.userVersion(), 1);
    } finally {
      reopened.close();
    }
  });
});

test("P1-010 rebuilds asset_search from ProjectDocument as derived state", async () => {
  await withTempDb(async ({ dbPath }) => {
    const db = await openProjectDerivedDatabase({ dbPath, now: fixedNow });
    try {
      db.rebuildAssetSearchFromProjectDocument(validFixture);

      assert.deepEqual(db.rebuildMarker(), { required: false, reason: null });
      assert.deepEqual(db.listAssets(), [
        {
          asset_id: "2ecfcb1a-cd64-4474-b38d-aee76a5689c4",
          kind: "source",
          relative_path: "assets/source/confirm.wav",
          media_sha256: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
          rights_record_id: "877c4475-6380-41ef-9056-259657496c91",
          sample_rate_hz: 48000,
          channels: 1,
          frame_count: 96000,
          display_name: "confirm.wav",
          document_revision: 0,
          updated_at: "2026-07-14T13:00:00.000Z",
        },
      ]);
    } finally {
      db.close();
    }
  });
});

test("P1-010 Unit of Work commits related job and cache records together", async () => {
  await withTempDb(async ({ dbPath }) => {
    const db = await openProjectDerivedDatabase({ dbPath, now: fixedNow });
    try {
      db.withUnitOfWork((unit) => {
        unit.recordJobEvent({
          jobId: "job-001",
          projectId: validFixture.project_id,
          state: "queued",
          recoverable: true,
          eventType: "queued",
          payload: { revision: validFixture.revision },
        });
        unit.upsertCacheEntry({
          cacheKey: "peaks:asset-001",
          cacheKind: "peaks",
          relativePath: "cache/peaks/asset-001.bin",
          sourceHash: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
          byteSize: 128,
        });
      });

      assert.deepEqual(db.listJobEvents("job-001"), [
        {
          job_id: "job-001",
          event_type: "queued",
          payload_json: "{\"revision\":0}",
          created_at: "2026-07-14T13:00:00.000Z",
        },
      ]);
      assert.equal(db.listCacheEntries().length, 1);
    } finally {
      db.close();
    }
  });
});

test("P1-010 Unit of Work rolls back all writes on failure", async () => {
  await withTempDb(async ({ dbPath }) => {
    const db = await openProjectDerivedDatabase({ dbPath, now: fixedNow });
    try {
      assert.throws(
        () =>
          db.withUnitOfWork((unit) => {
            unit.upsertCacheEntry({
              cacheKey: "peaks:asset-001",
              cacheKind: "peaks",
              relativePath: "cache/peaks/asset-001.bin",
              sourceHash: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
              byteSize: 128,
            });
            throw new Error("simulated index failure");
          }),
        (error) =>
          error instanceof ProjectDerivedDatabaseError &&
          error.code === PROJECT_DERIVED_DB_ERROR.UNIT_OF_WORK_FAILED,
      );

      assert.deepEqual(db.listCacheEntries(), []);
    } finally {
      db.close();
    }
  });
});

test("P1-010 deleted derived database can be rebuilt from ProjectDocument", async () => {
  await withTempDb(async ({ dbPath }) => {
    let db = await openProjectDerivedDatabase({ dbPath, now: fixedNow });
    db.rebuildAssetSearchFromProjectDocument(validFixture);
    db.close();

    await rm(dbPath, { force: true });
    await rm(`${dbPath}-wal`, { force: true });
    await rm(`${dbPath}-shm`, { force: true });

    db = await openProjectDerivedDatabase({ dbPath, now: fixedNow });
    try {
      assert.deepEqual(db.listAssets(), []);
      db.rebuildAssetSearchFromProjectDocument(validFixture);
      assert.equal(db.listAssets().length, 1);
    } finally {
      db.close();
    }
  });
});

test("P1-010 corrupt derived database is recreated with a rebuild marker", async () => {
  await withTempDb(async ({ dbPath }) => {
    await writeFile(dbPath, "not a sqlite database", "utf8");

    const db = await openProjectDerivedDatabase({ dbPath, recreateCorrupt: true, now: fixedNow });
    try {
      assert.equal(db.openStatus, "recreated_after_corruption");
      assert.deepEqual(db.rebuildMarker(), {
        required: true,
        reason: "database_recreated_after_corruption",
      });
      db.rebuildAssetSearchFromProjectDocument(validFixture);
      assert.deepEqual(db.rebuildMarker(), { required: false, reason: null });
    } finally {
      db.close();
    }
  });
});

test("P1-010 future SQLite user_version fails closed", async () => {
  await withTempDb(async ({ dbPath }) => {
    const db = await openProjectDerivedDatabase({ dbPath, now: fixedNow });
    db.database.exec("PRAGMA user_version = 999");
    db.close();

    await assert.rejects(
      () => openProjectDerivedDatabase({ dbPath, now: fixedNow }),
      (error) =>
        error instanceof ProjectDerivedDatabaseError &&
        error.code === PROJECT_DERIVED_DB_ERROR.FUTURE_VERSION &&
        error.details.currentVersion === 999,
    );
  });
});
