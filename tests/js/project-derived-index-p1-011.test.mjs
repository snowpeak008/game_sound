import assert from "node:assert/strict";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

import { openProjectDerivedDatabase, PROJECT_DERIVED_DB_ERROR, ProjectDerivedDatabaseError } from "../../tools/project-document/project-derived-db.mjs";

const root = join(import.meta.dirname, "..", "..");
const readJson = async (relativePath) => JSON.parse(await readFile(join(root, relativePath), "utf8"));
const validFixture = await readJson("tests/fixtures/project-document/valid-minimal.json");
const exportManifestFixture = await readJson(
  "tests/fixtures/project-document/export-manifest-generic.v1.json",
);
const fixedNow = () => new Date("2026-07-14T14:00:00Z");

async function withTempDb(testBody) {
  const directory = await mkdtemp(join(tmpdir(), "timbre-p1-011-"));
  try {
    return await testBody({
      directory,
      dbPath: join(directory, "derived.sqlite3"),
    });
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}

test("P1-011 rebuilds asset search from ProjectDocument and export manifest after DB deletion", async () => {
  await withTempDb(async ({ dbPath }) => {
    let db = await openProjectDerivedDatabase({ dbPath, now: fixedNow });
    db.rebuildDerivedIndexesFromProjectState({
      projectDocument: validFixture,
      exportManifests: [
        { manifest: exportManifestFixture, manifestPath: "exports/audio/parry-success/manifest.json" },
      ],
    });
    db.close();

    await rm(dbPath, { force: true });
    await rm(`${dbPath}-wal`, { force: true });
    await rm(`${dbPath}-shm`, { force: true });

    db = await openProjectDerivedDatabase({ dbPath, now: fixedNow });
    try {
      db.rebuildDerivedIndexesFromProjectState({
        projectDocument: validFixture,
        exportManifests: [
          { manifest: exportManifestFixture, manifestPath: "exports/audio/parry-success/manifest.json" },
        ],
      });

      assert.equal(db.searchAssets("confirm").at(0)?.asset_id, "2ecfcb1a-cd64-4474-b38d-aee76a5689c4");
      assert.equal(db.searchAssets("parry").at(0)?.asset_id, "0ef31483-7e9c-4af9-96f8-e078eb7ffcf1");
      assert.deepEqual(db.listExports(), [
        {
          export_id: "export-sfx-parry-success",
          profile_id: "sfx",
          manifest_path: "exports/audio/parry-success/manifest.json",
          output_hash: "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd",
          created_at: "2026-07-14T14:00:00.000Z",
        },
      ]);
      assert.equal(db.listCacheEntries().length, 1);
      assert.equal(db.stateValue("job_history_status"), "unrecoverable_after_db_rebuild");
    } finally {
      db.close();
    }
  });
});

test("P1-011 rebuilds job history when a job manifest is available", async () => {
  await withTempDb(async ({ dbPath }) => {
    const db = await openProjectDerivedDatabase({ dbPath, now: fixedNow });
    try {
      db.rebuildDerivedIndexesFromProjectState({
        projectDocument: validFixture,
        jobManifests: [
          {
            job_id: "job-render-001",
            project_id: validFixture.project_id,
            state: "interrupted",
            recoverable: false,
            events: [
              { event_type: "queued", payload: { revision: 0 } },
              { event_type: "interrupted", payload: { reason: "db_rebuild_fixture" } },
            ],
          },
        ],
      });

      assert.equal(db.stateValue("job_history_status"), "rebuilt_from_manifest");
      assert.deepEqual(
        db.listJobEvents("job-render-001").map((event) => event.event_type),
        ["queued", "interrupted"],
      );
    } finally {
      db.close();
    }
  });
});

test("P1-011 derived DB changes never mutate ProjectDocument", async () => {
  await withTempDb(async ({ dbPath }) => {
    const document = structuredClone(validFixture);
    const before = JSON.stringify(document);
    const db = await openProjectDerivedDatabase({ dbPath, now: fixedNow });
    try {
      db.rebuildDerivedIndexesFromProjectState({ projectDocument: document });
      db.withUnitOfWork((unit) => {
        unit.upsertAssetSearch({
          assetId: "2ecfcb1a-cd64-4474-b38d-aee76a5689c4",
          kind: "db_only_override",
          relativePath: "db/only/path.wav",
          mediaSha256: "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
          rightsRecordId: "877c4475-6380-41ef-9056-259657496c91",
          sampleRateHz: 48000,
          channels: 1,
          frameCount: 1,
          displayName: "db only",
          documentRevision: 999,
        });
      });

      assert.equal(JSON.stringify(document), before);
      assert.equal(document.assets["2ecfcb1a-cd64-4474-b38d-aee76a5689c4"].relative_path, "assets/source/confirm.wav");
      assert.equal(db.searchAssets("db only").at(0)?.relative_path, "db/only/path.wav");
    } finally {
      db.close();
    }
  });
});

test("P1-011 invalid manifest rebuild rolls back partial derived index writes", async () => {
  await withTempDb(async ({ dbPath }) => {
    const db = await openProjectDerivedDatabase({ dbPath, now: fixedNow });
    try {
      const invalidManifest = structuredClone(exportManifestFixture);
      invalidManifest.files[0].bytes = 0;

      assert.throws(
        () =>
          db.rebuildDerivedIndexesFromProjectState({
            projectDocument: validFixture,
            exportManifests: [{ manifest: invalidManifest, manifestPath: "exports/bad.json" }],
          }),
        (error) =>
          error instanceof ProjectDerivedDatabaseError &&
          error.code === PROJECT_DERIVED_DB_ERROR.UNIT_OF_WORK_FAILED,
      );

      assert.deepEqual(db.listAssets(), []);
      assert.deepEqual(db.listExports(), []);
      assert.deepEqual(db.listCacheEntries(), []);
    } finally {
      db.close();
    }
  });
});
