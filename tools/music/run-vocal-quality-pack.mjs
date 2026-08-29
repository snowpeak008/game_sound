import { createHash } from "node:crypto";
import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { execFile } from "node:child_process";
import { promisify } from "node:util";

const execFileAsync = promisify(execFile);
const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-042-vocal-quality-pack";
const DEFAULT_PRESETS = [
  "tools/music/vocal_quality_presets/party-reunion-60s.zh.json",
  "tools/music/vocal_quality_presets/love-after-separation-60s.zh.json"
];

function parseArgs(argv) {
  const args = {
    outputRoot: DEFAULT_OUTPUT,
    presets: [...DEFAULT_PRESETS],
    maxSeeds: 3,
    inferenceSteps: 8,
    presetManifest: null,
    task: null
  };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--output-root") args.outputRoot = argv[++index];
    else if (arg === "--preset") args.presets.push(argv[++index]);
    else if (arg === "--only-default-presets") args.presets = [...DEFAULT_PRESETS];
    else if (arg === "--no-default-presets") args.presets = [];
    else if (arg === "--preset-manifest") args.presetManifest = argv[++index];
    else if (arg === "--max-seeds") args.maxSeeds = Number(argv[++index]);
    else if (arg === "--inference-steps") args.inferenceSteps = Number(argv[++index]);
    else if (arg === "--task") args.task = argv[++index];
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return args;
}

async function expandPresetManifest(args) {
  if (!args.presetManifest) return args;
  const manifest = await readJson(resolve(REPO_ROOT, args.presetManifest));
  const manifestPresets = (manifest.presets ?? []).map((preset) => preset.preset_path).filter(Boolean);
  return {
    ...args,
    presets: [...args.presets, ...manifestPresets],
    sourcePresetManifestTask: manifest.task ?? null
  };
}

async function readJson(path) {
  return JSON.parse(await readFile(path, "utf8"));
}

function sha256Text(text) {
  return createHash("sha256").update(text, "utf8").digest("hex");
}

function sha256Buffer(buffer) {
  return createHash("sha256").update(buffer).digest("hex");
}

async function fileRecord(path) {
  const buffer = await readFile(path);
  return {
    path,
    bytes: buffer.byteLength,
    sha256: sha256Buffer(buffer)
  };
}

async function locateOne(globRoot, suffix) {
  const entries = await walk(globRoot);
  const matches = entries.filter((entry) => entry.endsWith(suffix)).sort();
  if (matches.length === 0) throw new Error(`Required executable not found under ${globRoot}: ${suffix}`);
  return matches[0];
}

async function walk(root) {
  const result = [];
  async function visit(dir) {
    const entries = await readdir(dir, { withFileTypes: true });
    for (const entry of entries) {
      const path = join(dir, entry.name);
      if (entry.isDirectory()) await visit(path);
      else if (entry.isFile()) result.push(path);
    }
  }
  await visit(root);
  return result;
}

async function runCommand(command, args, options = {}) {
  const started = Date.now();
  const { env: extraEnv, ...execOptions } = options;
  const env = {
    ...process.env,
    HF_HUB_DISABLE_TELEMETRY: "1",
    HF_HUB_OFFLINE: "1",
    PYTHONIOENCODING: "utf-8",
    PYTHONUTF8: "1",
    TRANSFORMERS_OFFLINE: "1",
    ...(extraEnv ?? {})
  };
  try {
    const result = await execFileAsync(command, args, {
      cwd: REPO_ROOT,
      maxBuffer: 1024 * 1024 * 32,
      ...execOptions,
      encoding: "utf8",
      env
    });
    return {
      ok: true,
      command,
      args,
      elapsed_ms: Date.now() - started,
      stdout: result.stdout,
      stderr: result.stderr
    };
  } catch (error) {
    return {
      ok: false,
      command,
      args,
      elapsed_ms: Date.now() - started,
      code: error.code,
      stdout: error.stdout ?? "",
      stderr: error.stderr ?? "",
      message: error.message
    };
  }
}

