import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { createDefaultExportProfile, fingerprintExportProfile } from "../export/export-profile.mjs";
import { createProjectDocumentCodec } from "../project-document/project-document-codec.mjs";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DEFAULT_REVIEW_PACK = ".project-evidence/tests/PX-065-sfx-human-review-pack/manifest.json";
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-067-sfx-reviewed-asset-intake";
const DEFAULT_PROJECT_SCHEMA = "schemas/project/project-document.v1.schema.json";
const DEFAULT_PROJECT_FIXTURE = "tests/fixtures/project-document/valid-minimal.json";
const TASK_ID = "PX-067";

export const PX067_STATUS_BLOCKED = "px067_sfx_reviewed_asset_intake_blocked_no_human_passed_sfx";
export const PX067_STATUS_READY = "px067_sfx_reviewed_asset_intake_dry_run_ready_bundle_blocked";

export async function buildPx067SfxReviewedAssetIntakePack({
  projectRoot = REPO_ROOT,
  reviewPackPath = DEFAULT_REVIEW_PACK,
  outputDir = DEFAULT_OUTPUT,
  projectDocumentSchemaPath = DEFAULT_PROJECT_SCHEMA,
  projectFixturePath = DEFAULT_PROJECT_FIXTURE,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const reviewPath = resolveInput(root, reviewPackPath);
  const outputRoot = resolve(root, outputDir);
  await mkdir(outputRoot, { recursive: true });

  const [reviewPack, projectSchema, projectFixture] = await Promise.all([
    readJsonWithHash(reviewPath),
    readJson(resolveInput(root, projectDocumentSchemaPath)),
    readJson(resolveInput(root, projectFixturePath))
  ]);

  const exportProfile = createDefaultExportProfile("sfx");
  const eligible = [];
  const blocked = [];
  for (const item of reviewPack.json.items ?? []) {
    const classification = classifyReviewedItem(item);
    if (classification.ready) eligible.push({ item, classification });
    else blocked.push({ item, classification });
  }

  const plannedAssets = eligible.map(({ item }) => plannedAssetFromReviewItem(item));
  const dryRunDocument = buildDryRunProjectDocument({
    fixture: projectFixture,
    plannedAssets,
    reviewPack,
    now
  });
  const codec = createProjectDocumentCodec(projectSchema);
  const dryRunText = codec.serialize(dryRunDocument);
  const dryRunSha256 = sha256Text(dryRunText);
  const bundleReadiness = buildUnityBundleReadiness({ plannedAssets, exportProfile });
  const manifest = {
    schema_version: 1,
    task: TASK_ID,
    status: plannedAssets.length > 0 ? PX067_STATUS_READY : PX067_STATUS_BLOCKED,
    generated_at: now().toISOString(),
    source: {
      px065_review_pack_path: toProjectPath(root, reviewPath),
      px065_review_pack_sha256: reviewPack.sha256,
      px065_status: reviewPack.json.status ?? null,
      px065_review_item_count: reviewPack.json.summary?.review_item_count ?? (reviewPack.json.items ?? []).length,
      px065_promoted_for_source_asset_intake_count:
        reviewPack.json.review_summary?.promoted_for_source_asset_intake_count ??
        (reviewPack.json.items ?? []).filter((item) => item.review?.decision === "promote_for_source_asset_intake").length,
      project_document_schema_path: toProjectPath(root, resolveInput(root, projectDocumentSchemaPath)),
      project_fixture_path: toProjectPath(root, resolveInput(root, projectFixturePath))
    },
    selection_policy: {
      source_review_task: "PX-065",
      require_review_state: "passed_human_source_review",
      require_decision: "promote_for_source_asset_intake",
      require_reviewer_kind: "human",
      require_sha256_match: true,
      require_48khz_integer_frames: true,
      require_no_final_quality_claim: true,
      require_human_final_quality_before_commit: true
    },
    export_profile: {
      profile_id: exportProfile.profile_id,
      content_kind: exportProfile.content_kind,
      fingerprint: fingerprintExportProfile(exportProfile),
      target_relative_root: exportProfile.target.relative_root,
      unity_import: exportProfile.unity_import
    },
    planned_assets: plannedAssets,
    blocked_review_items: blocked.map(({ item, classification }) => ({
      item_id: item.item_id ?? null,
      candidate_id: item.candidate_id ?? null,
      unity_event_key: item.unity_event_key ?? null,
      review_state: item.review_state ?? null,
      decision: item.review?.decision ?? null,
      inherited_risk_flags: item.inherited_risk_flags ?? [],
      blocked_reasons: classification.reasons
    })),
    dry_run_project_document: {
      valid: true,
      output_path: toProjectPath(root, join(outputRoot, "project-document.dry-run.json")),
      sha256: dryRunSha256,
      revision: dryRunDocument.revision,
      added_asset_count: plannedAssets.length,
      writes_user_project: false
    },
    unity_bundle_readiness: bundleReadiness,
    summary: {
      promoted_sfx_asset_count: plannedAssets.length,
      blocked_review_item_count: blocked.length,
      dry_run_project_document_valid: true,
      unity_bundle_ready: bundleReadiness.ready,
      final_quality_claim: false,
      provider_green: false
    },
    boundaries: {
      local_offline_source_development: true,
      dry_run_only: true,
      user_project_modified: false,
      audio_files_copied: false,
      render_or_encode_invoked: false,
      unity_project_modified: false,
      model_generation_not_run_by_this_tool: true,
      worker_spawned: false,
      ffmpeg_invoked: false,
      network_required: false,
      rights_or_legal_approval_claim: false,
      final_quality_claim: false,
      can_replace_mg003: false,
      provider_green: false
    }
  };

  await writeFile(join(outputRoot, "project-document.dry-run.json"), dryRunText, "utf8");
  await writeJson(join(outputRoot, "manifest.json"), manifest);
  await writeFile(join(outputRoot, "README.md"), buildReadme(manifest), "utf8");
  return manifest;
}

function classifyReviewedItem(item) {
  const reasons = [];
  if (item.review_state !== "passed_human_source_review") reasons.push("not_passed_human_source_review");
  if (item.review?.decision !== "promote_for_source_asset_intake") reasons.push("not_promoted_for_source_asset_intake");
  if (item.review?.reviewer?.kind !== "human") reasons.push("missing_human_reviewer");
  if (item.human_review_required !== true) reasons.push("human_review_required_flag_missing");
  if (item.can_claim_final_quality !== false) reasons.push("final_quality_claim_not_explicitly_false");
  if (item.expected_sha256_match !== true) reasons.push("sha256_not_verified_by_px065");
  if (!isSha256(item.sha256)) reasons.push("missing_or_invalid_sha256");
  if (!item.source_audio_path && !item.relative_path) reasons.push("missing_source_audio_path");

  const audio = item.audio ?? {};
  if (audio.sample_rate_hz !== 48000) reasons.push("audio_not_48khz");
  if (![1, 2].includes(audio.channels)) reasons.push("audio_channels_not_mono_or_stereo");
  if (!Number.isSafeInteger(audio.frame_count) || audio.frame_count <= 0) reasons.push("audio_frame_count_missing_or_invalid");

  return { ready: reasons.length === 0, reasons };
}

function plannedAssetFromReviewItem(item) {
  const assetId = uuidFromHash(`px067-sfx-reviewed-asset:${item.sha256}`);
  const rightsRecordId = uuidFromHash(`px067-sfx-source-stage-rights:${item.sha256}`);
  const safeEvent = safePathPart(item.unity_event_key ?? item.candidate_id ?? item.item_id);
  const safeItem = safePathPart(item.item_id ?? item.candidate_id ?? "sfx");
  const sourceAudioPath = item.source_audio_path ?? item.relative_path;
  return {
    intake_id: `px067-${safeItem}`,
    intake_source: "px065_sfx_human_source_review",
    source_px065_item_id: item.item_id,
    source_candidate_id: item.candidate_id,
    source_audio_path: sourceAudioPath,
    title: item.display_name ?? item.unity_event_key ?? item.candidate_id ?? item.item_id,
    review_evidence: {
      item_id: item.item_id,
      candidate_id: item.candidate_id,
      unity_event_key: item.unity_event_key,
      review_profile: item.review_profile ?? null,
      reviewer_kind: item.review?.reviewer?.kind ?? null,
      reviewer_id: item.review?.reviewer?.id ?? null,
      decision: item.review?.decision ?? null,
      reviewed_at: item.review?.reviewed_at ?? null,
      inherited_risk_flags: item.inherited_risk_flags ?? [],
      scores: item.review?.scores ?? null,
      notes_recorded: typeof item.review?.notes === "string" && item.review.notes.trim().length > 0,
      final_quality_claim: false
    },
    asset_record: {
      asset_id: assetId,
      kind: "generated",
      relative_path: `assets/generated/source-stage/sfx/${safeEvent}/${safeItem}.wav`,
      media_sha256: item.sha256,
      rights_record_id: rightsRecordId,
      sample_rate_hz: item.audio.sample_rate_hz,
      channels: item.audio.channels,
      frame_count: item.audio.frame_count
    },
    rights_record_draft: {
      rights_record_id: rightsRecordId,
      status: "source_stage_sfx_candidate_only_not_release_approved",
      basis: "Generated locally by a future approved SFX ModelPack workflow and promoted by human source-stage review; final rights/commercial approval is not claimed."
    },
    bundle_file_draft: {
      asset_id: assetId,
      role: bundleRoleFor(item),
      unity_event_key: unityKeyFor(item),
      relative_path: `Audio/SFX/${safeEvent}/${safeItem}.wav`,
      sha256: item.sha256,
      audio: {
        codec: item.audio.codec ?? "pcm_s24le",
        sample_rate_hz: item.audio.sample_rate_hz,
        channels: item.audio.channels,
        frame_count: item.audio.frame_count
      },
      rights_record_id: rightsRecordId
    },
    commit_gate: {
      can_write_project_document_now: false,
      required_before_commit: [
        "rights_record_approval",
        "asset_copy_or_import_receipt",
        "rendered_asset_or_import_receipt",
        "human_final_quality_review_before_release"
      ],
      source_stage_human_review_recorded: true,
      final_quality_claim: false
    }
  };
}

function buildDryRunProjectDocument({ fixture, plannedAssets, reviewPack, now }) {
  const document = structuredClone(fixture);
  document.revision += 1;
  document.saved_at = now().toISOString();
  document.extensions = {
    ...(document.extensions ?? {}),
    "timbre.px067": {
      dry_run_only: true,
      generated_at: document.saved_at,
      source_review_task: reviewPack.json.task ?? "PX-065",
      source_review_status: reviewPack.json.status ?? null,
      planned_sfx_asset_ids: plannedAssets.map((asset) => asset.asset_record.asset_id),
      source_stage_human_review_recorded: plannedAssets.length > 0,
      final_quality_claim: false
    }
  };
  for (const asset of plannedAssets) {
    document.assets[asset.asset_record.asset_id] = asset.asset_record;
  }
  return document;
}

function buildUnityBundleReadiness({ plannedAssets, exportProfile }) {
  return {
    ready: false,
    status: "blocked_pending_import_receipt_rights_and_mg003",
    profile_id: exportProfile.profile_id,
    blocker_count: plannedAssets.length > 0 ? 4 : 1,
    blockers:
      plannedAssets.length > 0
        ? [
            "ProjectDocument dry-run assets are source-stage generated drafts, not committed project assets.",
            "Audio copy/import receipts do not exist yet.",
            "Rights records are source-stage drafts and are not release-approved.",
            "MG-003 subjective final listening approval is still required before bundle-ready status."
          ]
        : ["No PX-065 human-promoted SFX assets were available for intake."],
    bundle_file_draft_count: plannedAssets.length
  };
}

function bundleRoleFor(item) {
  if (item.review_profile === "loop_ambience") return "sfx_loop";
  if (item.review_profile === "human_nonverbal") return "sfx_human_nonverbal";
  if (item.review_profile === "weapon") return "sfx_weapon";
  return "sfx_one_shot";
}

function unityKeyFor(item) {
  const value = item.unity_event_key ?? `sfx.${safePathPart(item.candidate_id ?? item.item_id)}`;
  return value
    .split(".")
    .map((part) => safePathPart(part).replaceAll("-", "_"))
    .filter(Boolean)
    .join(".")
    .slice(0, 128);
}

function buildReadme(manifest) {
  const rows =
    manifest.planned_assets
      .map(
        (asset) =>
          `| ${asset.intake_id} | ${asset.bundle_file_draft.unity_event_key} | ${asset.bundle_file_draft.role} | ${asset.asset_record.asset_id} | ${asset.commit_gate.can_write_project_document_now} |`
      )
      .join("\n") || "| none | n/a | n/a | n/a | n/a |";
  return `# PX-067 SFX Reviewed Asset Intake Dry Run

Status: \`${manifest.status}\`

PX-067 prepares PX-065 human-promoted source-stage SFX candidates for the
ProjectDocument and SFX ExportProfile pipeline without modifying the user's
project. It writes a schema-valid dry-run ProjectDocument and keeps Unity
Bundle readiness blocked until import receipts, rights approval and final
listening gates exist.

| Intake | Unity Event | Role | Asset ID | Can Commit Now |
|---|---|---|---|---|
${rows}

Unity Bundle readiness: \`${manifest.unity_bundle_readiness.status}\`
`;
}

function resolveInput(root, input) {
  return isAbsolute(input) ? resolve(input) : resolve(root, input);
}

async function readJson(path) {
  return JSON.parse(await readFile(path, "utf8"));
}

async function readJsonWithHash(path) {
  const raw = await readFile(path, "utf8");
  return { json: JSON.parse(raw), sha256: sha256Text(raw) };
}

async function writeJson(path, value) {
  await writeFile(path, JSON.stringify(value, null, 2) + "\n", "utf8");
}

function isSha256(value) {
  return /^[0-9a-fA-F]{64}$/u.test(String(value ?? ""));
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
      .slice(0, 96) || "asset"
  );
}

function sha256Text(text) {
  return createHash("sha256").update(text, "utf8").digest("hex");
}

function toProjectPath(root, absolutePath) {
  return relative(root, absolutePath).replaceAll("\\", "/");
}

function parseArgs(argv) {
  const args = {};
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--review-pack") args.reviewPackPath = argv[++index];
    else if (arg === "--output") args.outputDir = argv[++index];
    else if (arg === "--project-schema") args.projectDocumentSchemaPath = argv[++index];
    else if (arg === "--project-fixture") args.projectFixturePath = argv[++index];
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return args;
}

async function main() {
  const manifest = await buildPx067SfxReviewedAssetIntakePack(parseArgs(process.argv.slice(2)));
  console.log(JSON.stringify({ status: manifest.status, summary: manifest.summary }, null, 2));
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
