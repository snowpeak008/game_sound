import { readFile } from "node:fs/promises";

import Ajv2020 from "ajv/dist/2020.js";

import { sha256Canonical } from "../jobs/generation-job-ledger.mjs";
import { assertSoundDesignSpecValid } from "./sound-design-spec.mjs";

export const SA3_TARGET_ID = "stable-audio-3-small-sfx";
export const SA3_PROVIDER_ID = "sfx.candidate.stable_audio_3_small_sfx";
export const SA3_REQUEST_SCHEMA_VERSION = "1.0.0";

export const SA3_TARGET_CONTRACT = deepFreeze({
  target_id: SA3_TARGET_ID,
  provider_id: SA3_PROVIDER_ID,
  prompt_adapter_id: "stable-audio-3-small-sfx-px097-v1",
  evidence: {
    task: "PX-097",
    integrity_path: ".project-evidence/tests/PX-097-sa3-sfx-intake/T1-INTEGRITY.json",
    generation_path: ".project-evidence/tests/PX-097-sa3-sfx-intake/T5-GENERATION.json"
  },
  modelpack: {
    source_repo: "stabilityai/stable-audio-3-small-sfx",
    snapshot_root: "offline-cache/staging/stable-audio-3-small-sfx",
    runtime_root: "offline-cache/staging/stable-audio-3-runtime",
    source_root: "offline-cache/staging/stable-audio-3-official-source",
    model_revision: "ae12755283df9d62ca39a9b050a39a0b607b8c20",
    code_commit: "9ae61a0ae72fb22c80caf00378c61882fff25921",
    payload_file_count: 17,
    payload_total_bytes: 3493584212,
    model_sha256: "ed9cf1b6172f1a8c2921a9560c21109ff3239524563ced9dce6dcdef41e2f515",
    t5gemma_sha256: "9b05ea5a4f211d023832f706fb2c0e83e4fc721b6da35ab69ceb0b55eb7800d3"
  },
  generation: {
    precision: "fp16",
    steps: 8,
    cfg_scale: 1.0,
    batch_size: 1,
    chunked_decode: true,
    device: "cuda"
  },
  source_audio: {
    sample_rate_hz: 44100,
    channels: 2,
    format: "wav_float32"
  },
  delivery_audio: {
    sample_rate_hz: 48000,
    channels: 2,
    format: "wav_pcm24",
    codec: "pcm_s24le"
  },
  offline_environment: {
    HF_HUB_OFFLINE: "1",
    TRANSFORMERS_OFFLINE: "1",
    HF_DATASETS_OFFLINE: "1",
    HF_HUB_DISABLE_TELEMETRY: "1",
    DO_NOT_TRACK: "1",
    ENABLE_TORCH_COMPILE: "0"
  },
  approval: {
    local_integrity_verified: true,
    technical_generation_verified: true,
    quality_verified: false,
    provider_green: false,
    human_review_required: true
  }
});

export const SA3_PROVIDER_PROFILE = deepFreeze({
  candidate_id: SA3_TARGET_ID,
  provider_id: SA3_PROVIDER_ID,
  display_name: "Stable Audio 3 Small SFX",
  prompt_adapter_id: SA3_TARGET_CONTRACT.prompt_adapter_id,
  model_revision: SA3_TARGET_CONTRACT.modelpack.model_revision,
  code_commit: SA3_TARGET_CONTRACT.modelpack.code_commit,
  local_integrity_verified: true,
  technical_generation_verified: true,
  quality_verified: false,
  provider_green: false
});

export const SA3_REQUEST_CODES = Object.freeze({
  REQUEST_INVALID: "SA3_REQUEST_INVALID",
  TARGET_MISMATCH: "SA3_TARGET_MISMATCH"
});

const DEFAULT_SCHEMA_URL = new URL("../../schemas/sfx/sfx-provider-request.v1.schema.json", import.meta.url);
const FORBIDDEN_REQUEST_KEYS = new Set([
  "url",
  "urls",
  "credential",
  "credentials",
  "api_key",
  "token",
  "password",
  "command",
  "commands",
  "terms_acceptance",
  "terms_accepted"
]);

export class Sa3TargetError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "Sa3TargetError";
    this.code = code;
    this.details = details;
  }
}

