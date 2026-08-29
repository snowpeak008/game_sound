import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { lstat, mkdir, readdir, readFile, stat, writeFile } from "node:fs/promises";
import { basename, dirname, extname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { sha256Canonical } from "../jobs/generation-job-ledger.mjs";
import { validateModelPackManifest } from "../modelpacks/modelpack-registry.mjs";

export const PX076_TASK_ID = "PX-076";
export const PX076_STATUS_TEMPLATE_READY = "px076_sfx_modelpack_intake_kit_template_ready_waiting_local_source";
export const PX076_STATUS_DRAFT_READY = "px076_sfx_modelpack_intake_draft_ready_waiting_user_manifest_copy_and_mg002_receipt";
export const PX076_STATUS_DRAFT_BLOCKED = "px076_sfx_modelpack_intake_draft_blocked_source_contract";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DEFAULT_OUTPUT_DIR = ".project-evidence/tests/PX-076-sfx-modelpack-intake-kit";
const DEFAULT_MODEL_SCHEMA = "schemas/modelpack/modelpack.v1.schema.json";
const DEFAULT_PX061_MANIFEST = ".project-evidence/tests/PX-061-sfx-modelpack-readiness/manifest.json";
const DEFAULT_PX075_MANIFEST = ".project-evidence/tests/PX-075-source-internal-baseline-preflight/manifest.json";
const TARGET_PACK_ID = "stable-audio-3-small-sfx";
const TARGET_MODEL_SOURCE = "gated:huggingface:stabilityai/stable-audio-3-small-sfx";
const DEFAULT_VERSION = "source-dev-local-draft";
const DEFAULT_RUNTIME_VERSION = "python-3.11-source-dev";
const DEFAULT_HARDWARE = Object.freeze({ ram_mib: 12288, vram_mib: 8192 });
const SKIP_DIRS = new Set([".git", "__pycache__", ".pytest_cache", ".mypy_cache", ".ruff_cache", "node_modules"]);
const MODEL_EXTENSIONS = new Set([".safetensors", ".bin", ".pt", ".pth", ".ckpt", ".gguf", ".onnx", ".model", ".tflite"]);
const RUNTIME_EXTENSIONS = new Set([".py", ".json", ".yaml", ".yml", ".toml", ".txt", ".md", ".lock"]);
const EXECUTABLE_EXTENSIONS = new Set([".exe", ".bat", ".cmd", ".ps1", ".sh", ".com", ".scr"]);

export async function buildPx076SfxModelpackIntakeKit({
  projectRoot = REPO_ROOT,
  outputDir = DEFAULT_OUTPUT_DIR,
  sourceDir = process.env.M2W_SFX_MODELPACK_SOURCE ?? null,
  packVersion = process.env.M2W_SFX_MODELPACK_VERSION ?? DEFAULT_VERSION,
  runtimeEntryPoint = process.env.M2W_SFX_MODELPACK_ENTRYPOINT ?? null,
  licenseEvidencePath = process.env.M2W_SFX_MODELPACK_LICENSE_EVIDENCE ?? null,
  modelpackSchemaPath = DEFAULT_MODEL_SCHEMA,
  px061ManifestPath = DEFAULT_PX061_MANIFEST,
  px075ManifestPath = DEFAULT_PX075_MANIFEST,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const outputRoot = resolveInput(root, outputDir);
  const draftRoot = join(outputRoot, "drafts");
  await mkdir(draftRoot, { recursive: true });

  const [schema, px061, px075] = await Promise.all([
    readJsonWithHash(resolveInput(root, modelpackSchemaPath)),
    readOptionalJsonWithHash(resolveInput(root, px061ManifestPath), root),
    readOptionalJsonWithHash(resolveInput(root, px075ManifestPath), root)
  ]);

  const source = sourceDir
    ? await buildSourceDraft({
        root,
        sourceRoot: resolveInput(root, sourceDir),
        schema: schema.json,
        packVersion,
        runtimeEntryPoint,
        licenseEvidencePath
      })
    : null;
  const template = buildTemplate({ packVersion, runtimeEntryPoint, licenseEvidencePath });
  const acceptanceTemplate = buildAcceptanceTemplate({
    packVersion,
    modelpackManifestSha256: source?.draft_manifest_sha256 ?? "copy_sha256_after_modelpack_json_is_final"
  });
  const status = source
    ? (source.summary.ready_for_px061_file_preflight ? PX076_STATUS_DRAFT_READY : PX076_STATUS_DRAFT_BLOCKED)
    : PX076_STATUS_TEMPLATE_READY;
  const manifest = {
    schema_version: 1,
    task: PX076_TASK_ID,
    status,
    generated_at: now().toISOString(),
    purpose: {
      target_modelpack: TARGET_PACK_ID,
      target_source: TARGET_MODEL_SOURCE,
      prepares_px061_inputs: true,
      installs_modelpack: false,
      accepts_terms: false,
      runs_model_or_worker: false
    },
    source: {
      modelpack_schema_path: modelpackSchemaPath,
      modelpack_schema_sha256: schema.sha256,
      px061_manifest_path: px061.path,
      px061_exists: px061.exists,
      px061_status: px061.json?.status ?? null,
      px075_manifest_path: px075.path,
      px075_exists: px075.exists,
      px075_status: px075.json?.status ?? null,
      local_source_dir_provided: Boolean(sourceDir),
      local_source_dir: sourceDir ? toProjectRelativeOrAbsolute(root, resolveInput(root, sourceDir)) : null
    },
    draft_outputs: {
      modelpack_template_path: toProjectPath(root, join(draftRoot, "modelpack.template.json")),
      modelpack_draft_path: source ? toProjectPath(root, join(draftRoot, "modelpack.draft.json")) : null,
      mg002_acceptance_template_path: toProjectPath(root, join(draftRoot, "mg002-acceptance-template.json")),
      file_inventory_csv_path: source ? toProjectPath(root, join(outputRoot, "file-inventory.csv")) : null
    },
    intake: source
      ? source.report
      : {
          mode: "template_only",
          ready_for_px061_file_preflight: false,
          blocked_reasons: ["no_local_modelpack_source_dir_provided"],
          note: "Provide --source-dir or M2W_SFX_MODELPACK_SOURCE to generate a hash-linked source draft."
        },
    next_development_steps: buildNextDevelopmentSteps(source),
    summary: source?.summary ?? {
      source_file_count: 0,
      source_total_bytes: 0,
      modelpack_draft_schema_valid: false,
      required_roles_present: false,
      runtime_entrypoint_detected: false,
      license_evidence_detected: false,
      ready_for_px061_file_preflight: false,
      generated_audio_count: 0,
      provider_green: false
    },
    boundaries: {
      local_offline_source_development: true,
      template_or_draft_only: true,
      source_files_modified: false,
      modelpack_json_written_to_source: false,
      acceptance_record_written_to_source: false,
      modelpack_installed: false,
      terms_accepted_by_ai: false,
      active_model_inference_run: false,
      worker_spawned: false,
      ffmpeg_invoked: false,
      network_required: false,
      download_attempted: false,
      generated_audio_count: 0,
      final_quality_claim: false,
      provider_green: false,
      can_replace_mg003: false
    }
  };

  await writeJson(join(draftRoot, "modelpack.template.json"), template);
  await writeJson(join(draftRoot, "mg002-acceptance-template.json"), acceptanceTemplate);
  if (source) {
    await writeJson(join(draftRoot, "modelpack.draft.json"), source.draftManifest);
    await writeFile(join(outputRoot, "file-inventory.csv"), buildInventoryCsv(source.inventory), "utf8");
  }
  await writeJson(join(outputRoot, "manifest.json"), manifest);
  await writeFile(join(outputRoot, "README.md"), buildReadme(manifest), "utf8");

  return {
    status,
    outputRoot,
    manifestPath: join(outputRoot, "manifest.json"),
    manifest,
    template,
    acceptanceTemplate,
    draftManifest: source?.draftManifest ?? null
  };
}

async function buildSourceDraft({ root, sourceRoot, schema, packVersion, runtimeEntryPoint, licenseEvidencePath }) {
  const inventoryReport = await scanSourceDirectory(sourceRoot);
  const runtime = normalizeRuntimeEntryPoint(runtimeEntryPoint) ?? inferRuntimeEntryPoint(inventoryReport.files);
  const licensePath = normalizeRelativePath(licenseEvidencePath) ?? inferLicenseEvidencePath(inventoryReport.files);
  const files = inventoryReport.files.map((file) => ({
    path: file.path,
    sha256: file.sha256,
    size_bytes: file.size_bytes,
    role: inferRole(file.path, { runtimeEntryPoint: runtime, licenseEvidencePath: licensePath })
  }));
  const draftManifest = buildDraftManifest({
    packVersion,
    runtimeEntryPoint: runtime ?? "runtime/worker.py",
    licenseEvidencePath: licensePath ?? "LICENSES/rights.txt",
    files
  });
  const validation = validateModelPackManifest(schema, draftManifest);
  const roleCounts = countBy(files, (file) => file.role);
  const requiredRoles = ["worker-entrypoint", "model", "license"];
  const missingRequiredRoles = requiredRoles.filter((role) => !roleCounts[role]);
  const runtimeEntryListed =
    typeof runtime === "string" &&
    files.some((file) => file.path === runtime && file.role === "worker-entrypoint");
  const licenseEvidenceListed =
    typeof licensePath === "string" &&
    files.some((file) => file.path === licensePath && file.role === "license");
  const unexpectedExecutableLikeFiles = files
    .filter((file) => isExecutableLike(file.path) && file.role !== "worker-entrypoint")
    .map((file) => file.path);
  const blockedReasons = [
    ...inventoryReport.blocked_entries.map((entry) => `blocked_source_entry:${entry.reason}:${entry.path}`),
    ...(validation.valid ? [] : ["modelpack_draft_schema_invalid"]),
    ...missingRequiredRoles.map((role) => `missing_required_file_role:${role}`),
    ...(runtimeEntryListed ? [] : ["runtime_entrypoint_missing_or_not_listed_as_worker_entrypoint"]),
    ...(licenseEvidenceListed ? [] : ["license_evidence_missing_or_not_listed_as_license"]),
    ...(unexpectedExecutableLikeFiles.length > 0 ? ["unexpected_executable_like_file_present"] : [])
  ];
  const readyForPx061FilePreflight = blockedReasons.length === 0;

  return {
    draftManifest,
    draft_manifest_sha256: sha256Canonical(draftManifest),
    inventory: files,
    report: {
      mode: "source_scan_draft",
      source_dir: toProjectRelativeOrAbsolute(root, sourceRoot),
      scan: {
        source_file_count: files.length,
        source_total_bytes: files.reduce((sum, file) => sum + file.size_bytes, 0),
        skipped_dir_count: inventoryReport.skipped_dirs.length,
        blocked_entry_count: inventoryReport.blocked_entries.length,
        skipped_dirs: inventoryReport.skipped_dirs,
        blocked_entries: inventoryReport.blocked_entries
      },
      inferred_contract: {
        pack_id: TARGET_PACK_ID,
        version: packVersion,
        runtime_entrypoint: runtime,
        license_evidence_path: licensePath,
        role_counts: roleCounts,
        missing_required_roles: missingRequiredRoles,
        runtime_entrypoint_listed: runtimeEntryListed,
        license_evidence_listed: licenseEvidenceListed,
        unexpected_executable_like_files: unexpectedExecutableLikeFiles
      },
      draft_manifest: {
        sha256: sha256Canonical(draftManifest),
        schema_valid: validation.valid,
        schema_errors: validation.errors,
        ready_for_px061_file_preflight: readyForPx061FilePreflight,
        blocked_reasons: blockedReasons
      },
      mg002_acceptance_required: true,
      ready_for_px061_file_preflight: readyForPx061FilePreflight
    },
    summary: {
      source_file_count: files.length,
      source_total_bytes: files.reduce((sum, file) => sum + file.size_bytes, 0),
      modelpack_draft_schema_valid: validation.valid,
      required_roles_present: missingRequiredRoles.length === 0,
      runtime_entrypoint_detected: runtimeEntryListed,
      license_evidence_detected: licenseEvidenceListed,
      ready_for_px061_file_preflight: readyForPx061FilePreflight,
      generated_audio_count: 0,
      provider_green: false
    }
  };
}

async function scanSourceDirectory(sourceRoot) {
  const rootInfo = await stat(sourceRoot);
  if (!rootInfo.isDirectory()) throw new Error(`PX-076 sourceDir is not a directory: ${sourceRoot}`);
  const files = [];
  const skippedDirs = [];
  const blockedEntries = [];
  await walk(sourceRoot, "");
  files.sort((a, b) => a.path.localeCompare(b.path, "en-US"));
  return { files, skipped_dirs: skippedDirs, blocked_entries: blockedEntries };

  async function walk(current, relDir) {
    const entries = await readdir(current, { withFileTypes: true });
    entries.sort((a, b) => a.name.localeCompare(b.name, "en-US"));
    for (const entry of entries) {
      const childAbs = join(current, entry.name);
      const childRel = relDir ? `${relDir}/${entry.name}` : entry.name;
      if (entry.isDirectory()) {
        if (SKIP_DIRS.has(entry.name)) {
          skippedDirs.push(childRel);
          continue;
        }
        await walk(childAbs, childRel);
        continue;
      }
      const info = await lstat(childAbs);
      if (info.isSymbolicLink()) {
        blockedEntries.push({ path: childRel, reason: "symbolic_link_blocked" });
        continue;
      }
      if (!info.isFile()) {
        blockedEntries.push({ path: childRel, reason: "not_a_regular_file" });
        continue;
      }
      if (childRel === "modelpack.json") continue;
      files.push({
        path: normalizeScannedPath(childRel),
        size_bytes: info.size,
        sha256: await sha256FileStreaming(childAbs)
      });
    }
  }
}

function buildDraftManifest({ packVersion, runtimeEntryPoint, licenseEvidencePath, files }) {
  const licenseRef = {
    identifier: "LicenseRef-Stable-Audio-Community-User-Supplied-Source-Stage",
    status: "approved",
    evidence_path: licenseEvidencePath
  };
  const noVoiceRef = {
    identifier: "LicenseRef-No-Voice-Assets-In-SFX-Pack",
    status: "approved",
    evidence_path: licenseEvidencePath
  };
  return {
    schema_version: 1,
    pack_id: TARGET_PACK_ID,
    version: packVersion,
    tasks: ["sfx"],
    languages: ["und"],
    source: TARGET_MODEL_SOURCE,
    runtime: {
      kind: "python-3.11-worker",
      version: DEFAULT_RUNTIME_VERSION,
      entrypoint: runtimeEntryPoint,
      protocol_version: 1
    },
    licenses: {
      code: licenseRef,
      weights: licenseRef,
      voices: noVoiceRef,
      dependencies: licenseRef,
      outputs: licenseRef
    },
    minimum_hardware: DEFAULT_HARDWARE,
    files,
    known_limitations: [
      "Source-development draft generated from local files; user must verify license evidence and MG-002 acceptance before install.",
      "PX-076 does not prove model audio quality, provider green status or final rights approval."
    ],
    security: {
      network: "none",
      install_scripts: "forbidden",
      write_scope: "job-staging-only"
    }
  };
}

function buildTemplate({ packVersion, runtimeEntryPoint, licenseEvidencePath }) {
  return buildDraftManifest({
    packVersion,
    runtimeEntryPoint: normalizeRuntimeEntryPoint(runtimeEntryPoint) ?? "runtime/worker.py",
    licenseEvidencePath: normalizeRelativePath(licenseEvidencePath) ?? "LICENSES/rights.txt",
    files: [
      {
        path: "runtime/worker.py",
        sha256: "replace_with_64_hex_sha256_after_local_file_scan",
        size_bytes: 0,
        role: "worker-entrypoint"
      },
      {
        path: "models/replace-with-local-model-file.safetensors",
        sha256: "replace_with_64_hex_sha256_after_local_file_scan",
        size_bytes: 0,
        role: "model"
      },
      {
        path: "LICENSES/rights.txt",
        sha256: "replace_with_64_hex_sha256_after_local_file_scan",
        size_bytes: 0,
        role: "license"
      }
    ]
  });
}

function buildAcceptanceTemplate({ packVersion, modelpackManifestSha256 }) {
  return {
    schema_version: 1,
    gate_id: "MG-002",
    reviewer: {
      kind: "human",
      id: "manual-reviewer",
      display_name: "",
      reviewed_at: "manual_timestamp_required"
    },
    accepted: false,
    pack_id: TARGET_PACK_ID,
    version: packVersion,
    modelpack_manifest_sha256: modelpackManifestSha256,
    source: TARGET_MODEL_SOURCE,
    acceptance_scope: "source_development_local_modelpack_only_not_public_distribution",
    notes: "",
    boundaries: {
      ai_may_accept_terms: false,
      terms_accepted_by_ai: false,
      final_quality_claim: false,
      provider_green: false
    }
  };
}

function buildNextDevelopmentSteps(source) {
  if (!source) {
    return [
      {
        order: 1,
        task_target: "PX-076",
        action: "provide_local_stable_audio_3_small_sfx_source_dir_and_rerun_px076",
        reason: "PX-076 can only compute hashes and roles after a local source directory exists."
      },
      {
        order: 2,
        task_target: "PX-061",
        action: "after_px076_draft_ready_copy_reviewed_modelpack_json_to_source_dir_and_supply_human_mg002_receipt",
        reason: "PX-061 is the readiness gate for install; PX-076 does not install or accept terms."
      }
    ];
  }
  if (!source.summary.ready_for_px061_file_preflight) {
    return [
      {
        order: 1,
        task_target: "PX-076",
        action: "fix_local_source_layout_roles_entrypoint_license_or_blocked_entries_then_rerun_px076",
        reason: "The generated draft is not ready for PX-061 file preflight."
      }
    ];
  }
  return [
    {
      order: 1,
      task_target: "PX-061",
      action: "review_modelpack_draft_copy_as_modelpack_json_and_supply_matching_human_mg002_receipt",
      reason: "The file contract is ready, but human terms acceptance is still required before PX-061 can become ready."
    },
    {
      order: 2,
      task_target: "PX-062",
      action: "run_explicit_user_authorized_install_probe_after_px061_ready",
      reason: "PX-062 can install/probe only after PX-061 is ready and allow-install is explicit."
    },
    {
      order: 3,
      task_target: "PX-063",
      action: "run_real_sfx_batch_after_registry_probe_ready",
      reason: "Only then can PX-056/PX-064/PX-065/PX-067 move from blocked to real SFX evidence."
    }
  ];
}

function inferRuntimeEntryPoint(files) {
  const paths = files.map((file) => file.path);
  for (const candidate of ["runtime/worker.py", "worker.py", "provider.py"]) {
    if (paths.includes(candidate)) return candidate;
  }
  return paths.find((path) => extname(path).toLocaleLowerCase("en-US") === ".py") ?? null;
}

function inferLicenseEvidencePath(files) {
  const paths = files.map((file) => file.path);
  return (
    paths.find((path) => /(?:^|\/)(license|licence|rights|terms)(?:[._-]|$)/iu.test(basename(path))) ??
    paths.find((path) => /(?:^|\/)licenses?\//iu.test(path)) ??
    null
  );
}

function inferRole(path, { runtimeEntryPoint, licenseEvidencePath }) {
  if (path === runtimeEntryPoint) return "worker-entrypoint";
  if (path === licenseEvidencePath || /(?:^|\/)(license|licence|rights|terms)(?:[._-]|$)/iu.test(basename(path))) return "license";
  if (/(?:^|\/)notice(?:[._-]|$)/iu.test(basename(path))) return "notice";
  if (/schema\.json$/iu.test(path)) return "schema";
  const extension = extname(path).toLocaleLowerCase("en-US");
  if (MODEL_EXTENSIONS.has(extension) || /(?:model|checkpoint|weight|safetensors|gemma|t5|transformer|vae)/iu.test(path)) return "model";
  if (RUNTIME_EXTENSIONS.has(extension)) return "runtime";
  return "runtime";
}

function normalizeRuntimeEntryPoint(value) {
  return normalizeRelativePath(value);
}

function normalizeRelativePath(value) {
  if (typeof value !== "string" || value.trim().length === 0) return null;
  const normalized = value.trim().replaceAll("\\", "/");
  if (isAbsolute(normalized) || normalized.includes("../") || normalized.startsWith("../") || normalized === "..") {
    throw new Error(`PX-076 expects a safe relative path, got: ${value}`);
  }
  return normalized;
}

function normalizeScannedPath(value) {
  const normalized = value.replaceAll("\\", "/");
  if (normalized.includes("../") || normalized.startsWith("/") || /^[A-Za-z]:/u.test(normalized)) {
    throw new Error(`PX-076 scanned unsafe path: ${value}`);
  }
  return normalized;
}

function buildInventoryCsv(files) {
  const header = "path,role,size_bytes,sha256\n";
  const rows = files.map((file) => [file.path, file.role, String(file.size_bytes), file.sha256].map(csvCell).join(","));
  return `${header}${rows.join("\n")}${rows.length > 0 ? "\n" : ""}`;
}

function csvCell(value) {
  const text = String(value);
  return /[",\n\r]/u.test(text) ? `"${text.replaceAll('"', '""')}"` : text;
}

function buildReadme(manifest) {
  const blockers =
    manifest.intake.blocked_reasons?.map((reason) => `- ${reason}`).join("\n") ??
    manifest.intake.draft_manifest?.blocked_reasons?.map((reason) => `- ${reason}`).join("\n") ??
    "- none";
  return `# PX-076 SFX ModelPack Intake Kit

Status: \`${manifest.status}\`

PX-076 prepares local source-development inputs for the Stable Audio 3 Small
SFX ModelPack path. It can generate a template-only kit, or scan a user-supplied
local directory to produce a hash-linked \`modelpack.draft.json\`.

It does not write \`modelpack.json\` into the source directory, accept gated
terms, install a ModelPack, spawn workers, run inference, invoke FFmpeg, download
anything, approve final quality or make the provider green.

## Outputs

- Template: \`${manifest.draft_outputs.modelpack_template_path}\`
- Draft: \`${manifest.draft_outputs.modelpack_draft_path ?? "not generated"}\`
- Acceptance template: \`${manifest.draft_outputs.mg002_acceptance_template_path}\`
- Inventory: \`${manifest.draft_outputs.file_inventory_csv_path ?? "not generated"}\`

## Blockers

${blockers}
`;
}

function countBy(items, keyFn) {
  const counts = {};
  for (const item of items) {
    const key = keyFn(item);
    counts[key] = (counts[key] ?? 0) + 1;
  }
  return counts;
}

function isExecutableLike(path) {
  return EXECUTABLE_EXTENSIONS.has(extname(path).toLocaleLowerCase("en-US"));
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
      return { exists: false, path: toProjectPath(root, path), sha256: null, json: null };
    }
    throw error;
  }
}

async function readJsonWithHash(path) {
  const bytes = await readFile(path);
  return {
    sha256: sha256Bytes(bytes),
    json: JSON.parse(bytes.toString("utf8"))
  };
}

async function writeJson(path, value) {
  await writeFile(path, `${JSON.stringify(value, null, 2)}\n`, "utf8");
}

async function sha256FileStreaming(path) {
  const hash = createHash("sha256");
  await new Promise((resolvePromise, rejectPromise) => {
    const stream = createReadStream(path);
    stream.on("data", (chunk) => hash.update(chunk));
    stream.on("error", rejectPromise);
    stream.on("end", resolvePromise);
  });
  return hash.digest("hex");
}

function sha256Bytes(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function toProjectPath(root, absolutePath) {
  const rel = relative(root, absolutePath);
  return rel && !rel.startsWith("..") && !isAbsolute(rel) ? rel.replaceAll("\\", "/") : absolutePath;
}

function toProjectRelativeOrAbsolute(root, path) {
  const rel = relative(root, path);
  if (rel && !rel.startsWith("..") && !isAbsolute(rel)) return rel.replaceAll("\\", "/");
  return path;
}

function parseArgs(argv) {
  const args = {};
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--project-root") args.projectRoot = argv[++index];
    else if (arg === "--output-dir") args.outputDir = argv[++index];
    else if (arg === "--source-dir") args.sourceDir = argv[++index];
    else if (arg === "--pack-version") args.packVersion = argv[++index];
    else if (arg === "--runtime-entrypoint") args.runtimeEntryPoint = argv[++index];
    else if (arg === "--license-evidence") args.licenseEvidencePath = argv[++index];
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return args;
}

async function main() {
  const result = await buildPx076SfxModelpackIntakeKit(parseArgs(process.argv.slice(2)));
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
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
