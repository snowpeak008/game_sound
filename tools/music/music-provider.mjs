import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

import Ajv2020 from "ajv/dist/2020.js";

import { validateAndNormalizeAudioBrief } from "./audio-brief.mjs";
import { canonicalJson, sha256Canonical } from "../jobs/generation-job-ledger.mjs";

export const MUSIC_PROVIDER_RESULT_SCHEMA_VERSION = "1.0.0";
export const FAKE_MUSIC_PROVIDER_ID = "music.fake.descriptor_v1";
export const FIXTURE_MUSIC_PROVIDER_ID = "music.fixture.p0_020_bgm_variants";
export const ACE_STEP_MUSIC_PROVIDER_ID = "bgm.ace_step_1_5";

export const MUSIC_PROVIDER_CODES = Object.freeze({
  CANCELLED: "MUSIC_PROVIDER_CANCELLED",
  CAPABILITY_UNAVAILABLE: "MUSIC_PROVIDER_CAPABILITY_UNAVAILABLE",
  MG002_REQUIRED: "MUSIC_PROVIDER_MG002_REQUIRED",
  NOT_QUALIFIED: "MUSIC_PROVIDER_NOT_QUALIFIED",
  PROVIDER_BLOCKED: "MUSIC_PROVIDER_BLOCKED",
  RESOURCE_LIMIT: "MUSIC_PROVIDER_RESOURCE_LIMIT",
  RESULT_INVALID: "MUSIC_PROVIDER_RESULT_INVALID",
  UNSUPPORTED_BRIEF: "MUSIC_PROVIDER_UNSUPPORTED_BRIEF"
});

const DEFAULT_POLICY_VERSION = "phase2.music-provider-result.v1";
const DEFAULT_RESULT_SCHEMA_URL = new URL("../../schemas/provider/music-provider-result.v1.schema.json", import.meta.url);
const DEFAULT_AUDIO_BRIEF_SCHEMA_URL = new URL("../../schemas/music/audio-brief.v1.schema.json", import.meta.url);
const DEFAULT_FIXTURE_URL = new URL("../../tests/fixtures/music/p0-020-bgm-variants.v1.json", import.meta.url);
const DEFAULT_RUNTIME_MANIFEST_URL = new URL("../../licenses/runtime/acestep-p0-020-runtime.v1.json", import.meta.url);
const DEFAULT_PROVIDER_DECISIONS_URL = new URL("../../licenses/runtime/acestep-provider-decision.v1.json", import.meta.url);

export class MusicProviderError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "MusicProviderError";
    this.code = code;
    this.details = details;
  }
}

export async function loadMusicProviderResultSchema(schemaUrl = DEFAULT_RESULT_SCHEMA_URL) {
  return JSON.parse(await readFile(schemaUrl, "utf8"));
}

export async function loadDefaultAudioBriefSchema(schemaUrl = DEFAULT_AUDIO_BRIEF_SCHEMA_URL) {
  return JSON.parse(await readFile(schemaUrl, "utf8"));
}

export function validateMusicProviderResult(schema, result) {
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const valid = validate(result);
  return {
    valid,
    errors: valid ? [] : (validate.errors ?? []).map((error) => `${error.instancePath || "/"} ${error.message}`)
  };
}

export class FakeMusicProvider {
  constructor({ audioBriefSchema, resultSchema }) {
    this.provider_id = FAKE_MUSIC_PROVIDER_ID;
    this.adapter_kind = "fake";
    this.audioBriefSchema = audioBriefSchema;
    this.resultSchema = resultSchema;
    this.uninstalled = false;
  }

  probe() {
    return providerProbe({
      provider_id: this.provider_id,
      adapter_kind: this.adapter_kind,
      ready: !this.uninstalled,
      code: this.uninstalled ? MUSIC_PROVIDER_CODES.CAPABILITY_UNAVAILABLE : "OK",
      approval_scope: "phase2_contract_fixture_only",
      requires_modelpack: false,
      requires_gpu: false,
      capabilities: ["music_provider_result_v1", "descriptor_only", "offline_fake"]
    });
  }

  validate(brief) {
    return validateMusicBrief(this.audioBriefSchema, brief);
  }

  estimate(request = {}) {
    const { brief } = normalizeMusicRequest(this.audioBriefSchema, request.brief);
    const candidateCount = normalizeCandidateCount(request.candidate_count);
    const durationFrames = msToFrames(brief.duration.target_ms);
    return estimateShape({
      provider_id: this.provider_id,
      adapter_kind: this.adapter_kind,
      candidate_count: candidateCount,
      estimated_runtime_ms: 0,
      estimated_frames: durationFrames,
      requires_modelpack: false,
      requires_gpu: false,
      resources: { cpu_slots: 1, gpu_slots: 0, ram_mib: 512, vram_mib: 0 }
    });
  }

