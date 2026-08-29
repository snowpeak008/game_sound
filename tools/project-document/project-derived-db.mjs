import { DatabaseSync } from "node:sqlite";
import { mkdir, rm } from "node:fs/promises";
import { dirname, resolve } from "node:path";

export const CURRENT_DERIVED_DB_VERSION = 1;

export const PROJECT_DERIVED_DB_ERROR = Object.freeze({
  OPEN_FAILED: "PROJECT_DERIVED_DB_OPEN_FAILED",
  FUTURE_VERSION: "PROJECT_DERIVED_DB_FUTURE_VERSION",
  MIGRATION_FAILED: "PROJECT_DERIVED_DB_MIGRATION_FAILED",
  UNIT_OF_WORK_FAILED: "PROJECT_DERIVED_DB_UNIT_OF_WORK_FAILED",
  CORRUPT_RECREATE_FAILED: "PROJECT_DERIVED_DB_CORRUPT_RECREATE_FAILED",
});

const DEFAULT_BUSY_TIMEOUT_MS = 5000;
const PROJECT_DERIVED_DB_MIGRATIONS = Object.freeze([
  Object.freeze({
    version: 1,
    name: "p1_010_initial_derived_index",
    up(database) {
      database.exec(`
        CREATE TABLE IF NOT EXISTS schema_migrations (
          version INTEGER PRIMARY KEY,
          name TEXT NOT NULL,
          applied_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS derived_state (
          key TEXT PRIMARY KEY,
          value TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS asset_search (
          asset_id TEXT PRIMARY KEY,
          kind TEXT NOT NULL,
          relative_path TEXT NOT NULL,
          media_sha256 TEXT NOT NULL,
          rights_record_id TEXT NOT NULL,
          sample_rate_hz INTEGER NOT NULL CHECK (sample_rate_hz = 48000),
          channels INTEGER NOT NULL CHECK (channels IN (1, 2)),
          frame_count INTEGER NOT NULL CHECK (frame_count >= 0),
          display_name TEXT NOT NULL,
          document_revision INTEGER NOT NULL CHECK (document_revision >= 0),
          updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS jobs (
          job_id TEXT PRIMARY KEY,
          project_id TEXT NOT NULL,
          state TEXT NOT NULL,
          recoverable INTEGER NOT NULL CHECK (recoverable IN (0, 1)),
          created_at TEXT NOT NULL,
          updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS job_events (
          event_id INTEGER PRIMARY KEY AUTOINCREMENT,
          job_id TEXT NOT NULL REFERENCES jobs(job_id) ON DELETE CASCADE,
          event_type TEXT NOT NULL,
          payload_json TEXT NOT NULL,
          created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS cache_entries (
          cache_key TEXT PRIMARY KEY,
          cache_kind TEXT NOT NULL,
          relative_path TEXT NOT NULL,
          source_hash TEXT NOT NULL,
          byte_size INTEGER NOT NULL CHECK (byte_size >= 0),
          updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS export_history (
          export_id TEXT PRIMARY KEY,
          profile_id TEXT NOT NULL,
          manifest_path TEXT NOT NULL,
          output_hash TEXT NOT NULL,
          created_at TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_asset_search_path ON asset_search(relative_path);
        CREATE INDEX IF NOT EXISTS idx_asset_search_kind ON asset_search(kind);
        CREATE INDEX IF NOT EXISTS idx_job_events_job_id ON job_events(job_id);
      `);
    },
  }),
]);

export class ProjectDerivedDatabaseError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "ProjectDerivedDatabaseError";
    this.code = code;
    this.details = details;
  }
}

export async function openProjectDerivedDatabase({ dbPath, recreateCorrupt = false, now = () => new Date() }) {
  if (!dbPath) throw new ProjectDerivedDatabaseError(PROJECT_DERIVED_DB_ERROR.OPEN_FAILED, "dbPath is required");

  const resolvedDbPath = resolve(dbPath);
  await mkdir(dirname(resolvedDbPath), { recursive: true });

  let database;
  try {
    database = new DatabaseSync(resolvedDbPath);
    const derived = new ProjectDerivedDatabase(database, resolvedDbPath, "opened", now);
    derived.configureConnection();
    derived.applyMigrations();
    return derived;
  } catch (error) {
    database?.close();
    if (!recreateCorrupt || !isCorruptionError(error)) {
      throw wrapDerivedDbError(PROJECT_DERIVED_DB_ERROR.OPEN_FAILED, "Failed to open Project derived SQLite database", error);
    }

    await removeSqliteFiles(resolvedDbPath);
    try {
      const database = new DatabaseSync(resolvedDbPath);
      const derived = new ProjectDerivedDatabase(database, resolvedDbPath, "recreated_after_corruption", now);
      derived.configureConnection();
      derived.applyMigrations();
      derived.markRebuildRequired("database_recreated_after_corruption");
      return derived;
    } catch (recreateError) {
      throw wrapDerivedDbError(
        PROJECT_DERIVED_DB_ERROR.CORRUPT_RECREATE_FAILED,
        "Failed to recreate corrupt Project derived SQLite database",
        recreateError,
      );
    }
  }
}

