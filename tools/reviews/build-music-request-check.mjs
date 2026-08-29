import { createHash } from "node:crypto";
import { mkdir, readdir, readFile, stat, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DEFAULT_MANIFEST = ".project-evidence/tests/PX-080-world-cup-china-theme-song/world-cup-china-final-120s-zh/manifest.json";
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-080-request-risk-check";

function parseArgs(argv) {
  const args = {};
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--task") args.task = argv[++index];
    else if (arg === "--music-manifest") args.musicManifestPath = argv[++index];
    else if (arg === "--output") args.outputDir = argv[++index];
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return args;
}

export async function buildMusicRequestCheck({
  task = "PX-080",
  musicManifestPath = DEFAULT_MANIFEST,
  outputDir = DEFAULT_OUTPUT,
  now = () => new Date()
} = {}) {
  const outputRoot = resolveInput(outputDir);
  await mkdir(outputRoot, { recursive: true });
  const manifestPath = resolveInput(musicManifestPath);
  const musicManifest = await readJson(manifestPath);
  const selectedAudio = musicManifest.selected_audio;
  if (!selectedAudio?.path) throw new Error("Music manifest has no selected_audio.path");

  const selectedPath = resolveInput(selectedAudio.path);
  const selectedBytes = await readFile(selectedPath);
  const actualSongSha = sha256(selectedBytes);
  const qa = bestCandidateQa(musicManifest);
  const expectedDuration = Number(musicManifest.request?.duration_seconds ?? qa?.source?.duration_seconds ?? 0);
  const promptText = `${musicManifest.request?.caption ?? ""}\n${musicManifest.request?.lyrics ?? ""}`;
  const promptRiskFlags = promptRiskFlagsFor(promptText);
  const technicalRiskFlags = technicalRiskFlagsFor({
    qa,
    expectedDuration,
    selectedAudio,
    actualSongSha
  });
  const duplicateScan = await scanTextReferences({
    sha256Value: selectedAudio.sha256,
    excludedRoots: [dirname(manifestPath), dirname(dirname(manifestPath)), outputRoot]
  });
  const duplicateFlags = duplicateScan.length > 0 ? ["song_sha256_seen_outside_current_request"] : [];
  const allFlags = [...promptRiskFlags, ...technicalRiskFlags, ...duplicateFlags];

  const result = {
    schema_version: 1,
    task,
    status: allFlags.length === 0 ? "music_request_local_risk_check_pass_source_stage" : "music_request_local_risk_check_attention",
    generated_at: now().toISOString(),
    music: {
      title: musicManifest.title,
      manifest_path: toProjectPath(manifestPath),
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
      technical_risk_flags: technicalRiskFlags,
      duplicate_reference_count_outside_current_request: duplicateScan.length
    },
    duplicate_scan: {
      scope: ".project-evidence/tests json/md/csv files excluding current request output",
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

  await writeFile(join(outputRoot, "risk-check.json"), JSON.stringify(result, null, 2) + "\n", "utf8");
  await writeFile(join(outputRoot, "README.md"), readme(result), "utf8");
  return result;
}

function bestCandidateQa(manifest) {
  const selected = manifest.candidates?.find((candidate) => candidate.seed === manifest.selected_seed);
  return selected?.qa ?? null;
}

function technicalRiskFlagsFor({ qa, expectedDuration, selectedAudio, actualSongSha }) {
  const flags = [];
  const source = qa?.source ?? {};
  if (actualSongSha !== selectedAudio.sha256) flags.push("selected_audio_sha256_mismatch");
  if (source.sample_rate_hz !== 48000) flags.push("song_sample_rate_not_48000");
  if (source.channels !== 2) flags.push("song_not_stereo");
  if (source.codec_name !== "pcm_s24le") flags.push("song_not_pcm24");
  if (expectedDuration > 0 && Math.abs(Number(source.duration_seconds ?? 0) - expectedDuration) > 0.5) {
    flags.push("song_duration_outside_expected_tolerance");
  }
  if (Number(source.peak_dbfs ?? 0) > -0.2) flags.push("song_peak_too_close_to_full_scale");
  return flags;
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

async function scanTextReferences({ sha256Value, excludedRoots }) {
  const matches = [];
  if (!sha256Value) return matches;
  const root = resolve(REPO_ROOT, ".project-evidence/tests");
  try {
    await stat(root);
  } catch {
    return matches;
  }
  const files = await walk(root);
  for (const file of files) {
    if (![".json", ".md", ".csv"].some((suffix) => file.endsWith(suffix))) continue;
    if (excludedRoots.some((excluded) => isWithin(excluded, file))) continue;
    const text = await readFile(file, "utf8");
    if (text.includes(sha256Value)) matches.push(toProjectPath(file));
  }
  return matches;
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
  return `# ${manifest.task} Music Request Risk Check

Status: \`${manifest.status}\`

Source-stage local risk passed: \`${manifest.summary.source_stage_local_risk_passed}\`

Risk flags: ${manifest.summary.risk_flags.length === 0 ? "none" : manifest.summary.risk_flags.join(", ")}

This check is local-only: prompt risk terms, technical audio contract, and exact
SHA reuse inside local evidence. It is not external copyright clearance and does
not approve final subjective quality.
`;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  buildMusicRequestCheck(parseArgs(process.argv.slice(2)))
    .then((manifest) => {
      console.log(JSON.stringify({ status: manifest.status, summary: manifest.summary }, null, 2));
    })
    .catch((error) => {
      console.error(error);
      process.exitCode = 1;
    });
}