export async function loadSfxProviderRequestSchema(schemaUrl = DEFAULT_SCHEMA_URL) {
  return JSON.parse(await readFile(schemaUrl, "utf8"));
}

export function validateSfxProviderRequestSchema(schema, request) {
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const valid = validate(request);
  return { valid, errors: valid ? [] : formatAjvErrors(validate.errors) };
}

export function validateSa3ProviderRequest(request, { schema = null, soundDesignSpec = null } = {}) {
  const errors = [];
  if (schema) errors.push(...validateSfxProviderRequestSchema(schema, request).errors);
  for (const key of objectKeys(request)) {
    if (FORBIDDEN_REQUEST_KEYS.has(key.toLowerCase())) errors.push("/ request contains forbidden field: " + key);
  }
  if (request?.provider_id !== SA3_PROVIDER_ID) errors.push("/provider_id must target Stable Audio 3 Small SFX");
  if (request?.provider_profile_sha256 !== sha256Canonical(SA3_PROVIDER_PROFILE)) {
    errors.push("/provider_profile_sha256 does not match the pinned SA3 target profile");
  }
  if (request?.prompt?.adapter_id !== SA3_TARGET_CONTRACT.prompt_adapter_id) {
    errors.push("/prompt.adapter_id does not match the pinned SA3 adapter");
  }
  if (soundDesignSpec) {
    const expected = fidelityFromSpec(soundDesignSpec);
    if (JSON.stringify(request?.fidelity) !== JSON.stringify(expected)) {
      errors.push("/fidelity must retain SoundDesignSpec action material duration design and forbidden artifacts");
    }
    if (request?.sound_design_spec_sha256 !== sha256Canonical(soundDesignSpec)) {
      errors.push("/sound_design_spec_sha256 does not match SoundDesignSpec");
    }
  }
  return {
    valid: errors.length === 0,
    errors,
    fingerprint: errors.length === 0 ? sha256Canonical(request) : null
  };
}

// Compatibility name used by the generic ModelPack bridge. Validation is now
// intentionally target-only and rejects requests for every non-SA3 provider.
export const validateSfxProviderRequest = validateSa3ProviderRequest;

export function buildSa3ProviderRequest({
  soundDesignSpec,
  seed,
  soundDesignSpecSchema,
  requestSchema
}) {
  try {
    assertSoundDesignSpecValid(soundDesignSpec, { schema: soundDesignSpecSchema });
  } catch (error) {
    throw new Sa3TargetError(SA3_REQUEST_CODES.REQUEST_INVALID, error.message, { cause: error });
  }
  const normalizedSeed = normalizeSeed(seed);
  const fidelity = fidelityFromSpec(soundDesignSpec);
  const request = {
    schema_version: SA3_REQUEST_SCHEMA_VERSION,
    request_id: "sa3-request-" + sha256Canonical({ target: SA3_TARGET_ID, spec: soundDesignSpec.spec_id, seed: normalizedSeed }).slice(0, 20),
    provider_id: SA3_PROVIDER_ID,
    provider_profile_sha256: sha256Canonical(SA3_PROVIDER_PROFILE),
    sound_design_spec_sha256: sha256Canonical(soundDesignSpec),
    derived_from_sound_design_spec: true,
    fidelity,
    generation: {
      category: "sfx",
      seed: normalizedSeed,
      duration_ms: fidelity.target_duration_ms,
      loop: fidelity.loop,
      channels: soundDesignSpec.scene.delivery_channels === "mono" ? 1 : 2
    },
    prompt: {
      adapter_id: SA3_TARGET_CONTRACT.prompt_adapter_id,
      text: buildSa3Prompt(soundDesignSpec),
      negative_text: [...fidelity.forbidden_artifacts]
    },
    capability_translations: capabilityTranslations(soundDesignSpec),
    no_implicit_provider_fallback: true
  };
  const validation = validateSa3ProviderRequest(request, { schema: requestSchema, soundDesignSpec });
  if (!validation.valid) {
    throw new Sa3TargetError(
      SA3_REQUEST_CODES.REQUEST_INVALID,
      "SA3 provider request invalid: " + validation.errors.join("; "),
      validation
    );
  }
  return request;
}

