import { createHash, randomUUID } from "node:crypto";
import { mkdir, readFile, readdir, rename, stat, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";

export const GENERATION_JOB_MANIFEST_VERSION = 1;

export const JOB_STATES = Object.freeze({
  QUEUED: "queued",
  CAPABILITY_CHECK: "capability_check",
  RUNNING: "running",
  VALIDATING: "validating",
  SUCCEEDED: "succeeded",
  FAILED: "failed",
  CANCELLED: "cancelled",
  INTERRUPTED: "interrupted"
});

export const JOB_EVENT_TYPES = Object.freeze({
  QUEUED: "queued",
  CAPABILITY_CHECK: "capability_check",
  RUNNING: "running",
  VALIDATING: "validating",
  SUCCEEDED: "succeeded",
  FAILED: "failed",
  CANCELLED: "cancelled",
  INTERRUPTED: "interrupted",
  RETRY_REQUESTED: "retry_requested",
  STAGING_CLEANED: "staging_cleaned"
});

export const JOB_LEDGER_CODES = Object.freeze({
  CANCELLED: "JOB_CANCELLED",
  DUPLICATE: "JOB_DUPLICATE",
  INTERRUPTED: "JOB_INTERRUPTED",
  INVALID_MANIFEST: "JOB_MANIFEST_INVALID",
  INVALID_STATE_TRANSITION: "JOB_STATE_TRANSITION_INVALID",
  NOT_FOUND: "JOB_NOT_FOUND",
  OUTPUT_HASH_REQUIRED: "JOB_OUTPUT_HASH_REQUIRED",
  PATH_TRAVERSAL_BLOCKED: "JOB_PATH_TRAVERSAL_BLOCKED",
  RETRY_NOT_ALLOWED: "JOB_RETRY_NOT_ALLOWED",
  STAGING_CLEANUP_BLOCKED: "JOB_STAGING_CLEANUP_BLOCKED"
});

const terminalStates = new Set([JOB_STATES.SUCCEEDED, JOB_STATES.FAILED, JOB_STATES.CANCELLED]);
const recoverOnStartupStates = new Set([JOB_STATES.CAPABILITY_CHECK, JOB_STATES.RUNNING, JOB_STATES.VALIDATING]);
const allowedTransitions = new Map([
  [JOB_STATES.QUEUED, new Set([JOB_STATES.CAPABILITY_CHECK, JOB_STATES.RUNNING, JOB_STATES.FAILED, JOB_STATES.CANCELLED])],
  [JOB_STATES.CAPABILITY_CHECK, new Set([JOB_STATES.RUNNING, JOB_STATES.FAILED, JOB_STATES.CANCELLED, JOB_STATES.INTERRUPTED])],
  [JOB_STATES.RUNNING, new Set([JOB_STATES.VALIDATING, JOB_STATES.FAILED, JOB_STATES.CANCELLED, JOB_STATES.INTERRUPTED])],
  [JOB_STATES.VALIDATING, new Set([JOB_STATES.SUCCEEDED, JOB_STATES.FAILED, JOB_STATES.CANCELLED, JOB_STATES.INTERRUPTED])],
  [JOB_STATES.INTERRUPTED, new Set([])],
  [JOB_STATES.SUCCEEDED, new Set([])],
  [JOB_STATES.FAILED, new Set([])],
  [JOB_STATES.CANCELLED, new Set([])]
]);

export class GenerationJobLedgerError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "GenerationJobLedgerError";
    this.code = code;
    this.details = details;
  }
}

export function canonicalJson(value) {
  return JSON.stringify(normalizeForJson(value));
}

export function sha256Canonical(value) {
  return sha256Text(canonicalJson(value));
}

