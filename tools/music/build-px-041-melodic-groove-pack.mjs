import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { sha256Canonical } from "../jobs/generation-job-ledger.mjs";
import { createMusicMarkerSession, editMusicMarkers, loadMusicMarkerSessionSchema } from "./music-marker-editor.mjs";
import { createMusicProviders } from "./music-provider.mjs";
import { PROCEDURAL_BGM_STYLE_PROFILES, renderProceduralBgm } from "./procedural-bgm-renderer.mjs";

export const PX041_MELODIC_GROOVE_PACK_ID = "px-041-melodic-groove-music-pack";

export const PX041_STYLE_REQUESTS = Object.freeze([
  {
    slot: "01",
    slug: "melodic-piano-groove",
    label_zh: "01 旋律钢琴律动",
    style_profile: PROCEDURAL_BGM_STYLE_PROFILES.MELODIC_PIANO_GROOVE,
    design_intent_zh: "用四小节钢琴旋律动机、二四拍重拍和切分低音修复 PX-040 缺少旋律/节奏的问题。",
    listening_focus_zh: "重点听是否能听出旋律句子、重拍是否明确、低音是否在推动律动。"
  },
  {
    slot: "02",
    slug: "crystal-hook-groove",
    label_zh: "02 晶体 Hook 律动",
    style_profile: PROCEDURAL_BGM_STYLE_PROFILES.CRYSTAL_HOOK_GROOVE,
    design_intent_zh: "用短拨奏 Hook、backbeat 和 counter pluck 做更像游戏循环的清晰版本。",
    listening_focus_zh: "重点听 Hook 是否有记忆点、节奏是否比 PX-040 更像一段音乐、拨奏是否刺耳。"
  },
  {
    slot: "03",
    slug: "warm-synth-bass-groove",
    label_zh: "03 暖合成低音律动",
    style_profile: PROCEDURAL_BGM_STYLE_PROFILES.WARM_SYNTH_BASS_GROOVE,
    design_intent_zh: "用暖合成低音 ostinato、鼓组 backbeat 和短 lead answer 做更强 groove 的版本。",
    listening_focus_zh: "重点听低音律动是否成立、是否有明显拍点、lead answer 是否能形成旋律回应。"
  }
]);

const SAMPLE_RATE_HZ = 48000;
const DEFAULT_DURATION_MS = 32000;
const DEFAULT_OUTPUT_ROOT = ".project-evidence/tests/PX-041/melodic-groove-pack";
const DEFAULT_BRIEF_URL = new URL("../../tests/fixtures/music/audio-brief-bgm.v1.json", import.meta.url);

export async function buildPx041MelodicGroovePack({
  projectRoot = defaultProjectRoot(),
  outputRootRelative = DEFAULT_OUTPUT_ROOT,
  durationMs = DEFAULT_DURATION_MS,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const generatedAt = now().toISOString();
  const brief = await buildMelodicGrooveBrief(durationMs);
  const [providers, markerSchema] = await Promise.all([createMusicProviders(), loadMusicMarkerSessionSchema()]);
  const result = await providers.fake.run({
    job_id: "px-041-melodic-groove-music-pack",
    brief,
    candidate_count: 1
  });
  const candidate = result.candidates[0];
  const markerSession = createMelodicGrooveMarkerSession({ schema: markerSchema, candidate, now });
  const barCount = Math.round(candidate.duration_frames / secondsToFrames(2));
  const packMusicFeatures = {
    rhythm_grid: "16th_note",
    has_backbeat: true,
    has_syncopated_bass: true,
    has_melody_motif: true,
    has_phrase_variation: true,
    bar_count: barCount
  };
  const items = [];

  for (const request of PX041_STYLE_REQUESTS) {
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
      music_features: renderReport.arrangement.music_features,
      quality_proxy: renderReport.quality_proxy,
      render_fingerprint: renderReport.fingerprint
    });
  }

  const manifest = {
    schema_version: "1.0.0",
    pack_id: PX041_MELODIC_GROOVE_PACK_ID,
    generated_at: generatedAt,
    source_candidate_id: candidate.candidate_id,
    source_descriptor_sha256: candidate.descriptor_sha256,
    quality_intent: "melody_and_groove_repair_current_local_procedural_renderer",
    duration_seconds: Number((candidate.duration_frames / SAMPLE_RATE_HZ).toFixed(3)),
    music_features: packMusicFeatures,
    audio_contract: {
      sample_rate_hz: SAMPLE_RATE_HZ,
      format: "wav_pcm24",
      channels: 2,
      deterministic: true,
      network_required: false,
      modelpack_required: false
    },
    structure: {
      kind: "sixteen_bar_intro_core_outro_melodic_groove",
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
  await writeFile(readmePath, melodicGroovePackMarkdown(manifest));
  return manifest;
}

async function buildMelodicGrooveBrief(durationMs) {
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
      "Three local BGM sketches that must contain a clear melody motif, backbeat rhythm, syncopated bass groove, and a 16-bar intro/core/outro songform."
  };
  brief.content = {
    ...brief.content,
    bgm: {
      ...brief.content.bgm,
      mood_tags: ["melody motif", "backbeat groove", "syncopated bass", "16th-note grid"],
      bpm: { target: 120, min: 120, max: 120 },
      key: "D minor",
      structure: "intro_loop_outro"
    }
  };
  brief.loop = "intro_loop_outro";
  return brief;
}

function createMelodicGrooveMarkerSession({ schema, candidate, now }) {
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

function melodicGroovePackMarkdown(manifest) {
  const lines = [
    "# PX-041 Melodic Groove Music Pack",
    "",
    "This pack is a repair pass after PX-040 was judged as instrument hits without real melody or rhythm.",
    "Each WAV is a deterministic local 16-bar sketch with 16th-note grid, melody motif, backbeat drums, syncopated bass and intro/core/outro structure.",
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
  const manifest = await buildPx041MelodicGroovePack({ projectRoot });
  console.log(JSON.stringify(manifest, null, 2));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();
