import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { pathToFileURL } from "node:url";

import Ajv2020 from "ajv/dist/2020.js";

import { canonicalJson, sha256Canonical } from "../jobs/generation-job-ledger.mjs";

export const SFX_VARIANT_METADATA_SCHEMA_VERSION = "1.0.0";

export const SFX_VARIANT_METADATA_CODES = Object.freeze({
  BATCH_INVALID: "SFX_VARIANT_METADATA_BATCH_INVALID",
  BOUNDS_INVALID: "SFX_VARIANT_METADATA_BOUNDS_INVALID",
  CANDIDATE_MISSING: "SFX_VARIANT_METADATA_CANDIDATE_MISSING",
  COMPOSITION_AMBIGUOUS: "SFX_VARIANT_METADATA_COMPOSITION_AMBIGUOUS",
  COMPOSITION_MISSING: "SFX_VARIANT_METADATA_COMPOSITION_MISSING",
  METADATA_INVALID: "SFX_VARIANT_METADATA_INVALID",
  UNITY_CONTRACT_INVALID: "SFX_VARIANT_METADATA_UNITY_CONTRACT_INVALID"
});

const DEFAULT_SCHEMA_URL = new URL("../../schemas/sfx/sfx-variant-metadata.v1.schema.json", import.meta.url);
const UNITY_SIDECAR_FORMAT = "application/vnd.timbre.sfx-variants+json;version=1";
const DEFAULT_VARIANT_WEIGHT = 1;
const ZERO_SHA256 = "0".repeat(64);

export class SfxVariantMetadataError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "SfxVariantMetadataError";
    this.code = code;
    this.details = details;
  }
}

export async function loadSfxVariantMetadataSchema(schemaUrl = DEFAULT_SCHEMA_URL) {
  return JSON.parse(await readFile(schemaUrl, "utf8"));
}

export function validateSfxVariantMetadata(schema, metadata) {
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const valid = validate(metadata);
  return {
    valid,
    errors: valid ? [] : (validate.errors ?? []).map((error) => `${error.instancePath || "/"} ${error.message}`)
  };
}

export function buildSfxVariantMetadata({
  schema,
  batch,
  compositions,
  variantSettings = {},
  unity_event_key = null,
  import_path = null
}) {
  assertBatch(batch);
  if (!Array.isArray(compositions)) {
    throw new SfxVariantMetadataError(SFX_VARIANT_METADATA_CODES.COMPOSITION_MISSING, "SFX variant metadata requires layer compositions");
  }
  const unityEventKey = unity_event_key ?? batch.unity_event_key;
  if (unityEventKey !== batch.unity_event_key) {
    throw new SfxVariantMetadataError(SFX_VARIANT_METADATA_CODES.UNITY_CONTRACT_INVALID, "SFX variant metadata event key must match the candidate batch", {
      expected: batch.unity_event_key,
      actual: unityEventKey
    });
  }
  const unityContract = {
    manifest_role: "sfx_variant_metadata",
    compatible_unity_bundle_schema: "1.0.0",
    sidecar_format: UNITY_SIDECAR_FORMAT,
    import_path: import_path ?? defaultUnityImportPath(unityEventKey)
  };
  assertUnityContract(unityContract);

  const compositionIndex = indexCompositions(compositions);
  const variants = batch.candidates.map((candidate, index) => {
    const settings = settingsForCandidate(variantSettings, candidate, index);
    const composition = resolveComposition({ candidate, settings, compositionIndex });
    return variantRecord({ candidate, composition, settings });
  });
  normalizeVariantWeights(variants);

  for (const variant of variants) {
    variant.metadata_hash = sha256Canonical({
      ...variant,
      metadata_hash: null
    });
  }

  const draft = {
    schema_version: SFX_VARIANT_METADATA_SCHEMA_VERSION,
    metadata_id: "sfx-varmeta-0000000000000000",
    unity_event_key: unityEventKey,
    source_batch_id: batch.batch_id,
    source_composition_ids: [...new Set(variants.map((variant) => variant.composition_id))],
    unity_contract: unityContract,
    metadata_fingerprint: ZERO_SHA256,
    variants
  };
  draft.metadata_fingerprint = sha256Canonical({
    ...draft,
    metadata_id: null,
    metadata_fingerprint: null
  });
  draft.metadata_id = `sfx-varmeta-${draft.metadata_fingerprint.slice(0, 16)}`;
  return assertMetadataValid(schema, draft);
}