  async run(request = {}, options = {}) {
    assertProviderReady(this);
    throwIfCancelled(options);
    const { brief, rawInputHash, normalizedInputHash } = normalizeMusicRequest(this.audioBriefSchema, request.brief);
    const estimate = this.estimate(request);
    assertResourceLimits(estimate.resources, request.resource_limits);
    const candidateCount = normalizeCandidateCount(request.candidate_count);
    const parameters = normalizedRunParameters(request, { output_mode: "descriptor_only" });
    const candidates = [];
    for (let index = 0; index < candidateCount; index += 1) {
      throwIfCancelled(options);
      candidates.push(candidateFromDescriptor({
        provider_id: this.provider_id,
        adapter_kind: this.adapter_kind,
        source_kind: "fake_descriptor",
        algorithm: "timbre-fake-music-descriptor-v1",
        brief,
        rawInputHash,
        normalizedInputHash,
        index,
        seed: deterministicInteger({ brief, parameters, index, provider_id: this.provider_id }),
        base: fakeMusicBaseDescriptor(brief, index)
      }));
    }
    return finalizeResult({
      schema: this.resultSchema,
      job_id: request.job_id,
      brief,
      provider_id: this.provider_id,
      adapter_kind: this.adapter_kind,
      outputMode: "descriptor_only",
      rawInputHash,
      normalizedInputHash,
      parameters,
      resourceContract: resourceContractFromEstimate(estimate),
      candidates,
      modelpackRef: null,
      externalSourceAssets: 0,
      modelArtifacts: 0,
      approvalScope: "phase2_contract_fixture_only",
      manualGatesRemaining: ["MG-003"]
    });
  }

  cancel() {
    return { provider_id: this.provider_id, adapter_kind: this.adapter_kind, cancelled: false, reason: "fake_provider_has_no_running_process" };
  }
}

export class FixtureMusicProvider {
  constructor({ audioBriefSchema, resultSchema, fixture }) {
    this.provider_id = FIXTURE_MUSIC_PROVIDER_ID;
    this.adapter_kind = "fixture";
    this.audioBriefSchema = audioBriefSchema;
    this.resultSchema = resultSchema;
    this.fixture = fixture;
    this.uninstalled = false;
  }

  probe() {
    const ready = !this.uninstalled && this.fixture?.schema_version === 1 && Array.isArray(this.fixture.variants) && this.fixture.variants.length > 0;
    return providerProbe({
      provider_id: this.provider_id,
      adapter_kind: this.adapter_kind,
      ready,
      code: ready ? "OK" : MUSIC_PROVIDER_CODES.NOT_QUALIFIED,
      reason: ready ? null : "fixture_missing_or_invalid",
      approval_scope: "p0_020_fixture_contract_only_not_generation_not_release",
      requires_modelpack: false,
      requires_gpu: false,
      capabilities: ["music_provider_result_v1", "fixture_existing_audio", "offline_no_modelpack"]
    });
  }

  validate(brief) {
    return validateMusicBrief(this.audioBriefSchema, brief);
  }

  estimate(request = {}) {
    const { brief } = normalizeMusicRequest(this.audioBriefSchema, request.brief);
    const candidateCount = normalizeCandidateCount(request.candidate_count);
    const durationFrames = msToFrames(brief.duration.target_ms);
    return estimateShape({
      provider_id: this.provider_id,
      adapter_kind: this.adapter_kind,
      candidate_count: candidateCount,
      estimated_runtime_ms: 0,
      estimated_frames: durationFrames,
      requires_modelpack: false,
      requires_gpu: false,
      resources: { cpu_slots: 1, gpu_slots: 0, ram_mib: 256, vram_mib: 0 }
    });
  }

