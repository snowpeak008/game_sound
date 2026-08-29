import { createHash } from "node:crypto";
import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-046-structure-contract";
const DEFAULT_PRESET_DIRS = [
  "tools/music/vocal_quality_presets",
  "tools/music/instrumental_quality_presets"
];

const ROLE_WEIGHT = Object.freeze({
  intro: 4,
  verse: 12,
  pre_chorus: 7,
  chorus: 14,
  bridge: 8,
  final_chorus: 11,
  loop: 40,
  outro: 4
});

export async function buildPx046StructureContract({
  projectRoot = REPO_ROOT,
  presetDirs = DEFAULT_PRESET_DIRS,
  presets = [],
  outputDir = DEFAULT_OUTPUT,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const presetPaths = presets.length > 0
    ? presets.map((preset) => resolveInput(root, preset))
    : await discoverPresetPaths(root, presetDirs);
  const outputRoot = resolveInput(root, outputDir);
  await mkdir(outputRoot, { recursive: true });

  const items = [];
  for (const presetPath of presetPaths) {
    const preset = await readJson(presetPath);
    items.push(buildStructureItem({ root, preset, presetPath }));
  }

  const manifest = {
    schema_version: 1,
    task: "PX-046",
    status: items.every((item) => item.structure_quality.long_structure_ready) ? "px046_structure_contract_ready" : "px046_structure_contract_attention",
    generated_at: now().toISOString(),
    preset_count: items.length,
    items,
    boundaries: {
      local_offline_source_development: true,
      model_generation_not_run: true,
      final_quality_claim: false,
      can_replace_mg003: false
    }
  };
  await writeFile(join(outputRoot, "manifest.json"), JSON.stringify(manifest, null, 2) + "\n", "utf8");
  await writeFile(join(outputRoot, "README.md"), renderReadme(manifest), "utf8");
  return manifest;
}

function buildStructureItem({ root, preset, presetPath }) {
  const duration = Number(preset.duration_seconds ?? 60);
  const sections = preset.instrumental === true
    ? instrumentalSections()
    : parseLyricSections(String(preset.lyrics ?? ""));
  const segments = allocateSegments(sections, duration);
  const roles = new Set(segments.map((segment) => segment.role));
  const quality = {
    long_structure_ready: preset.instrumental === true
      ? roles.has("intro") && roles.has("loop") && roles.has("outro")
      : roles.has("intro") && hasAny(roles, ["chorus", "final_chorus"]) && roles.has("outro") && segments.length >= 4,
    section_count: segments.length,
    has_intro: roles.has("intro"),
    has_verse: roles.has("verse"),
    has_chorus: hasAny(roles, ["chorus", "final_chorus"]),
    has_bridge: roles.has("bridge"),
    has_loop: roles.has("loop"),
    has_outro: roles.has("outro"),
    can_replace_listening_review: false
  };
  return {
    preset_id: preset.id,
    title: preset.title,
    preset_path: toProjectPath(root, presetPath),
    preset_sha256: sha256Text(JSON.stringify(preset)),
    instrumental: preset.instrumental === true,
    duration_seconds: duration,
    segment_count: segments.length,
    segments,
    structure_quality: quality
  };
}

export function parseLyricSections(lyrics) {
  const sections = [];
  let current = null;
  for (const rawLine of lyrics.split(/\r?\n/u)) {
    const line = rawLine.trim();
    const heading = line.match(/^\[([^\]]+)\]$/u);
    if (heading) {
      current = { role: normalizeRole(heading[1]), label: heading[1], lines: [] };
      sections.push(current);
    } else if (line && current) {
      current.lines.push(line);
    }
  }
  return sections;
}

function instrumentalSections() {
  return [
    { role: "intro", label: "Intro", lines: [] },
    { role: "loop", label: "Loop", lines: [] },
    { role: "outro", label: "Outro", lines: [] }
  ];
}

function normalizeRole(label) {
  const value = label.trim().toLowerCase().replaceAll("-", "_").replaceAll(" ", "_");
  if (value.startsWith("verse")) return "verse";
  if (value === "prechorus") return "pre_chorus";
  if (value === "final") return "final_chorus";
  return value;
}

function allocateSegments(sections, duration) {
  const weighted = sections.map((section) => ({
    ...section,
    weight: ROLE_WEIGHT[section.role] ?? Math.max(4, section.lines.length * 2)
  }));
  const totalWeight = weighted.reduce((sum, section) => sum + section.weight, 0) || 1;
  let cursor = 0;
  return weighted.map((section, index) => {
    const isLast = index === weighted.length - 1;
    const span = isLast ? duration - cursor : Number(((section.weight / totalWeight) * duration).toFixed(3));
    const start = Number(cursor.toFixed(3));
    const end = Number((cursor + span).toFixed(3));
    cursor += span;
    return {
      role: section.role,
      label: section.label,
      start_seconds: start,
      end_seconds: end,
      estimated_duration_seconds: Number((end - start).toFixed(3)),
      lyric_line_count: section.lines.length,
      has_text: section.lines.length > 0
    };
  });
}

function hasAny(set, values) {
  return values.some((value) => set.has(value));
}

async function discoverPresetPaths(root, presetDirs) {
  const result = [];
  for (const dir of presetDirs) {
    const absoluteDir = resolveInput(root, dir);
    const entries = await readdir(absoluteDir, { withFileTypes: true });
    for (const entry of entries) {
      if (entry.isFile() && entry.name.endsWith(".json")) result.push(join(absoluteDir, entry.name));
    }
  }
  return result.sort();
}

function renderReadme(manifest) {
  const lines = [
    "# PX-046 Music Structure Contract",
    "",
    `Status: ${manifest.status}`,
    `Presets: ${manifest.preset_count}`,
    "",
    "## Items",
    ""
  ];
  for (const item of manifest.items) {
    lines.push(`- ${item.preset_id}: ${item.segment_count} segments, ready=${item.structure_quality.long_structure_ready}`);
  }
  lines.push(
    "",
    "## Boundary",
    "",
    "This contract checks planned structure only. It does not inspect generated audio, approve final quality or replace MG-003.",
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
  const args = { outputDir: DEFAULT_OUTPUT, presets: [], presetDirs: [...DEFAULT_PRESET_DIRS] };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--output") args.outputDir = argv[++index];
    else if (arg === "--preset") args.presets.push(argv[++index]);
    else if (arg === "--preset-dir") args.presetDirs.push(argv[++index]);
    else if (arg === "--no-default-preset-dirs") args.presetDirs = [];
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return args;
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const manifest = await buildPx046StructureContract(args);
  console.log(JSON.stringify(manifest, null, 2));
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