export class ProjectDerivedDatabase {
  constructor(database, dbPath, openStatus, now) {
    this.database = database;
    this.dbPath = dbPath;
    this.openStatus = openStatus;
    this.now = now;
  }

  close() {
    this.database.close();
  }

  configureConnection() {
    this.database.exec(`
      PRAGMA foreign_keys = ON;
      PRAGMA busy_timeout = ${DEFAULT_BUSY_TIMEOUT_MS};
      PRAGMA journal_mode = WAL;
    `);
  }

  applyMigrations() {
    const currentVersion = this.userVersion();
    if (currentVersion > CURRENT_DERIVED_DB_VERSION) {
      throw new ProjectDerivedDatabaseError(
        PROJECT_DERIVED_DB_ERROR.FUTURE_VERSION,
        `Project derived SQLite database version ${currentVersion} is newer than supported ${CURRENT_DERIVED_DB_VERSION}`,
        { currentVersion, supportedVersion: CURRENT_DERIVED_DB_VERSION },
      );
    }
    if (currentVersion === CURRENT_DERIVED_DB_VERSION) return;

    this.database.exec("BEGIN IMMEDIATE");
    try {
      for (const migration of PROJECT_DERIVED_DB_MIGRATIONS.filter((item) => item.version > currentVersion)) {
        migration.up(this.database);
        this.database
          .prepare("INSERT INTO schema_migrations(version, name, applied_at) VALUES (?, ?, ?)")
          .run(migration.version, migration.name, this.nowIso());
        this.database.exec(`PRAGMA user_version = ${migration.version}`);
      }
      this.database.exec("COMMIT");
    } catch (error) {
      this.database.exec("ROLLBACK");
      throw wrapDerivedDbError(PROJECT_DERIVED_DB_ERROR.MIGRATION_FAILED, "Project derived SQLite migration failed", error);
    }
  }

  pragmas() {
    return {
      journalMode: this.database.prepare("PRAGMA journal_mode").get().journal_mode,
      foreignKeys: this.database.prepare("PRAGMA foreign_keys").get().foreign_keys,
      busyTimeoutMs: this.database.prepare("PRAGMA busy_timeout").get().timeout,
      userVersion: this.userVersion(),
    };
  }

  userVersion() {
    return this.database.prepare("PRAGMA user_version").get().user_version;
  }

  listMigrations() {
    return rows(this.database.prepare("SELECT version, name, applied_at FROM schema_migrations ORDER BY version").all());
  }

  withUnitOfWork(action) {
    this.database.exec("BEGIN IMMEDIATE");
    try {
      const unit = new ProjectDerivedUnitOfWork(this.database, this.nowIso());
      const result = action(unit);
      if (result && typeof result.then === "function") {
        throw new ProjectDerivedDatabaseError(
          PROJECT_DERIVED_DB_ERROR.UNIT_OF_WORK_FAILED,
          "Project derived Unit of Work actions must be synchronous",
        );
      }
      this.database.exec("COMMIT");
      return result;
    } catch (error) {
      this.database.exec("ROLLBACK");
      if (error instanceof ProjectDerivedDatabaseError) throw error;
      throw wrapDerivedDbError(PROJECT_DERIVED_DB_ERROR.UNIT_OF_WORK_FAILED, "Project derived Unit of Work failed", error);
    }
  }

  rebuildAssetSearchFromProjectDocument(document) {
    return this.withUnitOfWork((unit) => {
      unit.clearAssetSearch();
      for (const asset of Object.values(document.assets)) {
        unit.upsertAssetSearch({
          assetId: asset.asset_id,
          kind: asset.kind,
          relativePath: asset.relative_path,
          mediaSha256: asset.media_sha256,
          rightsRecordId: asset.rights_record_id,
          sampleRateHz: asset.sample_rate_hz,
          channels: asset.channels,
          frameCount: asset.frame_count,
          displayName: fileNameFromRelativePath(asset.relative_path),
          documentRevision: document.revision,
        });
      }
      unit.setDerivedState("document_project_id", document.project_id);
      unit.setDerivedState("document_revision", String(document.revision));
      unit.deleteDerivedState("rebuild_required");
      unit.deleteDerivedState("rebuild_reason");
    });
  }

