import { createHash } from "node:crypto";
import { execFile } from "node:child_process";
import { copyFile, readFile, stat, writeFile } from "node:fs/promises";
import { relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

const execFileAsync = promisify(execFile);
const REPO_ROOT = resolve(fileURLToPath(new URL("../..", import.meta.url)));
const MODEL_REVISION = "19671f406d603126926c1b7e2adc169acbcade22";
const CONTENT_SOURCE = "claude_authored";

function parseArgs(argv) {
  if (argv.length !== 2 || argv[0] !== "--output-root") {
    throw new Error("Usage: node tools/music/build-px-094-manifest.mjs --output-root <path>");
  }
  return { outputRoot: resolve(REPO_ROOT, argv[1]) };
}

async function readJson(path) {
  return JSON.parse(await readFile(path, "utf8"));
}

function sha256(buffer) {
  return createHash("sha256").update(buffer).digest("hex");
}

function dbfs(value) {
  return value > 0 ? 20 * Math.log10(value) : null;
}

async function fileRecord(path) {
  const [info, bytes] = await Promise.all([stat(path), readFile(path)]);
  return { bytes: info.size, sha256: sha256(bytes) };
}

async function silenceSegments(ffmpeg, source) {
  const args = [
    "-nostdin",
    "-hide_banner",
    "-i",
    source,
    "-af",
    "silencedetect=n=-60dB:d=2",
    "-f",
    "null",
    "-"
  ];
  const result = await execFileAsync(ffmpeg, args, { encoding: "utf8", maxBuffer: 1024 * 1024 });
  const output = `${result.stdout}\n${result.stderr}`;
  const segments = [];
  const pattern = /silence_start:\s*([0-9.]+)[\s\S]*?silence_end:\s*([0-9.]+)\s*\|\s*silence_duration:\s*([0-9.]+)/g;
  for (const match of output.matchAll(pattern)) {
    segments.push({ start_seconds: Number(match[1]), end_seconds: Number(match[2]), duration_seconds: Number(match[3]) });
  }
  return segments;
}

function technicalScreen(qa, segments) {
  const source = qa.source;
  const peak = Number(source.peak ?? 0);
  const rms = Number(source.rms ?? 0);
  return {
    analysis_only: true,
    subjective_quality_assessment: "not_performed",
    clipping: {
      threshold_dbfs: -0.01,
      peak_dbfs: source.peak_dbfs,
      flagged: peak >= 10 ** (-0.01 / 20),
      status: peak >= 10 ** (-0.01 / 20) ? "flagged_peak_at_or_above_minus_0_01_dbfs" : "not_flagged"
    },
    long_silence: {
      threshold_dbfs: -60,
      minimum_duration_seconds: 2,
      segments: segments,
      flagged: segments.length > 0,
      status: segments.length > 0 ? "flagged_silence_segment_detected" : "not_flagged"
    },
    near_silence: {
      full_track_rms_dbfs: source.rms_dbfs,
      threshold_dbfs: -45,
      flagged: rms > 0 && dbfs(rms) <= -45,
      status: rms > 0 && dbfs(rms) <= -45 ? "flagged_full_track_near_silence" : "not_flagged"
    }
  };
}

async function candidateRecord({ theme, candidate, lyricsPath, ffmpeg }) {
  const argv = [candidate.generation.command, ...candidate.generation.args];
  const metrics = candidate.metrics ?? null;
  const attempt = await readJson(resolve(candidate.run_root, "acestep-attempt.json"));
  const qa = candidate.qa ?? null;
  const outputPath = candidate.normalized_audio?.path ?? null;
  const lyrics = await readFile(lyricsPath);
  const lyricsSha256 = sha256(lyrics);
  const record = {
    theme: theme.id,
    title: theme.title,
    seed: candidate.seed,
    status: candidate.generation.ok ? "generated" : "generation_failed",
    full_argv: argv,
    task_type: metrics?.task_type ?? attempt.request.task_type ?? null,
    model: {
      family: "ACE-Step-1.5",
      variant: "acestep-v15-turbo",
      revision: metrics?.model_revision ?? null,
      expected_revision: MODEL_REVISION,
      revision_matches_expected: metrics?.model_revision === MODEL_REVISION
    },
    input_lyrics: {
      path: relative(REPO_ROOT, lyricsPath),
      sha256: lyricsSha256,
      source_sha256_matches_attempt: attempt.request.lyrics_sha256 === lyricsSha256,
      content_source: CONTENT_SOURCE,
      exact_file_passed_to_runner: resolve(attempt.args.lyrics_file) === lyricsPath
    },
    boundaries: {
      offline: true,
      no_download: true,
      no_network_fallback: true,
      no_project_document_write: true,
      no_existing_audio_or_evidence_overwritten: true
    },
    output: outputPath ? {
      path: relative(REPO_ROOT, outputPath),
      ...(await fileRecord(outputPath)),
      duration_seconds: qa?.source?.duration_seconds ?? null,
      peak_dbfs: qa?.source?.peak_dbfs ?? null,
      rms_dbfs: qa?.source?.rms_dbfs ?? null,
      sample_rate_hz: qa?.source?.sample_rate_hz ?? null,
      channels: qa?.source?.channels ?? null,
      codec_name: qa?.source?.codec_name ?? null,
      sample_fmt: qa?.source?.sample_fmt ?? null
    } : null,
    technical_screen: qa && outputPath
      ? technicalScreen(qa, await silenceSegments(ffmpeg, outputPath))
      : { analysis_only: true, status: "not_run_due_to_missing_normalized_audio" },
    failure: candidate.generation.ok ? null : {
      code: candidate.generation.code ?? null,
      message: candidate.generation.message ?? null,
      stderr: candidate.generation.stderr ?? null
    }
  };
  return record;
}

async function main() {
  const { outputRoot } = parseArgs(process.argv.slice(2));
  const runnerManifestPath = resolve(outputRoot, "runner-manifest.json");
  const runnerManifest = await readJson(runnerManifestPath);
  const themes = [];
  for (const run of runnerManifest.runs) {
    const theme = await readJson(run.manifest_path);
    const lyricsPath = resolve(REPO_ROOT, theme.request.lyrics_file);
    const candidates = [];
    for (const candidate of theme.candidates) {
      candidates.push(await candidateRecord({ theme, candidate, lyricsPath, ffmpeg: runnerManifest.tools.ffmpeg }));
    }
    themes.push({
      theme: theme.id,
      title: theme.title,
      candidate_count: candidates.length,
      candidates
    });
  }
  const candidates = themes.flatMap((theme) => theme.candidates);
  const succeeded = candidates.filter((candidate) => candidate.status === "generated").length;
  const output = {
    schema_version: 1,
    task: "PX-094",
    generated_at: new Date().toISOString(),
    status: succeeded === candidates.length ? "completed_all_candidates" : "partial_or_failed_candidates",
    candidate_count: candidates.length,
    succeeded_candidate_count: succeeded,
    failed_candidate_count: candidates.length - succeeded,
    model: {
      family: "ACE-Step-1.5",
      variant: "acestep-v15-turbo",
      revision: MODEL_REVISION
    },
    content_source: CONTENT_SOURCE,
    boundaries: {
      offline: true,
      no_download: true,
      no_network_fallback: true,
      no_project_document_write: true,
      output_root_new_for_px094: true
    },
    source_runner_manifest: relative(REPO_ROOT, runnerManifestPath),
    themes
  };
  await writeFile(resolve(outputRoot, "manifest.json"), `${JSON.stringify(output, null, 2)}\n`, "utf8");
  console.log(JSON.stringify({ status: output.status, candidate_count: output.candidate_count, failed_candidate_count: output.failed_candidate_count }));
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
