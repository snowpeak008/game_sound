import { readFile } from "node:fs/promises";
import { pathToFileURL } from "node:url";

import Ajv2020 from "ajv/dist/2020.js";

import { canonicalJson, sha256Canonical } from "../jobs/generation-job-ledger.mjs";
import { fingerprintExportProfile } from "../export/export-profile.mjs";

export const MUSIC_GRAPH_BUNDLE_SCHEMA_VERSION = "1.0.0";
export const MUSIC_GRAPH_VERSION = "p2-019-music-graph-v1";

export const MUSIC_GRAPH_BUNDLE_CODES = Object.freeze({
  AUDIO_VARIANT_INVALID: "MUSIC_GRAPH_AUDIO_VARIANT_INVALID",
  AUDIO_VARIANT_MISMATCH: "MUSIC_GRAPH_AUDIO_VARIANT_MISMATCH",
  CANDIDATE_INVALID: "MUSIC_GRAPH_CANDIDATE_INVALID",
  EXPORT_PROFILE_INVALID: "MUSIC_GRAPH_EXPORT_PROFILE_INVALID",
  LOOP_METRICS_BLOCKED: "MUSIC_GRAPH_LOOP_METRICS_BLOCKED",
  LOOP_METRICS_MISMATCH: "MUSIC_GRAPH_LOOP_METRICS_MISMATCH",
  MUSIC_GRAPH_INVALID: "MUSIC_GRAPH_INVALID",
  STEM_ALIGNMENT_BLOCKED: "MUSIC_GRAPH_STEM_ALIGNMENT_BLOCKED",
  STEM_ALIGNMENT_MISMATCH: "MUSIC_GRAPH_STEM_ALIGNMENT_MISMATCH"
});

const DEFAULT_SCHEMA_URL = new URL("../../schemas/music/music-graph-bundle.v1.schema.json", import.meta.url);

export class MusicGraphBundleError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "MusicGraphBundleError";
    this.code = code;
    this.details = details;
  }
}

export async function loadMusicGraphBundleSchema(schemaUrl = DEFAULT_SCHEMA_URL) {
  return JSON.parse(await readFile(schemaUrl, "utf8"));
}

export function validateMusicGraphBundle(schema, bundle) {
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const valid = validate(bundle);
  return {
    valid,
    errors: valid ? [] : (validate.errors ?? []).map((error) => `${error.instancePath || "/"} ${error.message}`)
  };
}

