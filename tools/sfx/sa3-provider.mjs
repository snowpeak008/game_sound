import { createHash } from "node:crypto";
import { lstat, readFile } from "node:fs/promises";
import { isAbsolute, relative, resolve } from "node:path";

import Ajv2020 from "ajv/dist/2020.js";

import { SA3_PROVIDER_ID, validateSa3ProviderRequest } from "./sa3-target.mjs";

export const SA3_PROVIDER_CODES = Object.freeze({
  CANCELLED: "SA3_PROVIDER_CANCELLED",
  CAPABILITY_UNAVAILABLE: "CAPABILITY_UNAVAILABLE",
  MG002_REQUIRED: "SA3_PROVIDER_MG002_REQUIRED",
  NOT_QUALIFIED: "SA3_PROVIDER_NOT_QUALIFIED",
  RESULT_INVALID: "SA3_PROVIDER_RESULT_INVALID"
});

const DEFAULT_RESULT_SCHEMA_URL = new URL("../../schemas/provider/sfx-provider-result.v1.schema.json", import.meta.url);

export class Sa3ProviderError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "Sa3ProviderError";
    this.code = code;
    this.details = details;
  }
}

export async function loadSa3ProviderResultSchema(schemaUrl = DEFAULT_RESULT_SCHEMA_URL) {
  return JSON.parse(await readFile(schemaUrl, "utf8"));
}

export function validateSa3ProviderResult(schema, result) {
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const valid = validate(result);
  return {
    valid,
    errors: valid ? [] : (validate.errors ?? []).map((error) => `${error.instancePath || "/"} ${error.message}`)
  };
}

export class Sa3ModelpackProvider {
  constructor({ resultSchema, providerRequestSchema, modelGate = {}, bridge = null, stagingRoot = null }) {
    this.provider_id = SA3_PROVIDER_ID;
    this.adapter_kind = "modelpack";
    this.resultSchema = resultSchema;
    this.providerRequestSchema = providerRequestSchema;
    this.modelGate = modelGate;
    this.bridge = bridge;
    this.stagingRoot = stagingRoot;
    this.uninstalled = false;
  }

  probe() {
    const qualification = qualifySa3Provider(this.modelGate, this.uninstalled, this.bridge);
    return {
      provider_id: this.provider_id,
      adapter_kind: this.adapter_kind,
      ready: qualification.ready,
      code: qualification.code,
      reason: qualification.reason,
      approval_scope: "px097_verified_local_sa3_target_only",
      requires_modelpack: true,
      audio_contract: {
        sample_rate_hz: 48000,
        format: "wav_pcm24",
        channels: [1, 2],
        output_mode: "modelpack_generated_audio"
      },
      capabilities: ["sa3_target_only", "validated_structured_request_only", "no_implicit_provider_fallback"]
    };
  }

  async run(request = {}, options = {}) {
    if (options.signal?.aborted) throw new Sa3ProviderError(SA3_PROVIDER_CODES.CANCELLED, "SA3 provider run cancelled");
    const structuredRequest = request.provider_request;
    const validation = validateSa3ProviderRequest(structuredRequest, { schema: this.providerRequestSchema });
    if (!validation.valid) {
      throw new Sa3ProviderError(SA3_PROVIDER_CODES.RESULT_INVALID, "SA3 bridge requires a schema-valid target-only request", {
        errors: validation.errors
      });
    }
    assertProviderReady(this);
    const stagingDirectory = await resolveBridgeStagingDirectory(this.stagingRoot, request.staging_relative_path);
    const jobId = normalizeBridgeJobId(request.job_id);
    const modelpack = normalizedModelpackMetadata(this.modelGate);
    let result;
    try {
      result = await this.bridge.generate({
        job_id: jobId,
        provider_request: structuredClone(structuredRequest),
        output_staging_directory: stagingDirectory,
        modelpack: structuredClone(modelpack),
        signal: options.signal
      });
    } catch (error) {
      if (options.signal?.aborted) throw new Sa3ProviderError(SA3_PROVIDER_CODES.CANCELLED, "SA3 provider run cancelled");
      if (error instanceof Sa3ProviderError) throw error;
      throw new Sa3ProviderError(SA3_PROVIDER_CODES.RESULT_INVALID, "Injected SA3 bridge failed", {
        cause: error instanceof Error ? error.message : String(error)
      });
    }
    if (options.signal?.aborted) throw new Sa3ProviderError(SA3_PROVIDER_CODES.CANCELLED, "SA3 provider run cancelled");
    assertBridgeResult({ schema: this.resultSchema, result, jobId, providerRequest: structuredRequest, modelpack });
    await assertBridgeOutputFiles(result, stagingDirectory);
    return result;
  }
}

