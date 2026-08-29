import { open, mkdir, readFile, readdir, rename, rm, stat } from "node:fs/promises";
import { basename, dirname, join, resolve } from "node:path";
import { randomUUID } from "node:crypto";

import { createProjectDocumentCodec, PROJECT_DOCUMENT_CODEC_ERROR } from "./project-document-codec.mjs";

export const PROJECT_DOCUMENT_STORE_ERROR = Object.freeze({
  VALIDATION_FAILED: "PROJECT_DOCUMENT_STORE_VALIDATION_FAILED",
  STAGE_FAILED: "PROJECT_DOCUMENT_STORE_STAGE_FAILED",
  BACKUP_FAILED: "PROJECT_DOCUMENT_STORE_BACKUP_FAILED",
  REPLACE_FAILED: "PROJECT_DOCUMENT_STORE_REPLACE_FAILED",
  VERIFY_FAILED: "PROJECT_DOCUMENT_STORE_VERIFY_FAILED",
  RECOVERY_SCAN_FAILED: "PROJECT_DOCUMENT_STORE_RECOVERY_SCAN_FAILED",
});

const DEFAULT_BACKUP_LIMIT = 8;
const STAGING_PREFIX = ".project-document.";
const STAGING_SUFFIX = ".staging.json";
const BACKUP_SUFFIX = ".bak.json";

export class ProjectDocumentStoreError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "ProjectDocumentStoreError";
    this.code = code;
    this.details = details;
  }
}

export async function saveProjectDocumentAtomically({
  schema,
  projectPath,
  document,
  backupLimit = DEFAULT_BACKUP_LIMIT,
  clock = () => new Date(),
  nonce = () => randomUUID(),
  hooks = {},
}) {
  if (!schema) throw new ProjectDocumentStoreError(PROJECT_DOCUMENT_STORE_ERROR.VALIDATION_FAILED, "schema is required");
  if (!projectPath) throw new ProjectDocumentStoreError(PROJECT_DOCUMENT_STORE_ERROR.VALIDATION_FAILED, "projectPath is required");

  const codec = createProjectDocumentCodec(schema);
  const targetPath = resolve(projectPath);
  const projectDirectory = dirname(targetPath);
  const backupDirectory = backupDirForProjectPath(targetPath);
  const previousText = await readExistingText(targetPath);
  const stagedWrite = codec.stageWrite(previousText ?? "", document);

  if (!stagedWrite.ok) {
    throw new ProjectDocumentStoreError(
      PROJECT_DOCUMENT_STORE_ERROR.VALIDATION_FAILED,
      "ProjectDocument cannot be staged for saving",
      stagedWrite.error,
    );
  }

  await mkdir(projectDirectory, { recursive: true });
  const stagePath = join(projectDirectory, stageFileName(clock(), nonce()));
  const context = {
    targetPath,
    stagePath,
    backupDirectory,
    previousText,
    nextText: stagedWrite.text,
  };

  await runPhase(PROJECT_DOCUMENT_STORE_ERROR.STAGE_FAILED, "Failed to stage ProjectDocument save", async () => {
    await hooks.beforeStageWrite?.(context);
    await writeFileSynced(stagePath, stagedWrite.text);
    await hooks.afterStageWrite?.(context);

    const stagedText = await readFile(stagePath, "utf8");
    const stagedParse = codec.parse(stagedText);
    if (stagedParse.status !== "writable") {
      throw new ProjectDocumentStoreError(
        PROJECT_DOCUMENT_STORE_ERROR.STAGE_FAILED,
        "Staged ProjectDocument is not writable after round-trip",
        { validation: stagedParse.validation },
      );
    }
  });

  let backupPath = null;
  if (previousText !== null) {
    backupPath = await runPhase(PROJECT_DOCUMENT_STORE_ERROR.BACKUP_FAILED, "Failed to create ProjectDocument backup", async () => {
      await mkdir(backupDirectory, { recursive: true });
      const path = backupPathForPreviousText(targetPath, previousText, clock(), nonce());
      const backupTempPath = `${path}.${process.pid}.${nonce()}.tmp`;

      try {
        await hooks.beforeBackupWrite?.({ ...context, backupPath, backupTempPath });
        await writeFileSynced(backupTempPath, previousText);
        await rename(backupTempPath, path);
        await hooks.afterBackupWrite?.({ ...context, backupPath: path, backupTempPath });
        await syncDirectoryBestEffort(backupDirectory);
        return path;
      } catch (error) {
        await rm(backupTempPath, { force: true }).catch(() => {});
        throw error;
      }
    });
  }

  await runPhase(PROJECT_DOCUMENT_STORE_ERROR.REPLACE_FAILED, "Failed to replace ProjectDocument atomically", async () => {
    await hooks.beforeReplace?.({ ...context, backupPath });
    await rename(stagePath, targetPath);
    await syncDirectoryBestEffort(projectDirectory);
    await hooks.afterReplace?.({ ...context, backupPath });
  });

  try {
    await runPhase(PROJECT_DOCUMENT_STORE_ERROR.VERIFY_FAILED, "Saved ProjectDocument failed verification", async () => {
      const savedText = await readFile(targetPath, "utf8");
      if (savedText !== stagedWrite.text) {
        throw new ProjectDocumentStoreError(
          PROJECT_DOCUMENT_STORE_ERROR.VERIFY_FAILED,
          "Saved ProjectDocument text differs from the staged canonical text",
        );
      }

      const savedParse = codec.parse(savedText);
      if (savedParse.status !== "writable") {
        throw new ProjectDocumentStoreError(PROJECT_DOCUMENT_STORE_ERROR.VERIFY_FAILED, "Saved ProjectDocument is not writable", {
          validation: savedParse.validation,
        });
      }
    });
  } catch (error) {
    await restorePreviousCommitAfterVerifyFailure(targetPath, previousText, clock(), nonce(), error);
    throw error;
  }

  const backupPaths = await rotateProjectDocumentBackups(targetPath, backupLimit);

  return {
    status: "saved",
    projectPath: targetPath,
    backupPath,
    backupPaths,
    stagePath,
    revision: document.revision,
    bytes: Buffer.byteLength(stagedWrite.text, "utf8"),
  };
}

