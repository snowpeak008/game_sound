import { createHash } from "node:crypto";
import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DEFAULT_PRESET_DIR = "tools/music/instrumental_quality_presets";
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-050-instrumental-quality-batch";
const TASK_ID = "PX-050";

export async function buildPx050InstrumentalQualityBatch({
  projectRoot = REPO_ROOT,
  presetDir = DEFAULT_PRESET_DIR,
  outputDir = DEFAULT_OUTPUT,
  maxSeeds = 8,
  inferenceSteps = 8,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const outputRoot = resolve(root, outputDir);
  const presetOutput = join(outputRoot, "presets");
  await mkdir(presetOutput, { recursive: true });

  const presets = await loadInstrumentalPresets(resolve(root, presetDir));
  const copied = [];
  for (const preset of presets) {
    const next = {
      ...preset,
      seed_candidates: preset.seed_candidates.slice(0, maxSeeds),
      instrumental_batch_metadata: {
        source_task: "PX-045",
        task: TASK_ID,
        final_quality_claim: false,
        can_replace_mg003: false,
        provider_green: false
      }
    };
    const presetPath = join(presetOutput, `${next.id}.json`);
    await writeFile(presetPath, JSON.stringify(next, null, 2) + "\n", "utf8");
    copied.push({
      track_id: next.id,
      preset_id: next.id,
      title: next.title,
      variant_id: "instrumental_base",
      focus: "instrumental_bgm",
      preset_path: toProjectPath(root, presetPath),
      seed_count: next.seed_candidates.length,
      duration_seconds: next.duration_seconds,
      instrumental: next.instrumental,
      caption_sha256: sha256Text(next.caption),
      lyrics_sha256: sha256Text(next.lyrics)
    });
  }

  const manifest = {
    schema_version: 1,
    task: TASK_ID,
    status: "px050_instrumental_batch_ready",
    generated_at: now().toISOString(),
    source: {
      preset_dir: toProjectPath(root, resolve(root, presetDir)),
      source_task: "PX-045"
    },
    batch_policy: {
      preset_count: copied.length,
      seeds_per_preset: maxSeeds,
      total_generation_attempts: copied.reduce((sum, preset) => sum + preset.seed_count, 0),
      inference_steps: inferenceSteps,
      mode: "instrumental",
      keep_best_per_preset: 1
    },
    presets: copied,
    runner: {
      command: "node",
      args: [
        "tools/music/run-vocal-quality-pack.mjs",
        "--no-default-presets",
        "--preset-manifest",
        toProjectPath(root, join(outputRoot, "manifest.json")),
        "--output-root",
        ".project-evidence/tests/PX-050-instrumental-quality-batch/generated",
        "--max-seeds",
        String(maxSeeds),
        "--inference-steps",
        String(inferenceSteps)
      ]
    },
    boundaries: {
      local_offline_source_development: true,
      model_generation_not_run_by_this_tool: true,
      final_quality_claim: false,
      can_replace_mg003: false,
      provider_green: false
    }
  };
  const manifestPath = join(outputRoot, "manifest.json");
  await writeFile(manifestPath, JSON.stringify(manifest, null, 2) + "\n", "utf8");
  await writeFile(join(outputRoot, "README.md"), buildReadme(manifest), "utf8");
  return manifest;
}

async function loadInstrumentalPresets(dir) {
  const entries = await readdir(dir, { withFileTypes: true });
  const presets = [];
  for (const entry of entries) {
    if (!entry.isFile() || !entry.name.endsWith(".json")) continue;
    const preset = await readJson(join(dir, entry.name));
    validateInstrumentalPreset(preset, entry.name);
    presets.push(preset);
  }
  return presets.sort((left, right) => left.id.localeCompare(right.id));
}

function validateInstrumentalPreset(preset, fileName) {
  if (preset.instrumental !== true) throw new Error(`${fileName} is not marked instrumental`);
  if (preset.vocal_language !== "instrumental") throw new Error(`${fileName} must use vocal_language=instrumental`);
  if (preset.lyrics !== "[Instrumental]") throw new Error(`${fileName} must use [Instrumental] lyrics sentinel`);
  if (!Array.isArray(preset.seed_candidates) || preset.seed_candidates.length === 0) throw new Error(`${fileName} has no seed candidates`);
  if (/lead vocal|mandarin vocal|lyrics sung/iu.test(preset.caption)) throw new Error(`${fileName} caption contains vocal wording`);
}

function buildReadme(manifest) {
  const rows = manifest.presets
    .map((preset) => `| ${preset.preset_id} | ${preset.title} | ${preset.seed_count} | ${preset.preset_path} |`)
    .join("\n");
  return `# PX-050 Instrumental Quality Batch

Status: \`${manifest.status}\`

This task prepares the non-vocal ACE-Step batch. The runner command below is
local/offline and uses the same normalization/QA path as PX-044, but this
builder does not run model inference.

\`\`\`powershell
${manifest.runner.command} ${manifest.runner.args.join(" ")}
\`\`\`

| Preset | Title | Seeds | Path |
|---|---|---:|---|
${rows}

Boundary: no final quality claim, no MG-003 pass, no provider green.
`;
}

async function readJson(path) {
  return JSON.parse(await readFile(path, "utf8"));
}

function toProjectPath(root, absolutePath) {
  return relative(root, absolutePath).replaceAll("\\", "/");
}

function sha256Text(text) {
  return createHash("sha256").update(text, "utf8").digest("hex");
}

function parseArgs(argv) {
  const args = {};
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--preset-dir") args.presetDir = argv[++index];
    else if (arg === "--output") args.outputDir = argv[++index];
    else if (arg === "--max-seeds") args.maxSeeds = Number(argv[++index]);
    else if (arg === "--inference-steps") args.inferenceSteps = Number(argv[++index]);
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return args;
}

async function main() {
  const manifest = await buildPx050InstrumentalQualityBatch(parseArgs(process.argv.slice(2)));
  console.log(JSON.stringify({ status: manifest.status, preset_count: manifest.presets.length, attempts: manifest.batch_policy.total_generation_attempts }, null, 2));
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