  async run(request = {}, options = {}) {
    assertProviderReady(this);
    throwIfCancelled(options);
    const { brief, rawInputHash, normalizedInputHash } = normalizeMusicRequest(this.audioBriefSchema, request.brief);
    const estimate = this.estimate(request);
    assertResourceLimits(estimate.resources, request.resource_limits);
    const candidateCount = normalizeCandidateCount(request.candidate_count);
    const parameters = normalizedRunParameters(request, { output_mode: "fixture_existing_audio" });
    const selected = selectFixtureVariants(this.fixture, candidateCount);
    const candidates = selected.map((variant, index) =>
      candidateFromDescriptor({
        provider_id: this.provider_id,
        adapter_kind: this.adapter_kind,
        source_kind: "p0_020_fixture_descriptor",
        algorithm: "p0-020-acestep-fixture-descriptor-v1",
        brief,
        rawInputHash,
        normalizedInputHash,
        index,
        seed: variant.seed,
        base: fixtureMusicBaseDescriptor(brief, variant)
      })
    );
    return finalizeResult({
      schema: this.resultSchema,
      job_id: request.job_id,
      brief,
      provider_id: this.provider_id,
      adapter_kind: this.adapter_kind,
      outputMode: "fixture_existing_audio",
      rawInputHash,
      normalizedInputHash,
      parameters,
      resourceContract: resourceContractFromEstimate(estimate),
      candidates,
      modelpackRef: null,
      externalSourceAssets: candidates.reduce((sum, candidate) => sum + candidate.outputs.length, 0),
      modelArtifacts: 0,
      approvalScope: "p0_020_fixture_contract_only_not_generation_not_release",
      manualGatesRemaining: ["MG-003", "BGM quality approval"]
    });
  }

  cancel() {
    return { provider_id: this.provider_id, adapter_kind: this.adapter_kind, cancelled: false, reason: "fixture_provider_has_no_running_process" };
  }
}

export class AceStepMusicProvider {
  constructor({ audioBriefSchema, resultSchema, runtimeManifest, providerDecision, modelGate = {} }) {
    this.provider_id = ACE_STEP_MUSIC_PROVIDER_ID;
    this.adapter_kind = "modelpack";
    this.audioBriefSchema = audioBriefSchema;
    this.resultSchema = resultSchema;
    this.runtimeManifest = runtimeManifest;
    this.providerDecision = providerDecision;
    this.modelGate = modelGate;
    this.uninstalled = false;
  }

  probe() {
    const qualification = qualifyAceStepProvider(this.runtimeManifest, this.providerDecision, this.modelGate, this.uninstalled);
    return providerProbe({
      provider_id: this.provider_id,
      adapter_kind: this.adapter_kind,
      ready: qualification.ready,
      code: qualification.code,
      reason: qualification.reason,
      approval_scope: this.providerDecision?.approval_scope ?? "none",
      requires_modelpack: true,
      requires_gpu: true,
      capabilities: ["music_provider_result_v1", "modelpack_generation_blocked_until_gates_clear"]
    });
  }

  validate(brief) {
    return validateMusicBrief(this.audioBriefSchema, brief);
  }

  estimate(request = {}) {
    const { brief } = normalizeMusicRequest(this.audioBriefSchema, request.brief);
    const candidateCount = normalizeCandidateCount(request.candidate_count);
    const durationFrames = msToFrames(brief.duration.target_ms);
    return estimateShape({
      provider_id: this.provider_id,
      adapter_kind: this.adapter_kind,
      candidate_count: candidateCount,
      estimated_runtime_ms: Math.max(1, Math.round((this.runtimeManifest?.runtime?.performance?.rtf ?? 0.2) * brief.duration.target_ms)),
      estimated_frames: durationFrames,
      requires_modelpack: true,
      requires_gpu: true,
      resources: {
        cpu_slots: 1,
        gpu_slots: 1,
        ram_mib: 16 * 1024,
        vram_mib: Math.ceil((this.runtimeManifest?.runtime?.performance?.max_cuda_reserved_bytes ?? 8 * 1024 ** 3) / 1024 ** 2)
      }
    });
  }

  async run(request = {}, options = {}) {
    throwIfCancelled(options);
    const estimate = this.estimate(request);
    assertResourceLimits(estimate.resources, request.resource_limits);
    assertProviderReady(this);
    throw new MusicProviderError(MUSIC_PROVIDER_CODES.CAPABILITY_UNAVAILABLE, "ACE-Step MusicProvider generation is not enabled in Phase 2 until gates clear", {
      probe: this.probe()
    });
  }

  cancel() {
    return { provider_id: this.provider_id, adapter_kind: this.adapter_kind, cancelled: false, reason: "modelpack_provider_not_started" };
  }
}

export class AceStepSourcePackMusicProvider {
  constructor({
    audioBriefSchema,
    resultSchema,
    runtimeManifest,
    sourcePack,
    sourceDevelopmentReview,
    trackId,
    provider_id = ACE_STEP_MUSIC_PROVIDER_ID
  }) {
    this.provider_id = provider_id;
    this.adapter_kind = "modelpack";
    this.audioBriefSchema = audioBriefSchema;
    this.resultSchema = resultSchema;
    this.runtimeManifest = runtimeManifest;
    this.sourcePack = sourcePack;
    this.sourceDevelopmentReview = sourceDevelopmentReview;
    this.trackId = trackId;
    this.uninstalled = false;
  }