export function buildUnityVariantMetadataSidecar(metadata) {
  const content = `${canonicalJson(metadata)}\n`;
  return {
    role: "sfx_variant_metadata",
    relative_path: metadata.unity_contract.import_path,
    content_type: metadata.unity_contract.sidecar_format,
    bytes: Buffer.byteLength(content, "utf8"),
    sha256: createHash("sha256").update(content, "utf8").digest("hex"),
    content
  };
}

function assertBatch(batch) {
  if (
    !batch ||
    batch.schema_version !== "1.0.0" ||
    typeof batch.batch_id !== "string" ||
    typeof batch.unity_event_key !== "string" ||
    !Array.isArray(batch.candidates) ||
    batch.candidates.length < 2 ||
    batch.candidates.length > 8
  ) {
    throw new SfxVariantMetadataError(SFX_VARIANT_METADATA_CODES.BATCH_INVALID, "SFX variant metadata requires a valid candidate batch");
  }
  for (const candidate of batch.candidates) {
    if (
      !candidate ||
      typeof candidate.candidate_id !== "string" ||
      typeof candidate.provider_candidate_id !== "string" ||
      !Number.isSafeInteger(candidate.variant_index) ||
      !Number.isSafeInteger(candidate.seed) ||
      typeof candidate.descriptor_sha256 !== "string" ||
      !candidate.provenance
    ) {
      throw new SfxVariantMetadataError(SFX_VARIANT_METADATA_CODES.CANDIDATE_MISSING, "SFX candidate batch contains an invalid candidate");
    }
  }
}

function indexCompositions(compositions) {
  const byId = new Map();
  const bySourceCandidate = new Map();
  for (const composition of compositions) {
    if (!composition?.composition_id || !composition?.source_candidate_id || !composition?.render_fingerprint) continue;
    byId.set(composition.composition_id, composition);
    const existing = bySourceCandidate.get(composition.source_candidate_id) ?? [];
    existing.push(composition);
    bySourceCandidate.set(composition.source_candidate_id, existing.toSorted((left, right) => left.composition_id.localeCompare(right.composition_id)));
  }
  return { byId, bySourceCandidate };
}

function settingsForCandidate(variantSettings, candidate, index) {
  if (Array.isArray(variantSettings)) return structuredClone(variantSettings[index] ?? {});
  if (!variantSettings || typeof variantSettings !== "object") return {};
  return structuredClone(
    variantSettings[candidate.candidate_id] ??
      variantSettings[candidate.provider_candidate_id] ??
      variantSettings[String(candidate.variant_index)] ??
      {}
  );
}

function resolveComposition({ candidate, settings, compositionIndex }) {
  if (settings.composition_id) {
    const explicit = compositionIndex.byId.get(settings.composition_id);
    if (!explicit) {
      throw new SfxVariantMetadataError(SFX_VARIANT_METADATA_CODES.COMPOSITION_MISSING, `SFX composition not found: ${settings.composition_id}`);
    }
    if (explicit.source_candidate_id !== candidate.provider_candidate_id) {
      throw new SfxVariantMetadataError(
        SFX_VARIANT_METADATA_CODES.COMPOSITION_MISSING,
        "SFX composition source candidate does not match the variant candidate",
        { candidate_id: candidate.candidate_id, provider_candidate_id: candidate.provider_candidate_id, composition_id: explicit.composition_id }
      );
    }
    return explicit;
  }
  const matches = compositionIndex.bySourceCandidate.get(candidate.provider_candidate_id) ?? [];
  if (matches.length === 0) {
    throw new SfxVariantMetadataError(SFX_VARIANT_METADATA_CODES.COMPOSITION_MISSING, `No composition found for SFX candidate: ${candidate.candidate_id}`);
  }
  if (matches.length > 1) {
    throw new SfxVariantMetadataError(
      SFX_VARIANT_METADATA_CODES.COMPOSITION_AMBIGUOUS,
      "Multiple compositions match the SFX candidate; provide composition_id in variant settings",
      { candidate_id: candidate.candidate_id, composition_ids: matches.map((composition) => composition.composition_id) }
    );
  }
  return matches[0];
}

