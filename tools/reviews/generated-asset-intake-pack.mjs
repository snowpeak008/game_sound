import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { createDefaultExportProfile, fingerprintExportProfile } from "../export/export-profile.mjs";
import { createProjectDocumentCodec } from "../project-document/project-document-codec.mjs";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DEFAULT_AUDIT_PACK = ".project-evidence/tests/PX-057-audio-quality-audit/manifest.json";
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-058-generated-asset-intake";
const DEFAULT_PROJECT_SCHEMA = "schemas/project/project-document.v1.schema.json";
const DEFAULT_PROJECT_FIXTURE = "tests/fixtures/project-document/valid-minimal.json";
const TASK_ID = "PX-058";

export async function buildPx058GeneratedAssetIntakePack({
  projectRoot = REPO_ROOT,
  auditPackPath = DEFAULT_AUDIT_PACK,
  outputDir = DEFAULT_OUTPUT,
  projectDocumentSchemaPath = DEFAULT_PROJECT_SCHEMA,
  projectFixturePath = DEFAULT_PROJECT_FIXTURE,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const outputRoot = resolve(root, outputDir);
  await mkdir(outputRoot, { recursive: true });

  const auditPack = await readJsonWithHash(resolveInput(root, auditPackPath));
  const [projectSchema, projectFixture] = await Promise.all([
    readJson(resolveInput(root, projectDocumentSchemaPath)),
    readJson(resolveInput(root, projectFixturePath))
  ]);
  const exportProfile = createDefaultExportProfile("bgm");
  const eligible = [];
  const blocked = [];
  for (const item of auditPack.json.music_items ?? []) {
    const classification = classifyAuditItem(item);
    if (classification.ready) eligible.push({ item, classification });
    else blocked.push({ item, classification });
  }
  const plannedAssets = eligible.map(({ item }) => plannedAssetFromAuditItem(item));
  const dryRunDocument = buildDryRunProjectDocument({ fixture: projectFixture, plannedAssets, now });
  const codec = createProjectDocumentCodec(projectSchema);
  const dryRunText = codec.serialize(dryRunDocument);
  const dryRunSha256 = sha256Text(dryRunText);
  const bundleReadiness = buildUnityBundleReadiness({ plannedAssets, exportProfile });
  const manifest = {
    schema_version: 1,
    task: TASK_ID,
    status: plannedAssets.length > 0 ? "px058_generated_asset_intake_dry_run_ready_bundle_blocked" : "px058_no_eligible_assets",
    generated_at: now().toISOString(),
    source: {
      audit_pack_path: toProjectPath(root, resolveInput(root, auditPackPath)),
      audit_pack_sha256: auditPack.sha256,
      project_document_schema_path: toProjectPath(root, resolveInput(root, projectDocumentSchemaPath)),
      project_fixture_path: toProjectPath(root, resolveInput(root, projectFixturePath))
    },
    selection_policy: {
      source_tasks_allowed: ["PX-047"],
      require_sha256_match: true,
      require_no_px057_risk_flags: true,
      exclude_loop_proxy_risky: true,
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
    blocked_items: blocked.map(({ item, classification }) => ({
      audit_item_id: item.audit_item_id,
      source_task: item.source_task,
      title: item.title,
      risk_flags: item.risk_flags,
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
      eligible_music_asset_count: plannedAssets.length,
      blocked_music_item_count: blocked.length,
      sfx_asset_count: 0,
      dry_run_project_document_valid: true,
      unity_bundle_ready: bundleReadiness.ready,
      final_quality_claim: false,
      provider_green: false
    },
    boundaries: {
      dry_run_only: true,
      user_project_modified: false,
      audio_files_copied: false,
      render_or_encode_invoked: false,
      unity_project_modified: false,
      network_required: false,
      rights_or_legal_approval_claim: false,
      final_quality_claim: false,
      can_replace_mg003: false
    }
  };
  await writeFile(join(outputRoot, "project-document.dry-run.json"), dryRunText, "utf8");
  await writeJson(join(outputRoot, "manifest.json"), manifest);
  await writeFile(join(outputRoot, "README.md"), buildReadme(manifest), "utf8");
  return manifest;
}

function classifyAuditItem(item) {
  const reasons = [];
  if (item.source_task !== "PX-047") reasons.push("not_px047_vocal_source_stage_candidate");
  if (item.sha256_match !== true) reasons.push("sha256_not_verified");
  if ((item.risk_flags ?? []).length > 0) reasons.push(...item.risk_flags);
  if (item.review_boundary?.human_listening_required !== true) reasons.push("human_review_boundary_missing");
  return { ready: reasons.length === 0, reasons };
}

function plannedAssetFromAuditItem(item) {
  const assetId = uuidFromHash(`generated-asset:${item.sha256}`);
  const rightsRecordId = uuidFromHash(`source-stage-rights:${item.sha256}`);
  const safeTrack = safePathPart(item.track_id);
  const safeItem = safePathPart(item.audit_item_id);
  return {
    intake_id: `px058-${safeItem}`,
    source_audit_item_id: item.audit_item_id,
    source_audio_path: item.source_audio_path,
    title: item.title,
    asset_record: {
      asset_id: assetId,
      kind: "generated",
      relative_path: `assets/generated/source-stage/music/${safeTrack}/${safeItem}.wav`,
      media_sha256: item.sha256,
      rights_record_id: rightsRecordId,
      sample_rate_hz: item.audio.sample_rate_hz,
      channels: item.audio.channels,
      frame_count: item.audio.frame_count
    },
    rights_record_draft: {
      rights_record_id: rightsRecordId,
      status: "source_stage_candidate_only_not_release_approved",
      basis: "Generated locally by current source-stage model workflow; final rights/commercial approval is not claimed."
    },
    bundle_file_draft: {
      asset_id: assetId,
      role: "music_loop",
      unity_event_key: unityKeyFor(item),
      relative_path: `Audio/BGM/${safeTrack}/${safeItem}.wav`,
      sha256: item.sha256,
      audio: {
        codec: "pcm_s24le",
        sample_rate_hz: item.audio.sample_rate_hz,
        channels: item.audio.channels,
        frame_count: item.audio.frame_count
      },
      rights_record_id: rightsRecordId
    },
    commit_gate: {
      can_write_project_document_now: false,
      required_before_commit: ["human_final_quality_review", "rights_record_approval", "asset_copy_or_render_receipt"],
      final_quality_claim: false
    }
  };
}

function buildDryRunProjectDocument({ fixture, plannedAssets, now }) {
  const document = structuredClone(fixture);
  document.revision += 1;
  document.saved_at = now().toISOString();
  document.extensions = {
    ...(document.extensions ?? {}),
    "timbre.px058": {
      dry_run_only: true,
      generated_at: document.saved_at,
      planned_asset_ids: plannedAssets.map((asset) => asset.asset_record.asset_id),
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
    status: "blocked_pending_rendered_asset_rights_and_mg003",
    profile_id: exportProfile.profile_id,
    blocker_count: plannedAssets.length > 0 ? 3 : 1,
    blockers: plannedAssets.length > 0
      ? [
          "ProjectDocument dry-run assets are kind=generated, while Unity Bundle export requires rendered assets.",
          "Rights records are source-stage drafts and are not release-approved.",
          "MG-003 subjective listening approval is still required before bundle-ready status."
        ]
      : ["No eligible generated music assets were selected for intake."],
    bundle_file_draft_count: plannedAssets.length
  };
}

function unityKeyFor(item) {
  return `bgm.${safePathPart(item.track_id).replaceAll("-", "_")}.${String(item.rank).padStart(2, "0")}`.slice(0, 128);
}

function buildReadme(manifest) {
  const rows = manifest.planned_assets
    .map((asset) => `| ${asset.intake_id} | ${asset.title} | ${asset.asset_record.asset_id} | ${asset.commit_gate.can_write_project_document_now} |`)
    .join("\n");
  return `# PX-058 Generated Asset Intake Dry Run

Status: \`${manifest.status}\`

PX-058 prepares source-stage eligible generated music candidates for the
ProjectDocument and export pipeline without modifying the user's project. It
writes a schema-valid dry-run ProjectDocument, ExportProfile fingerprint and
Unity Bundle readiness blockers.

| Intake | Title | Asset ID | Can Commit Now |
|---|---|---|---|
${rows}

Unity Bundle readiness: \`${manifest.unity_bundle_readiness.status}\`
`;
}

function resolveInput(root, input) {
  return isAbsolute(input) ? input : resolve(root, input);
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

function uuidFromHash(input) {
  const hex = sha256Text(input);
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-4${hex.slice(13, 16)}-8${hex.slice(17, 20)}-${hex.slice(20, 32)}`;
}

function safePathPart(value) {
  return String(value)
    .toLowerCase()
    .replace(/[^a-z0-9._-]+/gu, "-")
    .replace(/[._-]{2,}/gu, (match) => match[0])
    .replace(/^[._-]+|[._-]+$/gu, "")
    .slice(0, 96) || "asset";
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
    if (arg === "--audit-pack") args.auditPackPath = argv[++index];
    else if (arg === "--output") args.outputDir = argv[++index];
    else if (arg === "--project-schema") args.projectDocumentSchemaPath = argv[++index];
    else if (arg === "--project-fixture") args.projectFixturePath = argv[++index];
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return args;
}

async function main() {
  const manifest = await buildPx058GeneratedAssetIntakePack(parseArgs(process.argv.slice(2)));
  console.log(JSON.stringify({ status: manifest.status, summary: manifest.summary }, null, 2));
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