  probe() {
    const qualification = qualifyAceStepSourcePackProvider(this.sourcePack, this.sourceDevelopmentReview, this.trackId, this.uninstalled);
    return providerProbe({
      provider_id: this.provider_id,
      adapter_kind: this.adapter_kind,
      ready: qualification.ready,
      code: qualification.code,
      reason: qualification.reason,
      approval_scope: "source_development_existing_audio_not_release_not_provider_green",
      requires_modelpack: false,
      requires_gpu: false,
      output_modes: ["source_pack_existing_audio"],
      capabilities: ["music_provider_result_v1", "source_development_existing_audio_pack", "offline_no_generation_run"]
    });
  }

  validate(brief) {
    return validateMusicBrief(this.audioBriefSchema, brief);
  }

  estimate(request = {}) {
    const { brief } = normalizeMusicRequest(this.audioBriefSchema, request.brief);
    const candidateCount = normalizeCandidateCount(request.candidate_count);
    const durationFrames = msToFrames(brief.duration.target_ms);
    return estimateShape({
      provider_id: this.provider_id,
      adapter_kind: this.adapter_kind,
      candidate_count: candidateCount,
      estimated_runtime_ms: 0,
      estimated_frames: durationFrames,
      requires_modelpack: false,
      requires_gpu: false,
      resources: { cpu_slots: 1, gpu_slots: 0, ram_mib: 256, vram_mib: 0 }
    });
  }

  async run(request = {}, options = {}) {
    assertProviderReady(this);
    throwIfCancelled(options);
    const { brief, rawInputHash, normalizedInputHash } = normalizeMusicRequest(this.audioBriefSchema, request.brief);
    const estimate = this.estimate(request);
    assertResourceLimits(estimate.resources, request.resource_limits);
    const candidateCount = normalizeCandidateCount(request.candidate_count);
    const parameters = normalizedRunParameters(request, { output_mode: "source_pack_existing_audio" });
    const selected = selectSourcePackItems(this.sourcePack, this.trackId, candidateCount);
    const candidates = selected.map((item, index) =>
      candidateFromDescriptor({
        provider_id: this.provider_id,
        adapter_kind: this.adapter_kind,
        source_kind: "modelpack_existing_audio",
        algorithm: "px-049-acestep-source-pack-existing-audio-v1",
        brief,
        rawInputHash,
        normalizedInputHash,
        index,
        seed: Number(item.seed),
        base: sourcePackMusicBaseDescriptor(brief, this.sourcePack, item)
      })
    );
    return finalizeResult({
      schema: this.resultSchema,
      job_id: request.job_id,
      brief,
      provider_id: this.provider_id,
      adapter_kind: this.adapter_kind,
      outputMode: "source_pack_existing_audio",
      rawInputHash,
      normalizedInputHash,
      parameters,
      resourceContract: resourceContractFromEstimate(estimate),
      candidates,
      modelpackRef: modelpackRefFromRuntimeManifest(this.runtimeManifest),
      externalSourceAssets: candidates.reduce((sum, candidate) => sum + candidate.outputs.length, 0),
      modelArtifacts: this.runtimeManifest?.model?.artifacts?.length ?? 0,
      approvalScope: "source_development_existing_audio_not_release_not_provider_green",
      manualGatesRemaining: ["MG-003", "final music quality approval", "provider green review"]
    });
  }

  cancel() {
    return { provider_id: this.provider_id, adapter_kind: this.adapter_kind, cancelled: false, reason: "source_pack_provider_has_no_running_process" };
  }
}

export async function createMusicProviders({
  audioBriefSchemaUrl = DEFAULT_AUDIO_BRIEF_SCHEMA_URL,
  resultSchemaUrl = DEFAULT_RESULT_SCHEMA_URL,
  fixtureUrl = DEFAULT_FIXTURE_URL,
  runtimeManifestUrl = DEFAULT_RUNTIME_MANIFEST_URL,
  providerDecisionsUrl = DEFAULT_PROVIDER_DECISIONS_URL
} = {}) {
  const [audioBriefSchema, resultSchema, fixture, runtimeManifest, providerDecisions] = await Promise.all([
    loadDefaultAudioBriefSchema(audioBriefSchemaUrl),
    loadMusicProviderResultSchema(resultSchemaUrl),
    readJson(fixtureUrl),
    readJson(runtimeManifestUrl),
    readJson(providerDecisionsUrl)
  ]);
  const aceStepDecision = providerDecisions?.decisions?.find((item) => item.provider_id === ACE_STEP_MUSIC_PROVIDER_ID) ?? null;
  return {
    fake: new FakeMusicProvider({ audioBriefSchema, resultSchema }),
    fixture: new FixtureMusicProvider({ audioBriefSchema, resultSchema, fixture }),
    aceStep: new AceStepMusicProvider({ audioBriefSchema, resultSchema, runtimeManifest, providerDecision: aceStepDecision }),
    schemas: { audioBriefSchema, resultSchema }
  };
}

