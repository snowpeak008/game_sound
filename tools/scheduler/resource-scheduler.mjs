export const SCHEDULER_CODES = Object.freeze({
  CANCELLED: "JOB_CANCELLED",
  CAPABILITY_UNAVAILABLE: "CAPABILITY_UNAVAILABLE",
  PROJECT_CLOSED: "PROJECT_CLOSED",
  PROVIDER_SWITCH_BLOCKED: "PROVIDER_SWITCH_BLOCKED",
  RESOURCE_BUDGET_EXCEEDED: "RESOURCE_BUDGET_EXCEEDED"
});

export class ResourceSchedulerError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "ResourceSchedulerError";
    this.code = code;
    this.details = details;
  }
}

function normalizeEstimate(estimate = {}) {
  return {
    cpu_slots: Math.max(0, Math.trunc(estimate.cpu_slots ?? 1)),
    gpu_slots: Math.max(0, Math.trunc(estimate.gpu_slots ?? (estimate.vram_mib > 0 ? 1 : 0))),
    ram_mib: Math.max(0, Math.trunc(estimate.ram_mib ?? 0)),
    vram_mib: Math.max(0, Math.trunc(estimate.vram_mib ?? 0)),
    exclusive_worker: estimate.exclusive_worker === true
  };
}

function defaultCapacity(capacity = {}) {
  return {
    cpu_slots: Math.max(1, Math.trunc(capacity.cpu_slots ?? 2)),
    gpu_slots: Math.max(0, Math.trunc(capacity.gpu_slots ?? 1)),
    ram_mib: Math.max(1, Math.trunc(capacity.ram_mib ?? 16384)),
    vram_mib: Math.max(0, Math.trunc(capacity.vram_mib ?? 8192))
  };
}

function clone(value) {
  return structuredClone(value);
}

export function estimateProviderResources({ task, duration_ms = 0, candidate_count = 1, provider_kind = "fake" } = {}) {
  const candidates = Math.max(1, Math.trunc(candidate_count));
  if (provider_kind === "music") {
    const minutes = Math.max(1, Math.ceil(duration_ms / 60000));
    return normalizeEstimate({
      cpu_slots: 1,
      gpu_slots: 1,
      ram_mib: 8192 + 512 * candidates,
      vram_mib: 6144 + 512 * minutes,
      exclusive_worker: true
    });
  }
  if (provider_kind === "tts") {
    return normalizeEstimate({ cpu_slots: 1, gpu_slots: 0, ram_mib: 2048 + 128 * candidates, vram_mib: 0 });
  }
  if (task === "peak-cache" || task === "render") {
    return normalizeEstimate({ cpu_slots: 1, gpu_slots: 0, ram_mib: 1024, vram_mib: 0 });
  }
  return normalizeEstimate({ cpu_slots: 1, gpu_slots: 0, ram_mib: 512, vram_mib: 0 });
}

export class ResourceScheduler {
  constructor({ capacity = {} } = {}) {
    this.capacity = defaultCapacity(capacity);
    this.jobs = new Map();
    this.queue = [];
    this.activeLeases = new Map();
    this.sequence = 0;
  }

  snapshot() {
    return {
      capacity: clone(this.capacity),
      queued: this.queue.map((jobId) => clone(this.jobs.get(jobId))),
      running: [...this.jobs.values()].filter((job) => job.state === "running").map(clone),
      jobs: [...this.jobs.values()].map(clone),
      active_leases: [...this.activeLeases.values()].map(clone),
      usage: this.currentUsage()
    };
  }

  currentUsage() {
    const usage = { cpu_slots: 0, gpu_slots: 0, ram_mib: 0, vram_mib: 0, exclusive_worker: false };
    for (const lease of this.activeLeases.values()) {
      usage.cpu_slots += lease.estimate.cpu_slots;
      usage.gpu_slots += lease.estimate.gpu_slots;
      usage.ram_mib += lease.estimate.ram_mib;
      usage.vram_mib += lease.estimate.vram_mib;
      usage.exclusive_worker ||= lease.estimate.exclusive_worker;
    }
    return usage;
  }

  job(jobId) {
    const job = this.jobs.get(jobId);
    return job ? clone(job) : null;
  }

  enqueue(input) {
    const estimate = normalizeEstimate(input.estimate);
    const job = {
      job_id: input.job_id,
      project_id: input.project_id,
      provider_id: input.provider_id,
      modelpack_ref: input.modelpack_ref ?? null,
      task: input.task ?? "unknown",
      priority: Math.trunc(input.priority ?? 0),
      estimate,
      state: "queued",
      result_code: null,
      failure: null,
      provider_switch_attempted: false,
      fallback_provider_id: null,
      queued_order: this.sequence++
    };
    if (!job.job_id || !job.project_id || !job.provider_id) throw new Error("job_id, project_id and provider_id are required");
    if (this.jobs.has(job.job_id)) throw new Error(`duplicate job_id: ${job.job_id}`);
    const impossible = this.impossibleReason(estimate);
    if (impossible) {
      job.state = "failed";
      job.result_code = SCHEDULER_CODES.RESOURCE_BUDGET_EXCEEDED;
      job.failure = impossible;
      this.jobs.set(job.job_id, job);
      return clone(job);
    }
    this.jobs.set(job.job_id, job);
    this.queue.push(job.job_id);
    this.sortQueue();
    this.dispatch();
    return clone(this.jobs.get(job.job_id));
  }