function qualifySa3Provider(gate, uninstalled, bridge) {
  if (uninstalled) return { ready: false, code: SA3_PROVIDER_CODES.CAPABILITY_UNAVAILABLE, reason: "provider_uninstalled" };
  if (gate?.requires_mg002 !== true || gate?.mg002_approved !== true) {
    return { ready: false, code: SA3_PROVIDER_CODES.MG002_REQUIRED, reason: "mg002_terms_not_accepted" };
  }
  if (gate?.verified_local_modelpack !== true) return { ready: false, code: SA3_PROVIDER_CODES.CAPABILITY_UNAVAILABLE, reason: "no_verified_local_sa3_modelpack" };
  if (gate?.hash_closure_verified !== true) return { ready: false, code: SA3_PROVIDER_CODES.NOT_QUALIFIED, reason: "sa3_hash_closure_not_verified" };
  if (gate?.runtime_entrypoint_declared !== true) return { ready: false, code: SA3_PROVIDER_CODES.CAPABILITY_UNAVAILABLE, reason: "sa3_runtime_entrypoint_not_declared" };
  try {
    normalizedModelpackMetadata(gate);
  } catch {
    return { ready: false, code: SA3_PROVIDER_CODES.NOT_QUALIFIED, reason: "sa3_modelpack_metadata_invalid" };
  }
  if (!bridge || typeof bridge.generate !== "function") return { ready: false, code: SA3_PROVIDER_CODES.CAPABILITY_UNAVAILABLE, reason: "sa3_bridge_not_injected" };
  return { ready: true, code: "OK", reason: null };
}

function assertProviderReady(provider) {
  const probe = provider.probe();
  if (!probe.ready) {
    throw new Sa3ProviderError(probe.code, `SA3 provider is not ready: ${provider.provider_id}`, { probe });
  }
}

function normalizedModelpackMetadata(gate) {
  const modelpack = gate?.modelpack;
  const metadata = {
    pack_id: modelpack?.pack_id,
    modelpack_ref: modelpack?.modelpack_ref,
    revision: modelpack?.revision,
    bytes: modelpack?.bytes,
    sha256: modelpack?.sha256,
    runtime_entrypoint: modelpack?.runtime_entrypoint,
    bridge_kind: modelpack?.bridge_kind
  };
  if (!isSafeIdentifier(metadata.pack_id) || !isSafeText(metadata.modelpack_ref) || !isSafeText(metadata.revision) || !Number.isInteger(metadata.bytes) || metadata.bytes < 1 || !isSha256(metadata.sha256) || !isSafeRelativePath(metadata.runtime_entrypoint) || !isSafeIdentifier(metadata.bridge_kind)) {
    throw new Error("SA3 modelpack metadata is invalid");
  }
  return metadata;
}

async function resolveBridgeStagingDirectory(stagingRoot, stagingRelativePath) {
  if (typeof stagingRoot !== "string" || !isAbsolute(stagingRoot)) {
    throw new Sa3ProviderError(SA3_PROVIDER_CODES.CAPABILITY_UNAVAILABLE, "SA3 bridge has no configured absolute staging root");
  }
  if (!isSafeRelativePath(stagingRelativePath)) {
    throw new Sa3ProviderError(SA3_PROVIDER_CODES.RESULT_INVALID, "SA3 bridge staging path must be a safe relative path");
  }
  const root = resolve(stagingRoot);
  const stagingDirectory = resolve(root, stagingRelativePath);
  assertChildPath(root, stagingDirectory, "SA3 bridge staging path escapes its configured root");
  let details;
  try {
    details = await lstat(stagingDirectory);
  } catch {
    throw new Sa3ProviderError(SA3_PROVIDER_CODES.RESULT_INVALID, "SA3 bridge staging directory is missing");
  }
  if (!details.isDirectory() || details.isSymbolicLink()) {
    throw new Sa3ProviderError(SA3_PROVIDER_CODES.RESULT_INVALID, "SA3 bridge staging directory must be a real directory");
  }
  return stagingDirectory;
}

function normalizeBridgeJobId(value) {
  if (typeof value !== "string" || !/^[a-zA-Z0-9._-]{1,128}$/u.test(value)) {
    throw new Sa3ProviderError(SA3_PROVIDER_CODES.RESULT_INVALID, "SA3 bridge job_id is invalid");
  }
  return value;
}

