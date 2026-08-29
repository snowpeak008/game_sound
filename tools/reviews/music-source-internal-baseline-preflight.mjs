import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const TASK_ID = "PX-075";
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-075-source-internal-baseline-preflight";
const DEFAULT_INPUTS = Object.freeze({
  representativeMusicPack: ".project-evidence/tests/PX-073-music-representative-quality-pack/manifest.json",
  musicListeningReview: ".project-evidence/tests/PX-074-music-listening-review-recorder/manifest.json",
  sfxBatch: ".project-evidence/tests/PX-056-sfx-modelpack-batch/manifest.json",
  sfxTechnicalQuality: ".project-evidence/tests/PX-064-sfx-technical-quality/manifest.json",
  sfxHumanReview: ".project-evidence/tests/PX-065-sfx-human-review-pack/manifest.json",
  sfxReviewedAssetIntake: ".project-evidence/tests/PX-067-sfx-reviewed-asset-intake/manifest.json",
  musicAssetIntake: ".project-evidence/tests/PX-060-repaired-music-asset-intake/manifest.json",
  aceGenerationRecovery: ".project-evidence/tests/PX-070-acestep-generation-recovery/manifest.json",
  aceLyricsEncoding: ".project-evidence/tests/PX-071-acestep-lyrics-encoding/manifest.json"
});

export const PX075_STATUS_BLOCKED = "px075_source_internal_baseline_preflight_blocked_pending_human_music_review_and_sfx";
export const PX075_STATUS_READY_INTERNAL_ONLY = "px075_source_internal_baseline_preflight_ready_internal_only_release_false";

