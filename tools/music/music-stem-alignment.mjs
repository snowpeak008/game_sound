import { readFile } from "node:fs/promises";
import { pathToFileURL } from "node:url";

import Ajv2020 from "ajv/dist/2020.js";

import { canonicalJson, sha256Canonical } from "../jobs/generation-job-ledger.mjs";

export const MUSIC_STEM_ALIGNMENT_SCHEMA_VERSION = "1.0.0";

export const MUSIC_STEM_ALIGNMENT_CODES = Object.freeze({
  BPM_GRID_INVALID: "MUSIC_STEM_BPM_GRID_INVALID",
  BPM_MISMATCH: "MUSIC_STEM_BPM_MISMATCH",
  CANDIDATE_INVALID: "MUSIC_STEM_CANDIDATE_INVALID",
  DOWNBEAT_MISMATCH: "MUSIC_STEM_DOWNBEAT_MISMATCH",
  LENGTH_MISMATCH: "MUSIC_STEM_LENGTH_MISMATCH",
  MARKER_GRID_MISMATCH: "MUSIC_STEM_MARKER_GRID_MISMATCH",
  MARKER_MISMATCH: "MUSIC_STEM_MARKER_MISMATCH",
  METER_MISMATCH: "MUSIC_STEM_METER_MISMATCH",
  SAMPLE_GRID_INVALID: "MUSIC_STEM_SAMPLE_GRID_INVALID",
  SPEC_INVALID: "MUSIC_STEM_SPEC_INVALID",
  STEM_INVALID: "MUSIC_STEM_INVALID"
});

const DEFAULT_SCHEMA_URL = new URL("../../schemas/music/music-stem-alignment.v1.schema.json", import.meta.url);
const SAMPLE_RATE_HZ = 48000;

export class MusicStemAlignmentError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "MusicStemAlignmentError";
    this.code = code;
    this.details = details;
  }
}

export async function loadMusicStemAlignmentSchema(schemaUrl = DEFAULT_SCHEMA_URL) {
  return JSON.parse(await readFile(schemaUrl, "utf8"));
}

export function validateMusicStemAlignment(schema, alignment) {
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const valid = validate(alignment);
  return {
    valid,
    errors: valid ? [] : (validate.errors ?? []).map((error) => `${error.instancePath || "/"} ${error.message}`)
  };
}

export function buildMusicStemAlignment({
  schema,
  candidate,
  markerSession,
  stems,
  downbeat_frame = 0
}) {
  assertCandidate(candidate);
  assertMarkerMatchesCandidate(markerSession, candidate);
  const downbeatFrame = integerFrame(downbeat_frame, "downbeat_frame");
  const { framesPerBeat, framesPerBar } = computeGrid(candidate.bpm, candidate.time_signature);
  if (downbeatFrame >= framesPerBeat) {
    throw new MusicStemAlignmentError(MUSIC_STEM_ALIGNMENT_CODES.DOWNBEAT_MISMATCH, "Music stem downbeat must be inside the first beat", {
      downbeat_frame: downbeatFrame,
      framesPerBeat
    });
  }
  const normalizedStems = normalizeStems({ stems, candidate, downbeatFrame });
  const markerGrid = buildMarkerGrid({ markerSession, framesPerBeat, downbeatFrame });
  const alignment = {
    schema_version: MUSIC_STEM_ALIGNMENT_SCHEMA_VERSION,
    alignment_id: `music-stem-align-${sha256Canonical({
      candidate_id: candidate.candidate_id,
      descriptor_sha256: candidate.descriptor_sha256,
      marker_session_id: markerSession.session_id,
      marker_revision: markerSession.revision,
      stems: normalizedStems,
      downbeatFrame,
      framesPerBeat,
      framesPerBar
    }).slice(0, 16)}`,
    source_candidate_id: candidate.candidate_id,
    source_descriptor_sha256: candidate.descriptor_sha256,
    marker_session_id: markerSession.session_id,
    marker_revision: markerSession.revision,
    sample_rate_hz: SAMPLE_RATE_HZ,
    duration_frames: candidate.duration_frames,
    bpm: candidate.bpm,
    time_signature: candidate.time_signature,
    frames_per_beat: framesPerBeat,
    frames_per_bar: framesPerBar,
    downbeat_frame: downbeatFrame,
    stems: normalizedStems,
    marker_grid: markerGrid,
    bundle_gate: {
      status: "passed",
      can_bundle: true,
      block_reasons: []
    },
    fingerprint: "0".repeat(64)
  };
  alignment.fingerprint = sha256Canonical({ ...alignment, fingerprint: null });
  return assertAlignmentValid(schema, alignment);
}

