import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { sha256Canonical } from "../jobs/generation-job-ledger.mjs";
import { createMusicMarkerSession, loadMusicMarkerSessionSchema } from "./music-marker-editor.mjs";
import { createMusicProviders } from "./music-provider.mjs";
import { PROCEDURAL_BGM_STYLE_PROFILES, renderProceduralBgm } from "./procedural-bgm-renderer.mjs";

export const PX039_LISTENING_PACK_ID = "px-039-local-longform-listening-pack";

export const PX039_STYLE_REQUESTS = Object.freeze([
  {
    slot: "01",
    slug: "open-consonant-felt-piano",
    label_zh: "01 开阔协和柔和钢琴",
    style_profile: PROCEDURAL_BGM_STYLE_PROFILES.OPEN_CONSONANT_FELT_PIANO,
    listening_focus_zh: "确认低中频是否更清楚、主音色是否舒服、循环段是否耐听。"
  },
  {
    slot: "02",
    slug: "bright-pizzicato-clockwork",
    label_zh: "02 明亮拨奏机械脉冲",
    style_profile: PROCEDURAL_BGM_STYLE_PROFILES.BRIGHT_PIZZICATO_CLOCKWORK,
    listening_focus_zh: "确认拨奏节奏是否清晰但不刺耳，是否比钢琴版更有游戏菜单感。"
  },
  {
    slot: "03",
    slug: "deep-felt-bass-pulse",
    label_zh: "03 深色柔和低频脉冲",
    style_profile: PROCEDURAL_BGM_STYLE_PROFILES.DEEP_FELT_BASS_PULSE,
    listening_focus_zh: "确认低频支撑是否更稳，整体是否偏闷或更适合长时间背景播放。"
  }
]);

const SAMPLE_RATE_HZ = 48000;
const DEFAULT_DURATION_MS = 60000;
const DEFAULT_OUTPUT_ROOT = ".project-evidence/tests/PX-039/listening-pack";
const DEFAULT_BRIEF_URL = new URL("../../tests/fixtures/music/audio-brief-bgm.v1.json", import.meta.url);

export async function buildPx039ListeningPack({
  projectRoot = defaultProjectRoot(),
  outputRootRelative = DEFAULT_OUTPUT_ROOT,
  durationMs = DEFAULT_DURATION_MS,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const generatedAt = now().toISOString();
  const brief = await buildLongformBrief(durationMs);
  const [providers, markerSchema] = await Promise.all([createMusicProviders(), loadMusicMarkerSessionSchema()]);
  const result = await providers.fake.run({
    job_id: "px-039-local-longform-listening-pack",
    brief,
    candidate_count: 1
  });
  const candidate = result.candidates[0];
  const markerSession = createMusicMarkerSession({ schema: markerSchema, candidate });
  const items = [];

  for (const request of PX039_STYLE_REQUESTS) {
    const outputRelativePath = `${outputRootRelative}/${request.slot}-${request.slug}.wav`;
    const renderReport = await renderProceduralBgm({
      candidate,
      markerSession,
      projectRoot: root,
      output_relative_path: outputRelativePath,
      render_stems: false,
      style_profile: request.style_profile,
      now
    });
    const fullMix = renderReport.outputs.find((output) => output.stem_id === "full_mix");
    items.push({
      slot: request.slot,
      label_zh: request.label_zh,
      style_profile: request.style_profile,
      listening_focus_zh: request.listening_focus_zh,
      output_relative_path: outputRelativePath,
      sha256: fullMix.sha256,
      bytes: fullMix.bytes,
      duration_seconds: Number((candidate.duration_frames / SAMPLE_RATE_HZ).toFixed(3)),
      audio: fullMix.audio,
      stats: fullMix.stats,
      arrangement: renderReport.arrangement,
      quality_proxy: renderReport.quality_proxy,
      render_fingerprint: renderReport.fingerprint
    });
  }

  const manifest = {
    schema_version: "1.0.0",
    pack_id: PX039_LISTENING_PACK_ID,
    generated_at: generatedAt,
    source_candidate_id: candidate.candidate_id,
    source_descriptor_sha256: candidate.descriptor_sha256,
    duration_seconds: Number((candidate.duration_frames / SAMPLE_RATE_HZ).toFixed(3)),
    audio_contract: {
      sample_rate_hz: SAMPLE_RATE_HZ,
      format: "wav_pcm24",
      channels: 2,
      deterministic: true,
      network_required: false,
      modelpack_required: false
    },
    structure: {
      kind: candidate.structure,
      segments: markerSession.segments.map((segment) => ({
        role: segment.role,
        start_seconds: Number((segment.range.start_frame / SAMPLE_RATE_HZ).toFixed(3)),
        end_seconds: Number((segment.range.end_frame / SAMPLE_RATE_HZ).toFixed(3))
      }))
    },
    items,
    boundaries: {
      release_deferred: true,
      signing_deferred: true,
      firewall_deferred: true,
      mg003_required: true,
      human_approved: false,
      provider_green: false,
      network_used: false,
      modelpack_used: false
    },
    fingerprint: "0".repeat(64)
  };
  manifest.fingerprint = sha256Canonical({ ...manifest, fingerprint: null });

  const manifestPath = resolve(root, outputRootRelative, "manifest.json");
  const readmePath = resolve(root, outputRootRelative, "README.md");
  await mkdir(dirname(manifestPath), { recursive: true });
  await writeFile(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`);
  await writeFile(readmePath, listeningPackMarkdown(manifest));
  return manifest;
}

async function buildLongformBrief(durationMs) {
  const brief = JSON.parse(await readFile(DEFAULT_BRIEF_URL, "utf8"));
  brief.duration = {
    ...brief.duration,
    target_ms: durationMs,
    hard_min_ms: Math.min(brief.duration.hard_min_ms ?? durationMs, durationMs),
    hard_max_ms: Math.max(brief.duration.hard_max_ms ?? durationMs, durationMs)
  };
  brief.user_intent = {
    ...brief.user_intent,
    prompt_text:
      "Three offline local longform BGM style previews with clear rhythm, pleasant timbre, low muddiness, and intro-loop-outro structure."
  };
  brief.content = {
    ...brief.content,
    bgm: {
      ...brief.content.bgm,
      mood_tags: ["focused", "clear rhythm", "pleasant timbre", "longform loop"],
      structure: "intro_loop_outro"
    }
  };
  brief.loop = "intro_loop_outro";
  return brief;
}

function listeningPackMarkdown(manifest) {
  const lines = [
    "# PX-039 Local Longform Listening Pack",
    "",
    "This pack contains three deterministic local WAV files for human listening.",
    "It does not use network, ModelPack generation, release signing, firewall approval or MG-003 approval.",
    "",
    `Duration: ${manifest.duration_seconds}s`,
    `Generated: ${manifest.generated_at}`,
    "",
    "| Slot | File | Focus |",
    "|---|---|---|"
  ];
  for (const item of manifest.items) {
    lines.push(`| ${item.label_zh} | \`${item.output_relative_path}\` | ${item.listening_focus_zh} |`);
  }
  lines.push("", "MG-003/final audio quality remains human-review-required.", "");
  return `${lines.join("\n")}`;
}

function defaultProjectRoot() {
  return resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");
}

async function main() {
  const [projectRoot = defaultProjectRoot()] = process.argv.slice(2);
  const manifest = await buildPx039ListeningPack({ projectRoot });
  console.log(JSON.stringify(manifest, null, 2));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();
