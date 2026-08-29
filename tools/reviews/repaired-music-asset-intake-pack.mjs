import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { createDefaultExportProfile, fingerprintExportProfile } from "../export/export-profile.mjs";
import { createProjectDocumentCodec } from "../project-document/project-document-codec.mjs";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DEFAULT_PX058_INTAKE = ".project-evidence/tests/PX-058-generated-asset-intake/manifest.json";
const DEFAULT_PX059_REPAIR = ".project-evidence/tests/PX-059-instrumental-loop-repair/manifest.json";
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-060-repaired-music-asset-intake";
const DEFAULT_PROJECT_SCHEMA = "schemas/project/project-document.v1.schema.json";
const DEFAULT_PROJECT_FIXTURE = "tests/fixtures/project-document/valid-minimal.json";
const TASK_ID = "PX-060";

export async function buildPx060RepairedMusicAssetIntakePack({
  projectRoot = REPO_ROOT,
  generatedAssetIntakePath = DEFAULT_PX058_INTAKE,
  loopRepairPackPath = DEFAULT_PX059_REPAIR,
  outputDir = DEFAULT_OUTPUT,
  projectDocumentSchemaPath = DEFAULT_PROJECT_SCHEMA,
  projectFixturePath = DEFAULT_PROJECT_FIXTURE,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const outputRoot = resolve(root, outputDir);
  await mkdir(outputRoot, { recursive: true });

  const [px058, px059, projectSchema, projectFixture] = await Promise.all([
    readJsonWithHash(resolveInput(root, generatedAssetIntakePath)),
    readJsonWithHash(resolveInput(root, loopRepairPackPath)),
    readJson(resolveInput(root, projectDocumentSchemaPath)),
    readJson(resolveInput(root, projectFixturePath))
  ]);

  const exportProfile = createDefaultExportProfile("bgm");
  const carriedForwardVocalAssets = (px058.json.planned_assets ?? []).map((asset) => ({
    ...structuredClone(asset),
    intake_id: `px060-vocal-${safePathPart(asset.source_audit_item_id ?? asset.intake_id)}`,
    intake_source: "px058_vocal_asset_intake"
  }));
  const repairedInstrumental = [];
  const blockedRepairItems = [];
  for (const item of px059.json.items ?? []) {
    const classification = classifyRepairItem(item);
    if (classification.ready) repairedInstrumental.push(plannedAssetFromRepairItem(item));
    else blockedRepairItems.push({ item, classification });
  }
  const plannedAssets = [...carriedForwardVocalAssets, ...repairedInstrumental];
  const dryRunDocument = buildDryRunProjectDocument({ fixture: projectFixture, plannedAssets, now });
  const codec = createProjectDocumentCodec(projectSchema);
  const dryRunText = codec.serialize(dryRunDocument);
  const dryRunSha256 = sha256Text(dryRunText);
  const bundleReadiness = buildUnityBundleReadiness({ plannedAssets, exportProfile });

  const manifest = {
    schema_version: 1,
    task: TASK_ID,
    status:
      plannedAssets.length > 0
        ? "px060_repaired_music_asset_intake_dry_run_ready_bundle_blocked"
        : "px060_no_music_assets_ready_for_repaired_intake",
    generated_at: now().toISOString(),
    source: {
      px058_generated_asset_intake_path: toProjectPath(root, resolveInput(root, generatedAssetIntakePath)),
      px058_generated_asset_intake_sha256: px058.sha256,
      px059_loop_repair_pack_path: toProjectPath(root, resolveInput(root, loopRepairPackPath)),
      px059_loop_repair_pack_sha256: px059.sha256,
      project_document_schema_path: toProjectPath(root, resolveInput(root, projectDocumentSchemaPath)),
      project_fixture_path: toProjectPath(root, resolveInput(root, projectFixturePath))
    },
    selection_policy: {
      carry_forward_px058_vocal_assets: true,
      repaired_instrumental_input: "px059.listening_audio_path",
      require_px059_machine_loop_proxy_ok: true,
      require_px059_wrapped_crossfade_boundary_ok: true,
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
    blocked_repair_items: blockedRepairItems.map(({ item, classification }) => ({
      item_id: item.item_id,
      title: item.title,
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
      carried_forward_vocal_asset_count: carriedForwardVocalAssets.length,
      repaired_instrumental_asset_count: repairedInstrumental.length,
      total_music_asset_count: plannedAssets.length,
      blocked_repair_item_count: blockedRepairItems.length,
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

function classifyRepairItem(item) {
  const reasons = [];
  if (!item.listening_audio_path || !item.listening_sha256) reasons.push("missing_wrapped_crossfade_listening_audio");
  if (item.repaired_loop_metrics?.classification !== "machine_loop_proxy_ok_needs_listening") {
    reasons.push("machine_loop_proxy_not_repaired");
  }
  if (item.wrapped_crossfade_metrics?.classification !== "loop_boundary_crossfade_ok_needs_listening") {
    reasons.push("wrapped_crossfade_boundary_not_ready");
  }
  if (item.quality_gate?.human_listening_required !== true) reasons.push("human_review_boundary_missing");
  return { ready: reasons.length === 0, reasons };
}

function plannedAssetFromRepairItem(item) {
  const assetId = uuidFromHash(`px060-repaired-generated-asset:${item.listening_sha256}`);
  const rightsRecordId = uuidFromHash(`px060-source-stage-rights:${item.listening_sha256}`);
  const safeTrack = safePathPart(item.track_id);
  const safeItem = safePathPart(item.item_id);
  return {
    intake_id: `px060-repaired-${safeItem}`,
    intake_source: "px059_instrumental_loop_repair",
    source_px059_item_id: item.item_id,
    source_audio_path: item.listening_audio_path,
    title: item.title,
    repair_evidence: {
      proxy_audio_path: item.output_audio_path,
      proxy_sha256: item.output_sha256,
      listening_audio_path: item.listening_audio_path,
      listening_sha256: item.listening_sha256,
      machine_loop_proxy: item.repaired_loop_metrics.classification,
      wrapped_crossfade_boundary: item.wrapped_crossfade_metrics.classification,
      final_quality_claim: false
    },
    asset_record: {
      asset_id: assetId,
      kind: "generated",
      relative_path: `assets/generated/source-stage/music-repaired/${safeTrack}/${safeItem}-wrapped-crossfade.wav`,
      media_sha256: item.listening_sha256,
      rights_record_id: rightsRecordId,
      sample_rate_hz: item.listening_audio.sample_rate_hz,
      channels: item.listening_audio.channels,
      frame_count: item.listening_audio.frame_count
    },
    rights_record_draft: {
      rights_record_id: rightsRecordId,
      status: "source_stage_repaired_candidate_only_not_release_approved",
      basis: "Generated and loop-repaired locally in source-stage workflow; final rights/commercial approval is not claimed."
    },
    bundle_file_draft: {
      asset_id: assetId,
      role: "music_loop",
      unity_event_key: unityKeyFor(item),
      relative_path: `Audio/BGM/${safeTrack}/${safeItem}-wrapped-crossfade.wav`,
      sha256: item.listening_sha256,
      audio: {
        codec: "pcm_s24le",
        sample_rate_hz: item.listening_audio.sample_rate_hz,
        channels: item.listening_audio.channels,
        frame_count: item.listening_audio.frame_count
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
    "timbre.px060": {
      dry_run_only: true,
      generated_at: document.saved_at,
      planned_asset_ids: plannedAssets.map((asset) => asset.asset_record.asset_id),
      repaired_instrumental_asset_ids: plannedAssets
        .filter((asset) => asset.intake_source === "px059_instrumental_loop_repair")
        .map((asset) => asset.asset_record.asset_id),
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
    blockers:
      plannedAssets.length > 0
        ? [
            "ProjectDocument dry-run assets are kind=generated, while Unity Bundle export requires rendered assets.",
            "Rights records are source-stage drafts and are not release-approved.",
            "MG-003 subjective listening approval is still required before bundle-ready status."
          ]
        : ["No eligible music assets were selected for repaired intake."],
    bundle_file_draft_count: plannedAssets.length
  };
}

function unityKeyFor(item) {
  return `bgm.${safePathPart(item.track_id).replaceAll("-", "_")}.${String(item.rank).padStart(2, "0")}`.slice(0, 128);
}

function buildReadme(manifest) {
  const rows = manifest.planned_assets
    .map(
      (asset) =>
        `| ${asset.intake_id} | ${asset.intake_source} | ${asset.title} | ${asset.asset_record.asset_id} | ${asset.commit_gate.can_write_project_document_now} |`
    )
    .join("\n");
  return `# PX-060 Repaired Music Asset Intake Dry Run

Status: \`${manifest.status}\`

PX-060 carries forward PX-058 vocal asset drafts and adds PX-059 repaired
instrumental loop listening WAVs to a combined source-stage ProjectDocument
dry-run. It does not copy audio or modify a user project.

| Intake | Source | Title | Asset ID | Can Commit Now |
|---|---|---|---|---|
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
    if (arg === "--px058-intake") args.generatedAssetIntakePath = argv[++index];
    else if (arg === "--px059-repair") args.loopRepairPackPath = argv[++index];
    else if (arg === "--output") args.outputDir = argv[++index];
    else if (arg === "--project-schema") args.projectDocumentSchemaPath = argv[++index];
    else if (arg === "--project-fixture") args.projectFixturePath = argv[++index];
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return args;
}

async function main() {
  const manifest = await buildPx060RepairedMusicAssetIntakePack(parseArgs(process.argv.slice(2)));
  console.log(JSON.stringify({ status: manifest.status, summary: manifest.summary }, null, 2));
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
