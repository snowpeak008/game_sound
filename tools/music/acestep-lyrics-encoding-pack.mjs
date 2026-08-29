import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const TASK_ID = "PX-071";
const DEFAULT_QUEUE_PLAN = ".project-evidence/tests/PX-069-acestep-source-development-gate/generation-queue.source-stage.json";
const DEFAULT_RUNNER_SOURCE = "tools/music/run-vocal-quality-pack.mjs";
const DEFAULT_SPIKE_SOURCE = "tools/music/run_acestep_spike.py";
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-071-acestep-lyrics-encoding";

export const PX071_STATUS_READY = "px071_acestep_lyrics_encoding_hardened_input_intact";
export const PX071_STATUS_WARN = "px071_acestep_lyrics_encoding_hardened_input_intact_legacy_log_warnings";
export const PX071_STATUS_BLOCKED = "px071_acestep_lyrics_encoding_blocked_input_integrity_failed";

export async function buildPx071AceStepLyricsEncodingPack({
  projectRoot = REPO_ROOT,
  queuePlanPath = DEFAULT_QUEUE_PLAN,
  runnerSourcePath = DEFAULT_RUNNER_SOURCE,
  spikeSourcePath = DEFAULT_SPIKE_SOURCE,
  outputDir = DEFAULT_OUTPUT,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const outputRoot = resolveInput(root, outputDir);
  await mkdir(outputRoot, { recursive: true });

  const [queuePlan, runnerSource, spikeSource] = await Promise.all([
    readJsonWithHash(resolveInput(root, queuePlanPath)),
    readTextWithHash(resolveInput(root, runnerSourcePath)),
    readTextWithHash(resolveInput(root, spikeSourcePath))
  ]);
  const sourceProbe = probeUtf8Hardening({
    runnerSource: runnerSource.text,
    spikeSource: spikeSource.text
  });
  const attemptRecords = await collectAttemptEncodingRecords({ root, queuePlan: queuePlan.json });
  const report = {
    schema_version: 1,
    task: TASK_ID,
    generated_at: now().toISOString(),
    source: {
      queue_plan_path: toProjectPath(root, resolveInput(root, queuePlanPath)),
      queue_plan_sha256: queuePlan.sha256,
      runner_source_path: toProjectPath(root, resolveInput(root, runnerSourcePath)),
      runner_source_sha256: runnerSource.sha256,
      spike_source_path: toProjectPath(root, resolveInput(root, spikeSourcePath)),
      spike_source_sha256: spikeSource.sha256
    },
    source_probe: sourceProbe,
    records: attemptRecords.records,
    issues: attemptRecords.issues,
    summary: summarizeEncoding({ records: attemptRecords.records, issues: attemptRecords.issues, sourceProbe }),
    boundaries: sourceBoundaries()
  };
  const reportPath = join(outputRoot, "lyrics-encoding-report.json");
  await writeJson(reportPath, report);

  const status = statusForSummary(report.summary);
  const manifest = {
    schema_version: 1,
    task: TASK_ID,
    status,
    generated_at: now().toISOString(),
    source: report.source,
    report: {
      output_path: toProjectPath(root, reportPath),
      sha256: sha256Json(report)
    },
    summary: report.summary,
    boundaries: sourceBoundaries()
  };
  await writeJson(join(outputRoot, "manifest.json"), manifest);
  await writeFile(join(outputRoot, "README.md"), buildReadme(manifest), "utf8");
  return manifest;
}

export function probeUtf8Hardening({ runnerSource, spikeSource }) {
  return {
    runner_sets_pythonioencoding_utf8: /PYTHONIOENCODING:\s*"utf-8"/u.test(runnerSource),
    runner_sets_pythonutf8: /PYTHONUTF8:\s*"1"/u.test(runnerSource),
    runner_execfile_encoding_utf8: /encoding:\s*"utf8"/u.test(runnerSource),
    runner_forces_offline_env: /HF_HUB_OFFLINE:\s*"1"/u.test(runnerSource) && /TRANSFORMERS_OFFLINE:\s*"1"/u.test(runnerSource),
    spike_reconfigures_stdio_utf8: /def configure_stdio_utf8/u.test(spikeSource) && /reconfigure\(encoding="utf-8"/u.test(spikeSource),
    spike_records_lyrics_utf8_integrity: /lyrics_utf8_integrity/u.test(spikeSource) && /roundtrip_ok/u.test(spikeSource),
    spike_reads_lyrics_file_utf8: /read_text\(encoding="utf-8"\)/u.test(spikeSource)
  };
}

export async function collectAttemptEncodingRecords({ root, queuePlan }) {
  const outputRoots = unique((queuePlan.queue_items ?? []).map((item) => item.output_root).filter(Boolean));
  const records = [];
  const issues = [];
  for (const outputRoot of outputRoots) {
    const batchPath = join(resolveInput(root, outputRoot), "manifest.json");
    const batch = await readOptionalJsonWithHash(batchPath);
    if (!batch.exists) {
      issues.push({ kind: "batch_manifest_missing", path: toProjectPath(root, batchPath) });
      continue;
    }
    for (const run of batch.json.runs ?? []) {
      const presetPath = resolveInput(root, run.manifest_path);
      const preset = await readOptionalJsonWithHash(presetPath);
      if (!preset.exists) {
        issues.push({ kind: "preset_manifest_missing", path: toProjectPath(root, presetPath), preset_id: run.preset_id ?? null });
        continue;
      }
      for (const candidate of preset.json.candidates ?? []) {
        const attemptPath = candidate.run_root ? join(resolveInput(root, candidate.run_root), "acestep-attempt.json") : null;
        if (!attemptPath) {
          issues.push({ kind: "run_root_missing", preset_id: preset.json.id ?? null, seed: candidate.seed ?? null });
          continue;
        }
        const attempt = await readOptionalJsonWithHash(attemptPath);
        if (!attempt.exists) {
          issues.push({
            kind: "attempt_missing",
            preset_id: preset.json.id ?? null,
            seed: candidate.seed ?? null,
            path: toProjectPath(root, attemptPath)
          });
          continue;
        }
        records.push(await buildAttemptRecord({ root, preset: preset.json, candidate, attempt: attempt.json, attemptPath }));
      }
    }
  }
  return { records, issues };
}

async function buildAttemptRecord({ root, preset, candidate, attempt, attemptPath }) {
  const lyrics = String(attempt.request?.lyrics ?? "");
  const lyricsFilePath = attempt.args?.lyrics_file ? resolveInput(root, attempt.args.lyrics_file) : null;
  const lyricsFile = lyricsFilePath ? await readOptionalTextWithHash(lyricsFilePath) : { exists: false, text: "", sha256: null };
  const requestLyricsSha = attempt.request?.lyrics_sha256 ?? null;
  const computedLyricsSha = sha256Text(lyrics);
  const fileMatchesRequest = lyricsFile.exists ? lyricsFile.text === lyrics : false;
  const candidateDiagnostics = `${candidate.generation?.stderr ?? ""}\n${candidate.generation?.stdout ?? ""}`;
  return {
    record_id: safePathPart(`${preset.id ?? "preset"}-seed-${candidate.seed ?? "unknown"}`),
    preset_id: preset.id ?? null,
    seed: candidate.seed ?? null,
    instrumental: attempt.request?.instrumental === true,
    vocal_language: attempt.request?.vocal_language ?? null,
    attempt_path: toProjectPath(root, attemptPath),
    lyrics_file_path: lyricsFilePath ? toProjectPath(root, lyricsFilePath) : null,
    lyrics_file_present: lyricsFile.exists,
    request_lyrics_sha256: requestLyricsSha,
    computed_lyrics_sha256: computedLyricsSha,
    lyrics_file_sha256: lyricsFile.sha256,
    request_sha_matches_computed: requestLyricsSha === computedLyricsSha,
    lyrics_file_matches_attempt_request: fileMatchesRequest,
    lyrics_character_count: lyrics.length,
    lyrics_non_ascii_character_count: countNonAscii(lyrics),
    lyrics_replacement_character_count: countReplacement(lyrics),
    lyrics_roundtrip_ok: Buffer.from(lyrics, "utf8").toString("utf8") === lyrics,
    legacy_log_replacement_character_count: countReplacement(candidateDiagnostics),
    legacy_log_encoding_warning: countReplacement(candidateDiagnostics) > 0,
    final_quality_claim: false,
    provider_green: false
  };
}

function summarizeEncoding({ records, issues, sourceProbe }) {
  const inputFailures = records.filter(
    (record) =>
      record.request_sha_matches_computed !== true ||
      record.lyrics_file_matches_attempt_request !== true ||
      record.lyrics_replacement_character_count > 0 ||
      record.lyrics_roundtrip_ok !== true
  );
  const sourceProbeValues = Object.values(sourceProbe);
  return {
    attempt_count: records.length,
    vocal_attempt_count: records.filter((record) => record.instrumental !== true).length,
    instrumental_attempt_count: records.filter((record) => record.instrumental === true).length,
    input_integrity_pass_count: records.length - inputFailures.length,
    input_integrity_failure_count: inputFailures.length,
    missing_attempt_or_manifest_issue_count: issues.length,
    legacy_log_encoding_warning_count: records.filter((record) => record.legacy_log_encoding_warning).length,
    source_utf8_hardening_passed: sourceProbeValues.every(Boolean),
    runner_utf8_hardened: sourceProbe.runner_sets_pythonioencoding_utf8 && sourceProbe.runner_sets_pythonutf8 && sourceProbe.runner_execfile_encoding_utf8,
    spike_utf8_integrity_recording_enabled: sourceProbe.spike_reconfigures_stdio_utf8 && sourceProbe.spike_records_lyrics_utf8_integrity,
    active_model_inference_run_by_this_task: false,
    final_quality_claim: false,
    provider_green: false
  };
}

function statusForSummary(summary) {
  if (summary.input_integrity_failure_count > 0 || !summary.source_utf8_hardening_passed) return PX071_STATUS_BLOCKED;
  if (summary.legacy_log_encoding_warning_count > 0 || summary.missing_attempt_or_manifest_issue_count > 0) return PX071_STATUS_WARN;
  return PX071_STATUS_READY;
}

function sourceBoundaries() {
  return {
    local_offline_source_development: true,
    active_model_inference_run_by_this_task: false,
    encoding_report_only: true,
    worker_spawned: false,
    ffmpeg_invoked: false,
    network_required: false,
    audio_files_modified: false,
    full_stdout_copied: false,
    full_stderr_copied: false,
    final_quality_claim: false,
    can_replace_mg003: false,
    provider_green: false,
    release_line_deferred: true
  };
}

function buildReadme(manifest) {
  return `# PX-071 ACE-Step Lyrics Encoding

Status: \`${manifest.status}\`

PX-071 verifies that existing ACE-Step source-development attempts preserved
lyrics as UTF-8 from the generated lyrics file into the Python attempt evidence,
and confirms the runner/spike have been hardened for UTF-8 stdio in future runs.

Attempts: \`${manifest.summary.attempt_count}\`
Input integrity failures: \`${manifest.summary.input_integrity_failure_count}\`
Legacy log encoding warnings: \`${manifest.summary.legacy_log_encoding_warning_count}\`

This task does not run ACE-Step or rewrite audio.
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
  const text = await readFile(path, "utf8");
  return { exists: true, text, sha256: sha256Text(text) };
}

async function readOptionalTextWithHash(path) {
  try {
    return await readTextWithHash(path);
  } catch (error) {
    if (error?.code === "ENOENT") return { exists: false, text: "", sha256: null };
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

function countNonAscii(text) {
  return [...String(text)].filter((char) => char.codePointAt(0) > 127).length;
}

function countReplacement(text) {
  return [...String(text)].filter((char) => char === "\ufffd").length;
}

function unique(values) {
  return [...new Set(values.map(String))].sort();
}

function safePathPart(value) {
  return String(value)
    .toLowerCase()
    .replace(/[^a-z0-9._-]+/gu, "-")
    .replace(/[._-]{2,}/gu, (match) => match[0])
    .replace(/^[._-]+|[._-]+$/gu, "")
    .slice(0, 128) || "lyrics";
}

function toProjectPath(root, absolutePath) {
  return relative(root, absolutePath).replaceAll("\\", "/");
}

function parseArgs(argv) {
  const args = {};
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--queue") args.queuePlanPath = argv[++index];
    else if (arg === "--runner") args.runnerSourcePath = argv[++index];
    else if (arg === "--spike") args.spikeSourcePath = argv[++index];
    else if (arg === "--output") args.outputDir = argv[++index];
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return args;
}

async function main() {
  const manifest = await buildPx071AceStepLyricsEncodingPack(parseArgs(process.argv.slice(2)));
  console.log(JSON.stringify({ status: manifest.status, summary: manifest.summary }, null, 2));
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