export async function listProjectDocumentRecoveryCandidates({ schema, projectPath }) {
  if (!schema) throw new ProjectDocumentStoreError(PROJECT_DOCUMENT_STORE_ERROR.RECOVERY_SCAN_FAILED, "schema is required");
  if (!projectPath) throw new ProjectDocumentStoreError(PROJECT_DOCUMENT_STORE_ERROR.RECOVERY_SCAN_FAILED, "projectPath is required");

  const codec = createProjectDocumentCodec(schema);
  const targetPath = resolve(projectPath);
  const projectDirectory = dirname(targetPath);
  const backupDirectory = backupDirForProjectPath(targetPath);
  const candidates = [];

  await addRecoveryCandidate(candidates, codec, "current", targetPath);

  for (const stagePath of await listStagingPaths(projectDirectory)) {
    await addRecoveryCandidate(candidates, codec, "staging", stagePath);
  }

  for (const backupPath of await listBackupPaths(targetPath)) {
    await addRecoveryCandidate(candidates, codec, "backup", backupPath);
  }

  return candidates
    .filter(Boolean)
    .sort((left, right) => recoveryKindRank(left.kind) - recoveryKindRank(right.kind) || right.mtimeMs - left.mtimeMs || left.path.localeCompare(right.path));
}

export async function rotateProjectDocumentBackups(projectPath, backupLimit = DEFAULT_BACKUP_LIMIT) {
  const paths = await listBackupPaths(resolve(projectPath));
  if (backupLimit < 0) throw new ProjectDocumentStoreError(PROJECT_DOCUMENT_STORE_ERROR.BACKUP_FAILED, "backupLimit must be non-negative");

  const stats = [];
  for (const path of paths) {
    stats.push({ path, ...(await stat(path)) });
  }

  stats.sort((left, right) => right.mtimeMs - left.mtimeMs || right.path.localeCompare(left.path));
  const keep = stats.slice(0, backupLimit);
  const remove = stats.slice(backupLimit);

  await Promise.all(remove.map((entry) => rm(entry.path, { force: true })));
  return keep.map((entry) => entry.path);
}

export function backupDirForProjectPath(projectPath) {
  return join(dirname(resolve(projectPath)), "backups");
}

function backupPathForPreviousText(projectPath, previousText, date, nonceText) {
  const revision = revisionFromText(previousText);
  const base = basename(projectPath);
  return join(backupDirForProjectPath(projectPath), `${base}.rev-${revision}.${timestampForPath(date)}.${nonceText}${BACKUP_SUFFIX}`);
}

