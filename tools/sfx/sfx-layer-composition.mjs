import { readFile } from "node:fs/promises";
import { pathToFileURL } from "node:url";

import Ajv2020 from "ajv/dist/2020.js";

import { canonicalJson, sha256Canonical } from "../jobs/generation-job-ledger.mjs";

export const SFX_LAYER_COMPOSITION_SCHEMA_VERSION = "1.0.0";

export const SFX_LAYER_CODES = Object.freeze({
  CANDIDATE_INVALID: "SFX_LAYER_CANDIDATE_INVALID",
  COMPOSITION_INVALID: "SFX_LAYER_COMPOSITION_INVALID",
  LAYER_NOT_FOUND: "SFX_LAYER_NOT_FOUND",
  RIGHTS_BLOCKED: "SFX_LAYER_RIGHTS_BLOCKED"
});

const DEFAULT_SCHEMA_URL = new URL("../../schemas/sfx/sfx-layer-composition.v1.schema.json", import.meta.url);

export class SfxLayerCompositionError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "SfxLayerCompositionError";
    this.code = code;
    this.details = details;
  }
}

export async function loadSfxLayerCompositionSchema(schemaUrl = DEFAULT_SCHEMA_URL) {
  return JSON.parse(await readFile(schemaUrl, "utf8"));
}

export function validateSfxLayerComposition(schema, composition) {
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const valid = validate(composition);
  return {
    valid,
    errors: valid ? [] : (validate.errors ?? []).map((error) => `${error.instancePath || "/"} ${error.message}`)
  };
}

export function buildSfxLayerComposition({
  schema,
  candidate,
  composition_id = null,
  rightsPolicy,
  layerEdits = {},
  requireApprovedRights = false
}) {
  assertCandidate(candidate);
  const compositionId = composition_id ?? `sfx-comp-${candidate.descriptor_sha256.slice(0, 16)}`;
  const layers = candidate.layers.map((layer) =>
    compositionLayer({
      candidate,
      layer,
      edit: layerEdits[layer.layer_id] ?? {},
      rightsPolicy
    })
  );
  const composition = finalizeComposition({
    schema,
    composition: {
      schema_version: SFX_LAYER_COMPOSITION_SCHEMA_VERSION,
      composition_id: safeId(compositionId),
      source_candidate_id: candidate.candidate_id,
      state: "draft",
      sample_rate_hz: 48000,
      channels: candidate.channels,
      duration_frames: candidate.duration_frames,
      parent_hashes: {
        candidate_descriptor_sha256: candidate.descriptor_sha256
      },
      rights_closure: rightsClosure(layers, rightsPolicy),
      render_fingerprint: "0".repeat(64),
      layers
    },
    requireApprovedRights
  });
  return composition;
}

export function updateSfxLayerComposition({ schema, composition, layerEdits, rightsPolicy = null, requireApprovedRights = false }) {
  const output = structuredClone(composition);
  const edits = layerEdits ?? {};
  for (const [layerId, edit] of Object.entries(edits)) {
    const layer = output.layers.find((item) => item.layer_id === layerId);
    if (!layer) throw new SfxLayerCompositionError(SFX_LAYER_CODES.LAYER_NOT_FOUND, `SFX layer not found: ${layerId}`);
    applyLayerEdit(layer, edit, output.duration_frames);
    layer.render_key = layerRenderKey(output.source_candidate_id, output.parent_hashes.candidate_descriptor_sha256, layer);
  }
  if (rightsPolicy) output.rights_closure = rightsClosure(output.layers, rightsPolicy);
  return finalizeComposition({ schema, composition: output, requireApprovedRights });
}

export function createSfxCompositionIndex({ sourceCandidates = [], compositions = [] } = {}) {
  return {
    schema_version: 1,
    source_candidates: sourceCandidates.map((candidate) => ({
      candidate_id: candidate.candidate_id,
      descriptor_sha256: candidate.descriptor_sha256,
      layer_count: candidate.layers?.length ?? 0
    })),
    compositions: structuredClone(compositions)
  };
}

export function addSfxLayerComposition(index, composition) {
  const output = structuredClone(index);
  output.compositions.push(structuredClone(composition));
  return output;
}

export function deleteSfxLayerComposition(index, compositionId) {
  const output = structuredClone(index);
  output.compositions = output.compositions.filter((composition) => composition.composition_id !== compositionId);
  return output;
}

export function diffLayerRenderKeys(before, after) {
  const beforeById = new Map(before.layers.map((layer) => [layer.layer_id, layer.render_key]));
  return after.layers
    .filter((layer) => beforeById.get(layer.layer_id) !== layer.render_key)
    .map((layer) => layer.layer_id);
}

function assertCandidate(candidate) {
  if (
    !candidate ||
    typeof candidate.candidate_id !== "string" ||
    typeof candidate.descriptor_sha256 !== "string" ||
    candidate.sample_rate_hz !== 48000 ||
    !Number.isSafeInteger(candidate.duration_frames) ||
    !Array.isArray(candidate.layers) ||
    candidate.layers.length === 0
  ) {
    throw new SfxLayerCompositionError(SFX_LAYER_CODES.CANDIDATE_INVALID, "SFX provider candidate is invalid for layer composition");
  }
}