export async function createAceStepSourcePackMusicProvider({
  audioBriefSchemaUrl = DEFAULT_AUDIO_BRIEF_SCHEMA_URL,
  resultSchemaUrl = DEFAULT_RESULT_SCHEMA_URL,
  runtimeManifestUrl = DEFAULT_RUNTIME_MANIFEST_URL,
  sourcePackPath,
  sourceDevelopmentReviewPath,
  trackId,
  provider_id = ACE_STEP_MUSIC_PROVIDER_ID
} = {}) {
  const [audioBriefSchema, resultSchema, runtimeManifest, sourcePack, sourceDevelopmentReview] = await Promise.all([
    loadDefaultAudioBriefSchema(audioBriefSchemaUrl),
    loadMusicProviderResultSchema(resultSchemaUrl),
    readJson(runtimeManifestUrl),
    readJson(pathToFileURL(resolvePath(sourcePackPath))),
    readJson(pathToFileURL(resolvePath(sourceDevelopmentReviewPath)))
  ]);
  return new AceStepSourcePackMusicProvider({
    audioBriefSchema,
    resultSchema,
    runtimeManifest,
    sourcePack,
    sourceDevelopmentReview,
    trackId,
    provider_id
  });
}

function providerProbe({
  provider_id,
  adapter_kind,
  ready,
  code,
  reason = null,
  approval_scope,
  requires_modelpack,
  requires_gpu,
  output_modes = ["descriptor_only", "fixture_existing_audio"],
  capabilities
}) {
  return {
    provider_id,
    adapter_kind,
    ready,
    code,
    reason,
    approval_scope,
    requires_modelpack,
    requires_gpu,
    audio_contract: {
      sample_rate_hz: 48000,
      format: "wav_pcm24",
      channels: [2],
      output_modes
    },
    capabilities
  };
}

function validateMusicBrief(schema, input) {
  const result = validateAndNormalizeAudioBrief(schema, input);
  const errors = [...result.errors];
  if (result.brief?.kind !== "bgm") errors.push("/kind MusicProvider only accepts kind=bgm");
  if (result.brief?.delivery?.channels !== "stereo") errors.push("/delivery/channels MusicProvider requires stereo delivery");
  return { valid: errors.length === 0, errors, brief: result.brief };
}

function normalizeMusicRequest(schema, input) {
  const validation = validateMusicBrief(schema, input);
  if (!validation.valid) {
    throw new MusicProviderError(MUSIC_PROVIDER_CODES.UNSUPPORTED_BRIEF, `Invalid music brief: ${validation.errors.join("; ")}`, {
      errors: validation.errors
    });
  }
  return {
    brief: validation.brief,
    rawInputHash: sha256Canonical(input),
    normalizedInputHash: sha256Canonical(validation.brief)
  };
}

function normalizedRunParameters(request, { output_mode }) {
  return {
    candidate_count: normalizeCandidateCount(request.candidate_count),
    output_mode,
    provider_contract: MUSIC_PROVIDER_RESULT_SCHEMA_VERSION
  };
}

function estimateShape({ provider_id, adapter_kind, candidate_count, estimated_runtime_ms, estimated_frames, requires_modelpack, requires_gpu, resources }) {
  return {
    provider_id,
    adapter_kind,
    candidate_count,
    estimated_runtime_ms,
    estimated_frames,
    requires_modelpack,
    requires_gpu,
    resources
  };
}

function resourceContractFromEstimate(estimate) {
  return {
    requires_modelpack: estimate.requires_modelpack,
    requires_gpu: estimate.requires_gpu,
    estimated_runtime_ms: estimate.estimated_runtime_ms,
    estimated_frames: estimate.estimated_frames,
    resources: structuredClone(estimate.resources)
  };
}