function variantRecord({ candidate, composition, settings }) {
  const concurrency = normalizeConcurrency(settings.concurrency);
  const playback = normalizePlayback(settings.playback);
  const weight = boundedNumber(settings.weight ?? DEFAULT_VARIANT_WEIGHT, {
    field: "weight",
    minExclusive: 0,
    max: 1000
  });
  const pitchSemitones = boundedNumber(settings.pitch_semitones ?? 0, {
    field: "pitch_semitones",
    min: -24,
    max: 24
  });
  const volumeDb = boundedNumber(settings.volume_db ?? 0, {
    field: "volume_db",
    min: -60,
    max: 12
  });
  return {
    variant_id: settings.variant_id ? safeId(settings.variant_id) : candidate.candidate_id,
    candidate_id: candidate.candidate_id,
    provider_candidate_id: candidate.provider_candidate_id,
    composition_id: composition.composition_id,
    variant_index: candidate.variant_index,
    seed: candidate.seed,
    weight,
    normalized_weight: 0,
    pitch_semitones: pitchSemitones,
    volume_db: volumeDb,
    concurrency,
    playback,
    baked_into_audio: false,
    source_hashes: {
      descriptor_sha256: candidate.descriptor_sha256,
      intent_sha256: candidate.provenance.intent_sha256,
      provider_result_sha256: candidate.provenance.provider_result_sha256,
      composition_render_fingerprint: composition.render_fingerprint
    },
    render_fingerprint: composition.render_fingerprint,
    metadata_hash: ZERO_SHA256
  };
}

function normalizeVariantWeights(variants) {
  const total = variants.reduce((sum, variant) => sum + variant.weight, 0);
  if (!Number.isFinite(total) || total <= 0) {
    throw new SfxVariantMetadataError(SFX_VARIANT_METADATA_CODES.BOUNDS_INVALID, "SFX variant weights must have a positive finite total");
  }
  let assigned = 0;
  variants.forEach((variant, index) => {
    if (index === variants.length - 1) {
      variant.normalized_weight = roundNumber(1 - assigned, 6);
      return;
    }
    variant.normalized_weight = roundNumber(variant.weight / total, 6);
    assigned = roundNumber(assigned + variant.normalized_weight, 6);
  });
}

function normalizeConcurrency(input = {}) {
  const mode = input.mode ?? "single";
  if (!["single", "limited", "unlimited"].includes(mode)) {
    throw new SfxVariantMetadataError(SFX_VARIANT_METADATA_CODES.BOUNDS_INVALID, `Unsupported SFX concurrency mode: ${mode}`);
  }
  if (mode === "single") {
    return {
      mode,
      max_instances: 1,
      steal_policy: normalizeStealPolicy(input.steal_policy ?? "oldest", mode)
    };
  }
  if (mode === "limited") {
    const maxInstances = boundedInteger(input.max_instances ?? 4, { field: "max_instances", min: 2, max: 32 });
    return {
      mode,
      max_instances: maxInstances,
      steal_policy: normalizeStealPolicy(input.steal_policy ?? "oldest", mode)
    };
  }
  if (input.max_instances !== undefined && input.max_instances !== null) {
    throw new SfxVariantMetadataError(SFX_VARIANT_METADATA_CODES.BOUNDS_INVALID, "Unlimited SFX concurrency must not set max_instances");
  }
  return {
    mode,
    max_instances: null,
    steal_policy: normalizeStealPolicy(input.steal_policy ?? "none", mode)
  };
}

function normalizeStealPolicy(value, mode) {
  if (!["oldest", "quietest", "none"].includes(value)) {
    throw new SfxVariantMetadataError(SFX_VARIANT_METADATA_CODES.BOUNDS_INVALID, `Unsupported SFX steal policy: ${value}`);
  }
  if (mode === "unlimited" && value !== "none") {
    throw new SfxVariantMetadataError(SFX_VARIANT_METADATA_CODES.BOUNDS_INVALID, "Unlimited SFX concurrency must use steal_policy=none");
  }
  if (mode !== "unlimited" && value === "none") {
    throw new SfxVariantMetadataError(SFX_VARIANT_METADATA_CODES.BOUNDS_INVALID, "Limited or single SFX concurrency must define a stealing policy");
  }
  return value;
}

