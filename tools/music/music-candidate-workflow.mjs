import { readFile } from "node:fs/promises";
import { pathToFileURL } from "node:url";

import Ajv2020 from "ajv/dist/2020.js";

import { canonicalJson, sha256Canonical } from "../jobs/generation-job-ledger.mjs";
import { loadMusicBriefIntentSchema, parseMusicBrief, validateMusicBriefIntent } from "./music-brief-parser.mjs";

export const MUSIC_CANDIDATE_BATCH_SCHEMA_VERSION = "1.0.0";

export const MUSIC_CANDIDATE_CODES = Object.freeze({
  CANDIDATE_COUNT_INVALID: "MUSIC_CANDIDATE_COUNT_INVALID",
  HANDLE_INVALID: "MUSIC_CANDIDATE_HANDLE_INVALID",
  INTENT_INVALID: "MUSIC_CANDIDATE_INTENT_INVALID",
  PROVIDER_RESULT_INVALID: "MUSIC_PROVIDER_RESULT_INVALID"
});

const DEFAULT_BATCH_SCHEMA_URL = new URL("../../schemas/music/music-candidate-batch.v1.schema.json", import.meta.url);

export class MusicCandidateWorkflowError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "MusicCandidateWorkflowError";
    this.code = code;
    this.details = details;
  }
}

export async function loadMusicCandidateBatchSchema(schemaUrl = DEFAULT_BATCH_SCHEMA_URL) {
  return JSON.parse(await readFile(schemaUrl, "utf8"));
}

export function validateMusicCandidateBatch(schema, batch) {
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const valid = validate(batch);
  return {
    valid,
    errors: valid ? [] : (validate.errors ?? []).map((error) => `${error.instancePath || "/"} ${error.message}`)
  };
}

export async function generateMusicCandidateBatch({
  audioBriefSchema,
  intentSchema = null,
  batchSchema,
  provider,
  brief,
  candidate_count,
  declaredProviderCapabilities = [],
  job_id = null,
  now = () => new Date()
}) {
  const candidateCount = assertCandidateCount(candidate_count);
  const resolvedIntentSchema = intentSchema ?? (await loadMusicBriefIntentSchema());
  const parsed = parseMusicBrief(audioBriefSchema, brief, { declaredProviderCapabilities });
  const intentValidation = parsed.intent ? validateMusicBriefIntent(resolvedIntentSchema, parsed.intent) : { valid: false, errors: [] };
  if (!parsed.valid || !intentValidation.valid) {
    throw new MusicCandidateWorkflowError(MUSIC_CANDIDATE_CODES.INTENT_INVALID, `Invalid BGM intent: ${[...parsed.errors, ...intentValidation.errors].join("; ")}`, {
      errors: [...parsed.errors, ...intentValidation.errors]
    });
  }
  const providerResult = await provider.run({
    job_id: job_id ?? `music-job-${parsed.intent.source_hashes.normalized_brief_sha256.slice(0, 12)}`,
    brief: parsed.brief,
    candidate_count: candidateCount
  });
  if (!Array.isArray(providerResult.candidates) || providerResult.candidates.length !== candidateCount) {
    throw new MusicCandidateWorkflowError(
      MUSIC_CANDIDATE_CODES.PROVIDER_RESULT_INVALID,
      "MusicProvider returned an unexpected candidate count",
      { expected: candidateCount, actual: providerResult.candidates?.length ?? 0 }
    );
  }
  for (const candidate of providerResult.candidates) assertCandidateHandles(candidate);

  const intentSha256 = sha256Canonical(parsed.intent);
  const providerResultSha256 = sha256Canonical(providerResult);
  const batch = {
    schema_version: MUSIC_CANDIDATE_BATCH_SCHEMA_VERSION,
    batch_id: `music-batch-${providerResultSha256.slice(0, 16)}`,
    job_id: providerResult.job_id,
    brief_id: parsed.intent.brief_id,
    unity_event_key: parsed.intent.unity_event_key,
    provider_id: providerResult.provider_id,
    status: "needs_review",
    candidate_count: candidateCount,
    intent_sha256: intentSha256,
    provider_result_sha256: providerResultSha256,
    candidates: providerResult.candidates.map((candidate, index) =>
      candidateRecord({ candidate, intent: parsed.intent, providerResultSha256, intentSha256, index })
    ),
    events: []
  };
  appendEvent(batch, "generated", {
    provider_id: providerResult.provider_id,
    candidate_count: candidateCount,
    auto_approved: false
  }, now);
  return assertBatchValid(batchSchema, batch);
}

