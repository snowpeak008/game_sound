import assert from "node:assert/strict";
import { mkdtemp, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  describeOutputBytes,
  GenerationJobLedger,
  GenerationJobLedgerError,
  JOB_LEDGER_CODES,
  JOB_STATES,
  sha256Canonical,
  syncJobManifestToDerivedDb
} from "../../tools/jobs/generation-job-ledger.mjs";
import { openProjectDerivedDatabase } from "../../tools/project-document/project-derived-db.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const readText = async (path) => readFile(resolve(root, path), "utf8");
const readJson = async (path) => JSON.parse(await readText(path));
const projectDocument = await readJson("tests/fixtures/project-document/valid-minimal.json");
const fixedNow = () => new Date("2026-07-15T02:00:00.000Z");

async function withTempLedger(testBody) {
  const directory = await mkdtemp(join(tmpdir(), "music-job-ledger-p2-006-"));
  try {
    return await testBody({
      directory,
      ledgerRoot: join(directory, "ledger")
    });
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}

function baseJob(overrides = {}) {
  return {
    job_id: "job-p2-006-001",
    project_id: projectDocument.project_id,
    kind: "sfx",
    task: "sfx-generation",
    provider_id: "sfx.internal_procedural_dsp",
    modelpack_ref: null,
    prompt_version: "audio-brief-system.v1",
    prompt_sha256: "a".repeat(64),
    seed: 42,
    input: {
      schema_version: "1.0.0",
      kind: "sfx",
      user_intent: { prompt_text: "clear UI confirm tick" }
    },
    normalized_input: {
      schema_version: "1.0.0",
      kind: "sfx",
      user_intent: { prompt_text: "clear UI confirm tick" },
      delivery: { sample_rate_hz: 48000 }
    },
    parameters: { candidate_count: 3, duration_ms: 500 },
    ...overrides
  };
}

test("P2-006 records lifecycle states, events, provenance and output hashes", async () => {
  await withTempLedger(async ({ ledgerRoot }) => {
    const ledger = new GenerationJobLedger({ ledgerRoot, now: fixedNow, idFactory: () => "fixed-id" });
    const job = baseJob();
    let manifest = await ledger.enqueue(job);
    assert.equal(manifest.state, JOB_STATES.QUEUED);
    assert.equal(manifest.provenance.input_sha256, sha256Canonical(job.input));
    assert.equal(manifest.provenance.normalized_input_sha256, sha256Canonical(job.normalized_input));
    assert.equal(manifest.provenance.parameters_sha256, sha256Canonical(job.parameters));

    manifest = await ledger.markCapabilityCheck(job.job_id, { provider_ready: true });
    assert.equal(manifest.state, JOB_STATES.CAPABILITY_CHECK);
    manifest = await ledger.markRunning(job.job_id, { lease_id: "lease-1" });
    assert.equal(manifest.state, JOB_STATES.RUNNING);
    manifest = await ledger.markValidating(job.job_id, { validator: "audio-contract-v1" });
    assert.equal(manifest.state, JOB_STATES.VALIDATING);

    const output = describeOutputBytes({
      relative_path: "generated/sfx/job-p2-006-001/take-001.wav",
      bytes: Buffer.from("fake 48k wav candidate")
    });
    manifest = await ledger.succeed(job.job_id, { outputs: [output] });

    assert.equal(manifest.state, JOB_STATES.SUCCEEDED);
    assert.equal(manifest.recoverable, false);
    assert.match(manifest.provenance.output_sha256, /^[a-f0-9]{64}$/u);
    assert.deepEqual(manifest.provenance.output_hashes, [
      {
        relative_path: output.relative_path,
        sha256: output.sha256,
        bytes: output.bytes,
        role: "candidate"
      }
    ]);
    assert.deepEqual(manifest.events.map((event) => event.event_type), [
      "queued",
      "capability_check",
      "running",
      "validating",
      "succeeded"
    ]);
  });
});

test("P2-006 recovers active jobs as interrupted and requires explicit retry", async () => {
  await withTempLedger(async ({ ledgerRoot }) => {
    const ledger = new GenerationJobLedger({ ledgerRoot, now: fixedNow, idFactory: () => "fixed-id" });
    const job = baseJob({ job_id: "job-crash-recover" });
    await ledger.enqueue(job);
    await ledger.markCapabilityCheck(job.job_id);
    await ledger.markRunning(job.job_id);

    const recovered = await new GenerationJobLedger({ ledgerRoot, now: fixedNow, idFactory: () => "retry-id" }).recoverOnStartup();
    assert.equal(recovered.length, 1);
    assert.equal(recovered[0].state, JOB_STATES.INTERRUPTED);
    assert.equal(recovered[0].result_code, JOB_LEDGER_CODES.INTERRUPTED);
    assert.equal(recovered[0].recoverable, true);
    assert.deepEqual(recovered[0].staging.cleanable_relative_paths, ["staging/job-crash-recover/attempt-1"]);

    const retried = await ledger.retryInterrupted(job.job_id, { actor: "operator", reason: "resume after crash" });
    assert.equal(retried.state, JOB_STATES.QUEUED);
    assert.equal(retried.attempt, 2);
    assert.equal(retried.result_code, null);
    assert.equal(retried.staging.current_relative_path, "staging/job-crash-recover/attempt-2");
    assert.deepEqual(retried.events.map((event) => event.event_type).slice(-2), ["retry_requested", "queued"]);
  });
});

test("P2-006 blocks retry unless the job is interrupted", async () => {
  await withTempLedger(async ({ ledgerRoot }) => {
    const ledger = new GenerationJobLedger({ ledgerRoot, now: fixedNow });
    const queued = await ledger.enqueue(baseJob({ job_id: "job-no-retry-queued" }));
    assert.equal(queued.state, JOB_STATES.QUEUED);

    await assert.rejects(
      () => ledger.retryInterrupted(queued.job_id),
      (error) =>
        error instanceof GenerationJobLedgerError &&
        error.code === JOB_LEDGER_CODES.RETRY_NOT_ALLOWED &&
        error.details.state === JOB_STATES.QUEUED
    );
  });
});

test("P2-006 refuses success without complete output hashes", async () => {
  await withTempLedger(async ({ ledgerRoot }) => {
    const ledger = new GenerationJobLedger({ ledgerRoot, now: fixedNow });
    const job = baseJob({ job_id: "job-output-required" });
    await ledger.enqueue(job);
    await ledger.markRunning(job.job_id);
    await ledger.markValidating(job.job_id);

    await assert.rejects(
      () => ledger.succeed(job.job_id, { outputs: [] }),
      (error) => error instanceof GenerationJobLedgerError && error.code === JOB_LEDGER_CODES.OUTPUT_HASH_REQUIRED
    );
    await assert.rejects(
      () =>
        ledger.succeed(job.job_id, {
          outputs: [{ relative_path: "../escape.wav", sha256: "f".repeat(64), bytes: 12 }]
        }),
      (error) => error instanceof GenerationJobLedgerError && error.code === JOB_LEDGER_CODES.PATH_TRAVERSAL_BLOCKED
    );
  });
});

test("P2-006 cancels jobs and moves cleanable staging into ledger trash", async () => {
  await withTempLedger(async ({ ledgerRoot }) => {
    const ledger = new GenerationJobLedger({ ledgerRoot, now: fixedNow, idFactory: () => "trash-id" });
    const job = baseJob({ job_id: "job-clean-stage" });
    await ledger.enqueue(job);
    const stageFile = join(ledgerRoot, "staging", "job-clean-stage", "attempt-1", "partial.wav");
    await writeFile(stageFile, "partial output", "utf8");

    const cancelled = await ledger.cancel(job.job_id, "operator_cancelled");
    assert.equal(cancelled.state, JOB_STATES.CANCELLED);
    assert.deepEqual(cancelled.staging.cleanable_relative_paths, ["staging/job-clean-stage/attempt-1"]);

    const cleanup = await ledger.cleanupStaging(job.job_id);
    assert.equal(cleanup.moved.length, 1);
    await assert.rejects(() => stat(join(ledgerRoot, "staging", "job-clean-stage", "attempt-1")));
    const moved = await stat(join(ledgerRoot, cleanup.moved[0].to));
    assert.equal(moved.isDirectory(), true);
    assert.deepEqual(cleanup.manifest.staging.cleanable_relative_paths, []);
    assert.equal(cleanup.manifest.events.at(-1).event_type, "staging_cleaned");
  });
});

test("P2-006 replays job manifest events into existing derived DB job history", async () => {
  await withTempLedger(async ({ directory, ledgerRoot }) => {
    const ledger = new GenerationJobLedger({ ledgerRoot, now: fixedNow });
    const job = baseJob({ job_id: "job-derived-sync" });
    await ledger.enqueue(job);
    await ledger.markRunning(job.job_id);
    await ledger.markValidating(job.job_id);
    const manifest = await ledger.succeed(job.job_id, {
      outputs: [
        describeOutputBytes({
          relative_path: "generated/sfx/job-derived-sync/take-001.wav",
          bytes: "candidate"
        })
      ]
    });

    const db = await openProjectDerivedDatabase({ dbPath: join(directory, "derived.sqlite3"), now: fixedNow });
    try {
      syncJobManifestToDerivedDb(db, manifest);
      const events = db.listJobEvents(job.job_id);
      assert.deepEqual(events.map((event) => event.event_type), ["queued", "running", "validating", "succeeded"]);
      const lastPayload = JSON.parse(events.at(-1).payload_json);
      assert.equal(lastPayload.provenance.input_sha256, manifest.provenance.input_sha256);
      assert.equal(lastPayload.provenance.output_sha256, manifest.provenance.output_sha256);
      assert.equal(lastPayload.state, JOB_STATES.SUCCEEDED);
    } finally {
      db.close();
    }
  });
});

test("P2-006 job ledger source does not execute workers or use network calls", async () => {
  const source = await readText("tools/jobs/generation-job-ledger.mjs");
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
});
