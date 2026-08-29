import assert from "node:assert/strict";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

import { createProjectDocumentCodec } from "../../tools/project-document/project-document-codec.mjs";
import {
  listProjectDocumentRecoveryCandidates,
  PROJECT_DOCUMENT_STORE_ERROR,
  ProjectDocumentStoreError,
  saveProjectDocumentAtomically,
} from "../../tools/project-document/project-document-store.mjs";

const root = join(import.meta.dirname, "..", "..");
const readJson = async (relativePath) => JSON.parse(await readFile(join(root, relativePath), "utf8"));
const schema = await readJson("schemas/project/project-document.v1.schema.json");
const validFixture = await readJson("tests/fixtures/project-document/valid-minimal.json");
const codec = createProjectDocumentCodec(schema);

function revisionDocument(revision) {
  const document = structuredClone(validFixture);
  document.revision = revision;
  document.display_name = `最小游戏音频工程 r${revision}`;
  document.saved_at = `2026-07-14T10:00:0${revision % 10}Z`;
  return document;
}

async function withTempProject(testBody) {
  const directory = await mkdtemp(join(tmpdir(), "timbre-p1-009-"));
  try {
    return await testBody({
      directory,
      projectPath: join(directory, "project-document.json"),
    });
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}

function fixedClock(revision) {
  return () => new Date(`2026-07-14T12:00:0${revision % 10}.000Z`);
}

function fixedNonce(revision) {
  let count = 0;
  return () => `rev-${revision}-${count++}`;
}

test("P1-009 saves ProjectDocument through staging, backup, replace, and verification", async () => {
  await withTempProject(async ({ projectPath }) => {
    const first = await saveProjectDocumentAtomically({
      schema,
      projectPath,
      document: revisionDocument(0),
      clock: fixedClock(0),
      nonce: fixedNonce(0),
    });
    assert.equal(first.status, "saved");
    assert.equal(first.backupPath, null);
    assert.equal(await readFile(projectPath, "utf8"), codec.serialize(revisionDocument(0)));

    const second = await saveProjectDocumentAtomically({
      schema,
      projectPath,
      document: revisionDocument(1),
      clock: fixedClock(1),
      nonce: fixedNonce(1),
    });
    assert.equal(second.status, "saved");
    assert.match(second.backupPath, /project-document\.json\.rev-0\..+\.bak\.json$/u);
    assert.equal(await readFile(projectPath, "utf8"), codec.serialize(revisionDocument(1)));

    const candidates = await listProjectDocumentRecoveryCandidates({ schema, projectPath });
    assert.equal(candidates.find((candidate) => candidate.kind === "current")?.revision, 1);
    assert.ok(candidates.some((candidate) => candidate.kind === "backup" && candidate.revision === 0));
  });
});

test("P1-009 rotates backups without deleting the latest saved document", async () => {
  await withTempProject(async ({ projectPath }) => {
    for (let revision = 0; revision < 5; revision += 1) {
      await saveProjectDocumentAtomically({
        schema,
        projectPath,
        document: revisionDocument(revision),
        backupLimit: 2,
        clock: fixedClock(revision),
        nonce: fixedNonce(revision),
      });
    }

    assert.equal(await readFile(projectPath, "utf8"), codec.serialize(revisionDocument(4)));
    const backups = (await listProjectDocumentRecoveryCandidates({ schema, projectPath })).filter(
      (candidate) => candidate.kind === "backup",
    );
    assert.equal(backups.length, 2);
    assert.deepEqual(
      backups.map((candidate) => candidate.revision).sort((left, right) => left - right),
      [2, 3],
    );
  });
});

test("P1-009 disk-full fixture preserves the previous ProjectDocument", async () => {
  await withTempProject(async ({ projectPath }) => {
    await saveProjectDocumentAtomically({ schema, projectPath, document: revisionDocument(0) });
    const previousText = await readFile(projectPath, "utf8");
    const diskFull = new Error("simulated disk full");
    diskFull.code = "ENOSPC";

    await assert.rejects(
      () =>
        saveProjectDocumentAtomically({
          schema,
          projectPath,
          document: revisionDocument(1),
          hooks: {
            beforeStageWrite() {
              throw diskFull;
            },
          },
        }),
      (error) =>
        error instanceof ProjectDocumentStoreError &&
        error.code === PROJECT_DOCUMENT_STORE_ERROR.STAGE_FAILED &&
        error.details.code === "ENOSPC",
    );

    assert.equal(await readFile(projectPath, "utf8"), previousText);
  });
});

test("P1-009 kill fixture leaves the last committed file intact and exposes staged recovery", async () => {
  await withTempProject(async ({ projectPath }) => {
    await saveProjectDocumentAtomically({ schema, projectPath, document: revisionDocument(0) });
    const previousText = await readFile(projectPath, "utf8");

    await assert.rejects(
      () =>
        saveProjectDocumentAtomically({
          schema,
          projectPath,
          document: revisionDocument(1),
          clock: fixedClock(1),
          nonce: fixedNonce(1),
          hooks: {
            afterStageWrite() {
              throw new Error("simulated process kill before commit");
            },
          },
        }),
      (error) => error instanceof ProjectDocumentStoreError && error.code === PROJECT_DOCUMENT_STORE_ERROR.STAGE_FAILED,
    );

    assert.equal(await readFile(projectPath, "utf8"), previousText);
    const candidates = await listProjectDocumentRecoveryCandidates({ schema, projectPath });
    assert.ok(candidates.some((candidate) => candidate.kind === "current" && candidate.revision === 0));
    assert.ok(candidates.some((candidate) => candidate.kind === "staging" && candidate.revision === 1));
  });
});

test("P1-009 file-lock fixture preserves current file and exposes backup plus staging candidates", async () => {
  await withTempProject(async ({ projectPath }) => {
    await saveProjectDocumentAtomically({ schema, projectPath, document: revisionDocument(0) });
    const previousText = await readFile(projectPath, "utf8");
    const locked = new Error("simulated file lock");
    locked.code = "EBUSY";

    await assert.rejects(
      () =>
        saveProjectDocumentAtomically({
          schema,
          projectPath,
          document: revisionDocument(1),
          clock: fixedClock(1),
          nonce: fixedNonce(1),
          hooks: {
            beforeReplace() {
              throw locked;
            },
          },
        }),
      (error) =>
        error instanceof ProjectDocumentStoreError &&
        error.code === PROJECT_DOCUMENT_STORE_ERROR.REPLACE_FAILED &&
        error.details.code === "EBUSY",
    );

    assert.equal(await readFile(projectPath, "utf8"), previousText);
    const candidates = await listProjectDocumentRecoveryCandidates({ schema, projectPath });
    assert.ok(candidates.some((candidate) => candidate.kind === "current" && candidate.revision === 0));
    assert.ok(candidates.some((candidate) => candidate.kind === "staging" && candidate.revision === 1));
    assert.ok(candidates.some((candidate) => candidate.kind === "backup" && candidate.revision === 0));
  });
});

test("P1-009 verification failure rolls back to the previous committed document", async () => {
  await withTempProject(async ({ projectPath }) => {
    await saveProjectDocumentAtomically({ schema, projectPath, document: revisionDocument(0) });
    const previousText = await readFile(projectPath, "utf8");

    await assert.rejects(
      () =>
        saveProjectDocumentAtomically({
          schema,
          projectPath,
          document: revisionDocument(1),
          clock: fixedClock(1),
          nonce: fixedNonce(1),
          hooks: {
            async afterReplace({ targetPath }) {
              await writeFile(targetPath, "corrupted after replace\n", "utf8");
            },
          },
        }),
      (error) =>
        error instanceof ProjectDocumentStoreError &&
        error.code === PROJECT_DOCUMENT_STORE_ERROR.VERIFY_FAILED &&
        error.details.rollback.status === "restored_previous_commit",
    );

    assert.equal(await readFile(projectPath, "utf8"), previousText);
  });
});
