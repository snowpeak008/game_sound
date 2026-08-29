import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DEFAULT_MANIFEST = ".project-evidence/tests/PX-042-vocal-quality-pack/manifest.json";
const DEFAULT_REVIEW = "tools/music/vocal_quality_reviews/px-042-user-review.zh.json";
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-043-quality-iteration";

export const PX043_DEVELOPMENT_SEQUENCE = Object.freeze([
  step(2, "ACE-Step 音乐质量迭代", "ready", "基于 PX-042 人工初审通过但需优化的结论，扩大 seed 与 prompt 变体。"),
  step(3, "批量候选生成与筛选工具产品化", "ready", "把 3 seed 脚本推进到多 seed、多 preset、自动 QA、保留最佳候选。"),
  step(4, "音乐生成 Provider 正式接入", "planned", "质量迭代稳定后，把 ACE-Step 接入 MusicProvider 合同。"),
  step(5, "无人声音乐路线补齐", "planned", "在有人声可用后补 instrumental BGM preset 与 loop/intro/outro 结构。"),
  step(6, "长结构打磨", "planned", "将 verse/chorus/bridge 或 intro/loop/outro 结构作为生成和筛选约束。"),
  step(7, "音乐后处理链路", "planned", "完善 loudness、fade、silence trim、peak guard、QA 和 manifest。"),
  step(8, "桌面 UI 接入真实音乐生成", "planned", "把脚本能力接到应用输入、试听、评分、重生成流程。"),
  step(9, "音效生成模型路线", "planned", "为脚步、落地、空调、哭泣、枪械等 SFX 选择独立 provider。"),
  step(10, "音效批量候选与变体", "planned", "SFX 多版本生成、标签、时长、响度、瞬态和循环检查。"),
  step(11, "音乐/音效审核辅助", "planned", "开发本地相似度、指纹、重复检测和风险提示。"),
  step(12, "生成资产进入工程链路", "planned", "将选中音频进入 ProjectDocument、ExportProfile、Unity Bundle/Catalog。"),
  step(13, "P1-024 桌面完整 E2E", "planned", "导入、编辑、保存、恢复、导出双跑通过。"),
  step(14, "模型性能与失败恢复", "planned", "覆盖 OOM、取消、超时、磁盘满、重复生成和缓存污染恢复。"),
  step(15, "MG-003 主观听审", "manual_later", "质量达到可用水平后再做系统性主观听审。")
]);

function step(order, title, status, description) {
  return { order, title, status, description };
}

