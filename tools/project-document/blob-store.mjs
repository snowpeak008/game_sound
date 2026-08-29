import { createHash } from "node:crypto";
import { mkdir, readFile, rename, rm, stat, writeFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";

export const BLOB_STORE_ERROR = Object.freeze({
  OPEN_FAILED: "BLOB_STORE_OPEN_FAILED",
  INVALID_REFERENCE: "BLOB_STORE_INVALID_REFERENCE",
  BLOB_NOT_FOUND: "BLOB_STORE_BLOB_NOT_FOUND",
  REFERENCE_NOT_FOUND: "BLOB_STORE_REFERENCE_NOT_FOUND",
  INDEX_WRITE_FAILED: "BLOB_STORE_INDEX_WRITE_FAILED",
});

const INDEX_NAME = "blob-index.v1.json";
const DEFAULT_TRASH_DELAY_MS = 24 * 60 * 60 * 1000;

export class BlobStoreError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "BlobStoreError";
    this.code = code;
    this.details = details;
  }
}

export async function openBlobStore({ root, now = () => new Date() }) {
  if (!root) throw new BlobStoreError(BLOB_STORE_ERROR.OPEN_FAILED, "root is required");
  const store = new BlobStore(resolve(root), now);
  await store.open();
  return store;
}

export class BlobStore {
  constructor(root, now) {
    this.root = root;
    this.now = now;
    this.indexPath = join(root, INDEX_NAME);
    this.index = emptyIndex();
  }

  async open() {
    await mkdir(this.blobRoot(), { recursive: true });
    await mkdir(this.trashRoot(), { recursive: true });
    try {
      const text = await readFile(this.indexPath, "utf8");
      const parsed = JSON.parse(text);
      if (parsed.schema_version !== 1 || !parsed.blobs || typeof parsed.blobs !== "object") {
        throw new BlobStoreError(BLOB_STORE_ERROR.OPEN_FAILED, "blob index schema is invalid");
      }
      this.index = parsed;
    } catch (error) {
      if (error?.code !== "ENOENT") throw error;
      this.index = emptyIndex();
      await this.writeIndex();
    }
  }

  async putBytes(bytes, { reference }) {
    const data = Buffer.isBuffer(bytes) ? bytes : Buffer.from(bytes);
    const hash = sha256(data);
    const path = this.blobPath(hash);
    const existing = this.index.blobs[hash] ?? null;

    if (!existing) {
      await mkdirBlobParent(path);
      await writeFileIfAbsent(path, data);
      this.index.blobs[hash] = {
        sha256: hash,
        bytes: data.byteLength,
        path: relativeBlobPath(hash),
        created_at: this.nowIso(),
        rights_record_ids: [],
        references: {},
        trash: null,
      };
    } else {
      await assertBlobFilePresent(path, hash);
      if (existing.bytes !== data.byteLength) {
        throw new BlobStoreError(BLOB_STORE_ERROR.OPEN_FAILED, "blob index byte count does not match content", { hash });
      }
    }

    this.addReferenceToEntry(this.index.blobs[hash], reference);
    await this.writeIndex();
    return {
      hash,
      path,
      bytes: data.byteLength,
      deduplicated: existing !== null,
      referenceCount: Object.keys(this.index.blobs[hash].references).length,
    };
  }

  async removeReference(hash, assetId, { trashDelayMs = DEFAULT_TRASH_DELAY_MS } = {}) {
    const entry = this.entry(hash);
    if (!Object.hasOwn(entry.references, assetId)) {
      throw new BlobStoreError(BLOB_STORE_ERROR.REFERENCE_NOT_FOUND, "blob reference does not exist", { hash, assetId });
    }

    delete entry.references[assetId];
    refreshRights(entry);
    if (Object.keys(entry.references).length === 0) {
      const markedAt = this.now();
      entry.trash = {
        marked_at: markedAt.toISOString(),
        recoverable_until: new Date(markedAt.getTime() + trashDelayMs).toISOString(),
      };
    }
    await this.writeIndex();
    return this.describe(hash);
  }

  async restoreReference(hash, reference) {
    const entry = this.entry(hash);
    await assertBlobFilePresent(this.blobPath(hash), hash);
    this.addReferenceToEntry(entry, reference);
    await this.writeIndex();
    return this.describe(hash);
  }

  async cleanupTrash({ protectedHashes = new Set() } = {}) {
    const removed = [];
    const retained = [];
    const now = this.now();
    for (const [hash, entry] of Object.entries(this.index.blobs)) {
      if (!entry.trash || Object.keys(entry.references).length > 0) continue;
      if (protectedHashes.has(hash)) {
        retained.push({ hash, reason: "protected_reference" });
        continue;
      }
      if (new Date(entry.trash.recoverable_until) > now) {
        retained.push({ hash, reason: "recoverable_delay" });
        continue;
      }
      await rm(this.blobPath(hash), { force: true });
      delete this.index.blobs[hash];
      removed.push(hash);
    }
    await this.writeIndex();
    return { removed, retained };
  }

