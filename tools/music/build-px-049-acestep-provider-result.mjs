import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import { createHash } from "node:crypto";
import { fileURLToPath } from "node:url";

import {
  ACE_STEP_MUSIC_PROVIDER_ID,
  AceStepSourcePackMusicProvider,
  loadDefaultAudioBriefSchema,
  loadMusicProviderResultSchema,
  validateMusicProviderResult
} from "./music-provider.mjs";
import {
  generateMusicCandidateBatch,
  loadMusicCandidateBatchSchema,
  validateMusicCandidateBatch
} from "./music-candidate-workflow.mjs";
import { loadMusicBriefIntentSchema } from "./music-brief-parser.mjs";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const TASK_ID = "PX-049";
const DEFAULT_SOURCE_PACK = ".project-evidence/tests/PX-048-vocal-listening-pack/manifest.json";
const DEFAULT_SOURCE_REVIEW = "tools/music/vocal_quality_reviews/px-048-user-source-review.zh.json";
const DEFAULT_RUNTIME_MANIFEST = "licenses/runtime/acestep-p0-020-runtime.v1.json";
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-049-acestep-source-pack-provider";

export async function buildPx049AceStepSourcePackProviderEvidence({
  projectRoot = REPO_ROOT,
  sourcePackPath = DEFAULT_SOURCE_PACK,
  sourceReviewPath = DEFAULT_SOURCE_REVIEW,
  runtimeManifestPath = DEFAULT_RUNTIME_MANIFEST,
  outputDir = DEFAULT_OUTPUT,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const outputRoot = resolve(root, outputDir);
  const briefsRoot = join(outputRoot, "briefs");
  const resultsRoot = join(outputRoot, "provider-results");
  const batchesRoot = join(outputRoot, "candidate-batches");
  await mkdir(briefsRoot, { recursive: true });
  await mkdir(resultsRoot, { recursive: true });
  await mkdir(batchesRoot, { recursive: true });

  const [audioBriefSchema, resultSchema, intentSchema, batchSchema, sourcePack, sourceReview, runtimeManifest] = await Promise.all([
    loadDefaultAudioBriefSchema(),
    loadMusicProviderResultSchema(),
    loadMusicBriefIntentSchema(),
    loadMusicCandidateBatchSchema(),
    readJson(resolve(root, sourcePackPath)),
    readJson(resolve(root, sourceReviewPath)),
    readJson(resolve(root, runtimeManifestPath))
  ]);

  const results = [];
  for (const track of trackConfigs()) {
    const brief = musicBriefForTrack(track);
    const provider = new AceStepSourcePackMusicProvider({
      audioBriefSchema,
      resultSchema,
      runtimeManifest,
      sourcePack,
      sourceDevelopmentReview: sourceReview,
      trackId: track.track_id
    });
    const providerResult = await provider.run({
      job_id: `${TASK_ID.toLowerCase()}-${track.track_id}`,
      brief,
      candidate_count: 2,
      resource_limits: { cpu_slots: 1, gpu_slots: 0, ram_mib: 256, vram_mib: 0 }
    });
    const validation = validateMusicProviderResult(resultSchema, providerResult);
    if (!validation.valid) throw new Error(`PX-049 provider result invalid for ${track.track_id}: ${validation.errors.join("; ")}`);
    const candidateBatch = await generateMusicCandidateBatch({
      audioBriefSchema,
      intentSchema,
      batchSchema,
      provider,
      brief,
      candidate_count: 2,
      job_id: `${TASK_ID.toLowerCase()}-${track.track_id}`,
      now
    });
    const batchValidation = validateMusicCandidateBatch(batchSchema, candidateBatch);
    if (!batchValidation.valid) throw new Error(`PX-049 candidate batch invalid for ${track.track_id}: ${batchValidation.errors.join("; ")}`);

    const briefPath = join(briefsRoot, `${track.track_id}.audio-brief.json`);
    const resultPath = join(resultsRoot, `${track.track_id}.music-provider-result.json`);
    const batchPath = join(batchesRoot, `${track.track_id}.music-candidate-batch.json`);
    await writeJson(briefPath, brief);
    await writeJson(resultPath, providerResult);
    await writeJson(batchPath, candidateBatch);
    results.push({
      track_id: track.track_id,
      title: track.title,
      brief_path: toProjectPath(root, briefPath),
      provider_result_path: toProjectPath(root, resultPath),
      provider_result_sha256: sha256Json(providerResult),
      candidate_batch_path: toProjectPath(root, batchPath),
      candidate_batch_sha256: sha256Json(candidateBatch),
      candidate_count: providerResult.candidate_count,
      output_mode: providerResult.audio_contract.output_mode,
      source_kinds: [...new Set(providerResult.candidates.map((candidate) => candidate.source_kind))],
      audio_outputs: providerResult.candidates.map((candidate) => ({
        candidate_id: candidate.candidate_id,
        seed: candidate.seed,
        relative_path: candidate.outputs[0]?.relative_path ?? null,
        sha256: candidate.outputs[0]?.sha256 ?? null
      }))
    });
  }

  const manifest = {
    schema_version: 1,
    task: TASK_ID,
    status: "px049_acestep_source_pack_provider_results_generated",
    generated_at: now().toISOString(),
    source: {
      px048_pack_path: sourcePackPath,
      px048_pack_sha256: sha256Json(sourcePack),
      source_review_path: sourceReviewPath,
      source_review_sha256: sha256Json(sourceReview),
      runtime_manifest_path: runtimeManifestPath,
      runtime_manifest_sha256: sha256Json(runtimeManifest)
    },
    provider: {
      provider_id: ACE_STEP_MUSIC_PROVIDER_ID,
      adapter_kind: "modelpack",
      output_mode: "source_pack_existing_audio",
      generation_run_by_this_task: false,
      consumes_existing_local_wav_pack: true,
      default_generation_provider_still_blocked: true,
      approval_scope: "source_development_existing_audio_not_release_not_provider_green"
    },
    results,
    boundaries: {
      local_offline_source_development: true,
      network_required: false,
      active_model_inference_run: false,
      final_quality_claim: false,
      can_replace_mg003: false,
      provider_green: false,
      release_line_deferred: true
    }
  };
  const manifestPath = join(outputRoot, "manifest.json");
  await writeJson(manifestPath, manifest);
  await writeFile(join(outputRoot, "README.md"), buildReadme(manifest), "utf8");
  return {
    status: manifest.status,
    outputRoot,
    manifestPath,
    resultCount: results.length,
    manifest
  };
}

function trackConfigs() {
  return [
    {
      track_id: "party-reunion-60s-zh",
      title: "今晚把灯点亮",
      brief_id: "04900000-0000-4000-8000-000000000001",
      unity_event_key: "music.party_reunion.vocal.01",
      prompt_text: "家庭聚会、朋友酒会、令人兴奋的中文有人声流行派对歌曲，主唱靠前，节奏清晰，副歌 hook 明确。",
      purpose: "Source-stage vocal party music provider candidate",
      mood_tags: ["excited", "party", "friends", "clear rhythm"],
      bpm: 124,
      key: "G major"
    },
    {
      track_id: "love-after-separation-60s-zh",
      title: "你走以后雨没有停",
      brief_id: "04900000-0000-4000-8000-000000000002",
      unity_event_key: "music.sad_love_separation.vocal.01",
      prompt_text: "爱情分离后的伤心中文有人声流行抒情歌曲，歌词情绪要清晰，主歌到副歌有推进，主唱克制但有感染力。",
      purpose: "Source-stage sad vocal music provider candidate",
      mood_tags: ["sad", "separation", "emotional vocal", "rain memory"],
      bpm: 76,
      key: "A minor"
    }
  ];
}

function musicBriefForTrack(track) {
  return {
    schema_version: "1.0.0",
    brief_id: track.brief_id,
    kind: "bgm",
    locale: "zh-CN",
    user_intent: {
      prompt_text: track.prompt_text,
      purpose: track.purpose,
      negative_prompt: ["living artist imitation", "muddy mix", "unintelligible vocal", "empty arrangement"]
    },
    duration: {
      target_ms: 60000,
      hard_min_ms: 58000,
      hard_max_ms: 62000
    },
    loop: "none",
    spatial_intent: "stereo_music",
    content: {
      sfx: null,
      bgm: {
        mood_tags: track.mood_tags,
        bpm: {
          target: track.bpm,
          min: Math.max(1, track.bpm - 6),
          max: track.bpm + 6
        },
        key: track.key,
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
      unity_event_key: track.unity_event_key
    },
    extensions: {
      source_task: TASK_ID,
      source_pack_track_id: track.track_id,
      source_stage_only: true
    }
  };
}

function buildReadme(manifest) {
  const rows = manifest.results
    .map(
      (result) =>
        `| ${result.track_id} | ${result.title} | ${result.candidate_count} | ${result.provider_result_path} | ${result.candidate_batch_path} |`
    )
    .join("\n");
  return `# PX-049 ACE-Step Source Pack Provider Evidence

Status: \`${manifest.status}\`

This task maps existing local PX-048 ACE-Step WAV candidates into the standard
MusicProvider result contract. It does not run model inference, approve final
music quality, pass MG-003, or make ACE-Step provider green.

| Track | Title | Candidates | Provider Result | Candidate Batch |
|---|---|---:|---|---|
${rows}
`;
}

async function readJson(path) {
  return JSON.parse(await readFile(path, "utf8"));
}

async function writeJson(path, value) {
  await writeFile(path, JSON.stringify(value, null, 2) + "\n", "utf8");
}

function sha256Json(value) {
  return createHash("sha256").update(JSON.stringify(value, null, 2) + "\n").digest("hex");
}

function toProjectPath(root, absolutePath) {
  return absolutePath.startsWith(root) ? absolutePath.slice(root.length + 1).replaceAll("\\", "/") : absolutePath.replaceAll("\\", "/");
}

function parseArgs(argv) {
  const args = {};
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--output") args.outputDir = argv[++index];
    else if (arg === "--source-pack") args.sourcePackPath = argv[++index];
    else if (arg === "--source-review") args.sourceReviewPath = argv[++index];
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return args;
}

async function main() {
  const result = await buildPx049AceStepSourcePackProviderEvidence(parseArgs(process.argv.slice(2)));
  console.log(JSON.stringify({ status: result.status, outputRoot: result.outputRoot, result_count: result.resultCount }, null, 2));
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