  rebuildDerivedIndexesFromProjectState({ projectDocument, exportManifests = [], jobManifests = [] }) {
    return this.withUnitOfWork((unit) => {
      unit.clearRebuildableDerivedIndexes();
      insertProjectDocumentAssets(unit, projectDocument);
      for (const manifestRecord of exportManifests) insertExportManifest(unit, manifestRecord, projectDocument);
      if (jobManifests.length === 0) {
        unit.setDerivedState("job_history_status", "unrecoverable_after_db_rebuild");
      } else {
        for (const jobManifest of jobManifests) insertJobManifest(unit, jobManifest, projectDocument);
        unit.setDerivedState("job_history_status", "rebuilt_from_manifest");
      }
      unit.setDerivedState("document_project_id", projectDocument.project_id);
      unit.setDerivedState("document_revision", String(projectDocument.revision));
      unit.deleteDerivedState("rebuild_required");
      unit.deleteDerivedState("rebuild_reason");
    });
  }

  markRebuildRequired(reason) {
    return this.withUnitOfWork((unit) => {
      unit.setDerivedState("rebuild_required", "true");
      unit.setDerivedState("rebuild_reason", reason);
    });
  }

  rebuildMarker() {
    const required = this.database.prepare("SELECT value FROM derived_state WHERE key = 'rebuild_required'").get()?.value === "true";
    const reason = this.database.prepare("SELECT value FROM derived_state WHERE key = 'rebuild_reason'").get()?.value ?? null;
    return { required, reason };
  }

  stateValue(key) {
    return this.database.prepare("SELECT value FROM derived_state WHERE key = ?").get(key)?.value ?? null;
  }

  listAssets() {
    return rows(
      this.database
        .prepare(
          `SELECT asset_id, kind, relative_path, media_sha256, rights_record_id,
                  sample_rate_hz, channels, frame_count, display_name,
                  document_revision, updated_at
             FROM asset_search
            ORDER BY relative_path`,
        )
        .all(),
    );
  }

  listCacheEntries() {
    return rows(
      this.database
        .prepare("SELECT cache_key, cache_kind, relative_path, source_hash, byte_size, updated_at FROM cache_entries ORDER BY cache_key")
        .all(),
    );
  }

  listJobEvents(jobId) {
    return rows(
      this.database
        .prepare("SELECT job_id, event_type, payload_json, created_at FROM job_events WHERE job_id = ? ORDER BY event_id")
        .all(jobId),
    );
  }

  listExports() {
    return rows(
      this.database
        .prepare("SELECT export_id, profile_id, manifest_path, output_hash, created_at FROM export_history ORDER BY export_id")
        .all(),
    );
  }

  searchAssets(query, { kind = null, limit = 50 } = {}) {
    const pattern = `%${String(query).toLowerCase()}%`;
    if (kind) {
      return rows(
        this.database
          .prepare(
            `SELECT asset_id, kind, relative_path, media_sha256, rights_record_id,
                    sample_rate_hz, channels, frame_count, display_name,
                    document_revision, updated_at
               FROM asset_search
              WHERE kind = ?
                AND lower(relative_path || ' ' || display_name || ' ' || media_sha256) LIKE ?
              ORDER BY relative_path
              LIMIT ?`,
          )
          .all(kind, pattern, limit),
      );
    }

    return rows(
      this.database
        .prepare(
          `SELECT asset_id, kind, relative_path, media_sha256, rights_record_id,
                  sample_rate_hz, channels, frame_count, display_name,
                  document_revision, updated_at
             FROM asset_search
            WHERE lower(kind || ' ' || relative_path || ' ' || display_name || ' ' || media_sha256) LIKE ?
            ORDER BY relative_path
            LIMIT ?`,
        )
        .all(pattern, limit),
    );
  }

  nowIso() {
    return this.now().toISOString();
  }
}

export class ProjectDerivedUnitOfWork {
  constructor(database, timestamp) {
    this.database = database;
    this.timestamp = timestamp;
  }

  clearAssetSearch() {
    this.database.prepare("DELETE FROM asset_search").run();
  }

  clearRebuildableDerivedIndexes() {
    this.database.prepare("DELETE FROM job_events").run();
    this.database.prepare("DELETE FROM jobs").run();
    this.database.prepare("DELETE FROM cache_entries").run();
    this.database.prepare("DELETE FROM export_history").run();
    this.database.prepare("DELETE FROM asset_search").run();
  }