export function buildMusicGraphBundle({
  schema,
  candidate,
  markerSession,
  loopMetricsReport,
  stemAlignment,
  exportProfile,
  audioVariants,
  created_at = new Date().toISOString()
}) {
  assertCandidate(candidate);
  assertExportProfile(exportProfile);
  assertLoopMetrics({ loopMetricsReport, candidate, markerSession });
  assertStemAlignment({ stemAlignment, candidate, markerSession });
  const variants = normalizeAudioVariants(audioVariants, candidate.duration_frames);
  const reference = assertPcmVorbisConsistency(variants);
  const bundle = {
    schema_version: MUSIC_GRAPH_BUNDLE_SCHEMA_VERSION,
    bundle_id: `music-graph-${sha256Canonical({
      candidate_id: candidate.candidate_id,
      descriptor_sha256: candidate.descriptor_sha256,
      export_profile: fingerprintExportProfile(exportProfile),
      loop_metrics_report_id: loopMetricsReport.report_id,
      stem_alignment_id: stemAlignment.alignment_id,
      audio_variants: variants
    }).slice(0, 16)}`,
    created_at,
    source_candidate_id: candidate.candidate_id,
    source_descriptor_sha256: candidate.descriptor_sha256,
    export_profile: {
      profile_id: exportProfile.profile_id,
      fingerprint: fingerprintExportProfile(exportProfile),
      content_kind: "bgm",
      unity_import: {
        compression_format: exportProfile.unity_import.compression_format,
        load_type: exportProfile.unity_import.load_type,
        loop: exportProfile.unity_import.loop,
        quality: exportProfile.unity_import.quality
      }
    },
    audio_metadata: {
      sample_rate_hz: reference.sample_rate_hz,
      channels: reference.channels,
      frame_count: reference.frame_count,
      metadata_consistent: true,
      pcm_variant_id: reference.pcm.variant_id,
      vorbis_variant_id: reference.vorbis.variant_id
    },
    audio_variants: variants,
    music_graph: {
      graph_version: MUSIC_GRAPH_VERSION,
      sample_rate_hz: 48000,
      duration_frames: candidate.duration_frames,
      bpm: candidate.bpm,
      time_signature: candidate.time_signature,
      frames_per_beat: stemAlignment.frames_per_beat,
      frames_per_bar: stemAlignment.frames_per_bar,
      downbeat_frame: stemAlignment.downbeat_frame,
      nodes: markerSession.segments.map((segment) => ({
        node_id: segment.segment_id,
        role: segment.role,
        range: structuredClone(segment.range),
        playable_range: structuredClone(segment.playable_range)
      })),
      edges: graphEdgesForSegments(markerSession.segments),
      stems: stemAlignment.stems.map((stem) => ({
        stem_id: stem.stem_id,
        role: stem.role,
        relative_path: stem.relative_path,
        source_audio_sha256: stem.source_audio_sha256
      })),
      loop_metrics_report_id: loopMetricsReport.report_id,
      stem_alignment_id: stemAlignment.alignment_id
    },
    quality_gate: {
      loop_metrics_passed: true,
      stem_alignment_passed: true,
      mg003_required: true,
      human_approved: false,
      can_replace_listening_review: false
    },
    runtime_scope: {
      unity_runtime_status: "not_implemented",
      runtime_phase: "phase4_pending",
      notes: ["MusicGraph runtime playback is explicitly deferred to Phase 4."]
    },
    fingerprint: "0".repeat(64)
  };
  bundle.fingerprint = sha256Canonical({ ...bundle, fingerprint: null });
  return assertBundleValid(schema, bundle);
}

function assertCandidate(candidate) {
  if (
    !candidate ||
    typeof candidate.candidate_id !== "string" ||
    !/^[a-f0-9]{64}$/u.test(String(candidate.descriptor_sha256 ?? "")) ||
    !Number.isSafeInteger(candidate.duration_frames) ||
    candidate.duration_frames < 1 ||
    candidate.channels !== 2 ||
    !Number.isFinite(candidate.bpm) ||
    typeof candidate.time_signature !== "string" ||
    !Array.isArray(candidate.segments)
  ) {
    throw new MusicGraphBundleError(MUSIC_GRAPH_BUNDLE_CODES.CANDIDATE_INVALID, "MusicGraph bundle requires a valid music candidate");
  }
}

function assertExportProfile(exportProfile) {
  if (
    !exportProfile ||
    exportProfile.schema_version !== "1.0.0" ||
    exportProfile.content_kind !== "bgm" ||
    exportProfile.audio?.sample_rate_hz !== 48000 ||
    exportProfile.audio?.channels !== "stereo" ||
    !["pcm", "vorbis"].includes(exportProfile.unity_import?.compression_format)
  ) {
    throw new MusicGraphBundleError(MUSIC_GRAPH_BUNDLE_CODES.EXPORT_PROFILE_INVALID, "MusicGraph bundle requires a BGM ExportProfile");
  }
}

function assertLoopMetrics({ loopMetricsReport, candidate, markerSession }) {
  if (
    !loopMetricsReport ||
    loopMetricsReport.marker?.source_candidate_id !== candidate.candidate_id ||
    loopMetricsReport.marker?.source_descriptor_sha256 !== candidate.descriptor_sha256 ||
    loopMetricsReport.marker?.session_id !== markerSession.session_id
  ) {
    throw new MusicGraphBundleError(MUSIC_GRAPH_BUNDLE_CODES.LOOP_METRICS_MISMATCH, "Music loop metrics report does not match candidate marker session");
  }
  if (
    loopMetricsReport.quality_gate?.machine_metrics_passed !== true ||
    loopMetricsReport.quality_gate?.mg003_required !== true ||
    loopMetricsReport.quality_gate?.human_approved !== false
  ) {
    throw new MusicGraphBundleError(MUSIC_GRAPH_BUNDLE_CODES.LOOP_METRICS_BLOCKED, "MusicGraph bundle requires passed loop metrics while preserving MG-003", {
      report_id: loopMetricsReport.report_id
    });
  }
}

