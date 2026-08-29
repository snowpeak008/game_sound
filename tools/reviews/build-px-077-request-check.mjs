import { createHash } from "node:crypto";
import { mkdir, readdir, readFile, stat, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DEFAULT_MUSIC_MANIFEST = ".project-evidence/tests/PX-077-heartbreak-electronic-song/heartbreak-electronic-60s-zh/manifest.json";
const DEFAULT_SFX_MANIFEST = ".project-evidence/tests/PX-077-requested-sfx-check-pack/manifest.json";
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-077-request-risk-check";

function parseArgs(argv) {
  const args = {};
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--music-manifest") args.musicManifestPath = argv[++index];
    else if (arg === "--sfx-manifest") args.sfxManifestPath = argv[++index];
    else if (arg === "--output") args.outputDir = argv[++index];
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return args;
}

export async function buildPx077RequestCheck({
  musicManifestPath = DEFAULT_MUSIC_MANIFEST,
  sfxManifestPath = DEFAULT_SFX_MANIFEST,
  outputDir = DEFAULT_OUTPUT,
  now = () => new Date()
} = {}) {
  const outputRoot = resolveInput(outputDir);
  await mkdir(outputRoot, { recursive: true });
  const musicManifest = await readJson(resolveInput(musicManifestPath));
  const sfxManifest = await readJson(resolveInput(sfxManifestPath));
  const selectedAudio = musicManifest.selected_audio;
  if (!selectedAudio?.path) throw new Error("PX-077 music manifest has no selected_audio.path");
  const selectedPath = resolveInput(selectedAudio.path);
  const selectedBytes = await readFile(selectedPath);
  const actualSongSha = sha256(selectedBytes);
  const duplicateScan = await scanJsonReferences({
    sha256Values: [selectedAudio.sha256, sfxManifest.output_audio.sha256],
    excludedRoots: [
      resolve(REPO_ROOT, ".project-evidence/tests/PX-077-heartbreak-electronic-song"),
      resolve(REPO_ROOT, ".project-evidence/tests/PX-077-requested-sfx-check-pack"),
      outputRoot
    ]
  });

  const promptRiskFlags = promptRiskFlagsFor(`${musicManifest.request.caption}\n${musicManifest.request.lyrics}`);
  const qa = bestCandidateQa(musicManifest);
  const songTechnicalFlags = [];
  if (actualSongSha !== selectedAudio.sha256) songTechnicalFlags.push("selected_audio_sha256_mismatch");
  if (qa?.source?.sample_rate_hz !== 48000) songTechnicalFlags.push("song_sample_rate_not_48000");
  if (qa?.source?.channels !== 2) songTechnicalFlags.push("song_not_stereo");
  if (qa?.source?.codec_name !== "pcm_s24le") songTechnicalFlags.push("song_not_pcm24");
  if (Number(qa?.source?.duration_seconds ?? 0) < 59.5) songTechnicalFlags.push("song_duration_shorter_than_expected");
  if (Number(qa?.source?.peak_dbfs ?? 0) > -0.2) songTechnicalFlags.push("song_peak_too_close_to_full_scale");

  const sfxFlags = [];
  if (sfxManifest.technical_risk_check?.status !== "pass_source_stage_technical_contract") sfxFlags.push("sfx_technical_contract_not_passed");
  if ((sfxManifest.technical_risk_check?.risk_flags ?? []).length > 0) sfxFlags.push(...sfxManifest.technical_risk_check.risk_flags);
  if (sfxManifest.source_boundary?.external_source_assets?.length > 0) sfxFlags.push("sfx_external_source_asset_present");
  if (sfxManifest.source_boundary?.network_required !== false) sfxFlags.push("sfx_network_boundary_not_false");

  const duplicateFlags = [];
  if ((duplicateScan[selectedAudio.sha256] ?? []).length > 0) duplicateFlags.push("song_sha256_seen_outside_px077");
  if ((duplicateScan[sfxManifest.output_audio.sha256] ?? []).length > 0) duplicateFlags.push("sfx_sha256_seen_outside_px077");

  const allFlags = [...promptRiskFlags, ...songTechnicalFlags, ...sfxFlags, ...duplicateFlags];
  const manifest = {
    schema_version: 1,
    task: "PX-077",
    status: allFlags.length === 0 ? "px077_request_local_risk_check_pass_source_stage" : "px077_request_local_risk_check_attention",
    generated_at: now().toISOString(),
    music: {
      title: musicManifest.title,
      selected_audio_path: toProjectPath(selectedPath),
      selected_audio_sha256: selectedAudio.sha256,
      selected_audio_sha256_match: actualSongSha === selectedAudio.sha256,
      selected_seed: musicManifest.selected_seed,
      selected_score: musicManifest.selected_score,
      qa: {
        sample_rate_hz: qa?.source?.sample_rate_hz ?? null,
        channels: qa?.source?.channels ?? null,
        codec_name: qa?.source?.codec_name ?? null,
        duration_seconds: qa?.source?.duration_seconds ?? null,
        peak_dbfs: round(qa?.source?.peak_dbfs ?? null),
        rms_dbfs: round(qa?.source?.rms_dbfs ?? null)
      },
      prompt_risk_flags: promptRiskFlags,
      technical_risk_flags: songTechnicalFlags,
      duplicate_reference_count_outside_px077: (duplicateScan[selectedAudio.sha256] ?? []).length
    },
    sfx: {
      combined_audio_path: sfxManifest.output_audio.path,
      combined_audio_sha256: sfxManifest.output_audio.sha256,
      duration_seconds: sfxManifest.output_audio.duration_seconds,
      layout: sfxManifest.layout,
      technical_risk_flags: sfxFlags,
      source_kind: sfxManifest.source_boundary?.source_kind ?? null,
      real_sfx_modelpack_used: sfxManifest.source_boundary?.real_sfx_modelpack_used === true,
      duplicate_reference_count_outside_px077: (duplicateScan[sfxManifest.output_audio.sha256] ?? []).length
    },
    duplicate_scan: {
      scope: ".project-evidence/tests json/md/csv files excluding current PX-077 outputs",
      matches: duplicateScan
    },
    summary: {
      source_stage_local_risk_passed: allFlags.length === 0,
      risk_flags: allFlags,
      legal_clearance_claim: false,
      final_quality_claim: false,
      provider_green: false
    },
    boundaries: {
      local_offline_source_development: true,
      external_copyright_database_checked: false,
      legal_clearance_claim: false,
      final_quality_claim: false,
      human_listening_required: true,
      network_required: false,
      provider_green: false
    }
  };

  await writeFile(join(outputRoot, "risk-check.json"), JSON.stringify(manifest, null, 2) + "\n", "utf8");
  await writeFile(join(outputRoot, "README.md"), readme(manifest), "utf8");
  return manifest;
}

function bestCandidateQa(manifest) {
  const selected = manifest.candidates?.find((candidate) => candidate.seed === manifest.selected_seed);
  return selected?.qa ?? null;
}

function promptRiskFlagsFor(text) {
  const flags = [];
  const normalized = text.toLocaleLowerCase("en-US");
  const patterns = [
    ["living_artist_style_request", /\b(in the style of|sound like|sounds like|voice of)\b/iu],
    ["cover_or_remix_request", /\b(cover|remix|sample from|interpolate)\b/iu],
    ["chinese_imitation_request", /(模仿|翻唱|改编自|采样|像.*唱|像.*风格)/u],
    ["famous_melody_reference", /(某首歌|原曲|经典旋律|知名旋律|版权歌曲)/u]
  ];
  for (const [flag, pattern] of patterns) {
    if (pattern.test(normalized)) flags.push(flag);
  }
  return flags;
}

async function scanJsonReferences({ sha256Values, excludedRoots }) {
  const result = Object.fromEntries(sha256Values.map((value) => [value, []]));
  const root = resolve(REPO_ROOT, ".project-evidence/tests");
  try {
    await stat(root);
  } catch {
    return result;
  }
  const files = await walk(root);
  for (const file of files) {
    if (![".json", ".md", ".csv"].some((suffix) => file.endsWith(suffix))) continue;
    if (excludedRoots.some((excluded) => isWithin(excluded, file))) continue;
    const text = await readFile(file, "utf8");
    for (const value of sha256Values) {
      if (value && text.includes(value)) result[value].push(toProjectPath(file));
    }
  }
  return result;
}

async function walk(root) {
  const files = [];
  async function visit(dir) {
    const entries = await readdir(dir, { withFileTypes: true });
    for (const entry of entries) {
      const child = join(dir, entry.name);
      if (entry.isDirectory()) await visit(child);
      else if (entry.isFile()) files.push(child);
    }
  }
  await visit(root);
  return files;
}

function isWithin(root, candidate) {
  const rel = relative(root, candidate);
  return rel === "" || (!rel.startsWith("..") && !isAbsolute(rel));
}

async function readJson(path) {
  return JSON.parse(await readFile(path, "utf8"));
}

function resolveInput(path) {
  return isAbsolute(path) ? resolve(path) : resolve(REPO_ROOT, path);
}

function toProjectPath(path) {
  return relative(REPO_ROOT, path).replaceAll("\\", "/");
}

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function round(value) {
  if (value === null || value === undefined || !Number.isFinite(Number(value))) return null;
  return Number(Number(value).toFixed(3));
}

function readme(manifest) {
  return `# PX-077 Request Risk Check

Status: \`${manifest.status}\`

Source-stage local risk passed: \`${manifest.summary.source_stage_local_risk_passed}\`

Risk flags: ${manifest.summary.risk_flags.length === 0 ? "none" : manifest.summary.risk_flags.join(", ")}

This check is local-only: prompt risk terms, technical audio contract, exact SHA
reuse inside local evidence, and SFX source boundary. It is not external
copyright clearance and does not approve final subjective quality.
`;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  buildPx077RequestCheck(parseArgs(process.argv.slice(2)))
    .then((manifest) => {
      console.log(JSON.stringify({ status: manifest.status, summary: manifest.summary }, null, 2));
    })
    .catch((error) => {
      console.error(error);
      process.exitCode = 1;
    });
}