  upsertAssetSearch(asset) {
    this.database
      .prepare(
        `INSERT INTO asset_search(
           asset_id, kind, relative_path, media_sha256, rights_record_id,
           sample_rate_hz, channels, frame_count, display_name,
           document_revision, updated_at
         )
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(asset_id) DO UPDATE SET
           kind = excluded.kind,
           relative_path = excluded.relative_path,
           media_sha256 = excluded.media_sha256,
           rights_record_id = excluded.rights_record_id,
           sample_rate_hz = excluded.sample_rate_hz,
           channels = excluded.channels,
           frame_count = excluded.frame_count,
           display_name = excluded.display_name,
           document_revision = excluded.document_revision,
           updated_at = excluded.updated_at`,
      )
      .run(
        asset.assetId,
        asset.kind,
        asset.relativePath,
        asset.mediaSha256,
        asset.rightsRecordId,
        asset.sampleRateHz,
        asset.channels,
        asset.frameCount,
        asset.displayName,
        asset.documentRevision,
        this.timestamp,
      );
  }

  recordJobEvent(event) {
    this.database
      .prepare(
        `INSERT INTO jobs(job_id, project_id, state, recoverable, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?)
         ON CONFLICT(job_id) DO UPDATE SET
           state = excluded.state,
           recoverable = excluded.recoverable,
           updated_at = excluded.updated_at`,
      )
      .run(event.jobId, event.projectId, event.state, event.recoverable ? 1 : 0, this.timestamp, this.timestamp);

    this.database
      .prepare("INSERT INTO job_events(job_id, event_type, payload_json, created_at) VALUES (?, ?, ?, ?)")
      .run(event.jobId, event.eventType, JSON.stringify(event.payload ?? {}), this.timestamp);
  }

  upsertCacheEntry(entry) {
    this.database
      .prepare(
        `INSERT INTO cache_entries(cache_key, cache_kind, relative_path, source_hash, byte_size, updated_at)
         VALUES (?, ?, ?, ?, ?, ?)
         ON CONFLICT(cache_key) DO UPDATE SET
           cache_kind = excluded.cache_kind,
           relative_path = excluded.relative_path,
           source_hash = excluded.source_hash,
           byte_size = excluded.byte_size,
           updated_at = excluded.updated_at`,
      )
      .run(entry.cacheKey, entry.cacheKind, entry.relativePath, entry.sourceHash, entry.byteSize, this.timestamp);
  }

  recordExport(exportRecord) {
    this.database
      .prepare(
        `INSERT INTO export_history(export_id, profile_id, manifest_path, output_hash, created_at)
         VALUES (?, ?, ?, ?, ?)
         ON CONFLICT(export_id) DO UPDATE SET
           profile_id = excluded.profile_id,
           manifest_path = excluded.manifest_path,
           output_hash = excluded.output_hash,
           created_at = excluded.created_at`,
      )
      .run(exportRecord.exportId, exportRecord.profileId, exportRecord.manifestPath, exportRecord.outputHash, this.timestamp);
  }

  setDerivedState(key, value) {
    this.database
      .prepare("INSERT INTO derived_state(key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value")
      .run(key, value);
  }

  deleteDerivedState(key) {
    this.database.prepare("DELETE FROM derived_state WHERE key = ?").run(key);
  }
}

async function removeSqliteFiles(dbPath) {
  await Promise.all([dbPath, `${dbPath}-wal`, `${dbPath}-shm`, `${dbPath}-journal`].map((path) => rm(path, { force: true })));
}

function fileNameFromRelativePath(relativePath) {
  return relativePath.split("/").at(-1) ?? relativePath;
}

function insertProjectDocumentAssets(unit, document) {
  if (!document || typeof document !== "object" || !document.assets || !Number.isSafeInteger(document.revision)) {
    throw new ProjectDerivedDatabaseError(PROJECT_DERIVED_DB_ERROR.UNIT_OF_WORK_FAILED, "ProjectDocument is required for derived index rebuild");
  }

  for (const asset of Object.values(document.assets)) {
    unit.upsertAssetSearch({
      assetId: asset.asset_id,
      kind: asset.kind,
      relativePath: asset.relative_path,
      mediaSha256: asset.media_sha256,
      rightsRecordId: asset.rights_record_id,
      sampleRateHz: asset.sample_rate_hz,
      channels: asset.channels,
      frameCount: asset.frame_count,
      displayName: fileNameFromRelativePath(asset.relative_path),
      documentRevision: document.revision,
    });
  }
}