async function normalize(ffmpeg, source, output) {
  await mkdir(dirname(output), { recursive: true });
  return runCommand(ffmpeg, [
    "-nostdin",
    "-y",
    "-hide_banner",
    "-loglevel",
    "error",
    "-i",
    source,
    "-af",
    "loudnorm=I=-16:TP=-3:LRA=11,aresample=48000",
    "-ar",
    "48000",
    "-ac",
    "2",
    "-c:a",
    "pcm_s24le",
    output
  ]);
}

async function analyze(python, ffmpeg, ffprobe, source, output) {
  return runCommand(python, [
    "tools/music/analyze_bgm_candidate.py",
    "--ffprobe",
    ffprobe,
    "--ffmpeg",
    ffmpeg,
    "--source",
    source,
    "--output",
    output
  ]);
}

function scoreCandidate(qa, targetDurationSeconds = 60) {
  const source = qa?.source ?? {};
  const peakDbfs = Number(source.peak_dbfs ?? -999);
  const rmsDbfs = Number(source.rms_dbfs ?? -999);
  const duration = Number(source.duration_seconds ?? 0);
  const targetDuration = Number(targetDurationSeconds) || 60;
  let score = 100;
  score -= Math.abs(duration - targetDuration) * 3;
  score -= Math.abs(rmsDbfs - -18) * 1.5;
  if (peakDbfs > -2.5) score -= (peakDbfs + 2.5) * 20;
  if (peakDbfs < -18) score -= 20;
  if (rmsDbfs < -32 || rmsDbfs > -8) score -= 30;
  if (source.sample_rate_hz !== 48000) score -= 50;
  if (source.channels !== 2) score -= 20;
  return Number(score.toFixed(3));
}

async function runPreset({ presetPath, outputRoot, python, ffmpeg, ffprobe, inferenceSteps, maxSeeds, task }) {
  const preset = await readJson(presetPath);
  const presetOutput = resolve(REPO_ROOT, outputRoot, preset.id);
  await mkdir(presetOutput, { recursive: true });
  const requestPath = join(presetOutput, "request.json");
  const declaredLyricsPath = typeof preset.lyrics_file === "string" ? resolve(REPO_ROOT, preset.lyrics_file) : null;
  const lyricsPath = declaredLyricsPath ?? join(presetOutput, "lyrics.txt");
  const instrumental = preset.instrumental === true;
  const lyrics = declaredLyricsPath
    ? await readFile(declaredLyricsPath, "utf8")
    : (typeof preset.lyrics === "string" ? preset.lyrics : "[Instrumental]");
  await writeFile(requestPath, JSON.stringify(preset, null, 2) + "\n", "utf8");
  if (!declaredLyricsPath) await writeFile(lyricsPath, lyrics + "\n", "utf8");

  const seeds = preset.seed_candidates.slice(0, maxSeeds);
  const candidates = [];
  for (const seed of seeds) {
    const runRoot = join(presetOutput, `seed-${seed}`);
    await mkdir(runRoot, { recursive: true });
    const generation = await runCommand(python, [
      "tools/music/run_acestep_spike.py",
      "--task-type",
      "text2music",
      "--source",
      "offline-cache/ACE-Step-1.5-v0.1.8",
      "--checkpoints",
      "offline-cache/models/ACE-Step1.5/19671f406d603126926c1b7e2adc169acbcade22",
      "--output",
      runRoot,
      "--duration",
      String(preset.duration_seconds),
      "--seed",
      String(seed),
      "--inference-steps",
      String(inferenceSteps),
      "--max-runtime-seconds",
      "1800",
      "--quantization",
      "none",
      "--vae-device",
      "gpu",
      instrumental ? "--instrumental" : "--no-instrumental",
      "--vocal-language",
      preset.vocal_language ?? (instrumental ? "instrumental" : "zh"),
      "--bpm",
      String(preset.bpm),
      "--keyscale",
      preset.keyscale,
      "--timesignature",
      preset.timesignature,
      "--fade-out-duration",
      "1.2",
      "--caption",
      preset.caption,
      "--lyrics-file",
      lyricsPath
    ]);

    const entry = { seed, run_root: runRoot, generation };
    if (!generation.ok) {
      candidates.push(entry);
      continue;
    }

    const metricsPath = join(runRoot, "acestep-metrics.json");
    const metrics = await readJson(metricsPath);
    const rawAudio = metrics.audio_files?.[0]?.path;
    entry.metrics = metrics;
    entry.raw_audio = rawAudio ? await fileRecord(rawAudio) : null;
    if (!rawAudio) {
      candidates.push(entry);
      continue;
    }

    const normalizedPath = join(runRoot, "normalized-24bit.wav");
    const normalization = await normalize(ffmpeg, rawAudio, normalizedPath);
    entry.normalization = normalization;
    if (!normalization.ok) {
      candidates.push(entry);
      continue;
    }
    entry.normalized_audio = await fileRecord(normalizedPath);

    const qaPath = join(runRoot, "audio-qa.json");
    const qaRun = await analyze(python, ffmpeg, ffprobe, normalizedPath, qaPath);
    entry.qa_run = qaRun;
    if (qaRun.ok) {
      entry.qa = await readJson(qaPath);
      entry.score = scoreCandidate(entry.qa, preset.duration_seconds);
    }
    candidates.push(entry);
  }

  const selected = candidates
    .filter((candidate) => candidate.normalized_audio && candidate.qa)
    .sort((a, b) => (b.score ?? -999) - (a.score ?? -999))[0];
  const manifest = {
    schema_version: 1,
    task,
    id: preset.id,
    title: preset.title,
    status: selected ? "generated_selected_for_human_listening" : "generation_failed",
    preset_path: presetPath,
    request: {
      ...preset,
      lyrics_sha256: sha256Text(lyrics),
      instrumental
    },
    selected_seed: selected?.seed ?? null,
    selected_audio: selected?.normalized_audio ?? null,
    selected_score: selected?.score ?? null,
    candidates
  };
  const manifestPath = join(presetOutput, "manifest.json");
  await writeFile(manifestPath, JSON.stringify(manifest, null, 2) + "\n", "utf8");
  return { preset_id: preset.id, manifest_path: manifestPath, selected_audio: manifest.selected_audio };
}