export async function buildPx043QualityIterationPlan({
  projectRoot = REPO_ROOT,
  manifestPath = DEFAULT_MANIFEST,
  reviewPath = DEFAULT_REVIEW,
  outputDir = DEFAULT_OUTPUT,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const manifest = await readJson(resolveInput(root, manifestPath));
  const review = await readJson(resolveInput(root, reviewPath));
  const outputRoot = resolveInput(root, outputDir);
  await mkdir(outputRoot, { recursive: true });

  const runDetails = await loadRunDetails(root, manifest.runs ?? []);
  const trackPlans = buildTrackPlans({ manifest, review, runDetails });
  const plan = {
    schema_version: 1,
    task: "PX-043",
    status: "px043_quality_iteration_ready",
    generated_at: now().toISOString(),
    source: {
      manifest_path: toProjectPath(root, resolveInput(root, manifestPath)),
      manifest_sha256: sha256Text(JSON.stringify(manifest)),
      review_path: toProjectPath(root, resolveInput(root, reviewPath)),
      review_sha256: sha256Text(JSON.stringify(review)),
      source_task: review.source_task ?? manifest.task ?? "PX-042"
    },
    human_quality_gate: {
      decision: review.decision,
      accepted_for_next_development: review.accepted_for_next_development === true,
      current_quality_confidence: "accepted_for_source_development_but_not_high_quality",
      final_quality_approved: review.final_quality_approved === true,
      mg003_passed: review.mg003_passed === true,
      provider_green: review.provider_green === true,
      can_continue_local_model_route: review.accepted_for_next_development === true
    },
    boundaries: {
      local_offline_source_development: review.scope?.local_offline_source_development === true,
      release_line_deferred: review.scope?.release_line_deferred !== false,
      signing_deferred: review.scope?.signing_deferred !== false,
      legal_commercial_review_deferred: review.scope?.legal_commercial_review_deferred !== false,
      firewall_deferred: review.scope?.firewall_deferred !== false,
      final_quality_claim: false,
      can_replace_mg003: false
    },
    next_batch_policy: {
      task_target: "PX-044",
      seeds_per_track: 8,
      prompt_variants_per_track: 3,
      keep_best_per_track: 2,
      inference_steps: 8,
      normalization: "ffmpeg loudnorm I=-16 TP=-3 LRA=11, 48k stereo pcm_s24le",
      required_machine_checks: [
        "duration_seconds_between_58_and_62",
        "sample_rate_hz_48000",
        "channels_stereo",
        "peak_dbfs_at_or_below_minus_2_5",
        "rms_dbfs_between_minus_24_and_minus_12",
        "selected_audio_sha256_recorded"
      ],
      human_checks: [
        "vocal_clarity",
        "lyric_intelligibility",
        "melody_memory",
        "arrangement_texture",
        "rhythm_energy",
        "emotion_match"
      ]
    },
    track_plans: trackPlans,
    development_sequence: PX043_DEVELOPMENT_SEQUENCE,
    next_actions: [
      {
        order: 1,
        action: "generate_px044_vocal_quality_batch",
        reason: "PX-042 已通过源码开发阶段初审，但质量仍需优化；下一轮应扩大 seed 和 prompt 变体。"
      },
      {
        order: 2,
        action: "promote_batch_runner_contract",
        reason: "批量生成和筛选需要稳定输出 manifest，后续才能接 MusicProvider。"
      },
      {
        order: 3,
        action: "start_instrumental_bgm_presets_after_vocal_iteration",
        reason: "先验证同一模型在有人声路线上的优化上限，再补无人声 BGM。"
      }
    ]
  };

  const manifestOut = join(outputRoot, "quality-iteration-plan.json");
  const readmeOut = join(outputRoot, "README.md");
  await writeFile(manifestOut, JSON.stringify(plan, null, 2) + "\n", "utf8");
  await writeFile(readmeOut, renderReadme(plan), "utf8");
  return plan;
}

function buildTrackPlans({ manifest, review, runDetails }) {
  const reviewByPreset = new Map((review.tracks ?? []).map((track) => [track.preset_id, track]));
  return (manifest.runs ?? []).map((run) => {
    const trackReview = reviewByPreset.get(run.preset_id) ?? {};
    const detail = runDetails.get(run.preset_id) ?? {};
    const selected = run.selected_audio ?? detail.selected_audio ?? null;
    const title = trackReview.title ?? detail.title ?? run.preset_id;
    const promptFamily = promptFamilyFor(run.preset_id);
    return {
      preset_id: run.preset_id,
      title,
      current_selected_seed: detail.selected_seed ?? null,
      current_audio: selected,
      current_score: detail.selected_score ?? null,
      human_status: trackReview.accepted_for_iteration === true ? "accepted_for_iteration_needs_optimization" : "needs_review_before_iteration",
      quality_confidence: trackReview.quality_confidence ?? "unknown",
      known_issues: trackReview.known_issues ?? [],
      optimization_targets: trackReview.optimization_targets ?? promptFamily.default_targets,
      next_generation: {
        recommended_seed_count: 8,
        prompt_variant_count: 3,
        duration_seconds: detail.request?.duration_seconds ?? 60,
        bpm: detail.request?.bpm ?? promptFamily.bpm,
        keyscale: detail.request?.keyscale ?? promptFamily.keyscale,
        vocal_language: detail.request?.vocal_language ?? "zh",
        lyrics_policy: "keep_lyrics_theme_then_create_one_tighter_revision_if_pronunciation_or_emotion_fails",
        prompt_variants: promptFamily.variants.map((variant, index) => ({
          variant_id: `${run.preset_id}-opt-${index + 1}`,
          focus: variant.focus,
          caption_addendum: variant.caption_addendum
        }))
      },
      acceptance_rules: {
        machine_qa_required: true,
        human_listening_required: true,
        reject_if_vocal_unintelligible: true,
        reject_if_emotion_mismatch: true,
        reject_if_arrangement_muddy_or_empty: true,
        final_quality_claim: false
      }
    };
  });
}

function promptFamilyFor(presetId) {
  if (presetId.includes("party")) {
    return {
      bpm: 124,
      keyscale: "G major",
      default_targets: ["clear lead vocal", "strong chorus hook", "clean drums and bass", "natural party excitement"],
      variants: [
        {
          focus: "hook_and_groove",
          caption_addendum: "Prioritize a memorable chorus hook, tight pop-funk groove, clean bass, crisp handclaps, and a lead vocal that stays clearly in front of the mix."
        },
        {
          focus: "vocal_clarity",
          caption_addendum: "Prioritize intelligible Mandarin lead vocal, less crowded backing vocals, shorter reverb, clean consonants, and no muddy ambience."
        },
        {
          focus: "premium_arrangement",
          caption_addendum: "Prioritize polished party-band arrangement with tasteful brass hits, piano stabs, controlled crowd energy, and no cheap synth or harsh noise."
        }
      ]
    };
  }
  return {
    bpm: 76,
    keyscale: "A minor",
    default_targets: ["emotional lead vocal", "clear lyrics", "memorable sad melody", "restrained piano and strings"],
    variants: [
      {
        focus: "emotional_vocal",
        caption_addendum: "Prioritize intimate emotional Mandarin vocal, fragile phrasing, controlled breath, and grief that feels restrained rather than theatrical."
      },
      {
        focus: "melody_and_structure",
        caption_addendum: "Prioritize a clear verse-to-chorus lift, memorable sad melody, sparse piano intro, and strings that rise only in the chorus."
      },
      {
        focus: "clean_ballad_mix",
        caption_addendum: "Prioritize clean cinematic pop ballad mix, vocal forward, no cheerful mood, no noisy distortion, and no over-dense low mids."
      }
    ]
  };
}

async function loadRunDetails(root, runs) {
  const details = new Map();
  for (const run of runs) {
    if (!run.manifest_path) continue;
    try {
      const detail = await readJson(resolveInput(root, run.manifest_path));
      details.set(run.preset_id, detail);
    } catch {
      details.set(run.preset_id, {});
    }
  }
  return details;
}

function renderReadme(plan) {
  const lines = [
    "# PX-043 Music Quality Iteration Plan",
    "",
    `Status: ${plan.status}`,
    "",
    "Human review: PX-042 passed for source-development iteration, but final quality is not approved.",
    "",
    "## Next Batch",
    "",
    `- Seeds per track: ${plan.next_batch_policy.seeds_per_track}`,
    `- Prompt variants per track: ${plan.next_batch_policy.prompt_variants_per_track}`,
    `- Keep best per track: ${plan.next_batch_policy.keep_best_per_track}`,
    `- Inference steps: ${plan.next_batch_policy.inference_steps}`,
    "",
    "## Track Plans",
    ""
  ];
  for (const track of plan.track_plans) {
    lines.push(`- ${track.preset_id}: ${track.human_status}; focus ${track.optimization_targets.join(", ")}`);
  }
  lines.push(
    "",
    "## Boundaries",
    "",
    "- Local offline source-development only.",
    "- Does not approve final quality, provider green, MG-003, release, signing, legal/commercial review or firewall gates.",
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
  const args = { manifestPath: DEFAULT_MANIFEST, reviewPath: DEFAULT_REVIEW, outputDir: DEFAULT_OUTPUT };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--manifest") args.manifestPath = argv[++index];
    else if (arg === "--review") args.reviewPath = argv[++index];
    else if (arg === "--output") args.outputDir = argv[++index];
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return args;
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const plan = await buildPx043QualityIterationPlan(args);
  console.log(JSON.stringify(plan, null, 2));
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
