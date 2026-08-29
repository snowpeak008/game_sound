import { readFile } from "node:fs/promises";
import { pathToFileURL } from "node:url";

import Ajv2020 from "ajv/dist/2020.js";

import { canonicalJson, sha256Canonical } from "../jobs/generation-job-ledger.mjs";

export const MUSIC_MARKER_SESSION_SCHEMA_VERSION = "1.0.0";

export const MUSIC_MARKER_CODES = Object.freeze({
  CANDIDATE_INVALID: "MUSIC_MARKER_CANDIDATE_INVALID",
  EDIT_INVALID: "MUSIC_MARKER_EDIT_INVALID",
  REVISION_STALE: "MUSIC_MARKER_REVISION_STALE",
  SEGMENT_NOT_FOUND: "MUSIC_MARKER_SEGMENT_NOT_FOUND",
  SESSION_INVALID: "MUSIC_MARKER_SESSION_INVALID",
  UNDO_EMPTY: "MUSIC_MARKER_UNDO_EMPTY"
});

const DEFAULT_SCHEMA_URL = new URL("../../schemas/music/music-marker-session.v1.schema.json", import.meta.url);

export class MusicMarkerEditorError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "MusicMarkerEditorError";
    this.code = code;
    this.details = details;
  }
}

export async function loadMusicMarkerSessionSchema(schemaUrl = DEFAULT_SCHEMA_URL) {
  return JSON.parse(await readFile(schemaUrl, "utf8"));
}

export function validateMusicMarkerSession(schema, session) {
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const valid = validate(session);
  return {
    valid,
    errors: valid ? [] : (validate.errors ?? []).map((error) => `${error.instancePath || "/"} ${error.message}`)
  };
}

export function createMusicMarkerSession({ schema, candidate }) {
  assertCandidate(candidate);
  const session = {
    schema_version: MUSIC_MARKER_SESSION_SCHEMA_VERSION,
    session_id: `music-markers-${sha256Canonical({
      candidate_id: candidate.candidate_id,
      descriptor_sha256: candidate.descriptor_sha256,
      segments: candidate.segments
    }).slice(0, 16)}`,
    revision: 1,
    source_candidate_id: candidate.candidate_id,
    source_descriptor_sha256: candidate.descriptor_sha256,
    duration_frames: candidate.duration_frames,
    sample_rate_hz: 48000,
    structure: candidate.structure,
    segments: structuredClone(candidate.segments),
    history: []
  };
  assertSegments(session.segments, session.duration_frames, session.structure);
  return assertSessionValid(schema, session);
}

export function editMusicMarkers({ schema, session, base_revision, segmentEdits, now = () => new Date() }) {
  if (base_revision !== session.revision) {
    throw new MusicMarkerEditorError(MUSIC_MARKER_CODES.REVISION_STALE, "Music marker edit base revision is stale", {
      base_revision,
      current_revision: session.revision
    });
  }
  if (!Array.isArray(segmentEdits) || segmentEdits.length === 0) {
    throw new MusicMarkerEditorError(MUSIC_MARKER_CODES.EDIT_INVALID, "Music marker edit requires segment edits");
  }
  const output = structuredClone(session);
  const previousSegments = structuredClone(output.segments);
  for (const edit of segmentEdits) {
    const segment = output.segments.find((item) => item.segment_id === edit.segment_id);
    if (!segment) throw new MusicMarkerEditorError(MUSIC_MARKER_CODES.SEGMENT_NOT_FOUND, `Music segment not found: ${edit.segment_id}`);
    applySegmentEdit(segment, edit);
  }
  assertSegments(output.segments, output.duration_frames, output.structure);
  output.history.push({
    revision: output.revision,
    edit_id: `marker-edit-${sha256Canonical({ revision: output.revision, segmentEdits, previousSegments }).slice(0, 16)}`,
    operation: "edit_segments",
    previous_segments: previousSegments,
    created_at: now().toISOString()
  });
  output.revision += 1;
  return assertSessionValid(schema, output);
}

export function undoMusicMarkerEdit({ schema, session, now = () => new Date() }) {
  const last = session.history.at(-1);
  if (!last) throw new MusicMarkerEditorError(MUSIC_MARKER_CODES.UNDO_EMPTY, "Music marker edit history is empty");
  const output = structuredClone(session);
  const currentSegments = structuredClone(output.segments);
  output.segments = structuredClone(last.previous_segments);
  output.history.pop();
  output.history.push({
    revision: output.revision,
    edit_id: `marker-edit-${sha256Canonical({ revision: output.revision, operation: "undo", currentSegments }).slice(0, 16)}`,
    operation: "undo",
    previous_segments: currentSegments,
    created_at: now().toISOString()
  });
  output.revision += 1;
  assertSegments(output.segments, output.duration_frames, output.structure);
  return assertSessionValid(schema, output);
}

