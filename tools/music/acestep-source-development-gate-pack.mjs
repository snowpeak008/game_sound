import { createHash } from "node:crypto";
import { access, mkdir, readFile, stat, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const TASK_ID = "PX-069";
const DEFAULT_QUALITY_PLAN = ".project-evidence/tests/PX-043-quality-iteration/quality-iteration-plan.json";
const DEFAULT_SOURCE_REVIEW = "tools/music/vocal_quality_reviews/px-048-user-source-review.zh.json";
const DEFAULT_PROVIDER_ADMISSION = ".project-evidence/tests/PX-068-acestep-provider-admission/manifest.json";
const DEFAULT_VOCAL_BATCH = ".project-evidence/tests/PX-044-vocal-optimization-batch/manifest.json";
const DEFAULT_INSTRUMENTAL_BATCH = ".project-evidence/tests/PX-050-instrumental-quality-batch/manifest.json";
const DEFAULT_RUNNER = "tools/music/run-vocal-quality-pack.mjs";
const DEFAULT_RUNTIME_PYTHON = "offline-cache/ACE-Step-1.5-v0.1.8/.venv/Scripts/python.exe";
const DEFAULT_MODEL_ROOT = "offline-cache/models/ACE-Step1.5/19671f406d603126926c1b7e2adc169acbcade22";
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-069-acestep-source-development-gate";

export const PX069_STATUS_READY = "px069_source_development_generation_gate_ready";
export const PX069_STATUS_BLOCKED = "px069_source_development_generation_gate_blocked";

export async function buildPx069AceStepSourceDevelopmentGatePack({
  projectRoot = REPO_ROOT,
  qualityPlanPath = DEFAULT_QUALITY_PLAN,
  sourceReviewPath = DEFAULT_SOURCE_REVIEW,
  providerAdmissionPath = DEFAULT_PROVIDER_ADMISSION,
  vocalBatchManifestPath = DEFAULT_VOCAL_BATCH,
  instrumentalBatchManifestPath = DEFAULT_INSTRUMENTAL_BATCH,
  runnerPath = DEFAULT_RUNNER,
  runtimePythonPath = DEFAULT_RUNTIME_PYTHON,
  modelRootPath = DEFAULT_MODEL_ROOT,
  outputDir = DEFAULT_OUTPUT,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const outputRoot = resolveInput(root, outputDir);
  await mkdir(outputRoot, { recursive: true });

  const [qualityPlan, sourceReview, providerAdmission, vocalBatch, instrumentalBatch, runner] = await Promise.all([
    readJsonWithHash(resolveInput(root, qualityPlanPath)),
    readJsonWithHash(resolveInput(root, sourceReviewPath)),
    readJsonWithHash(resolveInput(root, providerAdmissionPath)),
    readOptionalJsonWithHash(resolveInput(root, vocalBatchManifestPath)),
    readOptionalJsonWithHash(resolveInput(root, instrumentalBatchManifestPath)),
    readTextWithHash(resolveInput(root, runnerPath))
  ]);

  const modelCacheProbe = await probeLocalRuntime({
    root,
    runtimePythonPath,
    modelRootPath,
    runnerPath
  });
  const scope = classifySourceDevelopmentScope({
    sourceReview: sourceReview.json,
    providerAdmission: providerAdmission.json,
    qualityPlan: qualityPlan.json
  });
  const queueItems = [
    ...queueItemsFromBatch({
      root,
      batch: vocalBatch.json,
      batchHash: vocalBatch.sha256,
      fallbackOutputRoot: ".project-evidence/tests/PX-044-vocal-optimization-batch/generated",
      kind: "vocal_music"
    }),
    ...queueItemsFromBatch({
      root,
      batch: instrumentalBatch.json,
      batchHash: instrumentalBatch.sha256,
      fallbackOutputRoot: ".project-evidence/tests/PX-050-instrumental-quality-batch/generated",
      kind: "instrumental_music"
    })
  ].map((item) => ({
    ...item,
    allowed_to_queue_for_source_development: scope.allowed,
    executable_on_this_machine_now: scope.allowed && modelCacheProbe.ready,
    manual_listening_required_after_generation: true,
    final_quality_claim: false,
    provider_green: false
  }));

  const queuePlan = {
    schema_version: 1,
    task: TASK_ID,
    generated_at: now().toISOString(),
    provider_id: "bgm.ace_step_1_5",
    source_development_scope: scope,
    model_cache_probe: modelCacheProbe,
    queue_policy: {
      max_runtime_seconds_per_seed: 1800,
      no_cloud_fallback: true,
      offline_environment_required: true,
      allow_existing_runner: true,
      require_machine_qa_after_generation: true,
      require_human_listening_after_generation: true,
      stop_before_final_quality_claim: true
    },
    queue_items: queueItems
  };
  const queuePath = join(outputRoot, "generation-queue.source-stage.json");
  await writeJson(queuePath, queuePlan);

  const manifest = {
    schema_version: 1,
    task: TASK_ID,
    status: scope.allowed ? PX069_STATUS_READY : PX069_STATUS_BLOCKED,
    generated_at: now().toISOString(),
    source: {
      quality_plan_path: toProjectPath(root, resolveInput(root, qualityPlanPath)),
      quality_plan_sha256: qualityPlan.sha256,
      source_review_path: toProjectPath(root, resolveInput(root, sourceReviewPath)),
      source_review_sha256: sourceReview.sha256,
      provider_admission_path: toProjectPath(root, resolveInput(root, providerAdmissionPath)),
      provider_admission_sha256: providerAdmission.sha256,
      vocal_batch_manifest_path: toProjectPath(root, resolveInput(root, vocalBatchManifestPath)),
      vocal_batch_manifest_sha256: vocalBatch.sha256,
      vocal_batch_present: vocalBatch.exists,
      instrumental_batch_manifest_path: toProjectPath(root, resolveInput(root, instrumentalBatchManifestPath)),
      instrumental_batch_manifest_sha256: instrumentalBatch.sha256,
      instrumental_batch_present: instrumentalBatch.exists,
      runner_path: toProjectPath(root, resolveInput(root, runnerPath)),
      runner_sha256: runner.sha256
    },
    gate: {
      source_development_generation_allowed: scope.allowed,
      allowed_scope: scope.allowed_scope,
      blocked_reasons: scope.blocked_reasons,
      active_generation_provider_green: false,
      final_quality_approved: false,
      mg003_passed: false,
      release_ready: false
    },
    model_cache_probe: modelCacheProbe,
    generation_queue: {
      output_path: toProjectPath(root, queuePath),
      sha256: sha256Json(queuePlan),
      item_count: queueItems.length,
      executable_item_count: queueItems.filter((item) => item.executable_on_this_machine_now).length,
      vocal_item_count: queueItems.filter((item) => item.kind === "vocal_music").length,
      instrumental_item_count: queueItems.filter((item) => item.kind === "instrumental_music").length
    },
    summary: {
      source_development_generation_allowed: scope.allowed,
      local_runtime_ready: modelCacheProbe.ready,
      queue_item_count: queueItems.length,
      executable_queue_item_count: queueItems.filter((item) => item.executable_on_this_machine_now).length,
      can_continue_2_to_15_development_sequence: scope.allowed,
      active_model_inference_run_by_this_task: false,
      final_quality_claim: false,
      provider_green: false
    },
    boundaries: {
      local_offline_source_development: true,
      active_model_inference_run_by_this_task: false,
      queue_plan_only: true,
      worker_spawned: false,
      ffmpeg_invoked: false,
      network_required: false,
      no_cloud_fallback: true,
      no_release_claim: true,
      final_quality_claim: false,
      can_replace_mg003: false,
      provider_green: false,
      release_line_deferred: true
    }
  };
  await writeJson(join(outputRoot, "manifest.json"), manifest);
  await writeFile(join(outputRoot, "README.md"), buildReadme(manifest, queueItems), "utf8");
  return manifest;
}

export function classifySourceDevelopmentScope({ sourceReview, providerAdmission, qualityPlan }) {
  const blocked = [];
  if (sourceReview?.accepted_for_next_development !== true) blocked.push("source_review_not_accepted_for_next_development");
  if (sourceReview?.final_quality_approved === true) blocked.push("source_review_overclaims_final_quality");
  if (sourceReview?.provider_green === true) blocked.push("source_review_overclaims_provider_green");
  if (sourceReview?.mg003_passed === true) blocked.push("source_review_overclaims_mg003");
  if (providerAdmission?.summary?.source_stage_provider_ready !== true) blocked.push("px068_source_stage_provider_not_ready");
  if (providerAdmission?.summary?.provider_green === true) blocked.push("px068_overclaims_provider_green");
  if (providerAdmission?.summary?.final_quality_claim === true) blocked.push("px068_overclaims_final_quality");
  if (qualityPlan?.human_quality_gate?.accepted_for_next_development !== true) blocked.push("px043_quality_gate_not_accepted");
  if (qualityPlan?.human_quality_gate?.provider_green === true) blocked.push("px043_overclaims_provider_green");
  if (qualityPlan?.human_quality_gate?.final_quality_approved === true) blocked.push("px043_overclaims_final_quality");
  return {
    allowed: blocked.length === 0,
    allowed_scope: blocked.length === 0 ? "source_development_generation_iteration_only_not_release_not_provider_green" : "none",
    decision: sourceReview?.decision ?? null,
    quality_confidence: sourceReview?.quality_confidence ?? sourceReview?.current_quality_confidence ?? null,
    human_review_is_item_level_score_sheet: sourceReview?.source?.not_item_level_score_sheet === true ? false : null,
    blocked_reasons: blocked,
    final_quality_claim: false,
    provider_green: false
  };
}

function queueItemsFromBatch({ root, batch, batchHash, fallbackOutputRoot, kind }) {
  if (!batch?.presets || !Array.isArray(batch.presets)) return [];
  const runnerArgs = Array.isArray(batch.runner?.args) ? batch.runner.args : [];
  const outputRoot = argValue(runnerArgs, "--output-root") ?? fallbackOutputRoot;
  const inferenceSteps = Number(batch.batch_policy?.inference_steps ?? argValue(runnerArgs, "--inference-steps") ?? 8);
  const defaultSeedCount = Number(batch.batch_policy?.seeds_per_preset ?? batch.batch_policy?.seeds_per_track ?? argValue(runnerArgs, "--max-seeds") ?? 1);
  return batch.presets.map((preset) => {
    const seedCount = Number(preset.seed_count ?? defaultSeedCount);
    const mode = preset.instrumental === true || kind === "instrumental_music" ? "instrumental" : "vocal";
    const presetPath = String(preset.preset_path ?? "");
    const presetId = String(preset.preset_id ?? preset.id ?? presetPath);
    const queueId = safePathPart(`${TASK_ID}-${mode}-${presetId}`);
    return {
      queue_id: queueId,
      source_task: batch.task ?? null,
      source_batch_sha256: batchHash,
      kind,
      mode,
      track_id: preset.track_id ?? null,
      preset_id: presetId,
      preset_path: presetPath,
      focus: preset.focus ?? null,
      seed_count: seedCount,
      inference_steps: inferenceSteps,
      output_root: outputRoot,
      command: {
        command: "node",
        args: [
          "tools/music/run-vocal-quality-pack.mjs",
          "--no-default-presets",
          "--preset",
          toProjectPath(root, resolveInput(root, presetPath)),
          "--output-root",
          outputRoot,
          "--max-seeds",
          String(seedCount),
          "--inference-steps",
          String(inferenceSteps)
        ]
      },
      requires_local_modelpack: true,
      requires_gpu: true,
      writes_under_output_root_only: true
    };
  });
}

async function probeLocalRuntime({ root, runtimePythonPath, modelRootPath, runnerPath }) {
  const runtimePython = resolveInput(root, runtimePythonPath);
  const modelRoot = resolveInput(root, modelRootPath);
  const runner = resolveInput(root, runnerPath);
  const checks = [
    await probeFile(root, "runner", runner),
    await probeFile(root, "python", runtimePython),
    await probeDirectory(root, "model_root", modelRoot)
  ];
  const missing = checks.filter((check) => !check.present).map((check) => check.id);
  return {
    ready: missing.length === 0,
    missing,
    checks
  };
}

async function probeFile(root, id, path) {
  try {
    const info = await stat(path);
    return { id, kind: "file", path: toProjectPath(root, path), present: info.isFile(), bytes: info.isFile() ? info.size : null };
  } catch (error) {
    if (error?.code === "ENOENT") return { id, kind: "file", path: toProjectPath(root, path), present: false, bytes: null };
    throw error;
  }
}

async function probeDirectory(root, id, path) {
  try {
    await access(path);
    const info = await stat(path);
    return { id, kind: "directory", path: toProjectPath(root, path), present: info.isDirectory(), bytes: null };
  } catch (error) {
    if (error?.code === "ENOENT") return { id, kind: "directory", path: toProjectPath(root, path), present: false, bytes: null };
    throw error;
  }
}

function argValue(args, name) {
  const index = args.indexOf(name);
  return index >= 0 ? args[index + 1] : null;
}

function buildReadme(manifest, queueItems) {
  const rows = queueItems
    .map(
      (item) =>
        `| ${item.queue_id} | ${item.kind} | ${item.preset_id} | ${item.seed_count} | ${item.executable_on_this_machine_now} |`
    )
    .join("\n") || "| none | n/a | n/a | 0 | false |";
  return `# PX-069 ACE-Step Source Development Gate

Status: \`${manifest.status}\`

PX-069 converts the latest human source-stage decision into a generation queue
gate. It permits local source-development iteration when the review explicitly
allows continued development, while keeping final quality, MG-003, provider
green and release claims closed.

| Queue | Kind | Preset | Seeds | Executable Now |
|---|---|---|---:|---:|
${rows}

Source-development generation allowed: \`${manifest.summary.source_development_generation_allowed}\`
Local runtime ready: \`${manifest.summary.local_runtime_ready}\`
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

async function readTextWithHash(path) {
  const raw = await readFile(path, "utf8");
  return { text: raw, sha256: sha256Text(raw) };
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

function safePathPart(value) {
  return String(value)
    .toLowerCase()
    .replace(/[^a-z0-9._-]+/gu, "-")
    .replace(/[._-]{2,}/gu, (match) => match[0])
    .replace(/^[._-]+|[._-]+$/gu, "")
    .slice(0, 96) || "queue";
}

function toProjectPath(root, absolutePath) {
  return relative(root, absolutePath).replaceAll("\\", "/");
}

function parseArgs(argv) {
  const args = {};
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--quality-plan") args.qualityPlanPath = argv[++index];
    else if (arg === "--source-review") args.sourceReviewPath = argv[++index];
    else if (arg === "--provider-admission") args.providerAdmissionPath = argv[++index];
    else if (arg === "--vocal-batch") args.vocalBatchManifestPath = argv[++index];
    else if (arg === "--instrumental-batch") args.instrumentalBatchManifestPath = argv[++index];
    else if (arg === "--runner") args.runnerPath = argv[++index];
    else if (arg === "--runtime-python") args.runtimePythonPath = argv[++index];
    else if (arg === "--model-root") args.modelRootPath = argv[++index];
    else if (arg === "--output") args.outputDir = argv[++index];
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return args;
}

async function main() {
  const manifest = await buildPx069AceStepSourceDevelopmentGatePack(parseArgs(process.argv.slice(2)));
  console.log(JSON.stringify({ status: manifest.status, summary: manifest.summary }, null, 2));
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