function candidateRecord({ candidate, intent, providerResultSha256, intentSha256, index }) {
  const candidateId = `music-${intent.unity_event_key}-v${String(index + 1).padStart(2, "0")}`.replace(/[^a-zA-Z0-9._-]/gu, "-");
  return {
    candidate_id: candidateId,
    provider_candidate_id: candidate.candidate_id,
    variant_index: index + 1,
    seed: candidate.seed,
    reason: candidateReason({ candidate, intent, index }),
    descriptor_sha256: candidate.descriptor_sha256,
    duration_frames: candidate.duration_frames,
    channels: candidate.channels,
    bpm: candidate.bpm,
    key: candidate.key,
    time_signature: candidate.time_signature,
    structure: candidate.structure,
    segments: structuredClone(candidate.segments),
    approval: {
      status: "candidate",
      human_approved: false,
      decided_at: null,
      decided_by: null,
      reason: null
    },
    provenance: {
      provider_id: candidate.provenance.provider_id,
      source_kind: candidate.source_kind,
      descriptor_sha256: candidate.descriptor_sha256,
      intent_sha256: intentSha256,
      provider_result_sha256: providerResultSha256
    }
  };
}

function candidateReason({ candidate, intent, index }) {
  return [
    `variant ${index + 1}`,
    intent.structure.kind,
    `${candidate.bpm}bpm`,
    candidate.time_signature,
    candidate.key,
    candidate.source_kind
  ].join(" / ");
}

function assertCandidateCount(value) {
  const count = Math.trunc(value);
  if (!Number.isSafeInteger(count) || count < 1 || count > 4) {
    throw new MusicCandidateWorkflowError(MUSIC_CANDIDATE_CODES.CANDIDATE_COUNT_INVALID, "BGM candidate count must be between 1 and 4", {
      candidate_count: value
    });
  }
  return count;
}

function assertCandidateHandles(candidate) {
  if (!candidate || !Array.isArray(candidate.segments) || candidate.segments.length === 0) {
    throw new MusicCandidateWorkflowError(MUSIC_CANDIDATE_CODES.HANDLE_INVALID, "MusicProvider candidate has no segment handles");
  }
  for (const segment of candidate.segments) {
    const range = segment.range;
    const playable = segment.playable_range;
    if (
      !range ||
      !playable ||
      range.end_frame <= range.start_frame ||
      playable.end_frame <= playable.start_frame ||
      playable.start_frame < range.start_frame ||
      playable.end_frame > range.end_frame ||
      playable.start_frame !== range.start_frame + segment.handle_in_frames ||
      playable.end_frame !== range.end_frame - segment.handle_out_frames
    ) {
      throw new MusicCandidateWorkflowError(MUSIC_CANDIDATE_CODES.HANDLE_INVALID, "MusicProvider candidate segment handle/playable range is invalid", {
        candidate_id: candidate.candidate_id,
        segment
      });
    }
  }
}

function appendEvent(batch, eventType, payload, now) {
  const sequence = batch.events.length + 1;
  batch.events.push({
    event_id: `${batch.batch_id}:${String(sequence).padStart(6, "0")}`,
    sequence,
    event_type: eventType,
    payload,
    created_at: now().toISOString()
  });
}

function assertBatchValid(schema, batch) {
  const validation = validateMusicCandidateBatch(schema, batch);
  if (!validation.valid) {
    throw new MusicCandidateWorkflowError(MUSIC_CANDIDATE_CODES.PROVIDER_RESULT_INVALID, `Music candidate batch invalid: ${validation.errors.join("; ")}`, {
      errors: validation.errors,
      canonical: canonicalJson(batch)
    });
  }
  return batch;
}

async function main() {
  const [briefPath] = process.argv.slice(2);
  if (!briefPath) throw new Error("Usage: music-candidate-workflow <audio-brief.json>");
  const { createMusicProviders } = await import("./music-provider.mjs");
  const { loadAudioBriefSchema } = await import("./music-brief-parser.mjs");
  const [audioBriefSchema, intentSchema, batchSchema, { fixture }] = await Promise.all([
    loadAudioBriefSchema(),
    loadMusicBriefIntentSchema(),
    loadMusicCandidateBatchSchema(),
    createMusicProviders()
  ]);
  const brief = JSON.parse(await readFile(briefPath, "utf8"));
  const batch = await generateMusicCandidateBatch({
    audioBriefSchema,
    intentSchema,
    batchSchema,
    provider: fixture,
    brief,
    candidate_count: 2,
    declaredProviderCapabilities: ["intro_loop_outro", "loopable_music"]
  });
  console.log(JSON.stringify(batch, null, 2));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();