  sortQueue() {
    this.queue.sort((leftId, rightId) => {
      const left = this.jobs.get(leftId);
      const right = this.jobs.get(rightId);
      if (left.priority !== right.priority) return right.priority - left.priority;
      return left.queued_order - right.queued_order;
    });
  }

  impossibleReason(estimate) {
    if (estimate.cpu_slots > this.capacity.cpu_slots) return "cpu_slots exceeds scheduler capacity";
    if (estimate.gpu_slots > this.capacity.gpu_slots) return "gpu_slots exceeds scheduler capacity";
    if (estimate.ram_mib > this.capacity.ram_mib) return "ram_mib exceeds scheduler capacity";
    if (estimate.vram_mib > this.capacity.vram_mib) return "vram_mib exceeds scheduler capacity";
    return null;
  }

  canAcquire(estimate) {
    const usage = this.currentUsage();
    if (estimate.exclusive_worker && this.activeLeases.size > 0) return false;
    if (usage.exclusive_worker) return false;
    if (usage.cpu_slots + estimate.cpu_slots > this.capacity.cpu_slots) return false;
    if (usage.gpu_slots + estimate.gpu_slots > this.capacity.gpu_slots) return false;
    if (usage.ram_mib + estimate.ram_mib > this.capacity.ram_mib) return false;
    if (usage.vram_mib + estimate.vram_mib > this.capacity.vram_mib) return false;
    return true;
  }

  dispatch() {
    this.sortQueue();
    let started = 0;
    for (let index = 0; index < this.queue.length;) {
      const job = this.jobs.get(this.queue[index]);
      if (!job || job.state !== "queued") {
        this.queue.splice(index, 1);
        continue;
      }
      if (!this.canAcquire(job.estimate)) {
        index += 1;
        continue;
      }
      this.queue.splice(index, 1);
      this.acquire(job);
      started += 1;
    }
    return started;
  }

  acquire(job) {
    const lease = {
      lease_id: `lease-${job.job_id}-${this.sequence++}`,
      job_id: job.job_id,
      project_id: job.project_id,
      provider_id: job.provider_id,
      modelpack_ref: job.modelpack_ref,
      estimate: clone(job.estimate),
      acquired_order: this.sequence++
    };
    this.activeLeases.set(job.job_id, lease);
    job.state = "running";
    job.lease_id = lease.lease_id;
    job.started_order = lease.acquired_order;
  }

  release(jobId) {
    this.activeLeases.delete(jobId);
    this.dispatch();
  }

  complete(jobId, result = {}) {
    const job = this.jobs.get(jobId);
    if (!job || job.state !== "running") throw new ResourceSchedulerError(SCHEDULER_CODES.CAPABILITY_UNAVAILABLE, `job is not running: ${jobId}`);
    job.state = "succeeded";
    job.result = clone(result);
    job.result_code = "OK";
    this.release(jobId);
    return clone(job);
  }

  cancel(jobId, reason = SCHEDULER_CODES.CANCELLED) {
    const job = this.jobs.get(jobId);
    if (!job || ["succeeded", "failed", "cancelled"].includes(job.state)) return job ? clone(job) : null;
    job.state = "cancelled";
    job.result_code = reason;
    job.failure = reason;
    this.queue = this.queue.filter((id) => id !== jobId);
    this.release(jobId);
    return clone(job);
  }

  closeProject(projectId) {
    const cancelled = [];
    for (const job of this.jobs.values()) {
      if (job.project_id === projectId && (job.state === "queued" || job.state === "running")) {
        cancelled.push(this.cancel(job.job_id, SCHEDULER_CODES.PROJECT_CLOSED));
      }
    }
    return cancelled;
  }

  recordRuntimeFailure(jobId, failure = {}) {
    const job = this.jobs.get(jobId);
    if (!job || job.state !== "running") throw new ResourceSchedulerError(SCHEDULER_CODES.CAPABILITY_UNAVAILABLE, `job is not running: ${jobId}`);
    if (failure.suggested_provider_id && failure.suggested_provider_id !== job.provider_id) {
      job.provider_switch_attempted = true;
      job.fallback_provider_id = null;
    }
    job.state = "failed";
    job.result_code = failure.code === "OOM" ? SCHEDULER_CODES.RESOURCE_BUDGET_EXCEEDED : (failure.code ?? SCHEDULER_CODES.CAPABILITY_UNAVAILABLE);
    job.failure = {
      code: job.result_code,
      reason: failure.reason ?? failure.code ?? "runtime failure",
      provider_id: job.provider_id,
      modelpack_ref: job.modelpack_ref,
      suggested_provider_id_blocked: failure.suggested_provider_id && failure.suggested_provider_id !== job.provider_id
        ? failure.suggested_provider_id
        : null
    };
    this.release(jobId);
    return clone(job);
  }
}
