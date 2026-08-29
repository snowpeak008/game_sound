import { mkdir, stat, writeFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { pathToFileURL } from "node:url";

import { loadMusicQualitySchema, validateMusicQualityContract } from "./music-quality-contracts.mjs";
import { sha256Canonical } from "../jobs/generation-job-ledger.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const intakeSpecs = Object.freeze({
  lm_0_6b: { expected_model_path: "offline-cache/models/ACE-Step1.5/19671f406d603126926c1b7e2adc169acbcade22/acestep-5Hz-lm-0.6B", route: "lm_thinking" },
  base: { expected_model_path: "offline-cache/models/ACE-Step1.5/19671f406d603126926c1b7e2adc169acbcade22/acestep-v15-base", route: "base_extract" }
});

export async function runAceStepModelPackIntake({ projectRoot = root, modelPack, evidence = {} } = {}) {
  const spec = intakeSpecs[modelPack];
  if (!spec) throw new Error(`ModelPack intake supports only lm_0_6b or base, got ${modelPack}`);
  const localModelpack = await isDirectory(resolve(projectRoot, spec.expected_model_path));
  const closure = validHashClosure(evidence.modelpack_manifest, modelPack);
  const license = evidence.license_receipt?.reviewer?.kind === "human" && evidence.license_receipt?.accepted === true && evidence.license_receipt?.model_pack === modelPack;
  const sbom = hashRecord(evidence.sbom);
  const lock = hashRecord(evidence.dependency_lock);
  const runtimeRunner = typeof evidence.runtime?.version === "string" && typeof evidence.runner?.version === "string" && evidence.runtime.version.length > 0 && evidence.runner.version.length > 0;
  const checks = { local_modelpack: localModelpack, revision_bytes_sha256_closure: closure, license_receipt: license, sbom, dependency_lock: lock, runtime_runner: runtimeRunner };
  const status = !localModelpack ? "blocked_missing_local_modelpack" : !closure ? "blocked_hash_closure" : !license ? "blocked_missing_license_receipt" : !sbom ? "blocked_missing_sbom" : !lock ? "blocked_missing_dependency_lock" : "ready_for_generation_admission_only";
  return {
    schema_version: "1.0.0",
    intake_id: `acestep-intake-${sha256Canonical({ modelPack, expected_model_path: spec.expected_model_path, checks }).slice(0, 16)}`,
    model_pack: modelPack,
    expected_model_path: spec.expected_model_path,
    status,
    checks,
    next_human_action: nextHumanAction(status, spec.expected_model_path),
    boundaries: { network_required: false, download_attempted: false, terms_accepted_by_ai: false, model_inference_run: false, provider_green: false }
  };
}

export async function buildPx093AceStepModelPackIntake({ projectRoot = root, outputDir, now = () => new Date("2026-07-30T00:00:00.000Z") } = {}) {
  const outputRoot = resolve(projectRoot, outputDir ?? ".project-evidence/tests/PX-093-acestep-lm-base-modelpack-intake");
  const schema = await loadMusicQualitySchema("acestep_modelpack_intake", { projectRoot });
  const intakes = await Promise.all(["lm_0_6b", "base"].map((modelPack) => runAceStepModelPackIntake({ projectRoot, modelPack })));
  intakes.forEach((intake) => assertValid(schema, intake));
  const template = {
    schema_version: 1,
    task: "PX-093",
    purpose: "human-only local ModelPack receipt input; no terms are accepted by this template",
    modelpack_manifest: { revision: "", bytes: null, sha256: "", files: [], closure_sha256: "" },
    license_receipt: { reviewer: { kind: "human", id: "manual-reviewer-required" }, accepted: false, model_pack: null, reviewed_at: null },
    sbom: { sha256: "" },
    dependency_lock: { sha256: "" },
    runtime: { version: "" },
    runner: { version: "" },
    boundaries: { terms_accepted_by_ai: false, model_inference_run: false, download_attempted: false }
  };
  const manifest = {
    schema_version: 1,
    task: "PX-093",
    status: "px093_lm_base_modelpack_intake_blocked_missing_local_modelpacks",
    generated_at: now().toISOString(),
    intakes: intakes.map((intake) => ({ model_pack: intake.model_pack, expected_model_path: intake.expected_model_path, status: intake.status, next_human_action: intake.next_human_action })),
    template_path: "human-modelpack-intake-template.json",
    boundaries: { local_offline_source_development: true, network_required: false, download_attempted: false, terms_accepted_by_ai: false, model_inference_run: false, provider_green: false, can_replace_mg003: false }
  };
  await writeJson(resolve(outputRoot, "human-modelpack-intake-template.json"), template);
  await writeJson(resolve(outputRoot, "intakes.json"), intakes);
  await writeJson(resolve(outputRoot, "manifest.json"), manifest);
  return { outputRoot, manifest, intakes, template };
}

function validHashClosure(manifest, modelPack) {
  if (!manifest || manifest.model_pack !== modelPack || typeof manifest.revision !== "string" || !Number.isSafeInteger(manifest.bytes) || manifest.bytes <= 0 || !/^[a-f0-9]{64}$/u.test(manifest.sha256) || !Array.isArray(manifest.files) || manifest.files.length === 0) return false;
  if (manifest.files.some((file) => typeof file?.path !== "string" || !Number.isSafeInteger(file.bytes) || file.bytes < 0 || !/^[a-f0-9]{64}$/u.test(file.sha256))) return false;
  return manifest.closure_sha256 === sha256Canonical({ ...manifest, closure_sha256: null });
}

function hashRecord(record) {
  return typeof record?.sha256 === "string" && /^[a-f0-9]{64}$/u.test(record.sha256);
}

function nextHumanAction(status, expectedModelPath) {
  if (status === "blocked_missing_local_modelpack") return `Provide the separately authorized local ModelPack at ${expectedModelPath}; do not download from this workflow.`;
  if (status === "blocked_hash_closure") return "Provide revision, aggregate bytes, SHA-256 file inventory and a matching closure hash for the existing local ModelPack.";
  if (status === "blocked_missing_license_receipt") return "A designated human must record a matching local source-stage license receipt; AI cannot accept terms.";
  if (status === "blocked_missing_sbom") return "Provide a hash-bound SBOM for the local ModelPack and runtime dependencies.";
  if (status === "blocked_missing_dependency_lock") return "Provide a hash-bound dependency lock record.";
  return "Run a separate generation_admission dry-run for the exact route; this intake does not authorize invocation.";
}

async function isDirectory(path) {
  try { return (await stat(path)).isDirectory(); } catch (error) { if (error.code === "ENOENT") return false; throw error; }
}

function assertValid(schema, value) {
  const result = validateMusicQualityContract(schema, value);
  if (!result.valid) throw new Error(`ACE-Step ModelPack intake schema validation failed: ${result.errors.join("; ")}`);
}

async function writeJson(path, value) {
  await mkdir(dirname(path), { recursive: true });
  await writeFile(path, `${JSON.stringify(value, null, 2)}\n`, "utf8");
}

async function main() {
  const result = await buildPx093AceStepModelPackIntake();
  console.log(JSON.stringify({ status: result.manifest.status, manifest_path: `${result.outputRoot.replaceAll("\\", "/")}/manifest.json` }, null, 2));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main().catch((error) => { console.error(error); process.exitCode = 1; });