function normalizePlayback(input = {}) {
  return {
    randomize_start_frames: boundedInteger(input.randomize_start_frames ?? 0, { field: "randomize_start_frames", min: 0, max: 48000 }),
    cooldown_frames: boundedInteger(input.cooldown_frames ?? 0, { field: "cooldown_frames", min: 0, max: 480000 }),
    retrigger_policy: normalizeRetriggerPolicy(input.retrigger_policy ?? "restart")
  };
}

function normalizeRetriggerPolicy(value) {
  if (!["restart", "layer", "new_instance"].includes(value)) {
    throw new SfxVariantMetadataError(SFX_VARIANT_METADATA_CODES.BOUNDS_INVALID, `Unsupported SFX retrigger policy: ${value}`);
  }
  return value;
}

function boundedNumber(value, { field, min = -Infinity, minExclusive = null, max = Infinity }) {
  const number = Number(value);
  if (!Number.isFinite(number) || number < min || (minExclusive !== null && number <= minExclusive) || number > max) {
    throw new SfxVariantMetadataError(SFX_VARIANT_METADATA_CODES.BOUNDS_INVALID, `SFX variant ${field} is out of bounds`, {
      field,
      value,
      min,
      minExclusive,
      max
    });
  }
  return roundNumber(number, 6);
}

function boundedInteger(value, { field, min, max }) {
  const number = Math.trunc(value);
  if (!Number.isSafeInteger(number) || number < min || number > max) {
    throw new SfxVariantMetadataError(SFX_VARIANT_METADATA_CODES.BOUNDS_INVALID, `SFX variant ${field} is out of bounds`, {
      field,
      value,
      min,
      max
    });
  }
  return number;
}

function assertUnityContract(contract) {
  if (!/^Metadata\/SFX\/[a-z0-9][a-z0-9._-]*\.sfxvariants\.json$/u.test(contract.import_path)) {
    throw new SfxVariantMetadataError(SFX_VARIANT_METADATA_CODES.UNITY_CONTRACT_INVALID, "SFX variant metadata Unity import path is not safe", {
      import_path: contract.import_path
    });
  }
}

function defaultUnityImportPath(unityEventKey) {
  return `Metadata/SFX/${safeUnityPathSegment(unityEventKey)}.sfxvariants.json`;
}

function safeUnityPathSegment(value) {
  return String(value)
    .toLocaleLowerCase("en-US")
    .replace(/[^a-z0-9._-]+/gu, "-")
    .replace(/[._-]{2,}/gu, (match) => match[0])
    .replace(/^[._-]+|[._-]+$/gu, "")
    .slice(0, 96) || "sfx";
}

function safeId(value) {
  return String(value)
    .replace(/[^a-zA-Z0-9._-]+/gu, "-")
    .replace(/[._-]{2,}/gu, (match) => match[0])
    .replace(/^[._-]+|[._-]+$/gu, "")
    .slice(0, 128) || "sfx-variant";
}

function roundNumber(value, decimals) {
  const factor = 10 ** decimals;
  return Math.round(value * factor) / factor;
}

function assertMetadataValid(schema, metadata) {
  const validation = validateSfxVariantMetadata(schema, metadata);
  if (!validation.valid) {
    throw new SfxVariantMetadataError(SFX_VARIANT_METADATA_CODES.METADATA_INVALID, `SFX variant metadata invalid: ${validation.errors.join("; ")}`, {
      errors: validation.errors,
      canonical: canonicalJson(metadata)
    });
  }
  return metadata;
}

async function main() {
  const [batchPath, compositionsPath] = process.argv.slice(2);
  if (!batchPath || !compositionsPath) throw new Error("Usage: sfx-variant-metadata <candidate-batch.json> <compositions.json>");
  const [schema, batch, compositions] = await Promise.all([
    loadSfxVariantMetadataSchema(),
    readFile(batchPath, "utf8").then(JSON.parse),
    readFile(compositionsPath, "utf8").then(JSON.parse)
  ]);
  const metadata = buildSfxVariantMetadata({ schema, batch, compositions });
  console.log(JSON.stringify(metadata, null, 2));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();
