import { createHash } from "node:crypto";
import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DEFAULT_PLAN = ".project-evidence/tests/PX-043-quality-iteration/quality-iteration-plan.json";
const DEFAULT_PRESET_DIR = "tools/music/vocal_quality_presets";
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-044-vocal-optimization-batch";

export async function buildPx044VocalOptimizationPresets({
  projectRoot = REPO_ROOT,
  planPath = DEFAULT_PLAN,
  presetDir = DEFAULT_PRESET_DIR,
  outputDir = DEFAULT_OUTPUT,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const plan = await readJson(resolveInput(root, planPath));
  const outputRoot = resolveInput(root, outputDir);
  const presetOutput = join(outputRoot, "presets");
  await mkdir(presetOutput, { recursive: true });

  const basePresets = await loadBasePresets(resolveInput(root, presetDir));
  const generated = [];
  for (const track of plan.track_plans ?? []) {
    const base = basePresets.get(track.preset_id);
    if (!base) throw new Error(`Missing base vocal quality preset for ${track.preset_id}`);
    for (const variant of track.next_generation?.prompt_variants ?? []) {
      const preset = buildPreset({ base, track, variant, plan });
      const presetPath = join(presetOutput, `${preset.id}.json`);
      await writeFile(presetPath, JSON.stringify(preset, null, 2) + "\n", "utf8");
      generated.push({
        track_id: track.preset_id,
        title: base.title,
        variant_id: variant.variant_id,
        focus: variant.focus,
        preset_id: preset.id,
        preset_path: toProjectPath(root, presetPath),
        seed_count: preset.seed_candidates.length,
        caption_sha256: sha256Text(preset.caption),
        lyrics_sha256: sha256Text(preset.lyrics)
      });
    }
  }

  const manifest = {
    schema_version: 1,
    task: "PX-044",
    status: "px044_vocal_optimization_presets_ready",
    generated_at: now().toISOString(),
    source: {
      plan_path: toProjectPath(root, resolveInput(root, planPath)),
      plan_sha256: sha256Text(JSON.stringify(plan))
    },
    batch_policy: {
      track_count: plan.track_plans?.length ?? 0,
      prompt_variants_per_track: plan.next_batch_policy?.prompt_variants_per_track ?? 3,
      seeds_per_preset: plan.next_batch_policy?.seeds_per_track ?? 8,
      total_presets: generated.length,
      total_generation_attempts: generated.reduce((sum, item) => sum + item.seed_count, 0),
      inference_steps: plan.next_batch_policy?.inference_steps ?? 8,
      keep_best_per_track: plan.next_batch_policy?.keep_best_per_track ?? 2
    },
    presets: generated,
    runner: {
      command: "node",
      args: [
        "tools/music/run-vocal-quality-pack.mjs",
        "--no-default-presets",
        "--preset-manifest",
        toProjectPath(root, join(outputRoot, "manifest.json")),
        "--output-root",
        ".project-evidence/tests/PX-044-vocal-optimization-batch/generated",
        "--max-seeds",
        String(plan.next_batch_policy?.seeds_per_track ?? 8),
        "--inference-steps",
        String(plan.next_batch_policy?.inference_steps ?? 8)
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
  await writeFile(join(outputRoot, "README.md"), renderReadme(manifest), "utf8");
  return manifest;
}

function buildPreset({ base, track, variant, plan }) {
  const seeds = seedCandidates(`${base.id}:${variant.focus}:${plan.source?.review_sha256 ?? ""}`, track.next_generation?.recommended_seed_count ?? 8);
  return {
    ...base,
    id: `${base.id}-${variant.focus}-px044`,
    title: `${base.title} ${focusTitle(variant.focus)}`,
    seed_candidates: seeds,
    bpm: track.next_generation?.bpm ?? base.bpm,
    keyscale: track.next_generation?.keyscale ?? base.keyscale,
    vocal_language: track.next_generation?.vocal_language ?? base.vocal_language,
    caption: [
      base.caption,
      variant.caption_addendum,
      "This is a source-development PX-044 optimization candidate after user review accepted PX-042 as passable but not high quality.",
      "Prioritize musicality, emotion, clear vocal delivery, coherent structure, and a polished non-muddy mix."
    ].join(" "),
    lyrics: base.lyrics,
    optimization_metadata: {
      source_task: "PX-043",
      source_preset_id: base.id,
      source_selected_seed: track.current_selected_seed ?? null,
      focus: variant.focus,
      variant_id: variant.variant_id,
      human_status: track.human_status,
      optimization_targets: track.optimization_targets ?? [],
      final_quality_claim: false,
      can_replace_mg003: false
    }
  };
}

function focusTitle(focus) {
  return `优化-${focus.replaceAll("_", "-")}`;
}

function seedCandidates(input, count) {
  const digest = createHash("sha256").update(input, "utf8").digest();
  const base = 2026072000 + digest.readUInt16BE(0);
  return Array.from({ length: count }, (_, index) => base + index);
}

async function loadBasePresets(dir) {
  const entries = await readdir(dir, { withFileTypes: true });
  const presets = new Map();
  for (const entry of entries) {
    if (!entry.isFile() || !entry.name.endsWith(".json")) continue;
    const preset = await readJson(join(dir, entry.name));
    presets.set(preset.id, preset);
  }
  return presets;
}

function renderReadme(manifest) {
  const lines = [
    "# PX-044 Vocal Optimization Batch",
    "",
    `Status: ${manifest.status}`,
    "",
    `Presets: ${manifest.batch_policy.total_presets}`,
    `Generation attempts if executed: ${manifest.batch_policy.total_generation_attempts}`,
    "",
    "## Runner",
    "",
    "```powershell",
    `${manifest.runner.command} ${manifest.runner.args.join(" ")}`,
    "```",
    "",
    "## Presets",
    ""
  ];
  for (const preset of manifest.presets) {
    lines.push(`- ${preset.preset_id}: ${preset.focus}, ${preset.seed_count} seeds`);
  }
  lines.push(
    "",
    "## Boundary",
    "",
    "This tool prepares optimization presets only. It does not run ACE-Step, approve final quality, pass MG-003 or change provider green status.",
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

function sha256Text(text) {
  return createHash("sha256").update(text, "utf8").digest("hex");
}

function parseArgs(argv) {
  const args = { planPath: DEFAULT_PLAN, presetDir: DEFAULT_PRESET_DIR, outputDir: DEFAULT_OUTPUT };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--plan") args.planPath = argv[++index];
    else if (arg === "--preset-dir") args.presetDir = argv[++index];
    else if (arg === "--output") args.outputDir = argv[++index];
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return args;
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const manifest = await buildPx044VocalOptimizationPresets(args);
  console.log(JSON.stringify(manifest, null, 2));
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