async function main() {
  const args = await expandPresetManifest(parseArgs(process.argv.slice(2)));
  const python = resolve(REPO_ROOT, "offline-cache/ACE-Step-1.5-v0.1.8/.venv/Scripts/python.exe");
  const ffmpeg = await locateOne(resolve(REPO_ROOT, ".toolchain"), "bin\\ffmpeg.exe");
  const ffprobe = await locateOne(resolve(REPO_ROOT, ".toolchain"), "bin\\ffprobe.exe");
  const outputRoot = resolve(REPO_ROOT, args.outputRoot);
  await mkdir(outputRoot, { recursive: true });

  const runs = [];
  for (const preset of args.presets) {
    runs.push(
      await runPreset({
        presetPath: resolve(REPO_ROOT, preset),
        outputRoot: args.outputRoot,
        python,
        ffmpeg,
        ffprobe,
        inferenceSteps: args.inferenceSteps,
        maxSeeds: args.maxSeeds,
        task: args.task ?? (args.presetManifest ? (args.sourcePresetManifestTask ?? "PX-044") : "PX-042")
      })
    );
  }
  const task = args.task ?? (args.presetManifest ? (args.sourcePresetManifestTask ?? "PX-044") : "PX-042");
  const manifest = {
    schema_version: 1,
    task,
    status: statusForRunnerManifest({ args, runs }),
    generated_at: new Date().toISOString(),
    source_preset_manifest: args.presetManifest,
    tools: { python, ffmpeg, ffprobe },
    output_root: outputRoot,
    inference_steps: args.inferenceSteps,
    max_seeds: args.maxSeeds,
    runs
  };
  const manifestPath = join(outputRoot, "manifest.json");
  await writeFile(manifestPath, JSON.stringify(manifest, null, 2) + "\n", "utf8");
  console.log(JSON.stringify(manifest, null, 2));
}

function statusForRunnerManifest({ args, runs }) {
  if (!runs.every((run) => run.selected_audio)) return "partial";
  if (args.task) return "generated_custom_song_for_human_listening";
  if (!args.presetManifest) return "generated_two_vocal_songs_for_human_listening";
  if (args.sourcePresetManifestTask === "PX-050") return "generated_instrumental_batch_for_screening";
  return "generated_vocal_optimization_batch_for_screening";
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