function assertCandidate(candidate) {
  if (
    !candidate ||
    typeof candidate.candidate_id !== "string" ||
    typeof candidate.descriptor_sha256 !== "string" ||
    !/^[a-f0-9]{64}$/u.test(candidate.descriptor_sha256) ||
    candidate.channels !== 2 ||
    !Number.isSafeInteger(candidate.duration_frames) ||
    candidate.duration_frames < 1 ||
    !Number.isFinite(candidate.bpm) ||
    typeof candidate.time_signature !== "string" ||
    !Array.isArray(candidate.segments)
  ) {
    throw new MusicStemAlignmentError(MUSIC_STEM_ALIGNMENT_CODES.CANDIDATE_INVALID, "Music stem alignment requires a valid music candidate");
  }
}

function assertMarkerMatchesCandidate(markerSession, candidate) {
  if (
    !markerSession ||
    markerSession.source_candidate_id !== candidate.candidate_id ||
    markerSession.source_descriptor_sha256 !== candidate.descriptor_sha256 ||
    markerSession.duration_frames !== candidate.duration_frames ||
    markerSession.sample_rate_hz !== SAMPLE_RATE_HZ ||
    !Array.isArray(markerSession.segments)
  ) {
    throw new MusicStemAlignmentError(MUSIC_STEM_ALIGNMENT_CODES.MARKER_MISMATCH, "Music marker session must match the source candidate", {
      marker_candidate_id: markerSession?.source_candidate_id,
      candidate_id: candidate.candidate_id
    });
  }
}

function computeGrid(bpm, timeSignature) {
  const rawFramesPerBeat = (SAMPLE_RATE_HZ * 60) / bpm;
  const framesPerBeat = Math.round(rawFramesPerBeat);
  if (Math.abs(rawFramesPerBeat - framesPerBeat) > 1e-9) {
    throw new MusicStemAlignmentError(MUSIC_STEM_ALIGNMENT_CODES.BPM_GRID_INVALID, "Music BPM does not align to the 48 kHz sample grid", {
      bpm,
      rawFramesPerBeat
    });
  }
  const [beatsPerBarText] = timeSignature.split("/");
  const beatsPerBar = Number(beatsPerBarText);
  if (!Number.isSafeInteger(beatsPerBar) || beatsPerBar < 1) {
    throw new MusicStemAlignmentError(MUSIC_STEM_ALIGNMENT_CODES.METER_MISMATCH, "Music time signature is invalid", { timeSignature });
  }
  return {
    framesPerBeat,
    framesPerBar: framesPerBeat * beatsPerBar
  };
}

function normalizeStems({ stems, candidate, downbeatFrame }) {
  if (!Array.isArray(stems) || stems.length < 1 || stems.length > 16) {
    throw new MusicStemAlignmentError(MUSIC_STEM_ALIGNMENT_CODES.STEM_INVALID, "Music stem alignment requires 1-16 stems");
  }
  const seen = new Set();
  return stems.map((stem, index) => {
    const stemId = safeStemId(stem?.stem_id ?? `stem-${index + 1}`);
    if (seen.has(stemId)) {
      throw new MusicStemAlignmentError(MUSIC_STEM_ALIGNMENT_CODES.STEM_INVALID, "Music stem ids must be unique", { stem_id: stemId });
    }
    seen.add(stemId);
    assertStem(stem, stemId);
    if (stem.sample_rate_hz !== SAMPLE_RATE_HZ) {
      throw new MusicStemAlignmentError(MUSIC_STEM_ALIGNMENT_CODES.SAMPLE_GRID_INVALID, "Music stem sample rate must be 48000 Hz", {
        stem_id: stemId,
        sample_rate_hz: stem.sample_rate_hz
      });
    }
    if (stem.frame_count !== candidate.duration_frames) {
      throw new MusicStemAlignmentError(MUSIC_STEM_ALIGNMENT_CODES.LENGTH_MISMATCH, "Music stem length must match the source candidate duration", {
        stem_id: stemId,
        frame_count: stem.frame_count,
        duration_frames: candidate.duration_frames
      });
    }
    if (stem.bpm !== candidate.bpm) {
      throw new MusicStemAlignmentError(MUSIC_STEM_ALIGNMENT_CODES.BPM_MISMATCH, "Music stem BPM must match the source candidate", {
        stem_id: stemId,
        stem_bpm: stem.bpm,
        candidate_bpm: candidate.bpm
      });
    }
    if (stem.time_signature !== candidate.time_signature) {
      throw new MusicStemAlignmentError(MUSIC_STEM_ALIGNMENT_CODES.METER_MISMATCH, "Music stem time signature must match the source candidate", {
        stem_id: stemId,
        stem_time_signature: stem.time_signature,
        candidate_time_signature: candidate.time_signature
      });
    }
    if (stem.downbeat_frame !== downbeatFrame) {
      throw new MusicStemAlignmentError(MUSIC_STEM_ALIGNMENT_CODES.DOWNBEAT_MISMATCH, "Music stem downbeat must match the bundle downbeat", {
        stem_id: stemId,
        stem_downbeat_frame: stem.downbeat_frame,
        downbeat_frame: downbeatFrame
      });
    }
    return {
      stem_id: stemId,
      role: stem.role,
      source_audio_sha256: stem.source_audio_sha256,
      relative_path: normalizeRelativePath(stem.relative_path),
      sample_rate_hz: stem.sample_rate_hz,
      channels: stem.channels,
      frame_count: stem.frame_count,
      bpm: stem.bpm,
      time_signature: stem.time_signature,
      downbeat_frame: stem.downbeat_frame
    };
  });
}

