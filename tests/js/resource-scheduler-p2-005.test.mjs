import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import {
  estimateProviderResources,
  ResourceScheduler,
  SCHEDULER_CODES
} from "../../tools/scheduler/resource-scheduler.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const readText = async (path) => readFile(resolve(root, path), "utf8");

function gpuJob(jobId, priority = 0, projectId = "project-a") {
  return {
    job_id: jobId,
    project_id: projectId,
    provider_id: "bgm.ace_step_1_5",
    modelpack_ref: "fixture.music@1.0.0",
    task: "music",
    priority,
    estimate: { cpu_slots: 1, gpu_slots: 1, ram_mib: 4096, vram_mib: 4096, exclusive_worker: true }
  };
}

function cpuJob(jobId, projectId = "project-a") {
  return {
    job_id: jobId,
    project_id: projectId,
    provider_id: "sfx.internal_procedural_dsp",
    modelpack_ref: null,
    task: "render",
    priority: 0,
    estimate: { cpu_slots: 1, gpu_slots: 0, ram_mib: 512, vram_mib: 0 }
  };
}

test("P2-005 serializes GPU leases and starts higher-priority queued jobs first", () => {
  const scheduler = new ResourceScheduler({ capacity: { cpu_slots: 2, gpu_slots: 1, ram_mib: 16384, vram_mib: 8192 } });
  assert.equal(scheduler.enqueue(gpuJob("gpu-blocker", 0)).state, "running");
  assert.equal(scheduler.enqueue(gpuJob("gpu-low", 1)).state, "queued");
  assert.equal(scheduler.enqueue(gpuJob("gpu-high", 10)).state, "queued");

  let snapshot = scheduler.snapshot();
  assert.deepEqual(snapshot.running.map((job) => job.job_id), ["gpu-blocker"]);
  assert.deepEqual(snapshot.queued.map((job) => job.job_id), ["gpu-high", "gpu-low"]);

  scheduler.complete("gpu-blocker");
  snapshot = scheduler.snapshot();
  assert.deepEqual(snapshot.running.map((job) => job.job_id), ["gpu-high"]);
  assert.deepEqual(snapshot.queued.map((job) => job.job_id), ["gpu-low"]);
});

test("P2-005 allows bounded CPU parallelism and starts queued CPU work after cancellation", () => {
  const scheduler = new ResourceScheduler({ capacity: { cpu_slots: 2, gpu_slots: 0, ram_mib: 4096, vram_mib: 0 } });
  assert.equal(scheduler.enqueue(cpuJob("cpu-1")).state, "running");
  assert.equal(scheduler.enqueue(cpuJob("cpu-2")).state, "running");
  assert.equal(scheduler.enqueue(cpuJob("cpu-3")).state, "queued");

  scheduler.cancel("cpu-1");
  const snapshot = scheduler.snapshot();
  assert.equal(scheduler.job("cpu-1").state, "cancelled");
  assert.deepEqual(snapshot.running.map((job) => job.job_id).sort(), ["cpu-2", "cpu-3"]);
});

test("P2-005 fails impossible budgets and records OOM without silently switching provider", () => {
  const scheduler = new ResourceScheduler({ capacity: { cpu_slots: 2, gpu_slots: 1, ram_mib: 8192, vram_mib: 6144 } });
  const impossible = scheduler.enqueue({
    ...gpuJob("too-large"),
    estimate: { cpu_slots: 1, gpu_slots: 1, ram_mib: 4096, vram_mib: 8192, exclusive_worker: true }
  });
  assert.equal(impossible.state, "failed");
  assert.equal(impossible.result_code, SCHEDULER_CODES.RESOURCE_BUDGET_EXCEEDED);

  assert.equal(scheduler.enqueue(gpuJob("oom-job")).state, "running");
  const failed = scheduler.recordRuntimeFailure("oom-job", {
    code: "OOM",
    reason: "simulated worker OOM",
    suggested_provider_id: "bgm.other_provider"
  });
  assert.equal(failed.state, "failed");
  assert.equal(failed.result_code, SCHEDULER_CODES.RESOURCE_BUDGET_EXCEEDED);
  assert.equal(failed.provider_id, "bgm.ace_step_1_5");
  assert.equal(failed.fallback_provider_id, null);
  assert.equal(failed.provider_switch_attempted, true);
  assert.equal(failed.failure.suggested_provider_id_blocked, "bgm.other_provider");
});

test("P2-005 project close cancels only that project's queued and running jobs", () => {
  const scheduler = new ResourceScheduler({ capacity: { cpu_slots: 2, gpu_slots: 1, ram_mib: 16384, vram_mib: 8192 } });
  scheduler.enqueue(gpuJob("p1-running", 0, "project-1"));
  scheduler.enqueue(gpuJob("p1-queued", 0, "project-1"));
  scheduler.enqueue(gpuJob("p2-queued", 0, "project-2"));

  const cancelled = scheduler.closeProject("project-1");
  assert.deepEqual(cancelled.map((job) => job.job_id).sort(), ["p1-queued", "p1-running"]);
  assert.equal(scheduler.job("p1-running").result_code, SCHEDULER_CODES.PROJECT_CLOSED);
  assert.equal(scheduler.job("p1-queued").state, "cancelled");
  assert.equal(scheduler.job("p2-queued").state, "running");
});

test("P2-005 resource estimator declares GPU music and CPU render budgets", () => {
  const music = estimateProviderResources({ provider_kind: "music", duration_ms: 120000, candidate_count: 2 });
  assert.equal(music.gpu_slots, 1);
  assert.equal(music.exclusive_worker, true);
  assert.ok(music.vram_mib >= 6144);

  const render = estimateProviderResources({ task: "render" });
  assert.equal(render.gpu_slots, 0);
  assert.equal(render.cpu_slots, 1);
});

test("P2-005 scheduler source does not introduce provider fallback or process execution", async () => {
  const source = await readText("tools/scheduler/resource-scheduler.mjs");
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(source, /fallback_provider_id:\s*failure\.suggested_provider_id/u);
});