export function buildSa3RuntimeInvocation(providerRequest, { requestSchema = null } = {}) {
  const validation = validateSa3ProviderRequest(providerRequest, { schema: requestSchema });
  if (!validation.valid) {
    throw new Sa3TargetError(SA3_REQUEST_CODES.TARGET_MISMATCH, "Runtime invocation requires a valid SA3-only request", validation);
  }
  return {
    schema_version: "sa3-runtime-invocation.v1",
    target_id: SA3_TARGET_ID,
    provider_id: SA3_PROVIDER_ID,
    provider_request_sha256: validation.fingerprint,
    modelpack: structuredClone(SA3_TARGET_CONTRACT.modelpack),
    generation: {
      prompt: providerRequest.prompt.text,
      duration_seconds: providerRequest.generation.duration_ms / 1000,
      seed: providerRequest.generation.seed,
      ...structuredClone(SA3_TARGET_CONTRACT.generation)
    },
    source_audio: structuredClone(SA3_TARGET_CONTRACT.source_audio),
    delivery_audio: structuredClone(SA3_TARGET_CONTRACT.delivery_audio),
    offline_environment: structuredClone(SA3_TARGET_CONTRACT.offline_environment),
    no_network: true,
    no_implicit_provider_fallback: true,
    human_review_required: true
  };
}

export function fidelityFromSpec(spec) {
  return {
    brief_id: spec.origin.brief_id,
    unity_event_key: spec.origin.unity_event_key,
    action: spec.event.action,
    material: [...spec.event.material],
    target_duration_ms: spec.duration.target_ms,
    loop: spec.duration.loop,
    transient: spec.design.transient,
    body: spec.design.body,
    tail: spec.design.tail,
    rhythm: spec.design.rhythm,
    perspective: spec.design.perspective,
    space: spec.design.space,
    desired_timbre: [...spec.design.desired_timbre],
    forbidden_artifacts: [...spec.constraints.forbidden_artifacts]
  };
}

function buildSa3Prompt(spec) {
  const material = spec.event.material.join(" ");
  const timbre = spec.design.desired_timbre.slice(0, 3).join(" ");
  return `focused game sound effect, ${spec.event.action} ${material}, ${timbre}, ${spec.duration.target_ms} ms`;
}

function capabilityTranslations(spec) {
  const translations = [
    {
      capability: "spatial_delivery",
      source_value: spec.scene.spatial_intent + " " + spec.scene.delivery_channels,
      provider_value: "retain requested channel intent in downstream 48 kHz PCM24 audio contract",
      status: "preserved"
    },
    {
      capability: "loop_continuity",
      source_value: spec.duration.loop === "seamless" ? "seamless loop continuity required" : "no loop requested",
      provider_value: spec.duration.loop === "seamless"
        ? "request continuous material and require later loop screen"
        : "one shot duration retained",
      status: spec.duration.loop === "seamless" ? "translated_explicitly" : "preserved"
    }
  ];
  if (spec.constraints.human_nonverbal !== null) {
    translations.push({
      capability: "human_nonverbal",
      source_value: "nonverbal only with no specific person identity",
      provider_value: "carry nonverbal constraint and require human review",
      status: "translated_explicitly"
    });
  }
  return translations;
}

function normalizeSeed(value) {
  if (!Number.isInteger(value) || value < 1 || value > 2147483647) {
    throw new Sa3TargetError(SA3_REQUEST_CODES.REQUEST_INVALID, "seed must be an integer from 1 to 2147483647");
  }
  return value;
}

function* objectKeys(value) {
  if (Array.isArray(value)) {
    for (const item of value) yield* objectKeys(item);
    return;
  }
  if (!value || typeof value !== "object") return;
  for (const [key, nested] of Object.entries(value)) {
    yield key;
    yield* objectKeys(nested);
  }
}

function formatAjvErrors(errors = []) {
  return errors.map((error) => (error.instancePath || "/") + " " + error.message);
}

function deepFreeze(value) {
  if (!value || typeof value !== "object" || Object.isFrozen(value)) return value;
  for (const nested of Object.values(value)) deepFreeze(nested);
  return Object.freeze(value);
}