async function addRecoveryCandidate(candidates, codec, kind, path) {
  try {
    const text = await readFile(path, "utf8");
    const fileStat = await stat(path);
    const parsed = codec.parse(text);
    candidates.push({
      kind,
      path,
      mtimeMs: fileStat.mtimeMs,
      bytes: Buffer.byteLength(text, "utf8"),
      status: parsed.status,
      writable: parsed.writable,
      readOnly: parsed.readOnly,
      schemaVersion: parsed.document?.schema_version ?? null,
      revision: Number.isSafeInteger(parsed.document?.revision) ? parsed.document.revision : null,
      errors: parsed.validation?.errors ?? [],
    });
  } catch (error) {
    if (error?.code === "ENOENT") return;
    candidates.push({
      kind,
      path,
      mtimeMs: 0,
      bytes: 0,
      status: "unreadable",
      writable: false,
      readOnly: false,
      schemaVersion: null,
      revision: null,
      errors: [error instanceof Error ? error.message : String(error)],
    });
  }
}

async function listStagingPaths(projectDirectory) {
  const entries = await readdir(projectDirectory, { withFileTypes: true }).catch((error) => {
    if (error?.code === "ENOENT") return [];
    throw error;
  });

  return entries
    .filter((entry) => entry.isFile() && entry.name.startsWith(STAGING_PREFIX) && entry.name.endsWith(STAGING_SUFFIX))
    .map((entry) => join(projectDirectory, entry.name));
}

async function listBackupPaths(projectPath) {
  const backupDirectory = backupDirForProjectPath(projectPath);
  const base = basename(projectPath);
  const entries = await readdir(backupDirectory, { withFileTypes: true }).catch((error) => {
    if (error?.code === "ENOENT") return [];
    throw error;
  });

  return entries
    .filter((entry) => entry.isFile() && entry.name.startsWith(`${base}.rev-`) && entry.name.endsWith(BACKUP_SUFFIX))
    .map((entry) => join(backupDirectory, entry.name));
}

async function readExistingText(path) {
  try {
    return await readFile(path, "utf8");
  } catch (error) {
    if (error?.code === "ENOENT") return null;
    throw error;
  }
}

async function writeFileSynced(path, text) {
  const handle = await open(path, "wx");
  try {
    await handle.writeFile(text, "utf8");
    await handle.sync();
  } finally {
    await handle.close();
  }
}

async function restorePreviousCommitAfterVerifyFailure(targetPath, previousText, date, nonceText, originalError) {
  try {
    if (previousText === null) {
      await rm(targetPath, { force: true });
      setRollbackDetails(originalError, { status: "removed_failed_new_target" });
      return;
    }

    const rollbackPath = join(dirname(targetPath), `.project-document.rollback.${timestampForPath(date)}.${nonceText}.tmp`);
    await writeFileSynced(rollbackPath, previousText);
    await rename(rollbackPath, targetPath);
    await syncDirectoryBestEffort(dirname(targetPath));
    setRollbackDetails(originalError, { status: "restored_previous_commit" });
  } catch (rollbackError) {
    setRollbackDetails(originalError, {
      status: "rollback_failed",
      error: normalizeError(rollbackError),
    });
  }
}

function setRollbackDetails(error, rollback) {
  if (error instanceof ProjectDocumentStoreError) {
    error.details = { ...error.details, rollback };
  }
}

async function syncDirectoryBestEffort(path) {
  let handle;
  try {
    handle = await open(path, "r");
    await handle.sync();
  } catch (error) {
    if (!["EACCES", "EISDIR", "EINVAL", "ENOTSUP", "EPERM"].includes(error?.code)) throw error;
  } finally {
    await handle?.close();
  }
}

async function runPhase(code, message, action) {
  try {
    return await action();
  } catch (error) {
    if (error instanceof ProjectDocumentStoreError) throw error;
    throw new ProjectDocumentStoreError(code, message, normalizeError(error));
  }
}

function revisionFromText(text) {
  try {
    const document = JSON.parse(text);
    return Number.isSafeInteger(document?.revision) ? document.revision : "unknown";
  } catch {
    return "unknown";
  }
}

function stageFileName(date, nonceText) {
  return `${STAGING_PREFIX}${process.pid}.${timestampForPath(date)}.${nonceText}${STAGING_SUFFIX}`;
}

function timestampForPath(date) {
  return date.toISOString().replaceAll(":", "-").replaceAll(".", "-");
}

function recoveryKindRank(kind) {
  if (kind === "current") return 0;
  if (kind === "staging") return 1;
  if (kind === "backup") return 2;
  return 3;
}

function normalizeError(error) {
  if (error?.code === PROJECT_DOCUMENT_CODEC_ERROR.VALIDATION_FAILED) return error;
  return {
    code: error?.code ?? "UNKNOWN",
    message: error instanceof Error ? error.message : String(error),
  };
}