function assertResourceLimits(required, limits = null) {
  if (!limits) return;
  for (const key of ["cpu_slots", "gpu_slots", "ram_mib", "vram_mib"]) {
    if (Number.isFinite(limits[key]) && required[key] > limits[key]) {
      throw new MusicProviderError(MUSIC_PROVIDER_CODES.RESOURCE_LIMIT, `MusicProvider resource limit exceeded: ${key}`, {
        key,
        required: required[key],
        limit: limits[key]
      });
    }
  }
}

function assertProviderReady(provider) {
  const probe = provider.probe();
  if (!probe.ready) {
    throw new MusicProviderError(probe.code, `MusicProvider is not ready: ${provider.provider_id}`, { probe });
  }
}

function throwIfCancelled(options = {}) {
  if (options.signal?.aborted) {
    throw new MusicProviderError(MUSIC_PROVIDER_CODES.CANCELLED, "MusicProvider run cancelled");
  }
}

function qualifyAceStepProvider(runtimeManifest, decision, gate, uninstalled) {
  if (uninstalled) return { ready: false, code: MUSIC_PROVIDER_CODES.CAPABILITY_UNAVAILABLE, reason: "provider_uninstalled" };
  if (gate?.requires_mg002 === true && gate?.mg002_approved !== true) {
    return { ready: false, code: MUSIC_PROVIDER_CODES.MG002_REQUIRED, reason: "mg002_terms_not_accepted" };
  }
  if (decision?.decision !== "approved") {
    return { ready: false, code: MUSIC_PROVIDER_CODES.PROVIDER_BLOCKED, reason: decision?.reasons?.[0] ?? "provider_decision_not_approved" };
  }
  if (runtimeManifest?.release_status !== "technical_candidate_not_human_approved") {
    return { ready: false, code: MUSIC_PROVIDER_CODES.NOT_QUALIFIED, reason: "runtime_release_status_unexpected" };
  }
  return { ready: true, code: "OK", reason: null };
}

function qualifyAceStepSourcePackProvider(sourcePack, sourceDevelopmentReview, trackId, uninstalled) {
  if (uninstalled) return { ready: false, code: MUSIC_PROVIDER_CODES.CAPABILITY_UNAVAILABLE, reason: "provider_uninstalled" };
  if (sourceDevelopmentReview?.accepted_for_next_development !== true) {
    return { ready: false, code: MUSIC_PROVIDER_CODES.PROVIDER_BLOCKED, reason: "source_development_human_review_not_accepted" };
  }
  if (sourceDevelopmentReview?.final_quality_approved === true || sourceDevelopmentReview?.provider_green === true || sourceDevelopmentReview?.mg003_passed === true) {
    return { ready: false, code: MUSIC_PROVIDER_CODES.NOT_QUALIFIED, reason: "source_review_overclaims_final_quality" };
  }
  if (sourcePack?.task !== "PX-048" || !Array.isArray(sourcePack.items) || sourcePack.items.length === 0) {
    return { ready: false, code: MUSIC_PROVIDER_CODES.NOT_QUALIFIED, reason: "source_pack_missing_or_invalid" };
  }
  if (sourcePack.boundaries?.final_quality_claim !== false || sourcePack.boundaries?.provider_green !== false) {
    return { ready: false, code: MUSIC_PROVIDER_CODES.NOT_QUALIFIED, reason: "source_pack_boundary_overclaims_quality" };
  }
  if (trackId && sourcePack.items.every((item) => item.track_id !== trackId)) {
    return { ready: false, code: MUSIC_PROVIDER_CODES.NOT_QUALIFIED, reason: "source_pack_track_missing" };
  }
  return { ready: true, code: "OK", reason: null };
}

function selectSourcePackItems(sourcePack, trackId, count) {
  const items = [...(sourcePack.items ?? [])]
    .filter((item) => !trackId || item.track_id === trackId)
    .sort((left, right) => Number(left.rank) - Number(right.rank) || String(left.item_id).localeCompare(String(right.item_id)))
    .slice(0, count);
  if (items.length !== count) {
    throw new MusicProviderError(MUSIC_PROVIDER_CODES.NOT_QUALIFIED, "ACE-Step source pack does not contain enough candidates", {
      trackId,
      requested: count,
      available: items.length
    });
  }
  return items;
}