function assertStemAlignment({ stemAlignment, candidate, markerSession }) {
  if (
    !stemAlignment ||
    stemAlignment.source_candidate_id !== candidate.candidate_id ||
    stemAlignment.source_descriptor_sha256 !== candidate.descriptor_sha256 ||
    stemAlignment.marker_session_id !== markerSession.session_id ||
    stemAlignment.marker_revision !== markerSession.revision
  ) {
    throw new MusicGraphBundleError(MUSIC_GRAPH_BUNDLE_CODES.STEM_ALIGNMENT_MISMATCH, "Music stem alignment does not match candidate marker session");
  }
  if (stemAlignment.bundle_gate?.can_bundle !== true || stemAlignment.bundle_gate?.status !== "passed") {
    throw new MusicGraphBundleError(MUSIC_GRAPH_BUNDLE_CODES.STEM_ALIGNMENT_BLOCKED, "MusicGraph bundle requires a passed stem alignment", {
      alignment_id: stemAlignment.alignment_id
    });
  }
}

function normalizeAudioVariants(audioVariants, durationFrames) {
  if (!Array.isArray(audioVariants) || audioVariants.length < 2 || audioVariants.length > 8) {
    throw new MusicGraphBundleError(MUSIC_GRAPH_BUNDLE_CODES.AUDIO_VARIANT_INVALID, "MusicGraph bundle requires 2-8 audio variants");
  }
  const seen = new Set();
  return audioVariants.map((variant) => {
    assertAudioVariantShape(variant);
    const variantId = safeId(variant.variant_id);
    if (seen.has(variantId)) {
      throw new MusicGraphBundleError(MUSIC_GRAPH_BUNDLE_CODES.AUDIO_VARIANT_INVALID, "MusicGraph audio variant ids must be unique", { variant_id: variantId });
    }
    seen.add(variantId);
    if (variant.frame_count !== durationFrames) {
      throw new MusicGraphBundleError(MUSIC_GRAPH_BUNDLE_CODES.AUDIO_VARIANT_MISMATCH, "MusicGraph audio variant frame_count must match candidate duration", {
        variant_id: variantId,
        frame_count: variant.frame_count,
        durationFrames
      });
    }
    return {
      variant_id: variantId,
      format: variant.format,
      relative_path: normalizeRelativePath(variant.relative_path),
      sha256: String(variant.sha256).toLowerCase(),
      bytes: variant.bytes,
      codec: variant.codec,
      sample_rate_hz: variant.sample_rate_hz,
      channels: variant.channels,
      frame_count: variant.frame_count,
      bit_depth: variant.bit_depth ?? null,
      bitrate_kbps: variant.bitrate_kbps ?? null
    };
  });
}

function assertAudioVariantShape(variant) {
  if (
    !variant ||
    !["pcm", "vorbis"].includes(variant.format) ||
    !/^[a-f0-9]{64}$/u.test(String(variant.sha256 ?? "")) ||
    !Number.isSafeInteger(variant.bytes) ||
    variant.bytes < 1 ||
    variant.sample_rate_hz !== 48000 ||
    ![1, 2].includes(variant.channels) ||
    !Number.isSafeInteger(variant.frame_count) ||
    variant.frame_count < 1
  ) {
    throw new MusicGraphBundleError(MUSIC_GRAPH_BUNDLE_CODES.AUDIO_VARIANT_INVALID, "MusicGraph audio variant metadata is invalid");
  }
  if (variant.format === "pcm" && (variant.codec !== "pcm_s24le" || variant.bit_depth !== 24 || variant.bitrate_kbps !== null)) {
    throw new MusicGraphBundleError(MUSIC_GRAPH_BUNDLE_CODES.AUDIO_VARIANT_INVALID, "MusicGraph PCM variant metadata is invalid");
  }
  if (variant.format === "vorbis" && (variant.codec !== "vorbis" || variant.bit_depth !== null || !Number.isSafeInteger(variant.bitrate_kbps))) {
    throw new MusicGraphBundleError(MUSIC_GRAPH_BUNDLE_CODES.AUDIO_VARIANT_INVALID, "MusicGraph Vorbis variant metadata is invalid");
  }
}