function assertCandidate(candidate) {
  if (
    !candidate ||
    typeof candidate.candidate_id !== "string" ||
    typeof candidate.descriptor_sha256 !== "string" ||
    candidate.channels !== 2 ||
    !Number.isSafeInteger(candidate.duration_frames) ||
    !Array.isArray(candidate.segments) ||
    candidate.segments.length === 0
  ) {
    throw new MusicMarkerEditorError(MUSIC_MARKER_CODES.CANDIDATE_INVALID, "Music marker session requires a valid music candidate");
  }
}

function applySegmentEdit(segment, edit) {
  if (Object.hasOwn(edit, "start_frame")) segment.range.start_frame = integerFrame(edit.start_frame, "start_frame");
  if (Object.hasOwn(edit, "end_frame")) segment.range.end_frame = integerFrame(edit.end_frame, "end_frame");
  if (Object.hasOwn(edit, "handle_in_frames")) segment.handle_in_frames = integerFrame(edit.handle_in_frames, "handle_in_frames");
  if (Object.hasOwn(edit, "handle_out_frames")) segment.handle_out_frames = integerFrame(edit.handle_out_frames, "handle_out_frames");
  segment.playable_range = {
    start_frame: segment.range.start_frame + segment.handle_in_frames,
    end_frame: segment.range.end_frame - segment.handle_out_frames
  };
}

function integerFrame(value, label) {
  if (!Number.isSafeInteger(value) || value < 0) {
    throw new MusicMarkerEditorError(MUSIC_MARKER_CODES.EDIT_INVALID, `Music marker ${label} must be a non-negative integer frame`, { value });
  }
  return value;
}

function assertSegments(segments, durationFrames, structure) {
  const sorted = [...segments].sort((left, right) => left.range.start_frame - right.range.start_frame || left.range.end_frame - right.range.end_frame);
  const expectedRoles = expectedRolesForStructure(structure);
  const roles = sorted.map((segment) => segment.role);
  if (roles.join(",") !== expectedRoles.join(",")) {
    throw new MusicMarkerEditorError(MUSIC_MARKER_CODES.EDIT_INVALID, "Music marker roles do not match structure", { structure, roles, expectedRoles });
  }
  let previousEnd = 0;
  for (const segment of sorted) {
    const { range, playable_range: playable } = segment;
    if (range.start_frame < 0 || range.end_frame > durationFrames || range.end_frame <= range.start_frame) {
      throw new MusicMarkerEditorError(MUSIC_MARKER_CODES.EDIT_INVALID, "Music segment range is invalid", { segment, durationFrames });
    }
    if (range.start_frame < previousEnd) {
      throw new MusicMarkerEditorError(MUSIC_MARKER_CODES.EDIT_INVALID, "Music segments must not overlap", { segment });
    }
    if (
      playable.start_frame !== range.start_frame + segment.handle_in_frames ||
      playable.end_frame !== range.end_frame - segment.handle_out_frames ||
      playable.end_frame <= playable.start_frame ||
      playable.start_frame < range.start_frame ||
      playable.end_frame > range.end_frame
    ) {
      throw new MusicMarkerEditorError(MUSIC_MARKER_CODES.EDIT_INVALID, "Music segment playable range or handles are invalid", { segment });
    }
    previousEnd = range.end_frame;
  }
}

function expectedRolesForStructure(structure) {
  if (structure === "intro_loop_outro") return ["intro", "loop", "outro"];
  if (structure === "seamless_loop") return ["loop"];
  return ["full"];
}

function assertSessionValid(schema, session) {
  const validation = validateMusicMarkerSession(schema, session);
  if (!validation.valid) {
    throw new MusicMarkerEditorError(MUSIC_MARKER_CODES.SESSION_INVALID, `Music marker session invalid: ${validation.errors.join("; ")}`, {
      errors: validation.errors,
      canonical: canonicalJson(session)
    });
  }
  return session;
}

async function main() {
  const [candidatePath] = process.argv.slice(2);
  if (!candidatePath) throw new Error("Usage: music-marker-editor <candidate.json>");
  const [schema, candidate] = await Promise.all([
    loadMusicMarkerSessionSchema(),
    readFile(candidatePath, "utf8").then(JSON.parse)
  ]);
  const session = createMusicMarkerSession({ schema, candidate });
  console.log(JSON.stringify(session, null, 2));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();