function candidateFromDescriptor({
  provider_id,
  adapter_kind,
  source_kind,
  algorithm,
  brief,
  rawInputHash,
  normalizedInputHash,
  index,
  seed,
  base
}) {
  const durationFrames = base.duration_frames;
  const segments = segmentsFromBrief({ brief, durationFrames });
  const candidate = {
    candidate_id: safeId(`${base.id}-v${index + 1}`),
    brief_id: brief.brief_id,
    unity_event_key: safeId(brief.delivery.unity_event_key),
    display_name: base.display_name,
    duration_frames: durationFrames,
    sample_rate_hz: 48000,
    channels: 2,
    seed,
    descriptor_sha256: "0".repeat(64),
    source_kind,
    bpm: base.bpm,
    key: base.key,
    time_signature: base.time_signature,
    structure: structureFromBrief(brief),
    segments,
    render_plan: {
      plan_kind: base.plan_kind ?? (base.outputs.length > 0 ? "fixture_existing_audio" : "music_descriptor"),
      codec: "pcm_s24le",
      sample_rate_hz: 48000,
      channels: 2,
      duration_frames: durationFrames,
      segment_count: segments.length
    },
    outputs: structuredClone(base.outputs),
    approval: {
      status: "candidate",
      human_approved: false,
      reason: "requires_human_review"
    },
    provenance: {
      provider_id,
      adapter_kind,
      source_kind,
      algorithm,
      seed,
      input_sha256: rawInputHash,
      normalized_input_sha256: normalizedInputHash,
      external_source_assets: base.outputs.length,
      model_artifacts: source_kind === "modelpack_existing_audio" ? 1 : 0,
      release_status: "technical_candidate_not_human_approved"
    }
  };
  candidate.descriptor_sha256 = sha256Canonical({ ...candidate, descriptor_sha256: null });
  return candidate;
}

function sourcePackMusicBaseDescriptor(brief, sourcePack, item) {
  const packRoot = String(sourcePack.pack_root ?? "").replaceAll("\\", "/").replace(/\/+$/u, "");
  const relativePath = `${packRoot}/${String(item.relative_path ?? "").replaceAll("\\", "/").replace(/^\/+/u, "")}`;
  return {
    id: `${brief.delivery.unity_event_key}.${item.item_id}`,
    display_name: `${item.title ?? item.track_id} ${item.focus ?? "candidate"} seed ${item.seed}`.replace(/\s+/gu, " ").trim(),
    duration_frames: Number(item.audio?.frame_count ?? msToFrames(brief.duration.target_ms)),
    bpm: Number(brief.content?.bgm?.bpm?.target ?? 120),
    key: String(brief.content?.bgm?.key ?? "C major"),
    time_signature: String(brief.content?.bgm?.time_signature ?? "4/4"),
    plan_kind: "modelpack_existing_audio",
    outputs: [
      {
        output_kind: "normalized_master",
        relative_path: relativePath,
        sha256: String(item.sha256)
      }
    ]
  };
}

function fakeMusicBaseDescriptor(brief, index) {
  const bgm = brief.content?.bgm ?? {};
  return {
    id: `${brief.delivery.unity_event_key}.fake-${index + 1}`,
    display_name: `${brief.user_intent?.purpose ?? "music"} candidate ${index + 1}`.replace(/\s+/gu, " ").trim(),
    duration_frames: msToFrames(brief.duration.target_ms),
    bpm: Number(bgm.bpm?.target ?? 120) + index * 2,
    key: String(bgm.key ?? "C major"),
    time_signature: String(bgm.time_signature ?? "4/4"),
    outputs: []
  };
}

function modelpackRefFromRuntimeManifest(runtimeManifest) {
  const repository = runtimeManifest?.model?.repository ?? "ACE-Step/Ace-Step1.5";
  const revision = runtimeManifest?.model?.revision ?? "unknown";
  return `${repository}@${revision}`;
}

function fixtureMusicBaseDescriptor(brief, variant) {
  return {
    id: `p0-020.${variant.id}`,
    display_name: `${variant.id} fixture candidate`,
    duration_frames: msToFrames(Math.min(brief.duration.target_ms, variant.duration_seconds * 1000)),
    bpm: Number(brief.content?.bgm?.bpm?.target ?? variant.bpm),
    key: String(brief.content?.bgm?.key ?? variant.key),
    time_signature: String(brief.content?.bgm?.time_signature ?? variant.time_signature),
    outputs: [
      { output_kind: "normalized_master", relative_path: variant.normalized_master.path, sha256: variant.normalized_master.sha256 },
      { output_kind: "loop_crossfade", relative_path: variant.loop_crossfade.path, sha256: variant.loop_crossfade.sha256 }
    ]
  };
}