function insertExportManifest(unit, manifestRecord, projectDocument) {
  const manifest = manifestRecord?.manifest ?? manifestRecord;
  const manifestPath = manifestRecord?.manifestPath ?? `${manifest?.bundle_id ?? "unknown"}.json`;
  validateExportManifest(manifest, projectDocument);

  unit.recordExport({
    exportId: manifest.bundle_id,
    profileId: manifest.source_brief.kind,
    manifestPath,
    outputHash: manifest.files.map((file) => file.sha256).join(":"),
  });

  for (const file of manifest.files) {
    unit.upsertAssetSearch({
      assetId: file.asset_id,
      kind: file.role,
      relativePath: file.relative_path,
      mediaSha256: file.sha256,
      rightsRecordId: file.rights_record_id,
      sampleRateHz: file.audio.sample_rate_hz,
      channels: file.audio.channels,
      frameCount: file.audio.frame_count,
      displayName: `${file.unity_event_key} ${file.role}`,
      documentRevision: manifest.project.revision,
    });
    unit.upsertCacheEntry({
      cacheKey: `export:${manifest.bundle_id}:${file.asset_id}`,
      cacheKind: "export_manifest_file",
      relativePath: file.relative_path,
      sourceHash: file.sha256,
      byteSize: file.bytes,
    });
  }
}

function insertJobManifest(unit, jobManifest, projectDocument) {
  if (!jobManifest || typeof jobManifest !== "object" || !jobManifest.job_id || !jobManifest.state) {
    throw new ProjectDerivedDatabaseError(PROJECT_DERIVED_DB_ERROR.UNIT_OF_WORK_FAILED, "job manifest is invalid");
  }
  if (jobManifest.project_id !== projectDocument.project_id) {
    throw new ProjectDerivedDatabaseError(PROJECT_DERIVED_DB_ERROR.UNIT_OF_WORK_FAILED, "job manifest project_id mismatch");
  }
  const events = Array.isArray(jobManifest.events) && jobManifest.events.length > 0 ? jobManifest.events : [{ event_type: jobManifest.state }];
  for (const event of events) {
    unit.recordJobEvent({
      jobId: jobManifest.job_id,
      projectId: jobManifest.project_id,
      state: jobManifest.state,
      recoverable: jobManifest.recoverable === true,
      eventType: event.event_type,
      payload: event.payload ?? {},
    });
  }
}

function validateExportManifest(manifest, projectDocument) {
  if (!manifest || typeof manifest !== "object" || typeof manifest.bundle_id !== "string") {
    throw new ProjectDerivedDatabaseError(PROJECT_DERIVED_DB_ERROR.UNIT_OF_WORK_FAILED, "export manifest is invalid");
  }
  if (manifest.project?.project_id !== projectDocument.project_id) {
    throw new ProjectDerivedDatabaseError(PROJECT_DERIVED_DB_ERROR.UNIT_OF_WORK_FAILED, "export manifest project_id mismatch");
  }
  if (!Array.isArray(manifest.files) || manifest.files.length === 0) {
    throw new ProjectDerivedDatabaseError(PROJECT_DERIVED_DB_ERROR.UNIT_OF_WORK_FAILED, "export manifest has no files");
  }
  for (const file of manifest.files) {
    if (
      !file.asset_id ||
      !file.role ||
      !file.relative_path ||
      !file.sha256 ||
      !file.rights_record_id ||
      !Number.isSafeInteger(file.bytes) ||
      file.bytes <= 0 ||
      !file.audio ||
      file.audio.sample_rate_hz !== 48000 ||
      !Number.isSafeInteger(file.audio.frame_count)
    ) {
      throw new ProjectDerivedDatabaseError(PROJECT_DERIVED_DB_ERROR.UNIT_OF_WORK_FAILED, "export manifest file is invalid");
    }
  }
}

function isCorruptionError(error) {
  const message = error instanceof Error ? error.message : String(error);
  return /SQLITE_(NOTADB|CORRUPT)|file is not a database|database disk image is malformed/iu.test(message);
}

function wrapDerivedDbError(code, message, error) {
  if (error instanceof ProjectDerivedDatabaseError) return error;
  return new ProjectDerivedDatabaseError(code, message, {
    code: error?.code ?? "UNKNOWN",
    message: error instanceof Error ? error.message : String(error),
  });
}

function rows(resultRows) {
  return resultRows.map((row) => ({ ...row }));
}
