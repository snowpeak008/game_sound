import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DEFAULT_BATCH_MANIFEST = ".project-evidence/tests/PX-044-vocal-optimization-batch/manifest.json";
const DEFAULT_GENERATED_ROOT = ".project-evidence/tests/PX-044-vocal-optimization-batch/generated";
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-047-vocal-batch-screening";

export async function buildPx047VocalBatchScreening({
  projectRoot = REPO_ROOT,
  batchManifestPath = DEFAULT_BATCH_MANIFEST,
  generatedRoot = DEFAULT_GENERATED_ROOT,
  outputDir = DEFAULT_OUTPUT,
  taskId = "PX-047",
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const batchManifestFile = resolveInput(root, batchManifestPath);
  const generatedRootPath = resolveInput(root, generatedRoot);
  const outputRoot = resolveInput(root, outputDir);
  await mkdir(outputRoot, { recursive: true });

  const batch = await readJson(batchManifestFile);
  const presetReports = [];
  for (const preset of batch.presets ?? []) {
    presetReports.push(await readPresetReport({ root, generatedRootPath, preset }));
  }

  const selections = selectByTrack(presetReports, batch.batch_policy?.keep_best_per_track ?? 2);
  const coverage = summarizeCoverage(batch, presetReports);
  const manifest = {
    schema_version: 1,
    task: taskId,
    status: statusForCoverage(coverage, taskId),
    generated_at: now().toISOString(),
    source: {
      batch_manifest_path: toProjectPath(root, batchManifestFile),
      generated_root: toProjectPath(root, generatedRootPath),
      source_task: batch.task ?? "PX-044"
    },
    coverage,
    selection_policy: {
      keep_best_per_track: batch.batch_policy?.keep_best_per_track ?? 2,
      rank_order: ["machine_pass_desc", "score_desc", "preset_order_asc", "seed_asc"],
      human_review_required_before_quality_claim: true
    },
    tracks: selections,
    presets: presetReports,
    next_actions: nextActions(coverage, batch.task ?? "PX-044"),
    boundaries: {
      local_offline_source_development: true,
      model_generation_not_run_by_this_tool: true,
      final_quality_claim: false,
      can_replace_mg003: false,
      provider_green: false
    }
  };

  await writeFile(join(outputRoot, "screening-report.json"), JSON.stringify(manifest, null, 2) + "\n", "utf8");
  await writeFile(join(outputRoot, "README.md"), renderReadme(manifest), "utf8");
  return manifest;
}

async function readPresetReport({ root, generatedRootPath, preset }) {
  const manifestPath = join(generatedRootPath, preset.preset_id, "manifest.json");
  const base = {
    track_id: preset.track_id,
    title: preset.title,
    variant_id: preset.variant_id,
    focus: preset.focus,
    preset_id: preset.preset_id,
    preset_path: preset.preset_path,
    expected_seed_count: preset.seed_count,
    generated_manifest_path: toProjectPath(root, manifestPath)
  };
  let manifest = null;
  try {
    manifest = await readJson(manifestPath);
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
    return {
      ...base,
      status: "pending_generation",
      generated_seed_count: 0,
      machine_pass_count: 0,
      candidates: []
    };
  }

  const candidates = (manifest.candidates ?? []).map((candidate, index) =>
    normalizeCandidate({ candidate, index, preset, generatedManifestPath: base.generated_manifest_path })
  );
  const machinePassCount = candidates.filter((candidate) => candidate.machine_pass).length;
  return {
    ...base,
    status: machinePassCount > 0 ? "generated_with_machine_pass_candidates" : "generated_without_machine_pass_candidates",
    run_status: manifest.status ?? null,
    generated_seed_count: candidates.length,
    machine_pass_count: machinePassCount,
    selected_seed_from_runner: manifest.selected_seed ?? null,
    selected_score_from_runner: manifest.selected_score ?? null,
    selected_audio_from_runner: manifest.selected_audio ?? null,
    candidates
  };
}

function normalizeCandidate({ candidate, index, preset, generatedManifestPath }) {
  const qa = candidate.qa?.source ?? {};
  const issues = candidateIssues(candidate, qa);
  const machinePass = issues.length === 0;
  return {
    track_id: preset.track_id,
    title: preset.title,
    preset_id: preset.preset_id,
    focus: preset.focus,
    seed: candidate.seed ?? null,
    candidate_index: index,
    generated_manifest_path: generatedManifestPath,
    status: machinePass ? "machine_pass_needs_human_review" : "machine_rejected_or_incomplete",
    machine_pass: machinePass,
    score: Number.isFinite(Number(candidate.score)) ? Number(candidate.score) : null,
    normalized_audio: candidate.normalized_audio ?? null,
    qa: candidate.qa
      ? {
          duration_seconds: qa.duration_seconds ?? null,
          sample_rate_hz: qa.sample_rate_hz ?? null,
          channels: qa.channels ?? null,
          peak_dbfs: qa.peak_dbfs ?? null,
          rms_dbfs: qa.rms_dbfs ?? null
        }
      : null,
    issues
  };
}

function candidateIssues(candidate, qa) {
  const issues = [];
  if (candidate.generation?.ok !== true) issues.push("generation_failed");
  if (!candidate.normalized_audio) issues.push("missing_normalized_audio");
  if (!candidate.qa) issues.push("missing_audio_qa");
  if (candidate.qa_run && candidate.qa_run.ok !== true) issues.push("qa_run_failed");
  const duration = Number(qa.duration_seconds ?? 0);
  if (duration < 58 || duration > 62) issues.push("duration_out_of_range");
  if (qa.sample_rate_hz !== 48000) issues.push("sample_rate_not_48000");
  if (qa.channels !== 2) issues.push("not_stereo");
  const peak = Number(qa.peak_dbfs ?? 999);
  if (peak > -2.5) issues.push("peak_too_hot");
  const rms = Number(qa.rms_dbfs ?? -999);
  if (rms < -24 || rms > -12) issues.push("rms_out_of_review_range");
  return issues;
}

export function selectByTrack(presetReports, keepBestPerTrack = 2) {
  const grouped = new Map();
  for (const report of presetReports) {
    if (!grouped.has(report.track_id)) {
      grouped.set(report.track_id, {
        track_id: report.track_id,
        title: report.title,
        expected_presets: 0,
        generated_presets: 0,
        pending_presets: 0,
        selected_candidates: []
      });
    }
    const group = grouped.get(report.track_id);
    group.expected_presets += 1;
    if (report.status === "pending_generation") group.pending_presets += 1;
    else group.generated_presets += 1;
    for (const candidate of report.candidates ?? []) {
      if (candidate.machine_pass) group.selected_candidates.push(candidate);
    }
  }

  return [...grouped.values()].map((group) => {
    group.selected_candidates = group.selected_candidates
      .sort(compareCandidates)
      .slice(0, keepBestPerTrack)
      .map((candidate, index) => ({
        rank: index + 1,
        track_id: candidate.track_id,
        title: candidate.title,
        preset_id: candidate.preset_id,
        focus: candidate.focus,
        seed: candidate.seed,
        score: candidate.score,
        normalized_audio: candidate.normalized_audio,
        qa: candidate.qa,
        human_review_required: true,
        final_quality_claim: false
      }));
    group.ready_for_human_review = group.selected_candidates.length > 0;
    return group;
  });
}

function compareCandidates(a, b) {
  if (a.machine_pass !== b.machine_pass) return a.machine_pass ? -1 : 1;
  const scoreDelta = (b.score ?? -999) - (a.score ?? -999);
  if (scoreDelta !== 0) return scoreDelta;
  if (a.preset_id !== b.preset_id) return a.preset_id.localeCompare(b.preset_id);
  return (a.seed ?? 0) - (b.seed ?? 0);
}

function summarizeCoverage(batch, presetReports) {
  const expectedPresets = batch.presets?.length ?? 0;
  const generatedPresets = presetReports.filter((report) => report.status !== "pending_generation").length;
  const observedCandidates = presetReports.reduce((sum, report) => sum + report.generated_seed_count, 0);
  const machinePassCandidates = presetReports.reduce((sum, report) => sum + report.machine_pass_count, 0);
  return {
    expected_presets: expectedPresets,
    generated_presets: generatedPresets,
    pending_presets: expectedPresets - generatedPresets,
    expected_generation_attempts: batch.batch_policy?.total_generation_attempts ?? 0,
    observed_candidates: observedCandidates,
    machine_pass_candidates: machinePassCandidates,
    machine_rejected_or_incomplete_candidates: observedCandidates - machinePassCandidates
  };
}

function statusForCoverage(coverage, taskId = "PX-047") {
  const prefix = String(taskId).toLowerCase().replace(/[^a-z0-9]+/gu, "");
  if (coverage.generated_presets === 0) return `${prefix}_waiting_for_generation_outputs`;
  if (coverage.pending_presets > 0) return `${prefix}_partial_screening_ready`;
  if (coverage.machine_pass_candidates > 0) return `${prefix}_batch_screened`;
  return `${prefix}_no_machine_pass_candidates`;
}

function nextActions(coverage, sourceTask = "PX-044") {
  if (coverage.generated_presets === 0) {
    return [
      {
        order: 1,
        action: `run_${String(sourceTask).toLowerCase().replace(/[^a-z0-9]+/gu, "")}_generation_batch`,
        reason: "No generated preset manifests were found under the configured generated root."
      }
    ];
  }
  if (coverage.pending_presets > 0) {
    return [
      {
        order: 1,
        action: `resume_${String(sourceTask).toLowerCase().replace(/[^a-z0-9]+/gu, "")}_generation_batch`,
        reason: "Some preset manifests are still pending."
      },
      {
        order: 2,
        action: "review_current_machine_pass_candidates",
        reason: "Existing machine-pass candidates can already be inspected while the batch completes."
      }
    ];
  }
  return [
    {
      order: 1,
      action: "human_listen_top_candidates",
      reason: "Machine QA can rank technical candidates, but cannot approve music quality."
    },
    {
      order: 2,
      action: "feed_human_marks_into_next_iteration",
      reason: "The next optimization loop should be based on listening marks, not only loudness metrics."
    }
  ];
}

function renderReadme(manifest) {
  const lines = [
    `# ${manifest.task} Music Batch Screening`,
    "",
    `Status: ${manifest.status}`,
    "",
    "## Coverage",
    "",
    `- Expected presets: ${manifest.coverage.expected_presets}`,
    `- Generated presets: ${manifest.coverage.generated_presets}`,
    `- Pending presets: ${manifest.coverage.pending_presets}`,
    `- Machine-pass candidates: ${manifest.coverage.machine_pass_candidates}`,
    "",
    "## Selected Candidates",
    ""
  ];
  for (const track of manifest.tracks) {
    lines.push(`### ${track.title}`);
    if (track.selected_candidates.length === 0) {
      lines.push("", "- No machine-pass candidates are ready yet.", "");
      continue;
    }
    for (const candidate of track.selected_candidates) {
      lines.push(`- #${candidate.rank} ${candidate.focus} seed ${candidate.seed}, score ${candidate.score}`);
    }
    lines.push("");
  }
  lines.push(
    "## Boundary",
    "",
    `${manifest.task} reads generated manifests and ranks technical candidates only. It does not run ACE-Step, approve final music quality, pass MG-003 or change provider green status.`,
    ""
  );
  return lines.join("\n");
}

function resolveInput(root, input) {
  return resolve(root, input);
}

function toProjectPath(root, absolutePath) {
  return relative(root, absolutePath).replaceAll("\\", "/");
}

async function readJson(path) {
  return JSON.parse(await readFile(path, "utf8"));
}

function parseArgs(argv) {
  const args = {
    batchManifestPath: DEFAULT_BATCH_MANIFEST,
    generatedRoot: DEFAULT_GENERATED_ROOT,
    outputDir: DEFAULT_OUTPUT,
    taskId: "PX-047"
  };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--batch-manifest") args.batchManifestPath = argv[++index];
    else if (arg === "--generated-root") args.generatedRoot = argv[++index];
    else if (arg === "--output") args.outputDir = argv[++index];
    else if (arg === "--task-id") args.taskId = argv[++index];
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return args;
}

async function main() {
  const manifest = await buildPx047VocalBatchScreening(parseArgs(process.argv.slice(2)));
  console.log(JSON.stringify(manifest, null, 2));
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