function segmentsFromBrief({ brief, durationFrames }) {
  const structure = structureFromBrief(brief);
  if (structure === "intro_loop_outro" && durationFrames >= 48000 * 18) {
    const introFrames = 48000 * 8;
    const outroFrames = 48000 * 8;
    const loopStart = introFrames;
    const loopEnd = durationFrames - outroFrames;
    return [
      segment("intro", "intro", 0, introFrames, 0, 0),
      segment("loop", "loop", loopStart, loopEnd, 96000, 96000),
      segment("outro", "outro", loopEnd, durationFrames, 0, 0)
    ];
  }
  if (structure === "seamless_loop") return [segment("loop", "loop", 0, durationFrames, 0, 0)];
  return [segment("full", "full", 0, durationFrames, 0, 0)];
}

function segment(segment_id, role, start, end, handleInFrames, handleOutFrames) {
  const playableStart = Math.min(end - 1, start + handleInFrames);
  const playableEnd = Math.max(playableStart + 1, end - handleOutFrames);
  return {
    segment_id,
    role,
    range: { start_frame: start, end_frame: end },
    playable_range: { start_frame: playableStart, end_frame: playableEnd },
    handle_in_frames: handleInFrames,
    handle_out_frames: handleOutFrames
  };
}

function structureFromBrief(brief) {
  if (brief.loop === "intro_loop_outro" || brief.content?.bgm?.structure === "intro_loop_outro") return "intro_loop_outro";
  if (brief.loop === "seamless") return "seamless_loop";
  return "full";
}

function selectFixtureVariants(fixture, count) {
  return [...fixture.variants]
    .sort((left, right) => left.rank - right.rank || left.id.localeCompare(right.id))
    .slice(0, count);
}

function finalizeResult({
  schema,
  job_id,
  brief,
  provider_id,
  adapter_kind,
  outputMode,
  rawInputHash,
  normalizedInputHash,
  parameters,
  resourceContract,
  candidates,
  modelpackRef,
  externalSourceAssets,
  modelArtifacts,
  approvalScope,
  manualGatesRemaining
}) {
  const result = {
    schema_version: MUSIC_PROVIDER_RESULT_SCHEMA_VERSION,
    job_id: job_id ?? `music-${normalizedInputHash.slice(0, 16)}`,
    brief_id: brief.brief_id,
    provider_id,
    adapter_kind,
    status: "succeeded",
    candidate_count: candidates.length,
    audio_contract: {
      sample_rate_hz: 48000,
      format: "wav_pcm24",
      channels: [2],
      output_mode: outputMode
    },
    resource_contract: resourceContract,
    provenance: {
      input_sha256: rawInputHash,
      normalized_input_sha256: normalizedInputHash,
      parameters_sha256: sha256Canonical(parameters),
      provider_id,
      modelpack_ref: modelpackRef,
      policy_version: DEFAULT_POLICY_VERSION,
      external_source_assets: externalSourceAssets,
      model_artifacts: modelArtifacts,
      approval_scope: approvalScope,
      manual_gates_remaining: manualGatesRemaining
    },
    candidates
  };
  const validation = validateMusicProviderResult(schema, result);
  if (!validation.valid) {
    throw new MusicProviderError(MUSIC_PROVIDER_CODES.RESULT_INVALID, `MusicProvider result invalid: ${validation.errors.join("; ")}`, {
      errors: validation.errors,
      canonical: canonicalJson(result)
    });
  }
  return result;
}

function normalizeCandidateCount(value) {
  return Math.min(4, Math.max(1, Math.trunc(Number.isFinite(value) ? value : 1)));
}

function msToFrames(ms) {
  return Math.max(1, Math.round(ms * 48));
}

function deterministicInteger(value) {
  return Number.parseInt(createHash("sha256").update(canonicalJson(value), "utf8").digest("hex").slice(0, 8), 16);
}

function safeId(value) {
  return String(value)
    .toLocaleLowerCase("en-US")
    .replace(/[^a-z0-9._-]+/gu, "-")
    .replace(/[._-]{2,}/gu, (match) => match[0])
    .replace(/^[._-]+|[._-]+$/gu, "")
    .slice(0, 96) || "music";
}

async function readJson(url) {
  return JSON.parse(await readFile(url, "utf8"));
}

function resolvePath(path) {
  if (typeof path !== "string" || path.length === 0) throw new Error("path is required");
  return resolve(path);
}

async function main() {
  const [briefPath] = process.argv.slice(2);
  if (!briefPath) throw new Error("Usage: music-provider <audio-brief.json>");
  const { fixture } = await createMusicProviders();
  const brief = JSON.parse(await readFile(briefPath, "utf8"));
  const result = await fixture.run({ brief, candidate_count: 2 });
  console.log(JSON.stringify(result, null, 2));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();

export const DEFAULT_MUSIC_PROVIDER_RESULT_SCHEMA_PATH = DEFAULT_RESULT_SCHEMA_URL;
