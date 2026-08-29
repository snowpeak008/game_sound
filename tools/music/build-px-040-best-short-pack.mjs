import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { sha256Canonical } from "../jobs/generation-job-ledger.mjs";
import { createMusicMarkerSession, editMusicMarkers, loadMusicMarkerSessionSchema } from "./music-marker-editor.mjs";
import { createMusicProviders } from "./music-provider.mjs";
import { PROCEDURAL_BGM_STYLE_PROFILES, renderProceduralBgm } from "./procedural-bgm-renderer.mjs";

export const PX040_BEST_SHORT_PACK_ID = "px-040-best-effort-short-music-pack";

export const PX040_STYLE_REQUESTS = Object.freeze([
  {
    slot: "01",
    slug: "soft-felt-piano-nocturne",
    label_zh: "01 柔和钢琴夜曲",
    style_profile: PROCEDURAL_BGM_STYLE_PROFILES.BEST_FELT_PIANO_NOCTURNE,
    design_intent_zh: "用同族柔和钢琴、低音和极轻铺底做当前最稳妥的耐听方向。",
    listening_focus_zh: "重点听主音色是否舒服、是否还像廉价合成器、低中频是否清楚。"
  },
  {
    slot: "02",
    slug: "crystal-pluck-arpeggio",
    label_zh: "02 晶体拨奏琶音",
    style_profile: PROCEDURAL_BGM_STYLE_PROFILES.BEST_CRYSTAL_PLUCK_ARP,
    design_intent_zh: "用清晰短拨奏和轻量琶音做最有游戏循环感的方向。",
    listening_focus_zh: "重点听节奏是否清楚、拨奏是否刺耳、是否比钢琴版更有记忆点。"
  },
  {
    slot: "03",
    slug: "warm-analog-bass-pulse",
    label_zh: "03 暖低频脉冲",
    style_profile: PROCEDURAL_BGM_STYLE_PROFILES.BEST_WARM_ANALOG_PULSE,
    design_intent_zh: "用圆润低频脉冲、暖钢琴回答和轻铺底做深色但不糊的方向。",
    listening_focus_zh: "重点听低频是否稳、整体是否偏闷、长时间背景感是否更好。"
  }
]);

const SAMPLE_RATE_HZ = 48000;
const DEFAULT_DURATION_MS = 24000;
const DEFAULT_OUTPUT_ROOT = ".project-evidence/tests/PX-040/best-short-pack";
const DEFAULT_BRIEF_URL = new URL("../../tests/fixtures/music/audio-brief-bgm.v1.json", import.meta.url);

export async function buildPx040BestShortPack({
  projectRoot = defaultProjectRoot(),
  outputRootRelative = DEFAULT_OUTPUT_ROOT,
  durationMs = DEFAULT_DURATION_MS,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const generatedAt = now().toISOString();
  const brief = await buildBestShortBrief(durationMs);
  const [providers, markerSchema] = await Promise.all([createMusicProviders(), loadMusicMarkerSessionSchema()]);
  const result = await providers.fake.run({
    job_id: "px-040-best-effort-short-music-pack",
    brief,
    candidate_count: 1
  });
  const candidate = result.candidates[0];
  const markerSession = createShortShowcaseMarkerSession({ schema: markerSchema, candidate, now });
  const items = [];

  for (const request of PX040_STYLE_REQUESTS) {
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
      design_intent_zh: request.design_intent_zh,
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
    pack_id: PX040_BEST_SHORT_PACK_ID,
    generated_at: generatedAt,
    source_candidate_id: candidate.candidate_id,
    source_descriptor_sha256: candidate.descriptor_sha256,
    quality_intent: "best_effort_current_local_procedural_renderer_short_music",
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
      kind: "short_showcase_intro_core_outro",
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
      modelpack_used: false,
      final_quality_claim: false
    },
    fingerprint: "0".repeat(64)
  };
  manifest.fingerprint = sha256Canonical({ ...manifest, fingerprint: null });

  const manifestPath = resolve(root, outputRootRelative, "manifest.json");
  const readmePath = resolve(root, outputRootRelative, "README.md");
  await mkdir(dirname(manifestPath), { recursive: true });
  await writeFile(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`);
  await writeFile(readmePath, bestShortPackMarkdown(manifest));
  return manifest;
}

async function buildBestShortBrief(durationMs) {
  const brief = JSON.parse(await readFile(DEFAULT_BRIEF_URL, "utf8"));
  brief.duration = {
    ...brief.duration,
    target_ms: durationMs,
    hard_min_ms: durationMs,
    hard_max_ms: durationMs
  };
  brief.user_intent = {
    ...brief.user_intent,
    prompt_text:
      "Three short best-effort local BGM sketches prioritizing pleasant timbre, clean instrument separation, low masking, and clear rhythm over long structure."
  };
  brief.content = {
    ...brief.content,
    bgm: {
      ...brief.content.bgm,
      mood_tags: ["pleasant timbre", "clean rhythm", "short showcase", "low masking"],
      bpm: { target: 120, min: 120, max: 120 },
      key: "D minor",
      structure: "intro_loop_outro"
    }
  };
  brief.loop = "intro_loop_outro";
  return brief;
}

function createShortShowcaseMarkerSession({ schema, candidate, now }) {
  const session = createMusicMarkerSession({ schema, candidate });
  const introEnd = secondsToFrames(4);
  const outroStart = candidate.duration_frames - secondsToFrames(4);
  return editMusicMarkers({
    schema,
    session,
    base_revision: session.revision,
    now,
    segmentEdits: [
      { segment_id: "intro", end_frame: introEnd, handle_in_frames: 0, handle_out_frames: 0 },
      { segment_id: "loop", start_frame: introEnd, end_frame: outroStart, handle_in_frames: 0, handle_out_frames: 0 },
      { segment_id: "outro", start_frame: outroStart, end_frame: candidate.duration_frames, handle_in_frames: 0, handle_out_frames: 0 }
    ]
  });
}

function bestShortPackMarkdown(manifest) {
  const lines = [
    "# PX-040 Best-Effort Short Music Pack",
    "",
    "This pack contains three deterministic local WAV files designed as the current best-effort short music sketches in the procedural renderer.",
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
  lines.push("", "Final music quality still requires human listening feedback.", "");
  return `${lines.join("\n")}`;
}

function secondsToFrames(seconds) {
  return Math.round(seconds * SAMPLE_RATE_HZ);
}

function defaultProjectRoot() {
  return resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");
}

async function main() {
  const [projectRoot = defaultProjectRoot()] = process.argv.slice(2);
  const manifest = await buildPx040BestShortPack({ projectRoot });
  console.log(JSON.stringify(manifest, null, 2));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();