function compositionLayer({ candidate, layer, edit, rightsPolicy }) {
  const output = {
    layer_id: layer.layer_id,
    parent_ref: `candidate:${candidate.candidate_id}:layer:${layer.layer_id}`,
    rights_record_id: rightsForLayer(layer, rightsPolicy),
    source_start_frame: layer.start_frame,
    source_end_frame: layer.end_frame,
    start_frame: layer.start_frame,
    end_frame: layer.end_frame,
    gain_linear: layer.gain_linear,
    muted: false,
    parameters: structuredClone(layer.parameters ?? {}),
    render_key: "0".repeat(64)
  };
  applyLayerEdit(output, edit, candidate.duration_frames);
  output.render_key = layerRenderKey(candidate.candidate_id, candidate.descriptor_sha256, output);
  return output;
}

function applyLayerEdit(layer, edit, durationFrames) {
  if (Object.hasOwn(edit, "start_frame")) layer.start_frame = boundedFrame(edit.start_frame, 0, durationFrames - 1);
  if (Object.hasOwn(edit, "end_frame")) layer.end_frame = boundedFrame(edit.end_frame, layer.start_frame + 1, durationFrames);
  if (Object.hasOwn(edit, "gain_linear")) layer.gain_linear = Math.max(0, Math.min(2, Number(edit.gain_linear)));
  if (Object.hasOwn(edit, "muted")) layer.muted = edit.muted === true;
  if (edit.parameters && typeof edit.parameters === "object") {
    layer.parameters = { ...layer.parameters, ...structuredClone(edit.parameters) };
  }
  if (layer.end_frame <= layer.start_frame) layer.end_frame = Math.min(durationFrames, layer.start_frame + 1);
}

function boundedFrame(value, min, max) {
  return Math.max(min, Math.min(max, Math.trunc(value)));
}

function rightsForLayer(layer, rightsPolicy) {
  const layerRights = rightsPolicy?.layer_rights_record_ids?.[layer.layer_id];
  return layerRights ?? rightsPolicy?.default_rights_record_id ?? "rights.internal_dsp.proprietary";
}

function rightsClosure(layers, rightsPolicy = {}) {
  const ids = [...new Set(layers.map((layer) => layer.rights_record_id))].toSorted();
  const records = rightsPolicy.records ?? {};
  const blocked = ids.filter((id) => records[id]?.status !== "approved");
  return {
    status: blocked.length === 0 ? "approved" : "blocked",
    rights_record_ids: ids,
    blocked_rights_record_ids: blocked
  };
}

function layerRenderKey(candidateId, candidateDescriptorSha256, layer) {
  return sha256Canonical({
    candidate_id: candidateId,
    candidate_descriptor_sha256: candidateDescriptorSha256,
    layer: {
      layer_id: layer.layer_id,
      parent_ref: layer.parent_ref,
      rights_record_id: layer.rights_record_id,
      source_start_frame: layer.source_start_frame,
      source_end_frame: layer.source_end_frame,
      start_frame: layer.start_frame,
      end_frame: layer.end_frame,
      gain_linear: layer.gain_linear,
      muted: layer.muted,
      parameters: layer.parameters
    }
  });
}

function finalizeComposition({ schema, composition, requireApprovedRights }) {
  composition.render_fingerprint = sha256Canonical({
    source_candidate_id: composition.source_candidate_id,
    candidate_descriptor_sha256: composition.parent_hashes.candidate_descriptor_sha256,
    duration_frames: composition.duration_frames,
    channels: composition.channels,
    layer_render_keys: composition.layers.map((layer) => layer.render_key),
    rights_closure: composition.rights_closure
  });
  if (requireApprovedRights && composition.rights_closure.status !== "approved") {
    throw new SfxLayerCompositionError(SFX_LAYER_CODES.RIGHTS_BLOCKED, "SFX layer rights closure is blocked", composition.rights_closure);
  }
  const validation = validateSfxLayerComposition(schema, composition);
  if (!validation.valid) {
    throw new SfxLayerCompositionError(SFX_LAYER_CODES.COMPOSITION_INVALID, `SFX layer composition invalid: ${validation.errors.join("; ")}`, {
      errors: validation.errors,
      canonical: canonicalJson(composition)
    });
  }
  return composition;
}

function safeId(value) {
  return String(value)
    .replace(/[^a-zA-Z0-9._-]/gu, "-")
    .replace(/[._-]{2,}/gu, (match) => match[0])
    .replace(/^[._-]+|[._-]+$/gu, "")
    .slice(0, 128) || "sfx-composition";
}

async function main() {
  const [candidatePath] = process.argv.slice(2);
  if (!candidatePath) throw new Error("Usage: sfx-layer-composition <candidate.json>");
  const [schema, candidate] = await Promise.all([
    loadSfxLayerCompositionSchema(),
    readFile(candidatePath, "utf8").then(JSON.parse)
  ]);
  const composition = buildSfxLayerComposition({
    schema,
    candidate,
    rightsPolicy: {
      default_rights_record_id: "rights.internal_dsp.proprietary",
      records: { "rights.internal_dsp.proprietary": { status: "approved" } }
    }
  });
  console.log(JSON.stringify(composition, null, 2));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();