function assertStem(stem, stemId) {
  if (
    !stem ||
    !["full_mix", "drums", "bass", "harmony", "melody", "pad", "fx", "other"].includes(stem.role) ||
    !/^[a-f0-9]{64}$/u.test(String(stem.source_audio_sha256 ?? "")) ||
    !Number.isSafeInteger(stem.sample_rate_hz) ||
    !Number.isSafeInteger(stem.channels) ||
    stem.channels < 1 ||
    stem.channels > 2 ||
    !Number.isSafeInteger(stem.frame_count) ||
    stem.frame_count < 1 ||
    !Number.isFinite(stem.bpm) ||
    typeof stem.time_signature !== "string" ||
    !Number.isSafeInteger(stem.downbeat_frame) ||
    stem.downbeat_frame < 0
  ) {
    throw new MusicStemAlignmentError(MUSIC_STEM_ALIGNMENT_CODES.STEM_INVALID, "Music stem metadata is invalid", { stem_id: stemId });
  }
}

function buildMarkerGrid({ markerSession, framesPerBeat, downbeatFrame }) {
  return {
    segments: markerSession.segments.map((segment) => markerGridSegment({ segment, framesPerBeat, downbeatFrame }))
  };
}

function markerGridSegment({ segment, framesPerBeat, downbeatFrame }) {
  const rangeStartBeat = beatIndex(segment.range.start_frame, framesPerBeat, downbeatFrame, `${segment.segment_id}.range.start_frame`);
  const rangeEndBeat = beatIndex(segment.range.end_frame, framesPerBeat, downbeatFrame, `${segment.segment_id}.range.end_frame`);
  beatIndex(segment.playable_range.start_frame, framesPerBeat, downbeatFrame, `${segment.segment_id}.playable_range.start_frame`);
  beatIndex(segment.playable_range.end_frame, framesPerBeat, downbeatFrame, `${segment.segment_id}.playable_range.end_frame`);
  return {
    segment_id: segment.segment_id,
    role: segment.role,
    range: structuredClone(segment.range),
    playable_range: structuredClone(segment.playable_range),
    range_start_beat: rangeStartBeat,
    range_end_beat: rangeEndBeat
  };
}

function beatIndex(frame, framesPerBeat, downbeatFrame, label) {
  const value = integerFrame(frame, label);
  const delta = value - downbeatFrame;
  if (delta < 0 || delta % framesPerBeat !== 0) {
    throw new MusicStemAlignmentError(MUSIC_STEM_ALIGNMENT_CODES.MARKER_GRID_MISMATCH, "Music marker frame must align to the beat grid", {
      label,
      frame: value,
      downbeatFrame,
      framesPerBeat
    });
  }
  return delta / framesPerBeat;
}

function integerFrame(value, label) {
  if (!Number.isSafeInteger(value) || value < 0) {
    throw new MusicStemAlignmentError(MUSIC_STEM_ALIGNMENT_CODES.SAMPLE_GRID_INVALID, `Music stem alignment ${label} must be a non-negative integer frame`, { value });
  }
  return value;
}

function normalizeRelativePath(value) {
  const output = String(value ?? "").replaceAll("\\", "/");
  if (!output || output.startsWith("/") || /^[A-Za-z]:/u.test(output) || output.split("/").includes("..") || !/^[A-Za-z0-9._/-]+$/u.test(output)) {
    throw new MusicStemAlignmentError(MUSIC_STEM_ALIGNMENT_CODES.STEM_INVALID, "Music stem relative path is invalid", {
      relative_path: value
    });
  }
  return output;
}

function safeStemId(value) {
  return String(value)
    .replace(/[^a-zA-Z0-9._-]+/gu, "-")
    .replace(/[._-]{2,}/gu, (match) => match[0])
    .replace(/^[._-]+|[._-]+$/gu, "")
    .slice(0, 96) || "stem";
}

function assertAlignmentValid(schema, alignment) {
  const validation = validateMusicStemAlignment(schema, alignment);
  if (!validation.valid) {
    throw new MusicStemAlignmentError(MUSIC_STEM_ALIGNMENT_CODES.SPEC_INVALID, `Music stem alignment spec invalid: ${validation.errors.join("; ")}`, {
      errors: validation.errors,
      canonical: canonicalJson(alignment)
    });
  }
  return alignment;
}

async function main() {
  const [requestPath] = process.argv.slice(2);
  if (!requestPath) throw new Error("Usage: music-stem-alignment <request.json>");
  const [schema, request] = await Promise.all([
    loadMusicStemAlignmentSchema(),
    readFile(requestPath, "utf8").then(JSON.parse)
  ]);
  const alignment = buildMusicStemAlignment({ schema, ...request });
  console.log(JSON.stringify(alignment, null, 2));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();