  async readBytes(hash) {
    this.entry(hash);
    return readFile(this.blobPath(hash));
  }

  describe(hash) {
    const entry = this.entry(hash);
    return cloneEntry(entry);
  }

  listBlobs() {
    return Object.keys(this.index.blobs)
      .sort()
      .map((hash) => cloneEntry(this.index.blobs[hash]));
  }

  addReferenceToEntry(entry, reference) {
    const normalized = normalizeReference(reference);
    entry.references[normalized.asset_id] = normalized;
    entry.trash = null;
    refreshRights(entry);
  }

  blobRoot() {
    return join(this.root, "blobs", "sha256");
  }

  trashRoot() {
    return join(this.root, "trash");
  }

  blobPath(hash) {
    return join(this.root, relativeBlobPath(hash));
  }

  entry(hash) {
    const normalized = normalizeHash(hash);
    const entry = this.index.blobs[normalized];
    if (!entry) throw new BlobStoreError(BLOB_STORE_ERROR.BLOB_NOT_FOUND, "blob does not exist", { hash: normalized });
    return entry;
  }

  async writeIndex() {
    const canonical = canonicalIndex(this.index);
    const tempPath = `${this.indexPath}.${process.pid}.tmp`;
    try {
      await writeFile(tempPath, `${JSON.stringify(canonical, null, 2)}\n`, "utf8");
      await rename(tempPath, this.indexPath);
      this.index = canonical;
    } catch (error) {
      await rm(tempPath, { force: true }).catch(() => {});
      throw new BlobStoreError(BLOB_STORE_ERROR.INDEX_WRITE_FAILED, "failed to write blob index", {
        message: error instanceof Error ? error.message : String(error),
      });
    }
  }

  nowIso() {
    return this.now().toISOString();
  }
}

function emptyIndex() {
  return {
    schema_version: 1,
    blobs: {},
  };
}

function normalizeReference(reference) {
  if (!reference || typeof reference !== "object" || !reference.assetId || !reference.rightsRecordId) {
    throw new BlobStoreError(BLOB_STORE_ERROR.INVALID_REFERENCE, "blob reference requires assetId and rightsRecordId");
  }
  return {
    asset_id: String(reference.assetId),
    rights_record_id: String(reference.rightsRecordId),
    purpose: String(reference.purpose ?? "source"),
    display_name: String(reference.displayName ?? reference.assetId),
  };
}

function refreshRights(entry) {
  entry.rights_record_ids = [...new Set(Object.values(entry.references).map((reference) => reference.rights_record_id))].sort();
}

function canonicalIndex(index) {
  const blobs = {};
  for (const hash of Object.keys(index.blobs).sort()) {
    const entry = index.blobs[hash];
    const references = {};
    for (const assetId of Object.keys(entry.references).sort()) {
      references[assetId] = entry.references[assetId];
    }
    blobs[hash] = {
      sha256: entry.sha256,
      bytes: entry.bytes,
      path: entry.path,
      created_at: entry.created_at,
      rights_record_ids: [...entry.rights_record_ids].sort(),
      references,
      trash: entry.trash,
    };
  }
  return { schema_version: 1, blobs };
}

function cloneEntry(entry) {
  return structuredClone(entry);
}

function relativeBlobPath(hash) {
  const normalized = normalizeHash(hash);
  return join("blobs", "sha256", normalized.slice(0, 2), `${normalized}.blob`);
}

async function mkdirBlobParent(path) {
  await mkdir(dirname(path), { recursive: true });
}

async function writeFileIfAbsent(path, data) {
  try {
    await writeFile(path, data, { flag: "wx" });
  } catch (error) {
    if (error?.code !== "EEXIST") throw error;
  }
}

async function assertBlobFilePresent(path, hash) {
  try {
    await stat(path);
  } catch (error) {
    if (error?.code === "ENOENT") throw new BlobStoreError(BLOB_STORE_ERROR.BLOB_NOT_FOUND, "blob file is missing", { hash });
    throw error;
  }
}

function normalizeHash(hash) {
  const value = String(hash).toLowerCase();
  if (!/^[0-9a-f]{64}$/u.test(value)) throw new BlobStoreError(BLOB_STORE_ERROR.BLOB_NOT_FOUND, "invalid blob hash", { hash });
  return value;
}

function sha256(data) {
  return createHash("sha256").update(data).digest("hex");
}