function assertPcmVorbisConsistency(variants) {
  const pcm = variants.find((variant) => variant.format === "pcm");
  const vorbis = variants.find((variant) => variant.format === "vorbis");
  if (!pcm || !vorbis) {
    throw new MusicGraphBundleError(MUSIC_GRAPH_BUNDLE_CODES.AUDIO_VARIANT_MISMATCH, "MusicGraph bundle requires both PCM and Vorbis fixture metadata");
  }
  for (const field of ["sample_rate_hz", "channels", "frame_count"]) {
    if (pcm[field] !== vorbis[field]) {
      throw new MusicGraphBundleError(MUSIC_GRAPH_BUNDLE_CODES.AUDIO_VARIANT_MISMATCH, `MusicGraph PCM/Vorbis metadata mismatch: ${field}`, {
        field,
        pcm: pcm[field],
        vorbis: vorbis[field]
      });
    }
  }
  return {
    sample_rate_hz: pcm.sample_rate_hz,
    channels: pcm.channels,
    frame_count: pcm.frame_count,
    pcm,
    vorbis
  };
}

function graphEdgesForSegments(segments) {
  const ordered = [...segments].sort((left, right) => left.range.start_frame - right.range.start_frame);
  const edges = [];
  for (let index = 0; index < ordered.length - 1; index += 1) {
    edges.push({ from: ordered[index].segment_id, to: ordered[index + 1].segment_id, edge_type: "sequence" });
  }
  const loop = ordered.find((segment) => segment.role === "loop");
  if (loop) edges.push({ from: loop.segment_id, to: loop.segment_id, edge_type: "loop" });
  return edges;
}

function normalizeRelativePath(value) {
  const output = String(value ?? "").replaceAll("\\", "/");
  if (!output || output.startsWith("/") || /^[A-Za-z]:/u.test(output) || output.split("/").includes("..") || !/^[A-Za-z0-9._/-]+$/u.test(output)) {
    throw new MusicGraphBundleError(MUSIC_GRAPH_BUNDLE_CODES.AUDIO_VARIANT_INVALID, "MusicGraph audio variant path is invalid", {
      relative_path: value
    });
  }
  return output;
}

function safeId(value) {
  return String(value)
    .replace(/[^a-zA-Z0-9._-]+/gu, "-")
    .replace(/[._-]{2,}/gu, (match) => match[0])
    .replace(/^[._-]+|[._-]+$/gu, "")
    .slice(0, 96) || "variant";
}

function assertBundleValid(schema, bundle) {
  const validation = validateMusicGraphBundle(schema, bundle);
  if (!validation.valid) {
    throw new MusicGraphBundleError(MUSIC_GRAPH_BUNDLE_CODES.MUSIC_GRAPH_INVALID, `MusicGraph bundle invalid: ${validation.errors.join("; ")}`, {
      errors: validation.errors,
      canonical: canonicalJson(bundle)
    });
  }
  return bundle;
}

async function main() {
  const [requestPath] = process.argv.slice(2);
  if (!requestPath) throw new Error("Usage: music-graph-bundle <request.json>");
  const [schema, request] = await Promise.all([
    loadMusicGraphBundleSchema(),
    readFile(requestPath, "utf8").then(JSON.parse)
  ]);
  const bundle = buildMusicGraphBundle({ schema, ...request });
  console.log(JSON.stringify(bundle, null, 2));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();