function assertBridgeResult({ schema, result, jobId, providerRequest, modelpack }) {
  const validation = validateSa3ProviderResult(schema, result);
  if (!validation.valid) {
    throw new Sa3ProviderError(SA3_PROVIDER_CODES.RESULT_INVALID, "SA3 bridge returned an invalid SfxProviderResult", { errors: validation.errors });
  }
  if (result.job_id !== jobId || result.brief_id !== providerRequest.fidelity.brief_id || result.provider_id !== SA3_PROVIDER_ID || result.adapter_kind !== "modelpack") {
    throw new Sa3ProviderError(SA3_PROVIDER_CODES.RESULT_INVALID, "SA3 bridge returned a result with mismatched identity");
  }
  if (result.provenance?.provider_id !== SA3_PROVIDER_ID || result.provenance?.modelpack_ref !== modelpack.modelpack_ref || result.provenance?.modelpack_revision !== modelpack.revision || result.provenance?.modelpack_bytes !== modelpack.bytes || result.provenance?.modelpack_sha256 !== modelpack.sha256) {
    throw new Sa3ProviderError(SA3_PROVIDER_CODES.RESULT_INVALID, "SA3 bridge result does not report the verified ModelPack provenance");
  }
  const reported = result.provenance?.modelpack_provenance;
  if (!reported || reported.pack_id !== modelpack.pack_id || reported.runtime_entrypoint !== modelpack.runtime_entrypoint || reported.bridge_kind !== modelpack.bridge_kind || reported.verified_local_pack !== true) {
    throw new Sa3ProviderError(SA3_PROVIDER_CODES.RESULT_INVALID, "SA3 bridge result has incomplete ModelPack provenance");
  }
  if (result.candidates.some((candidate) => candidate.brief_id !== result.brief_id || candidate.unity_event_key !== providerRequest.fidelity.unity_event_key)) {
    throw new Sa3ProviderError(SA3_PROVIDER_CODES.RESULT_INVALID, "SA3 bridge result does not retain structured request fidelity");
  }
}

async function assertBridgeOutputFiles(result, stagingDirectory) {
  for (const candidate of result.candidates) {
    for (const output of candidate.outputs) {
      if (!isSafeRelativePath(output.relative_path)) {
        throw new Sa3ProviderError(SA3_PROVIDER_CODES.RESULT_INVALID, "SA3 bridge returned an unsafe output path");
      }
      const outputPath = resolve(stagingDirectory, output.relative_path);
      assertChildPath(stagingDirectory, outputPath, "SA3 bridge output path escapes job staging");
      let details;
      try {
        details = await lstat(outputPath);
      } catch {
        throw new Sa3ProviderError(SA3_PROVIDER_CODES.RESULT_INVALID, "SA3 bridge output file is missing");
      }
      if (!details.isFile() || details.isSymbolicLink()) {
        throw new Sa3ProviderError(SA3_PROVIDER_CODES.RESULT_INVALID, "SA3 bridge output must be a real file");
      }
      const bytes = await readFile(outputPath);
      const sha256 = createHash("sha256").update(bytes).digest("hex");
      if (details.size !== output.bytes || sha256 !== output.sha256) {
        throw new Sa3ProviderError(SA3_PROVIDER_CODES.RESULT_INVALID, "SA3 bridge output bytes or SHA-256 do not match its DTO");
      }
    }
  }
}

function assertChildPath(root, path, message) {
  const fromRoot = relative(root, path);
  if (!fromRoot || fromRoot === ".." || fromRoot.startsWith(".." + "\\") || fromRoot.startsWith("../") || isAbsolute(fromRoot)) {
    throw new Sa3ProviderError(SA3_PROVIDER_CODES.RESULT_INVALID, message);
  }
}

function isSafeRelativePath(value) {
  if (typeof value !== "string" || !value || isAbsolute(value)) return false;
  const normalized = value.replaceAll("\\", "/");
  return !normalized.split("/").includes("..") && !normalized.startsWith("/") && !/^[A-Za-z]:/u.test(normalized) && /^[A-Za-z0-9._/-]+$/u.test(normalized);
}

function isSafeIdentifier(value) {
  return typeof value === "string" && /^[a-z0-9][a-z0-9._-]{0,127}$/u.test(value);
}

function isSafeText(value) {
  return typeof value === "string" && value.trim().length > 0 && value.length <= 180 && !/[\u0000-\u001F\u007F]/u.test(value);
}

function isSha256(value) {
  return typeof value === "string" && /^[a-f0-9]{64}$/u.test(value);
}