export function sha256Bytes(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

export function describeOutputBytes({ relative_path, bytes, role = "candidate", media_type = "audio/wav" }) {
  const data = Buffer.isBuffer(bytes) ? bytes : Buffer.from(bytes ?? "");
  return {
    relative_path,
    role,
    media_type,
    bytes: data.byteLength,
    sha256: sha256Bytes(data)
  };
}

export class GenerationJobLedger {
  constructor({ ledgerRoot, now = () => new Date(), idFactory = randomUUID } = {}) {
    if (!ledgerRoot) throw new Error("GenerationJobLedger requires ledgerRoot");
    this.ledgerRoot = resolve(ledgerRoot);
    this.now = now;
    this.idFactory = idFactory;
  }

  async enqueue(job) {
    const manifest = await this.createInitialManifest(job);
    await mkdir(this.jobDir(manifest.job_id), { recursive: true });
    if (await exists(this.manifestPath(manifest.job_id))) {
      throw new GenerationJobLedgerError(JOB_LEDGER_CODES.DUPLICATE, `Generation job already exists: ${manifest.job_id}`);
    }
    await mkdir(this.resolveLedgerRelative(manifest.staging.current_relative_path), { recursive: true });
    await this.writeManifest(manifest);
    return clone(manifest);
  }

  async load(jobId) {
    assertSafeId(jobId, "job_id");
    try {
      const raw = await readFile(this.manifestPath(jobId), "utf8");
      return validateManifest(JSON.parse(raw));
    } catch (error) {
      if (error.code === "ENOENT") {
        throw new GenerationJobLedgerError(JOB_LEDGER_CODES.NOT_FOUND, `Generation job not found: ${jobId}`);
      }
      if (error instanceof GenerationJobLedgerError) throw error;
      throw new GenerationJobLedgerError(JOB_LEDGER_CODES.INVALID_MANIFEST, `Failed to load generation job: ${jobId}`, {
        message: error instanceof Error ? error.message : String(error)
      });
    }
  }

  async listManifests() {
    const jobsRoot = this.jobsRoot();
    let entries = [];
    try {
      entries = await readdir(jobsRoot, { withFileTypes: true });
    } catch (error) {
      if (error.code === "ENOENT") return [];
      throw error;
    }
    const manifests = [];
    for (const entry of entries) {
      if (!entry.isDirectory()) continue;
      try {
        manifests.push(await this.load(entry.name));
      } catch (error) {
        if (error.code !== JOB_LEDGER_CODES.NOT_FOUND) throw error;
      }
    }
    return manifests.sort((left, right) => left.created_at.localeCompare(right.created_at) || left.job_id.localeCompare(right.job_id));
  }

  async transition(jobId, nextState, payload = {}) {
    const manifest = await this.load(jobId);
    assertTransition(manifest.state, nextState);
    if (nextState === JOB_STATES.FAILED) {
      return this.failLoaded(manifest, {
        code: payload.code ?? "JOB_FAILED",
        reason: payload.reason ?? "generation job failed",
        payload
      });
    }
    if (nextState === JOB_STATES.CANCELLED) return this.cancelLoaded(manifest, payload.reason ?? JOB_LEDGER_CODES.CANCELLED, payload);
    if (nextState === JOB_STATES.SUCCEEDED) {
      throw new GenerationJobLedgerError(
        JOB_LEDGER_CODES.OUTPUT_HASH_REQUIRED,
        "Use succeed() so output hashes are recorded before success"
      );
    }
    manifest.state = nextState;
    manifest.recoverable = true;
    manifest.updated_at = this.nowIso();
    appendEvent(manifest, nextState, { ...payload, state: nextState }, this.nowIso());
    await this.writeManifest(manifest);
    return clone(manifest);
  }

  async markCapabilityCheck(jobId, payload = {}) {
    return this.transition(jobId, JOB_STATES.CAPABILITY_CHECK, payload);
  }

  async markRunning(jobId, payload = {}) {
    return this.transition(jobId, JOB_STATES.RUNNING, payload);
  }

  async markValidating(jobId, payload = {}) {
    return this.transition(jobId, JOB_STATES.VALIDATING, payload);
  }

  async succeed(jobId, { outputs, payload = {} } = {}) {
    const manifest = await this.load(jobId);
    assertTransition(manifest.state, JOB_STATES.SUCCEEDED);
    const normalizedOutputs = normalizeOutputs(outputs, this.ledgerRoot);
    const outputSha256 = sha256Canonical(normalizedOutputs);
    manifest.outputs = normalizedOutputs;
    manifest.provenance.output_sha256 = outputSha256;
    manifest.provenance.output_hashes = normalizedOutputs.map((output) => ({
      relative_path: output.relative_path,
      sha256: output.sha256,
      bytes: output.bytes,
      role: output.role
    }));
    manifest.state = JOB_STATES.SUCCEEDED;
    manifest.result_code = "OK";
    manifest.recoverable = false;
    markCurrentStagingCleanable(manifest);
    manifest.updated_at = this.nowIso();
    appendEvent(manifest, JOB_EVENT_TYPES.SUCCEEDED, {
      ...payload,
      output_sha256: outputSha256,
      output_count: normalizedOutputs.length,
      state: JOB_STATES.SUCCEEDED
    }, this.nowIso());
    await this.writeManifest(manifest);
    return clone(manifest);
  }

  async fail(jobId, { code = "JOB_FAILED", reason = "generation job failed", payload = {} } = {}) {
    const manifest = await this.load(jobId);
    return this.failLoaded(manifest, { code, reason, payload });
  }

  async cancel(jobId, reason = JOB_LEDGER_CODES.CANCELLED, payload = {}) {
    const manifest = await this.load(jobId);
    return this.cancelLoaded(manifest, reason, payload);
  }

  async recoverOnStartup(reason = "startup_recovery") {
    const recovered = [];
    for (const manifest of await this.listManifests()) {
      if (!recoverOnStartupStates.has(manifest.state)) continue;
      manifest.state = JOB_STATES.INTERRUPTED;
      manifest.result_code = JOB_LEDGER_CODES.INTERRUPTED;
      manifest.failure = { code: JOB_LEDGER_CODES.INTERRUPTED, reason };
      manifest.recoverable = true;
      markCurrentStagingCleanable(manifest);
      manifest.updated_at = this.nowIso();
      appendEvent(manifest, JOB_EVENT_TYPES.INTERRUPTED, {
        reason,
        interrupted_attempt: manifest.attempt,
        state: JOB_STATES.INTERRUPTED
      }, this.nowIso());
      await this.writeManifest(manifest);
      recovered.push(clone(manifest));
    }
    return recovered;
  }

  async retryInterrupted(jobId, { actor = "user", reason = "explicit_retry" } = {}) {
    const manifest = await this.load(jobId);
    if (manifest.state !== JOB_STATES.INTERRUPTED) {
      throw new GenerationJobLedgerError(
        JOB_LEDGER_CODES.RETRY_NOT_ALLOWED,
        `Generation job can only retry from interrupted state: ${jobId}`,
        { state: manifest.state }
      );
    }
    const previousAttempt = manifest.attempt;
    manifest.attempt += 1;
    manifest.state = JOB_STATES.QUEUED;
    manifest.result_code = null;
    manifest.failure = null;
    manifest.outputs = [];
    manifest.provenance.output_sha256 = null;
    manifest.provenance.output_hashes = [];
    manifest.staging.current_relative_path = stagingRelativePath(manifest.job_id, manifest.attempt);
    manifest.recoverable = true;
    manifest.updated_at = this.nowIso();
    await mkdir(this.resolveLedgerRelative(manifest.staging.current_relative_path), { recursive: true });
    appendEvent(manifest, JOB_EVENT_TYPES.RETRY_REQUESTED, {
      actor,
      reason,
      previous_attempt: previousAttempt,
      next_attempt: manifest.attempt,
      state: JOB_STATES.QUEUED
    }, this.nowIso());
    appendEvent(manifest, JOB_EVENT_TYPES.QUEUED, {
      attempt: manifest.attempt,
      retry: true,
      state: JOB_STATES.QUEUED
    }, this.nowIso());
    await this.writeManifest(manifest);
    return clone(manifest);
  }

  async cleanupStaging(jobId) {
    const manifest = await this.load(jobId);
    if (!terminalStates.has(manifest.state) && manifest.state !== JOB_STATES.INTERRUPTED) {
      throw new GenerationJobLedgerError(
        JOB_LEDGER_CODES.STAGING_CLEANUP_BLOCKED,
        `Cannot clean staging for active generation job: ${jobId}`,
        { state: manifest.state }
      );
    }
    markCurrentStagingCleanable(manifest);
    const moved = [];
    for (const relativePath of unique(manifest.staging.cleanable_relative_paths)) {
      const source = this.resolveStagingRelative(relativePath);
      if (!(await exists(source))) continue;
      const trashRelative = `trash/staging/${safePathId(jobId)}-${safePathId(relativePath.split("/").at(-1) ?? "stage")}-${this.idFactory()}`;
      const destination = this.resolveLedgerRelative(trashRelative);
      await mkdir(dirname(destination), { recursive: true });
      await rename(source, destination);
      moved.push({
        from: normalizeSlash(relative(this.ledgerRoot, source)),
        to: trashRelative
      });
    }
    manifest.staging.cleanable_relative_paths = [];
    manifest.staging.cleaned.push(...moved);
    manifest.updated_at = this.nowIso();
    appendEvent(manifest, JOB_EVENT_TYPES.STAGING_CLEANED, {
      moved,
      state: manifest.state
    }, this.nowIso());
    await this.writeManifest(manifest);
    return { manifest: clone(manifest), moved };
  }

  async createInitialManifest(job = {}) {
    const jobId = job.job_id ?? `job-${this.idFactory()}`;
    assertSafeId(jobId, "job_id");
    if (!job.project_id || typeof job.project_id !== "string") throw new Error("generation job project_id is required");
    if (!job.provider_id || typeof job.provider_id !== "string") throw new Error("generation job provider_id is required");
    const now = this.nowIso();
    const inputSha256 = job.input_sha256 ?? sha256Canonical(job.input ?? {});
    const normalizedInputSha256 = job.normalized_input_sha256 ?? sha256Canonical(job.normalized_input ?? job.input ?? {});
    const manifest = {
      schema_version: GENERATION_JOB_MANIFEST_VERSION,
      job_id: jobId,
      project_id: job.project_id,
      kind: job.kind ?? "generation",
      task: job.task ?? "unknown",
      state: JOB_STATES.QUEUED,
      recoverable: true,
      attempt: 1,
      result_code: null,
      failure: null,
      created_at: now,
      updated_at: now,
      staging: {
        current_relative_path: stagingRelativePath(jobId, 1),
        cleanable_relative_paths: [],
        cleaned: []
      },
      provenance: {
        input_sha256: inputSha256,
        normalized_input_sha256: normalizedInputSha256,
        output_sha256: null,
        output_hashes: [],
        provider_id: job.provider_id,
        modelpack_ref: job.modelpack_ref ?? null,
        prompt_version: job.prompt_version ?? null,
        prompt_sha256: job.prompt_sha256 ?? null,
        seed: job.seed ?? null,
        parameters_sha256: job.parameters_sha256 ?? sha256Canonical(job.parameters ?? {}),
        policy_version: job.policy_version ?? "phase2.generation-job-ledger.v1",
        deterministic: job.deterministic ?? null
      },
      outputs: [],
      events: []
    };
    appendEvent(manifest, JOB_EVENT_TYPES.QUEUED, {
      attempt: 1,
      input_sha256: inputSha256,
      normalized_input_sha256: normalizedInputSha256,
      state: JOB_STATES.QUEUED
    }, now);
    return validateManifest(manifest);
  }

  jobsRoot() {
    return join(this.ledgerRoot, "jobs");
  }

  jobDir(jobId) {
    assertSafeId(jobId, "job_id");
    return join(this.jobsRoot(), jobId);
  }

  manifestPath(jobId) {
    return join(this.jobDir(jobId), "job-manifest.v1.json");
  }

  resolveLedgerRelative(relativePath) {
    return safeJoin(this.ledgerRoot, relativePath);
  }

  resolveStagingRelative(relativePath) {
    const resolved = safeJoin(this.ledgerRoot, relativePath);
    const stagingRoot = join(this.ledgerRoot, "staging");
    if (!isWithin(stagingRoot, resolved)) {
      throw new GenerationJobLedgerError(
        JOB_LEDGER_CODES.PATH_TRAVERSAL_BLOCKED,
        `Staging path escapes staging root: ${relativePath}`
      );
    }
    return resolved;
  }

  async writeManifest(manifest) {
    validateManifest(manifest);
    const jobDir = this.jobDir(manifest.job_id);
    await mkdir(jobDir, { recursive: true });
    const target = this.manifestPath(manifest.job_id);
    const staging = join(jobDir, `job-manifest.v1.${this.idFactory()}.tmp`);
    await writeFile(staging, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
    await rename(staging, target);
  }

  async failLoaded(manifest, { code, reason, payload }) {
    assertTransition(manifest.state, JOB_STATES.FAILED);
    manifest.state = JOB_STATES.FAILED;
    manifest.result_code = code;
    manifest.failure = { code, reason };
    manifest.recoverable = false;
    markCurrentStagingCleanable(manifest);
    manifest.updated_at = this.nowIso();
    appendEvent(manifest, JOB_EVENT_TYPES.FAILED, {
      ...payload,
      code,
      reason,
      state: JOB_STATES.FAILED
    }, this.nowIso());
    await this.writeManifest(manifest);
    return clone(manifest);
  }

  async cancelLoaded(manifest, reason, payload) {
    assertTransition(manifest.state, JOB_STATES.CANCELLED);
    manifest.state = JOB_STATES.CANCELLED;
    manifest.result_code = JOB_LEDGER_CODES.CANCELLED;
    manifest.failure = { code: JOB_LEDGER_CODES.CANCELLED, reason };
    manifest.recoverable = false;
    markCurrentStagingCleanable(manifest);
    manifest.updated_at = this.nowIso();
    appendEvent(manifest, JOB_EVENT_TYPES.CANCELLED, {
      ...payload,
      reason,
      state: JOB_STATES.CANCELLED
    }, this.nowIso());
    await this.writeManifest(manifest);
    return clone(manifest);
  }

  nowIso() {
    return this.now().toISOString();
  }
}

export function syncJobManifestToDerivedDb(database, manifest) {
  const valid = validateManifest(manifest);
  return database.withUnitOfWork((unit) => {
    for (const event of valid.events) {
      unit.recordJobEvent({
        jobId: valid.job_id,
        projectId: valid.project_id,
        state: valid.state,
        recoverable: valid.recoverable,
        eventType: event.event_type,
        payload: {
          ...event.payload,
          manifest_event_id: event.event_id,
          event_sequence: event.sequence,
          attempt: valid.attempt,
          provenance: {
            input_sha256: valid.provenance.input_sha256,
            normalized_input_sha256: valid.provenance.normalized_input_sha256,
            output_sha256: valid.provenance.output_sha256
          }
        }
      });
    }
  });
}

function normalizeForJson(value) {
  if (value === undefined) return null;
  if (value === null || typeof value !== "object") return value;
  if (Array.isArray(value)) return value.map(normalizeForJson);
  return Object.fromEntries(
    Object.entries(value)
      .filter(([, child]) => child !== undefined)
      .sort(([left], [right]) => left.localeCompare(right))
      .map(([key, child]) => [key, normalizeForJson(child)])
  );
}

function sha256Text(value) {
  return createHash("sha256").update(value, "utf8").digest("hex");
}

function clone(value) {
  return structuredClone(value);
}

function assertSafeId(value, field) {
  if (typeof value !== "string" || !/^[a-zA-Z0-9._-]{1,128}$/u.test(value)) {
    throw new GenerationJobLedgerError(JOB_LEDGER_CODES.PATH_TRAVERSAL_BLOCKED, `${field} is not a safe identifier`);
  }
}

function safePathId(value) {
  return String(value).replace(/[^a-zA-Z0-9._-]/gu, "_").slice(0, 96);
}

function safeJoin(root, child) {
  if (typeof child !== "string" || child.length === 0 || child.includes("\\") || isAbsolute(child)) {
    throw new GenerationJobLedgerError(JOB_LEDGER_CODES.PATH_TRAVERSAL_BLOCKED, `Unsafe ledger relative path: ${child}`);
  }
  const resolvedRoot = resolve(root);
  const resolved = resolve(resolvedRoot, child);
  if (!isWithin(resolvedRoot, resolved)) {
    throw new GenerationJobLedgerError(JOB_LEDGER_CODES.PATH_TRAVERSAL_BLOCKED, `Ledger path escapes root: ${child}`);
  }
  return resolved;
}

function isWithin(root, candidate) {
  const rel = relative(resolve(root), resolve(candidate));
  return rel === "" || (!rel.startsWith("..") && !isAbsolute(rel));
}

function normalizeSlash(path) {
  return path.replace(/\\/gu, "/");
}

function stagingRelativePath(jobId, attempt) {
  assertSafeId(jobId, "job_id");
  return `staging/${jobId}/attempt-${attempt}`;
}

async function exists(path) {
  try {
    await stat(path);
    return true;
  } catch (error) {
    if (error.code === "ENOENT") return false;
    throw error;
  }
}

function appendEvent(manifest, eventType, payload, timestamp) {
  const sequence = manifest.events.length + 1;
  manifest.events.push({
    event_id: `${manifest.job_id}:${String(sequence).padStart(6, "0")}`,
    sequence,
    event_type: eventType,
    payload: payload ?? {},
    created_at: timestamp
  });
}

function assertTransition(from, to) {
  if (!allowedTransitions.has(from) || !allowedTransitions.get(from).has(to)) {
    throw new GenerationJobLedgerError(
      JOB_LEDGER_CODES.INVALID_STATE_TRANSITION,
      `Invalid generation job transition: ${from} -> ${to}`,
      { from, to }
    );
  }
}

function markCurrentStagingCleanable(manifest) {
  if (!manifest.staging.current_relative_path) return;
  if (!manifest.staging.cleanable_relative_paths.includes(manifest.staging.current_relative_path)) {
    manifest.staging.cleanable_relative_paths.push(manifest.staging.current_relative_path);
  }
}

function normalizeOutputs(outputs, ledgerRoot) {
  if (!Array.isArray(outputs) || outputs.length === 0) {
    throw new GenerationJobLedgerError(JOB_LEDGER_CODES.OUTPUT_HASH_REQUIRED, "At least one output hash is required");
  }
  const seen = new Set();
  return outputs.map((output) => {
    if (!output || typeof output !== "object") {
      throw new GenerationJobLedgerError(JOB_LEDGER_CODES.OUTPUT_HASH_REQUIRED, "Output record is required");
    }
    const relativePath = output.relative_path;
    safeJoin(ledgerRoot, relativePath);
    if (seen.has(relativePath)) {
      throw new GenerationJobLedgerError(JOB_LEDGER_CODES.OUTPUT_HASH_REQUIRED, `Duplicate output path: ${relativePath}`);
    }
    seen.add(relativePath);
    if (typeof output.sha256 !== "string" || !/^[a-f0-9]{64}$/u.test(output.sha256)) {
      throw new GenerationJobLedgerError(JOB_LEDGER_CODES.OUTPUT_HASH_REQUIRED, `Output hash is required: ${relativePath}`);
    }
    if (!Number.isSafeInteger(output.bytes) || output.bytes <= 0) {
      throw new GenerationJobLedgerError(JOB_LEDGER_CODES.OUTPUT_HASH_REQUIRED, `Output byte size is required: ${relativePath}`);
    }
    return {
      relative_path: relativePath,
      sha256: output.sha256,
      bytes: output.bytes,
      role: output.role ?? "candidate",
      media_type: output.media_type ?? "audio/wav"
    };
  });
}

function validateManifest(manifest) {
  if (!manifest || typeof manifest !== "object") {
    throw new GenerationJobLedgerError(JOB_LEDGER_CODES.INVALID_MANIFEST, "Generation job manifest must be an object");
  }
  if (manifest.schema_version !== GENERATION_JOB_MANIFEST_VERSION) {
    throw new GenerationJobLedgerError(JOB_LEDGER_CODES.INVALID_MANIFEST, "Unsupported generation job manifest version");
  }
  assertSafeId(manifest.job_id, "job_id");
  if (!manifest.project_id || typeof manifest.project_id !== "string") {
    throw new GenerationJobLedgerError(JOB_LEDGER_CODES.INVALID_MANIFEST, "project_id is required");
  }
  if (!Object.values(JOB_STATES).includes(manifest.state)) {
    throw new GenerationJobLedgerError(JOB_LEDGER_CODES.INVALID_MANIFEST, `Invalid generation job state: ${manifest.state}`);
  }
  if (!Number.isSafeInteger(manifest.attempt) || manifest.attempt < 1) {
    throw new GenerationJobLedgerError(JOB_LEDGER_CODES.INVALID_MANIFEST, "attempt must be a positive integer");
  }
  if (!manifest.staging || typeof manifest.staging !== "object" || !Array.isArray(manifest.staging.cleanable_relative_paths)) {
    throw new GenerationJobLedgerError(JOB_LEDGER_CODES.INVALID_MANIFEST, "staging manifest is invalid");
  }
  if (!manifest.provenance || !isSha256(manifest.provenance.input_sha256) || !isSha256(manifest.provenance.normalized_input_sha256)) {
    throw new GenerationJobLedgerError(JOB_LEDGER_CODES.INVALID_MANIFEST, "provenance input hashes are required");
  }
  if (manifest.provenance.output_sha256 !== null && !isSha256(manifest.provenance.output_sha256)) {
    throw new GenerationJobLedgerError(JOB_LEDGER_CODES.INVALID_MANIFEST, "provenance output hash is invalid");
  }
  if (!Array.isArray(manifest.events) || manifest.events.length === 0) {
    throw new GenerationJobLedgerError(JOB_LEDGER_CODES.INVALID_MANIFEST, "at least one job event is required");
  }
  return manifest;
}

function isSha256(value) {
  return typeof value === "string" && /^[a-f0-9]{64}$/u.test(value);
}

function unique(items) {
  return [...new Set(items)];
}