export async function buildPx075SourceInternalBaselinePreflight({
  projectRoot = REPO_ROOT,
  inputs = {},
  outputDir = DEFAULT_OUTPUT,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const outputRoot = resolveInput(root, outputDir);
  await mkdir(outputRoot, { recursive: true });

  const inputPaths = { ...DEFAULT_INPUTS, ...inputs };
  const evidence = {};
  for (const [key, value] of Object.entries(inputPaths)) {
    evidence[key] = await readOptionalJsonWithHash(resolveInput(root, value), root);
  }

  const gateConditions = buildGateConditions(evidence);
  const blockers = gateConditions.filter((condition) => condition.blocking);
  const readyForInternalBaseline = blockers.length === 0;
  const status = readyForInternalBaseline ? PX075_STATUS_READY_INTERNAL_ONLY : PX075_STATUS_BLOCKED;
  const manifest = {
    schema_version: 1,
    task: TASK_ID,
    status,
    generated_at: now().toISOString(),
    baseline_scope: {
      source_development_only: true,
      release: false,
      signing: false,
      public_distribution: false,
      commercial_approval: false,
      firewall_or_os_network_gate: false
    },
    source_evidence: Object.fromEntries(
      Object.entries(evidence).map(([key, entry]) => [
        key,
        {
          path: entry.path,
          exists: entry.exists,
          sha256: entry.sha256,
          status: entry.json?.status ?? null,
          task: entry.json?.task ?? null
        }
      ])
    ),
    gate_conditions: gateConditions,
    blockers: blockers.map((condition) => ({
      id: condition.id,
      severity: condition.severity,
      status: condition.status,
      reason: condition.finding,
      required_next_action: condition.required_next_action
    })),
    summary: {
      gate_condition_count: gateConditions.length,
      passed_condition_count: gateConditions.filter((condition) => condition.status === "passed").length,
      blocking_condition_count: blockers.length,
      ready_for_source_internal_baseline: readyForInternalBaseline,
      accepted_internal: false,
      release: false,
      signing: false,
      public_distribution: false,
      final_quality_claim: false,
      provider_green: false
    },
    next_actions: buildNextActions(gateConditions),
    boundaries: {
      local_offline_source_development: true,
      active_model_inference_run: false,
      worker_spawned: false,
      ffmpeg_invoked: false,
      network_required: false,
      git_tag_created: false,
      release_material_created: false,
      user_project_modified: false,
      audio_files_copied: false,
      ai_filled_user_conclusion: false,
      final_quality_claim: false,
      can_replace_mg003: false,
      provider_green: false
    }
  };

  await writeJson(join(outputRoot, "manifest.json"), manifest);
  await writeJson(join(outputRoot, "blockers.json"), { schema_version: 1, task: TASK_ID, blockers: manifest.blockers });
  await writeFile(join(outputRoot, "README.md"), buildReadme(manifest), "utf8");
  return {
    status,
    outputRoot,
    manifestPath: join(outputRoot, "manifest.json"),
    manifest
  };
}

function buildGateConditions(evidence) {
  const representative = evidence.representativeMusicPack.json;
  const musicReview = evidence.musicListeningReview.json;
  const sfxBatch = evidence.sfxBatch.json;
  const sfxTechnical = evidence.sfxTechnicalQuality.json;
  const sfxHumanReview = evidence.sfxHumanReview.json;
  const sfxReviewedIntake = evidence.sfxReviewedAssetIntake.json;
  const musicAssetIntake = evidence.musicAssetIntake.json;
  const aceRecovery = evidence.aceGenerationRecovery.json;
  const aceEncoding = evidence.aceLyricsEncoding.json;

  return [
    condition({
      id: "music_representative_pack_ready",
      passed: evidence.representativeMusicPack.exists && representative?.summary?.music_representative_pack_ready === true,
      severity: "blocking_for_music_review",
      finding: evidence.representativeMusicPack.exists
        ? `PX-073 music representative pack status is ${representative?.status ?? "unknown"}.`
        : "PX-073 music representative pack evidence is missing.",
      required_next_action: "Generate PX-073 with 3 vocal and 3 instrumental SHA-matched items."
    }),
    condition({
      id: "music_human_review_complete",
      passed: evidence.musicListeningReview.exists && musicReview?.review_summary?.complete_review_recorded === true,
      severity: "blocking_for_internal_baseline",
      finding: evidence.musicListeningReview.exists
        ? `PX-074 reviewed_count=${musicReview?.review_summary?.reviewed_count ?? 0}, pending_count=${musicReview?.review_summary?.pending_count ?? null}.`
        : "PX-074 music listening review evidence is missing.",
      required_next_action: "Apply a real human review input for every MUSIC item."
    }),
    condition({
      id: "music_source_review_passed",
      passed: evidence.musicListeningReview.exists && musicReview?.review_summary?.source_development_passed === true,
      severity: "blocking_for_internal_baseline",
      finding: evidence.musicListeningReview.exists
        ? `PX-074 source_development_passed=${musicReview?.review_summary?.source_development_passed === true}.`
        : "PX-074 source review has not been recorded.",
      required_next_action: "Resolve music review failures or record human source-stage pass."
    }),
    condition({
      id: "music_asset_intake_dry_run_ready",
      passed:
        evidence.musicAssetIntake.exists &&
        Number(
          musicAssetIntake?.summary?.total_music_asset_count ??
            musicAssetIntake?.summary?.music_asset_count ??
            musicAssetIntake?.summary?.planned_asset_count ??
            0
        ) > 0,
      severity: "blocking_for_internal_baseline",
      finding: evidence.musicAssetIntake.exists
        ? `PX-060 status is ${musicAssetIntake?.status ?? "unknown"}.`
        : "PX-060 repaired music asset intake evidence is missing.",
      required_next_action: "Regenerate PX-060 source-stage music asset intake dry-run."
    }),
    condition({
      id: "ace_generation_recovery_ready",
      passed: evidence.aceGenerationRecovery.exists && Number(aceRecovery?.summary?.ready_candidate_count ?? 0) > 0,
      severity: "blocking_for_music_generation_resumption",
      finding: evidence.aceGenerationRecovery.exists
        ? `PX-070 ready_candidate_count=${aceRecovery?.summary?.ready_candidate_count ?? 0}.`
        : "PX-070 recovery matrix evidence is missing.",
      required_next_action: "Regenerate PX-070 recovery matrix before baseline."
    }),
    condition({
      id: "ace_lyrics_encoding_hardened",
      passed: evidence.aceLyricsEncoding.exists && Number(aceEncoding?.summary?.input_integrity_failure_count ?? 1) === 0,
      severity: "blocking_for_vocal_generation_resumption",
      finding: evidence.aceLyricsEncoding.exists
        ? `PX-071 input_integrity_failure_count=${aceEncoding?.summary?.input_integrity_failure_count ?? "unknown"}.`
        : "PX-071 encoding hardening evidence is missing.",
      required_next_action: "Regenerate PX-071 encoding integrity report."
    }),
    condition({
      id: "sfx_real_audio_generated",
      passed: evidence.sfxBatch.exists && Number(sfxBatch?.summary?.generated_audio_count ?? 0) > 0,
      severity: "blocking_for_sfx_capability",
      finding: evidence.sfxBatch.exists
        ? `PX-056 generated_audio_count=${sfxBatch?.summary?.generated_audio_count ?? 0}.`
        : "PX-056 SFX modelpack batch evidence is missing.",
      required_next_action: "Prepare approved local SFX ModelPack and run real SFX generation."
    }),
    condition({
      id: "sfx_technical_quality_passed",
      passed: evidence.sfxTechnicalQuality.exists && Number(sfxTechnical?.summary?.technical_pass_count ?? 0) > 0,
      severity: "blocking_for_sfx_review",
      finding: evidence.sfxTechnicalQuality.exists
        ? `PX-064 technical_pass_count=${sfxTechnical?.summary?.technical_pass_count ?? 0}.`
        : "PX-064 SFX technical quality evidence is missing.",
      required_next_action: "Run PX-064 after real SFX audio exists."
    }),
    condition({
      id: "sfx_human_review_promoted",
      passed:
        evidence.sfxHumanReview.exists &&
        Number(
          sfxHumanReview?.review_summary?.promoted_for_source_asset_intake_count ??
            sfxHumanReview?.summary?.promoted_for_source_asset_intake_count ??
            0
        ) > 0,
      severity: "blocking_for_sfx_asset_intake",
      finding: evidence.sfxHumanReview.exists
        ? `PX-065 promoted_for_source_asset_intake_count=${
            sfxHumanReview?.review_summary?.promoted_for_source_asset_intake_count ??
            sfxHumanReview?.summary?.promoted_for_source_asset_intake_count ??
            0
          }.`
        : "PX-065 SFX human review evidence is missing.",
      required_next_action: "Record real human SFX review and promote at least one SFX item."
    }),
    condition({
      id: "sfx_reviewed_asset_intake_ready",
      passed: evidence.sfxReviewedAssetIntake.exists && Number(sfxReviewedIntake?.summary?.promoted_sfx_asset_count ?? 0) > 0,
      severity: "blocking_for_three_category_internal_baseline",
      finding: evidence.sfxReviewedAssetIntake.exists
        ? `PX-067 promoted_sfx_asset_count=${sfxReviewedIntake?.summary?.promoted_sfx_asset_count ?? 0}.`
        : "PX-067 reviewed SFX asset intake evidence is missing.",
      required_next_action: "Run PX-067 after human-promoted real SFX items exist."
    }),
    condition({
      id: "release_line_deferred",
      passed: true,
      severity: "informational",
      finding: "User explicitly deferred signing, publishing, commercial approval, firewall and release work.",
      required_next_action: "Keep release=false/signing=false/publicDistribution=false."
    })
  ];
}

function condition({ id, passed, severity, finding, required_next_action }) {
  return {
    id,
    status: passed ? "passed" : "blocked",
    blocking: !passed && severity !== "informational",
    severity,
    finding,
    required_next_action
  };
}

function buildNextActions(gateConditions) {
  return gateConditions
    .filter((condition) => condition.blocking)
    .map((condition, index) => ({
      order: index + 1,
      blocker_id: condition.id,
      action: condition.required_next_action
    }));
}

function buildReadme(manifest) {
  const blockerRows =
    manifest.blockers.map((blocker) => `| ${blocker.id} | ${blocker.status} | ${blocker.required_next_action} |`).join("\n") ||
    "| none | passed | Source internal baseline preflight has no blockers. |";
  return `# PX-075 Source Internal Baseline Preflight

Status: \`${manifest.status}\`

PX-075 summarizes whether the local source-development music/SFX evidence is
ready to write an internal baseline. It is fail-closed and keeps release,
signing, public distribution and commercial approval false.

| Blocker | Status | Required Next Action |
|---|---|---|
${blockerRows}

Ready for source internal baseline:
\`${manifest.summary.ready_for_source_internal_baseline}\`

This tool does not run models, copy audio, spawn workers, invoke FFmpeg, use the
network, create a git tag, create release material or fill any user listening
conclusion.
`;
}

function resolveInput(root, input) {
  return isAbsolute(input) ? resolve(input) : resolve(root, input);
}

async function readOptionalJsonWithHash(path, root) {
  try {
    const bytes = await readFile(path);
    return {
      exists: true,
      path: toProjectPath(root, path),
      sha256: sha256Bytes(bytes),
      json: JSON.parse(bytes.toString("utf8"))
    };
  } catch (error) {
    if (error.code === "ENOENT") {
      return {
        exists: false,
        path: toProjectPath(root, path),
        sha256: null,
        json: null
      };
    }
    throw error;
  }
}

async function writeJson(path, value) {
  await writeFile(path, JSON.stringify(value, null, 2) + "\n", "utf8");
}

function sha256Bytes(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function toProjectPath(root, absolutePath) {
  const rel = relative(root, absolutePath);
  return rel && !rel.startsWith("..") && !isAbsolute(rel) ? rel.replaceAll("\\", "/") : absolutePath;
}

function parseArgs(argv) {
  const args = { inputs: {} };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--project-root") args.projectRoot = argv[++index];
    else if (arg === "--output-dir") args.outputDir = argv[++index];
    else if (arg.startsWith("--input-")) args.inputs[arg.slice("--input-".length)] = argv[++index];
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return args;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  buildPx075SourceInternalBaselinePreflight(parseArgs(process.argv.slice(2)))
    .then((result) => {
      console.log(
        JSON.stringify(
          {
            status: result.status,
            manifest_path: result.manifestPath,
            summary: result.manifest.summary
          },
          null,
          2
        )
      );
    })
    .catch((error) => {
      console.error(error);
      process.exitCode = 1;
    });
}
