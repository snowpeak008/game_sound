import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const TASK_ID = "PX-070";
const DEFAULT_GATE_MANIFEST = ".project-evidence/tests/PX-069-acestep-source-development-gate/manifest.json";
const DEFAULT_QUEUE_PLAN = ".project-evidence/tests/PX-069-acestep-source-development-gate/generation-queue.source-stage.json";
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-070-acestep-generation-recovery";

export const PX070_STATUS_READY = "px070_acestep_generation_recovery_matrix_ready";
export const PX070_STATUS_BLOCKED = "px070_acestep_generation_recovery_blocked_no_queue";

export async function buildPx070AceStepGenerationRecoveryPack({
  projectRoot = REPO_ROOT,
  gateManifestPath = DEFAULT_GATE_MANIFEST,
  queuePlanPath = DEFAULT_QUEUE_PLAN,
  outputDir = DEFAULT_OUTPUT,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const outputRoot = resolveInput(root, outputDir);
  await mkdir(outputRoot, { recursive: true });

  const [gateManifest, queuePlan] = await Promise.all([
    readJsonWithHash(resolveInput(root, gateManifestPath)),
    readJsonWithHash(resolveInput(root, queuePlanPath))
  ]);
  const inventory = await collectActualRunInventory({ root, queuePlan: queuePlan.json });
  const policyCases = buildRecoveryPolicyCases();
  const recoveryMatrix = {
    schema_version: 1,
    task: TASK_ID,
    generated_at: now().toISOString(),
    source_gate: {
      gate_manifest_path: toProjectPath(root, resolveInput(root, gateManifestPath)),
      gate_manifest_sha256: gateManifest.sha256,
      queue_plan_path: toProjectPath(root, resolveInput(root, queuePlanPath)),
      queue_plan_sha256: queuePlan.sha256,
      source_development_generation_allowed: gateManifest.json?.summary?.source_development_generation_allowed === true
    },
    actual_run_inventory: inventory,
    recovery_policy_cases: policyCases,
    log_policy: {
      full_stdout_copied: false,
      full_stderr_copied: false,
      copied_fields: [
        "seed",
        "stage",
        "state",
        "failure_code",
        "recommended_action",
        "elapsed_ms",
        "score",
        "rtf",
        "max_cuda_reserved_bytes"
      ]
    },
    boundaries: sourceBoundaries()
  };
  const matrixPath = join(outputRoot, "recovery-matrix.json");
  await writeJson(matrixPath, recoveryMatrix);

  const status = queuePlan.json?.queue_items?.length > 0 ? PX070_STATUS_READY : PX070_STATUS_BLOCKED;
  const manifest = {
    schema_version: 1,
    task: TASK_ID,
    status,
    generated_at: now().toISOString(),
    source: {
      gate_manifest_path: toProjectPath(root, resolveInput(root, gateManifestPath)),
      gate_manifest_sha256: gateManifest.sha256,
      queue_plan_path: toProjectPath(root, resolveInput(root, queuePlanPath)),
      queue_plan_sha256: queuePlan.sha256
    },
    recovery_matrix: {
      output_path: toProjectPath(root, matrixPath),
      sha256: sha256Json(recoveryMatrix),
      policy_case_count: policyCases.length
    },
    summary: {
      queue_item_count: queuePlan.json?.queue_items?.length ?? 0,
      actual_run_manifest_count: inventory.batch_runs.length,
      preset_manifest_count: inventory.preset_runs.length,
      candidate_count: inventory.summary.candidate_count,
      ready_candidate_count: inventory.summary.ready_candidate_count,
      failed_or_incomplete_candidate_count: inventory.summary.failed_or_incomplete_candidate_count,
      retry_generation_candidate_count: inventory.summary.retry_generation_candidate_count,
      reprocess_candidate_count: inventory.summary.reprocess_candidate_count,
      qa_rerun_candidate_count: inventory.summary.qa_rerun_candidate_count,
      hard_block_candidate_count: inventory.summary.hard_block_candidate_count,
      active_model_inference_run_by_this_task: false,
      final_quality_claim: false,
      provider_green: false
    },
    boundaries: sourceBoundaries()
  };
  await writeJson(join(outputRoot, "manifest.json"), manifest);
  await writeFile(join(outputRoot, "README.md"), buildReadme(manifest), "utf8");
  return manifest;
}

export async function collectActualRunInventory({ root, queuePlan }) {
  const outputRoots = unique((queuePlan.queue_items ?? []).map((item) => item.output_root).filter(Boolean));
  const batchRuns = [];
  const presetRuns = [];
  const candidates = [];
  const issues = [];

  for (const outputRoot of outputRoots) {
    const batchManifestPath = join(resolveInput(root, outputRoot), "manifest.json");
    const batch = await readOptionalJsonWithHash(batchManifestPath);
    if (!batch.exists) {
      issues.push({
        kind: "batch_manifest_missing",
        output_root: toProjectPath(root, resolveInput(root, outputRoot)),
        recommended_action: "run_or_rerun_queue_item_after_source_development_gate"
      });
      continue;
    }
    batchRuns.push({
      task: batch.json.task ?? null,
      status: batch.json.status ?? null,
      output_root: toProjectPath(root, resolveInput(root, outputRoot)),
      manifest_path: toProjectPath(root, batchManifestPath),
      manifest_sha256: batch.sha256,
      run_count: batch.json.runs?.length ?? 0
    });

    for (const run of batch.json.runs ?? []) {
      const presetManifestPath = resolveInput(root, run.manifest_path);
      const preset = await readOptionalJsonWithHash(presetManifestPath);
      if (!preset.exists) {
        issues.push({
          kind: "preset_manifest_missing",
          preset_id: run.preset_id ?? null,
          manifest_path: toProjectPath(root, presetManifestPath),
          recommended_action: "quarantine_preset_staging_and_rerun_queue_item"
        });
        continue;
      }
      const presetSummary = {
        preset_id: preset.json.id ?? run.preset_id ?? null,
        status: preset.json.status ?? null,
        title: preset.json.title ?? null,
        manifest_path: toProjectPath(root, presetManifestPath),
        manifest_sha256: preset.sha256,
        selected_seed: preset.json.selected_seed ?? null,
        candidate_count: preset.json.candidates?.length ?? 0
      };
      presetRuns.push(presetSummary);
      for (const candidate of preset.json.candidates ?? []) {
        const classification = classifyAceStepCandidate(candidate);
        candidates.push({
          candidate_id: safePathPart(`${presetSummary.preset_id ?? "preset"}-seed-${candidate.seed ?? "unknown"}`),
          preset_id: presetSummary.preset_id,
          seed: candidate.seed ?? null,
          selected: preset.json.selected_seed === candidate.seed,
          run_root: candidate.run_root ? toProjectPath(root, resolveInput(root, candidate.run_root)) : null,
          state: classification.state,
          failure_code: classification.failure_code,
          failure_stage: classification.failure_stage,
          recommended_action: classification.recommended_action,
          retry_allowed: classification.retry_allowed,
          destructive_cleanup_required: classification.destructive_cleanup_required,
          has_raw_audio: Boolean(candidate.raw_audio),
          has_normalized_audio: Boolean(candidate.normalized_audio),
          has_qa: Boolean(candidate.qa),
          generation_elapsed_ms: finiteOrNull(candidate.generation?.elapsed_ms),
          normalization_elapsed_ms: finiteOrNull(candidate.normalization?.elapsed_ms),
          qa_elapsed_ms: finiteOrNull(candidate.qa_run?.elapsed_ms),
          score: finiteOrNull(candidate.score),
          rtf: finiteOrNull(candidate.metrics?.rtf),
          max_cuda_reserved_bytes: finiteOrNull(candidate.metrics?.max_cuda_reserved_bytes),
          final_quality_claim: false,
          provider_green: false
        });
      }
    }
  }

  return {
    batch_runs: batchRuns,
    preset_runs: presetRuns,
    candidates,
    issues,
    summary: summarizeCandidates(candidates)
  };
}

export function classifyAceStepCandidate(candidate = {}) {
  if (candidate.generation?.ok !== true) {
    const code = candidate.generation?.code ?? null;
    const text = diagnosticText(candidate.generation);
    if (code === 124 || /MUSIC_RUNTIME_TIMEOUT|timed? out|timeout/iu.test(text)) {
      return recovery("generation_failed", "music_runtime_timeout", "generation", "retry_same_seed_once_after_clean_staging", true, false);
    }
    if (/CUDA out of memory|out of memory|\bOOM\b|vram/iu.test(text)) {
      return recovery("generation_failed", "music_oom_or_vram_pressure", "generation", "retry_serial_with_lower_resource_profile", true, false);
    }
    if (/cancelled|canceled|aborted|MUSIC_PROVIDER_CANCELLED/iu.test(text)) {
      return recovery("generation_cancelled", "music_generation_cancelled", "generation", "mark_cancelled_no_auto_retry", false, false);
    }
    if (/MUSIC_ASSET_MISSING|Required ACE-Step files are missing|No such file|not found/iu.test(text)) {
      return recovery("hard_blocked", "modelpack_or_runtime_asset_missing", "generation", "block_until_modelpack_probe_passes", false, false);
    }
    if (/MUSIC_CUDA_UNAVAILABLE|cuda\.is_available\(\).*false|cuda unavailable|no cuda/iu.test(text)) {
      return recovery("hard_blocked", "cuda_unavailable", "generation", "block_until_gpu_available", false, false);
    }
    return recovery("generation_failed", "music_generation_failed_unknown", "generation", "quarantine_staging_and_manual_diagnosis", false, false);
  }

  if (!candidate.raw_audio) {
    return recovery("incomplete", "raw_audio_missing_after_generation", "generation", "quarantine_staging_and_retry_generation", true, false);
  }
  if (candidate.normalization?.ok !== true) {
    return recovery("postprocess_failed", "normalization_failed", "normalization", "reprocess_from_raw_audio_after_clean_staging", true, false);
  }
  if (!candidate.normalized_audio) {
    return recovery("postprocess_failed", "normalized_audio_missing", "normalization", "reprocess_from_raw_audio_after_clean_staging", true, false);
  }
  if (candidate.qa_run?.ok !== true || !candidate.qa) {
    return recovery("qa_failed", "machine_qa_missing_or_failed", "qa", "rerun_machine_qa_from_normalized_audio", true, false);
  }
  if (!Number.isFinite(Number(candidate.score))) {
    return recovery("qa_failed", "candidate_score_missing", "qa", "rerun_machine_qa_from_normalized_audio", true, false);
  }
  return recovery("ready_for_screening", null, null, "no_recovery_needed_continue_screening", false, false);
}

export function buildRecoveryPolicyCases() {
  return [
    policyCase("timeout", { generation: { ok: false, code: 124, message: "MUSIC_RUNTIME_TIMEOUT" } }),
    policyCase("oom", { generation: { ok: false, stderr: "CUDA out of memory while decoding" } }),
    policyCase("cancelled", { generation: { ok: false, message: "cancelled by user" } }),
    policyCase("modelpack_missing", { generation: { ok: false, message: "MUSIC_ASSET_MISSING Required ACE-Step files are missing" } }),
    policyCase("cuda_unavailable", { generation: { ok: false, message: "MUSIC_CUDA_UNAVAILABLE torch.cuda.is_available() returned false" } }),
    policyCase("raw_audio_missing", { generation: { ok: true } }),
    policyCase("normalization_failed", { generation: { ok: true }, raw_audio: { path: "raw.wav" }, normalization: { ok: false } }),
    policyCase("normalized_audio_missing", { generation: { ok: true }, raw_audio: { path: "raw.wav" }, normalization: { ok: true } }),
    policyCase("qa_failed", {
      generation: { ok: true },
      raw_audio: { path: "raw.wav" },
      normalization: { ok: true },
      normalized_audio: { path: "normalized.wav" },
      qa_run: { ok: false }
    }),
    policyCase("ready", {
      generation: { ok: true },
      raw_audio: { path: "raw.wav" },
      normalization: { ok: true },
      normalized_audio: { path: "normalized.wav" },
      qa_run: { ok: true },
      qa: { source: { sample_rate_hz: 48000 } },
      score: 99
    })
  ];
}

function policyCase(caseId, candidate) {
  const classification = classifyAceStepCandidate(candidate);
  return {
    case_id: caseId,
    state: classification.state,
    failure_code: classification.failure_code,
    failure_stage: classification.failure_stage,
    recommended_action: classification.recommended_action,
    retry_allowed: classification.retry_allowed
  };
}

function recovery(state, failureCode, failureStage, recommendedAction, retryAllowed, destructiveCleanupRequired) {
  return {
    state,
    failure_code: failureCode,
    failure_stage: failureStage,
    recommended_action: recommendedAction,
    retry_allowed: retryAllowed,
    destructive_cleanup_required: destructiveCleanupRequired
  };
}

function summarizeCandidates(candidates) {
  return {
    candidate_count: candidates.length,
    ready_candidate_count: candidates.filter((candidate) => candidate.state === "ready_for_screening").length,
    failed_or_incomplete_candidate_count: candidates.filter((candidate) => candidate.state !== "ready_for_screening").length,
    retry_generation_candidate_count: candidates.filter((candidate) =>
      ["retry_same_seed_once_after_clean_staging", "retry_serial_with_lower_resource_profile", "quarantine_staging_and_retry_generation"].includes(
        candidate.recommended_action
      )
    ).length,
    reprocess_candidate_count: candidates.filter((candidate) => candidate.recommended_action === "reprocess_from_raw_audio_after_clean_staging").length,
    qa_rerun_candidate_count: candidates.filter((candidate) => candidate.recommended_action === "rerun_machine_qa_from_normalized_audio").length,
    hard_block_candidate_count: candidates.filter((candidate) => candidate.state === "hard_blocked").length
  };
}

function sourceBoundaries() {
  return {
    local_offline_source_development: true,
    active_model_inference_run_by_this_task: false,
    recovery_matrix_only: true,
    worker_spawned: false,
    ffmpeg_invoked: false,
    network_required: false,
    audio_files_modified: false,
    staging_deleted: false,
    full_stdout_copied: false,
    full_stderr_copied: false,
    final_quality_claim: false,
    can_replace_mg003: false,
    provider_green: false,
    release_line_deferred: true
  };
}

function diagnosticText(value = {}) {
  return [value.code, value.message, value.stderr, value.stdout].filter(Boolean).join("\n").slice(0, 8192);
}

function buildReadme(manifest) {
  return `# PX-070 ACE-Step Generation Recovery

Status: \`${manifest.status}\`

PX-070 summarizes existing ACE-Step source-development generation attempts and
records deterministic recovery actions for timeout, OOM, cancellation,
ModelPack/runtime missing, CUDA unavailable, normalization failure, missing
normalized WAV and machine-QA failure.

Actual candidates: \`${manifest.summary.candidate_count}\`
Ready candidates: \`${manifest.summary.ready_candidate_count}\`
Failed or incomplete candidates: \`${manifest.summary.failed_or_incomplete_candidate_count}\`

No model inference, audio rewrite, staging cleanup, FFmpeg invocation or network
call is performed by this task.
`;
}

function resolveInput(root, input) {
  return isAbsolute(input) ? resolve(input) : resolve(root, input);
}

async function readJsonWithHash(path) {
  const raw = await readFile(path, "utf8");
  return { exists: true, json: JSON.parse(raw), sha256: sha256Text(raw) };
}

async function readOptionalJsonWithHash(path) {
  try {
    return await readJsonWithHash(path);
  } catch (error) {
    if (error?.code === "ENOENT") return { exists: false, json: null, sha256: null };
    throw error;
  }
}

async function writeJson(path, value) {
  await writeFile(path, JSON.stringify(value, null, 2) + "\n", "utf8");
}

function sha256Json(value) {
  return sha256Text(JSON.stringify(value, null, 2) + "\n");
}

function sha256Text(text) {
  return createHash("sha256").update(text, "utf8").digest("hex");
}

function unique(values) {
  return [...new Set(values.map(String))].sort();
}

function finiteOrNull(value) {
  const number = Number(value);
  return Number.isFinite(number) ? number : null;
}

function safePathPart(value) {
  return String(value)
    .toLowerCase()
    .replace(/[^a-z0-9._-]+/gu, "-")
    .replace(/[._-]{2,}/gu, (match) => match[0])
    .replace(/^[._-]+|[._-]+$/gu, "")
    .slice(0, 128) || "candidate";
}

function toProjectPath(root, absolutePath) {
  return relative(root, absolutePath).replaceAll("\\", "/");
}

function parseArgs(argv) {
  const args = {};
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--gate") args.gateManifestPath = argv[++index];
    else if (arg === "--queue") args.queuePlanPath = argv[++index];
    else if (arg === "--output") args.outputDir = argv[++index];
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return args;
}

async function main() {
  const manifest = await buildPx070AceStepGenerationRecoveryPack(parseArgs(process.argv.slice(2)));
  console.log(JSON.stringify({ status: manifest.status, summary: manifest.summary }, null, 2));
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
