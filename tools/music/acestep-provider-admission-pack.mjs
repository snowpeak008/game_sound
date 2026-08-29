import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import {
  ACE_STEP_MUSIC_PROVIDER_ID,
  AceStepSourcePackMusicProvider,
  createMusicProviders,
  loadDefaultAudioBriefSchema,
  loadMusicProviderResultSchema,
  validateMusicProviderResult
} from "./music-provider.mjs";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DEFAULT_SOURCE_PACK = ".project-evidence/tests/PX-048-vocal-listening-pack/manifest.json";
const DEFAULT_SOURCE_REVIEW = "tools/music/vocal_quality_reviews/px-048-user-source-review.zh.json";
const DEFAULT_PX049_EVIDENCE = ".project-evidence/tests/PX-049-acestep-source-pack-provider/manifest.json";
const DEFAULT_RUNTIME_MANIFEST = "licenses/runtime/acestep-p0-020-runtime.v1.json";
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-068-acestep-provider-admission";
const TASK_ID = "PX-068";

export const PX068_STATUS_READY = "px068_acestep_source_stage_provider_admitted_generation_blocked";
export const PX068_STATUS_BLOCKED = "px068_acestep_provider_admission_blocked_no_source_stage_route";

export async function buildPx068AceStepProviderAdmissionPack({
  projectRoot = REPO_ROOT,
  sourcePackPath = DEFAULT_SOURCE_PACK,
  sourceReviewPath = DEFAULT_SOURCE_REVIEW,
  px049EvidencePath = DEFAULT_PX049_EVIDENCE,
  runtimeManifestPath = DEFAULT_RUNTIME_MANIFEST,
  outputDir = DEFAULT_OUTPUT,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const outputRoot = resolve(root, outputDir);
  const providerResultsRoot = join(outputRoot, "provider-results");
  await mkdir(providerResultsRoot, { recursive: true });

  const [audioBriefSchema, resultSchema, sourcePack, sourceReview, runtimeManifest, px049Evidence, providerSet] = await Promise.all([
    loadDefaultAudioBriefSchema(),
    loadMusicProviderResultSchema(),
    readJsonWithHash(resolveInput(root, sourcePackPath)),
    readJsonWithHash(resolveInput(root, sourceReviewPath)),
    readJsonWithHash(resolveInput(root, runtimeManifestPath)),
    readOptionalJsonWithHash(resolveInput(root, px049EvidencePath)),
    createMusicProviders()
  ]);

  const activeGenerationProbe = providerSet.aceStep.probe();
  const trackIds = uniqueTrackIds(sourcePack.json);
  const sourceRoutes = [];
  const smokeResults = [];
  for (const trackId of trackIds) {
    const provider = new AceStepSourcePackMusicProvider({
      audioBriefSchema,
      resultSchema,
      runtimeManifest: runtimeManifest.json,
      sourcePack: sourcePack.json,
      sourceDevelopmentReview: sourceReview.json,
      trackId
    });
    const probe = provider.probe();
    const trackItems = itemsForTrack(sourcePack.json, trackId);
    const candidateCount = Math.min(2, trackItems.length);
    const route = {
      provider_id: ACE_STEP_MUSIC_PROVIDER_ID,
      route_id: `source_pack_existing_audio:${trackId}`,
      track_id: trackId,
      ready: probe.ready,
      code: probe.code,
      reason: probe.reason,
      output_mode: "source_pack_existing_audio",
      candidate_count_available: trackItems.length,
      candidate_count_smoke_requested: probe.ready ? candidateCount : 0
    };
    sourceRoutes.push(route);
    if (!probe.ready || candidateCount <= 0) continue;

    const brief = musicBriefForSourceTrack(trackId, trackItems[0]);
    const result = await provider.run({
      job_id: `${TASK_ID.toLowerCase()}-${safePathPart(trackId)}`,
      brief,
      candidate_count: candidateCount,
      resource_limits: { cpu_slots: 1, gpu_slots: 0, ram_mib: 256, vram_mib: 0 }
    });
    const validation = validateMusicProviderResult(resultSchema, result);
    if (!validation.valid) throw new Error(`PX-068 provider result invalid for ${trackId}: ${validation.errors.join("; ")}`);
    const resultPath = join(providerResultsRoot, `${safePathPart(trackId)}.music-provider-result.json`);
    await writeJson(resultPath, result);
    smokeResults.push({
      track_id: trackId,
      provider_result_path: toProjectPath(root, resultPath),
      provider_result_sha256: sha256Json(result),
      candidate_count: result.candidate_count,
      output_mode: result.audio_contract.output_mode,
      source_kinds: [...new Set(result.candidates.map((candidate) => candidate.source_kind))],
      final_quality_claim: false,
      provider_green: false
    });
  }

  const sourceRouteReady = sourceRoutes.some((route) => route.ready);
  const providerCatalog = buildProviderCatalog({
    now,
    activeGenerationProbe,
    sourceRoutes,
    smokeResults
  });
  const catalogPath = join(outputRoot, "provider-catalog.source-stage.json");
  await writeJson(catalogPath, providerCatalog);

  const manifest = {
    schema_version: 1,
    task: TASK_ID,
    status: sourceRouteReady ? PX068_STATUS_READY : PX068_STATUS_BLOCKED,
    generated_at: now().toISOString(),
    source: {
      source_pack_path: toProjectPath(root, resolveInput(root, sourcePackPath)),
      source_pack_sha256: sourcePack.sha256,
      source_review_path: toProjectPath(root, resolveInput(root, sourceReviewPath)),
      source_review_sha256: sourceReview.sha256,
      runtime_manifest_path: toProjectPath(root, resolveInput(root, runtimeManifestPath)),
      runtime_manifest_sha256: runtimeManifest.sha256,
      px049_evidence_path: toProjectPath(root, resolveInput(root, px049EvidencePath)),
      px049_evidence_sha256: px049Evidence.sha256,
      px049_present: px049Evidence.exists
    },
    active_generation_provider: {
      probe: activeGenerationProbe,
      enabled_now: false,
      generation_run_by_this_task: false,
      blocked_reason: activeGenerationProbe.reason ?? "active_generation_route_not_enabled_for_source_stage"
    },
    source_stage_provider_routes: sourceRoutes,
    provider_catalog: {
      output_path: toProjectPath(root, catalogPath),
      sha256: sha256Json(providerCatalog),
      source_stage_route_count: sourceRoutes.length,
      ready_source_stage_route_count: sourceRoutes.filter((route) => route.ready).length
    },
    smoke_results: smokeResults,
    summary: {
      source_stage_provider_ready: sourceRouteReady,
      active_generation_provider_ready: activeGenerationProbe.ready,
      provider_result_smoke_count: smokeResults.length,
      source_audio_track_count: trackIds.length,
      default_generation_provider_still_blocked: true,
      final_quality_claim: false,
      provider_green: false
    },
    boundaries: {
      local_offline_source_development: true,
      source_pack_existing_audio_only: true,
      active_model_inference_run: false,
      model_generation_not_run_by_this_tool: true,
      worker_spawned: false,
      ffmpeg_invoked: false,
      network_required: false,
      final_quality_claim: false,
      can_replace_mg003: false,
      provider_green: false,
      release_line_deferred: true
    }
  };
  await writeJson(join(outputRoot, "manifest.json"), manifest);
  await writeFile(join(outputRoot, "README.md"), buildReadme(manifest), "utf8");
  return manifest;
}

function buildProviderCatalog({ now, activeGenerationProbe, sourceRoutes, smokeResults }) {
  return {
    schema_version: 1,
    task: TASK_ID,
    generated_at: now().toISOString(),
    provider_id: ACE_STEP_MUSIC_PROVIDER_ID,
    routes: [
      {
        route_id: "active_generation",
        enabled_now: false,
        ready: activeGenerationProbe.ready,
        code: activeGenerationProbe.code,
        reason: activeGenerationProbe.reason,
        output_mode: "model_generation_blocked",
        requires_modelpack: true,
        requires_gpu: true,
        generation_run_by_this_task: false
      },
      {
        route_id: "source_pack_existing_audio",
        enabled_now: sourceRoutes.some((route) => route.ready),
        ready_track_ids: sourceRoutes.filter((route) => route.ready).map((route) => route.track_id),
        output_mode: "source_pack_existing_audio",
        requires_modelpack: false,
        requires_gpu: false,
        generation_run_by_this_task: false,
        provider_result_smoke_paths: smokeResults.map((result) => result.provider_result_path)
      }
    ],
    routing_policy: {
      prefer_source_pack_existing_audio_for_current_source_stage: true,
      active_generation_requires_separate_gate: true,
      no_cloud_fallback: true,
      no_silent_provider_switch: true,
      final_quality_claim: false,
      provider_green: false
    }
  };
}

function uniqueTrackIds(sourcePack) {
  return [...new Set((sourcePack.items ?? []).map((item) => item.track_id).filter(Boolean))].sort();
}

function itemsForTrack(sourcePack, trackId) {
  return (sourcePack.items ?? [])
    .filter((item) => item.track_id === trackId)
    .sort((left, right) => Number(left.rank) - Number(right.rank) || String(left.item_id).localeCompare(String(right.item_id)));
}

function musicBriefForSourceTrack(trackId, item) {
  const profile = trackProfile(trackId);
  const durationMs = Math.round(Number(item.audio?.duration_seconds ?? 60) * 1000);
  return {
    schema_version: "1.0.0",
    brief_id: uuidFromHash(`px068:${trackId}`),
    kind: "bgm",
    locale: "zh-CN",
    user_intent: {
      prompt_text: profile.prompt_text,
      purpose: `Source-stage ACE-Step provider admission smoke for ${trackId}`,
      negative_prompt: ["living artist imitation", "muddy mix", "unintelligible vocal", "empty arrangement"]
    },
    duration: {
      target_ms: durationMs,
      hard_min_ms: Math.max(1000, durationMs - 2000),
      hard_max_ms: durationMs + 2000
    },
    loop: "none",
    spatial_intent: "stereo_music",
    content: {
      sfx: null,
      bgm: {
        mood_tags: profile.mood_tags,
        bpm: {
          target: profile.bpm,
          min: Math.max(1, profile.bpm - 8),
          max: profile.bpm + 8
        },
        key: profile.key,
        time_signature: "4/4",
        structure: "one_shot"
      },
      dialogue: null
    },
    constraints: {
      offline_required: true,
      commercial_release: true,
      no_cloud_fallback: true,
      disallow_voice_cloning: true,
      disallow_living_artist_imitation: true,
      requires_human_approval: true
    },
    delivery: {
      sample_rate_hz: 48000,
      format: "wav_pcm24",
      channels: "stereo",
      unity_event_key: `music.${safePathPart(trackId).replaceAll("-", "_")}.source_pack.01`
    },
    extensions: {
      source_task: TASK_ID,
      source_pack_track_id: trackId,
      source_stage_only: true,
      final_quality_claim: false
    }
  };
}

function trackProfile(trackId) {
  if (String(trackId).includes("love-after-separation")) {
    return {
      prompt_text: "爱情分离后的伤心中文有人声流行抒情歌曲，歌词情绪清晰，主唱克制但有感染力。",
      mood_tags: ["sad", "separation", "emotional vocal", "rain memory"],
      bpm: 76,
      key: "A minor"
    };
  }
  return {
    prompt_text: "家庭聚会、朋友酒会、令人兴奋的中文有人声流行派对歌曲，主唱靠前，节奏清晰，副歌 hook 明确。",
    mood_tags: ["excited", "party", "friends", "clear rhythm"],
    bpm: 124,
    key: "G major"
  };
}

function buildReadme(manifest) {
  const rows =
    manifest.source_stage_provider_routes
      .map(
        (route) =>
          `| ${route.track_id} | ${route.ready} | ${route.output_mode} | ${route.candidate_count_available} | ${route.reason ?? "n/a"} |`
      )
      .join("\n") || "| none | false | n/a | 0 | no source pack route |";
  return `# PX-068 ACE-Step Provider Admission

Status: \`${manifest.status}\`

PX-068 admits the current ACE-Step source-stage existing-audio route into a
provider catalog while keeping active model generation blocked. It validates
standard MusicProvider DTO smoke results from the current PX-048 source pack
without running model inference.

| Track | Ready | Output Mode | Candidates | Reason |
|---|---:|---|---:|---|
${rows}

Active generation provider ready: \`${manifest.summary.active_generation_provider_ready}\`

No final quality, MG-003 or provider-green claim is made.
`;
}

function resolveInput(root, input) {
  return isAbsolute(input) ? resolve(input) : resolve(root, input);
}

async function readJsonWithHash(path) {
  const raw = await readFile(path, "utf8");
  return { exists: true, json: JSON.parse(raw), sha256: sha256Text(raw) };
}

async function readOptionalJsonWithHash(path) {
  try {
    return await readJsonWithHash(path);
  } catch (error) {
    if (error?.code === "ENOENT") return { exists: false, json: null, sha256: null };
    throw error;
  }
}

async function writeJson(path, value) {
  await writeFile(path, JSON.stringify(value, null, 2) + "\n", "utf8");
}

function sha256Json(value) {
  return sha256Text(JSON.stringify(value, null, 2) + "\n");
}

function sha256Text(text) {
  return createHash("sha256").update(text, "utf8").digest("hex");
}

function uuidFromHash(input) {
  const hex = sha256Text(input);
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-4${hex.slice(13, 16)}-8${hex.slice(17, 20)}-${hex.slice(20, 32)}`;
}

function safePathPart(value) {
  return (
    String(value)
      .toLowerCase()
      .replace(/[^a-z0-9._-]+/gu, "-")
      .replace(/[._-]{2,}/gu, (match) => match[0])
      .replace(/^[._-]+|[._-]+$/gu, "")
      .slice(0, 96) || "music"
  );
}

function toProjectPath(root, absolutePath) {
  return relative(root, absolutePath).replaceAll("\\", "/");
}

function parseArgs(argv) {
  const args = {};
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--source-pack") args.sourcePackPath = argv[++index];
    else if (arg === "--source-review") args.sourceReviewPath = argv[++index];
    else if (arg === "--px049-evidence") args.px049EvidencePath = argv[++index];
    else if (arg === "--runtime-manifest") args.runtimeManifestPath = argv[++index];
    else if (arg === "--output") args.outputDir = argv[++index];
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return args;
}

async function main() {
  const manifest = await buildPx068AceStepProviderAdmissionPack(parseArgs(process.argv.slice(2)));
  console.log(JSON.stringify({ status: manifest.status, summary: manifest.summary }, null, 2));
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
