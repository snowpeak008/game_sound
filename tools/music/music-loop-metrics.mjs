import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { isAbsolute, relative, resolve } from "node:path";
import { pathToFileURL } from "node:url";

import Ajv2020 from "ajv/dist/2020.js";

import { canonicalJson, sha256Canonical } from "../jobs/generation-job-ledger.mjs";

export const MUSIC_LOOP_METRICS_SCHEMA_VERSION = "1.0.0";
export const MUSIC_LOOP_METRICS_ALGORITHM_VERSION = "p2-017-loop-metrics-v1";

export const MUSIC_LOOP_METRICS_CODES = Object.freeze({
  AUDIO_INVALID: "MUSIC_LOOP_AUDIO_INVALID",
  LOOP_NOT_FOUND: "MUSIC_LOOP_NOT_FOUND",
  MARKER_INVALID: "MUSIC_LOOP_MARKER_INVALID",
  PATH_INVALID: "MUSIC_LOOP_PATH_INVALID",
  RANGE_INVALID: "MUSIC_LOOP_RANGE_INVALID",
  REPORT_INVALID: "MUSIC_LOOP_REPORT_INVALID",
  WINDOW_INVALID: "MUSIC_LOOP_WINDOW_INVALID"
});

export const DEFAULT_LOOP_THRESHOLDS = Object.freeze({
  waveform_rms_delta_max: 0.015,
  waveform_peak_delta_max: 0.08,
  energy_delta_db_max: 1.5,
  spectral_flux_max: 0.03,
  spectral_centroid_delta_hz_max: 250
});

const DEFAULT_SCHEMA_URL = new URL("../../schemas/music/music-loop-metrics-report.v1.schema.json", import.meta.url);

export class MusicLoopMetricsError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "MusicLoopMetricsError";
    this.code = code;
    this.details = details;
  }
}

export async function loadMusicLoopMetricsReportSchema(schemaUrl = DEFAULT_SCHEMA_URL) {
  return JSON.parse(await readFile(schemaUrl, "utf8"));
}

export function validateMusicLoopMetricsReport(schema, report) {
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const valid = validate(report);
  return {
    valid,
    errors: valid ? [] : (validate.errors ?? []).map((error) => `${error.instancePath || "/"} ${error.message}`)
  };
}

export async function analyzeMusicLoopMetrics({
  schema,
  sourcePath,
  markerSession,
  projectRoot = null,
  window_frames = 2048,
  spectral_bins = 32,
  thresholds = DEFAULT_LOOP_THRESHOLDS,
  now = () => new Date()
}) {
  if (!schema || !sourcePath || !markerSession) {
    throw new MusicLoopMetricsError(MUSIC_LOOP_METRICS_CODES.MARKER_INVALID, "Music loop metrics require schema, sourcePath and markerSession");
  }
  const normalizedPath = resolve(sourcePath);
  const normalizedRoot = projectRoot ? resolve(projectRoot) : null;
  if (normalizedRoot) assertInside(normalizedRoot, normalizedPath);

  const sourceBytes = await readFile(normalizedPath);
  const sourceAudioSha256 = sha256Bytes(sourceBytes);
  const audio = decodeWav(sourceBytes);
  const loop = selectLoopSegment(markerSession);
  assertMarkerCompatible(markerSession, loop, audio.frame_count);

  const windowFrames = normalizeWindowFrames(window_frames, loop.playable_range.end_frame - loop.playable_range.start_frame);
  const spectralBins = normalizeSpectralBins(spectral_bins, windowFrames);
  const headStartFrame = loop.playable_range.start_frame;
  const tailStartFrame = loop.playable_range.end_frame - windowFrames;
  const head = extractMonoWindow(audio, headStartFrame, windowFrames);
  const tail = extractMonoWindow(audio, tailStartFrame, windowFrames);
  const metrics = computeMetrics({ head, tail, sampleRateHz: audio.sample_rate_hz, spectralBins });
  const normalizedThresholds = normalizeThresholds(thresholds);
  const machineMetricsPassed = passesThresholds(metrics, normalizedThresholds);

  const report = {
    schema_version: MUSIC_LOOP_METRICS_SCHEMA_VERSION,
    report_id: `music-loop-metrics-${sha256Canonical({
      algorithm_version: MUSIC_LOOP_METRICS_ALGORITHM_VERSION,
      sourceAudioSha256,
      marker_session_id: markerSession.session_id,
      marker_revision: markerSession.revision,
      loop,
      windowFrames,
      spectralBins
    }).slice(0, 16)}`,
    algorithm_version: MUSIC_LOOP_METRICS_ALGORITHM_VERSION,
    generated_at: now().toISOString(),
    source: {
      audio_sha256: sourceAudioSha256,
      relative_path: normalizedRoot ? toPosixRelative(normalizedRoot, normalizedPath) : normalizedPath.replaceAll("\\", "/"),
      container: "wav",
      codec: audio.codec,
      sample_rate_hz: audio.sample_rate_hz,
      channels: audio.channels,
      bits_per_sample: audio.bits_per_sample,
      frame_count: audio.frame_count
    },
    marker: {
      session_id: markerSession.session_id,
      revision: markerSession.revision,
      source_candidate_id: markerSession.source_candidate_id,
      source_descriptor_sha256: markerSession.source_descriptor_sha256,
      structure: markerSession.structure,
      segment_id: loop.segment_id,
      range: structuredClone(loop.range),
      playable_range: structuredClone(loop.playable_range),
      handle_in_frames: loop.handle_in_frames,
      handle_out_frames: loop.handle_out_frames
    },
    analysis_window: {
      window_frames: windowFrames,
      head_start_frame: headStartFrame,
      tail_start_frame: tailStartFrame,
      spectral_bins: spectralBins
    },
    metrics,
    thresholds: normalizedThresholds,
    classification: machineMetricsPassed ? "likely_seamless" : "likely_bad",
    quality_gate: {
      machine_metrics_passed: machineMetricsPassed,
      mg003_required: true,
      can_replace_listening_review: false,
      human_approved: false
    },
    fingerprint: "0".repeat(64)
  };
  report.fingerprint = sha256Canonical({ ...report, fingerprint: null });
  return assertReportValid(schema, report);
}

function assertMarkerCompatible(markerSession, loop, audioFrameCount) {
  if (
    markerSession.sample_rate_hz !== 48000 ||
    !Number.isSafeInteger(markerSession.duration_frames) ||
    markerSession.duration_frames < 1 ||
    markerSession.duration_frames > audioFrameCount
  ) {
    throw new MusicLoopMetricsError(MUSIC_LOOP_METRICS_CODES.MARKER_INVALID, "Music marker session is incompatible with source audio", {
      session_duration_frames: markerSession.duration_frames,
      audioFrameCount
    });
  }
  const playable = loop.playable_range;
  if (
    !Number.isSafeInteger(playable.start_frame) ||
    !Number.isSafeInteger(playable.end_frame) ||
    playable.start_frame < 0 ||
    playable.end_frame > markerSession.duration_frames ||
    playable.end_frame <= playable.start_frame
  ) {
    throw new MusicLoopMetricsError(MUSIC_LOOP_METRICS_CODES.RANGE_INVALID, "Music loop playable range is invalid", { playable });
  }
}

function selectLoopSegment(markerSession) {
  if (!markerSession || !Array.isArray(markerSession.segments)) {
    throw new MusicLoopMetricsError(MUSIC_LOOP_METRICS_CODES.MARKER_INVALID, "Music loop metrics require marker session segments");
  }
  const loop = markerSession.segments.find((segment) => segment.role === "loop");
  if (!loop) throw new MusicLoopMetricsError(MUSIC_LOOP_METRICS_CODES.LOOP_NOT_FOUND, "Music marker session has no loop segment");
  return loop;
}

function normalizeWindowFrames(value, loopLengthFrames) {
  const windowFrames = Number(value);
  if (!Number.isSafeInteger(windowFrames) || windowFrames < 32) {
    throw new MusicLoopMetricsError(MUSIC_LOOP_METRICS_CODES.WINDOW_INVALID, "Music loop metrics window_frames must be an integer >= 32", { value });
  }
  if (windowFrames * 2 > loopLengthFrames) {
    throw new MusicLoopMetricsError(MUSIC_LOOP_METRICS_CODES.WINDOW_INVALID, "Music loop metrics window must fit twice inside the playable loop", {
      windowFrames,
      loopLengthFrames
    });
  }
  return windowFrames;
}

function normalizeSpectralBins(value, windowFrames) {
  const spectralBins = Number(value);
  if (!Number.isSafeInteger(spectralBins) || spectralBins < 4 || spectralBins > 128 || spectralBins >= windowFrames / 2) {
    throw new MusicLoopMetricsError(MUSIC_LOOP_METRICS_CODES.WINDOW_INVALID, "Music loop metrics spectral_bins are invalid", {
      spectralBins,
      windowFrames
    });
  }
  return spectralBins;
}

function normalizeThresholds(thresholds) {
  const normalized = {};
  for (const [key, fallback] of Object.entries(DEFAULT_LOOP_THRESHOLDS)) {
    const value = Number(thresholds?.[key] ?? fallback);
    if (!Number.isFinite(value) || value < 0) {
      throw new MusicLoopMetricsError(MUSIC_LOOP_METRICS_CODES.WINDOW_INVALID, `Music loop metrics threshold is invalid: ${key}`, { value });
    }
    normalized[key] = value;
  }
  return normalized;
}

function computeMetrics({ head, tail, sampleRateHz, spectralBins }) {
  let sumSquares = 0;
  let peak = 0;
  for (let index = 0; index < head.length; index += 1) {
    const diff = tail[index] - head[index];
    sumSquares += diff * diff;
    peak = Math.max(peak, Math.abs(diff));
  }
  const waveformRms = Math.sqrt(sumSquares / head.length);
  const headRms = rms(head);
  const tailRms = rms(tail);
  const headSpectrum = spectrum(head, spectralBins, sampleRateHz);
  const tailSpectrum = spectrum(tail, spectralBins, sampleRateHz);
  return {
    waveform_rms_delta: roundMetric(waveformRms),
    waveform_peak_delta: roundMetric(peak),
    head_rms_dbfs: linearToDbfs(headRms),
    tail_rms_dbfs: linearToDbfs(tailRms),
    energy_delta_db: roundDb(Math.abs(linearToDbfs(headRms) - linearToDbfs(tailRms))),
    spectral_flux: spectralFlux(headSpectrum.normalized, tailSpectrum.normalized),
    head_spectral_centroid_hz: roundMetric(headSpectrum.centroid_hz),
    tail_spectral_centroid_hz: roundMetric(tailSpectrum.centroid_hz),
    spectral_centroid_delta_hz: roundMetric(Math.abs(headSpectrum.centroid_hz - tailSpectrum.centroid_hz))
  };
}

function passesThresholds(metrics, thresholds) {
  return (
    metrics.waveform_rms_delta <= thresholds.waveform_rms_delta_max &&
    metrics.waveform_peak_delta <= thresholds.waveform_peak_delta_max &&
    metrics.energy_delta_db <= thresholds.energy_delta_db_max &&
    metrics.spectral_flux <= thresholds.spectral_flux_max &&
    metrics.spectral_centroid_delta_hz <= thresholds.spectral_centroid_delta_hz_max
  );
}

function extractMonoWindow(audio, startFrame, frameCount) {
  const output = new Float64Array(frameCount);
  for (let frame = 0; frame < frameCount; frame += 1) {
    let sum = 0;
    const sourceOffset = (startFrame + frame) * audio.channels;
    for (let channel = 0; channel < audio.channels; channel += 1) sum += audio.samples[sourceOffset + channel];
    output[frame] = sum / audio.channels;
  }
  return output;
}

function rms(samples) {
  let sumSquares = 0;
  for (const sample of samples) sumSquares += sample * sample;
  return Math.sqrt(sumSquares / samples.length);
}

function spectrum(samples, bins, sampleRateHz) {
  const magnitudes = [];
  const n = samples.length;
  for (let bin = 1; bin <= bins; bin += 1) {
    let real = 0;
    let imaginary = 0;
    for (let index = 0; index < n; index += 1) {
      const windowed = samples[index] * hann(index, n);
      const phase = (-2 * Math.PI * bin * index) / n;
      real += windowed * Math.cos(phase);
      imaginary += windowed * Math.sin(phase);
    }
    magnitudes.push(Math.sqrt(real * real + imaginary * imaginary) / n);
  }
  const total = magnitudes.reduce((sum, value) => sum + value, 0);
  const binHz = sampleRateHz / n;
  const centroid = total <= 0 ? 0 : magnitudes.reduce((sum, value, index) => sum + value * (index + 1) * binHz, 0) / total;
  return {
    normalized: total <= 0 ? magnitudes.map(() => 0) : magnitudes.map((value) => value / total),
    centroid_hz: centroid
  };
}

function spectralFlux(left, right) {
  let sumSquares = 0;
  for (let index = 0; index < left.length; index += 1) {
    const diff = right[index] - left[index];
    sumSquares += diff * diff;
  }
  return roundMetric(Math.sqrt(sumSquares / left.length));
}

function hann(index, length) {
  if (length <= 1) return 1;
  return 0.5 * (1 - Math.cos((2 * Math.PI * index) / (length - 1)));
}

function decodeWav(buffer) {
  if (buffer.length < 44 || buffer.toString("ascii", 0, 4) !== "RIFF" || buffer.toString("ascii", 8, 12) !== "WAVE") {
    throw new MusicLoopMetricsError(MUSIC_LOOP_METRICS_CODES.AUDIO_INVALID, "Music loop metrics input is not a RIFF/WAVE file");
  }
  let offset = 12;
  let format = null;
  let dataStart = null;
  let dataBytes = null;
  while (offset + 8 <= buffer.length) {
    const chunkId = buffer.toString("ascii", offset, offset + 4);
    const chunkSize = buffer.readUInt32LE(offset + 4);
    const chunkStart = offset + 8;
    const chunkEnd = chunkStart + chunkSize;
    if (chunkEnd > buffer.length) {
      throw new MusicLoopMetricsError(MUSIC_LOOP_METRICS_CODES.AUDIO_INVALID, "Music loop metrics WAV chunk exceeds file length", { chunkId });
    }
    if (chunkId === "fmt ") {
      if (chunkSize < 16) throw new MusicLoopMetricsError(MUSIC_LOOP_METRICS_CODES.AUDIO_INVALID, "Music loop metrics WAV fmt chunk is too small");
      format = {
        audio_format: buffer.readUInt16LE(chunkStart),
        channels: buffer.readUInt16LE(chunkStart + 2),
        sample_rate_hz: buffer.readUInt32LE(chunkStart + 4),
        block_align: buffer.readUInt16LE(chunkStart + 12),
        bits_per_sample: buffer.readUInt16LE(chunkStart + 14)
      };
    } else if (chunkId === "data") {
      dataStart = chunkStart;
      dataBytes = chunkSize;
    }
    if (format && dataStart !== null) break;
    offset = chunkEnd + (chunkSize % 2);
  }
  if (!format || dataStart === null) throw new MusicLoopMetricsError(MUSIC_LOOP_METRICS_CODES.AUDIO_INVALID, "Music loop metrics WAV is missing fmt or data");
  if (format.sample_rate_hz !== 48000 || ![1, 2].includes(format.channels)) {
    throw new MusicLoopMetricsError(MUSIC_LOOP_METRICS_CODES.AUDIO_INVALID, "Music loop metrics supports only 48 kHz mono/stereo WAV", { format });
  }
  if (!((format.audio_format === 1 && [16, 24, 32].includes(format.bits_per_sample)) || (format.audio_format === 3 && format.bits_per_sample === 32))) {
    throw new MusicLoopMetricsError(MUSIC_LOOP_METRICS_CODES.AUDIO_INVALID, "Music loop metrics WAV format is unsupported", { format });
  }
  if (dataBytes % format.block_align !== 0) {
    throw new MusicLoopMetricsError(MUSIC_LOOP_METRICS_CODES.AUDIO_INVALID, "Music loop metrics WAV data is not frame aligned");
  }
  const frameCount = dataBytes / format.block_align;
  const samples = new Float64Array(frameCount * format.channels);
  const bytesPerSample = format.bits_per_sample / 8;
  let sampleIndex = 0;
  for (let frameOffset = dataStart; frameOffset < dataStart + dataBytes; frameOffset += format.block_align) {
    for (let channel = 0; channel < format.channels; channel += 1) {
      samples[sampleIndex] = readSample(buffer, frameOffset + channel * bytesPerSample, format);
      sampleIndex += 1;
    }
  }
  return {
    sample_rate_hz: 48000,
    channels: format.channels,
    bits_per_sample: format.bits_per_sample,
    codec: format.audio_format === 3 ? "pcm_f32le" : `pcm_s${format.bits_per_sample}le`,
    frame_count: frameCount,
    samples
  };
}

function readSample(buffer, offset, format) {
  if (format.audio_format === 3 && format.bits_per_sample === 32) return finiteSample(buffer.readFloatLE(offset));
  if (format.bits_per_sample === 16) return buffer.readInt16LE(offset) / 32768;
  if (format.bits_per_sample === 24) {
    let value = buffer[offset] | (buffer[offset + 1] << 8) | (buffer[offset + 2] << 16);
    if (value & 0x800000) value |= 0xff000000;
    return value / 8388608;
  }
  return buffer.readInt32LE(offset) / 2147483648;
}

function finiteSample(value) {
  if (!Number.isFinite(value)) throw new MusicLoopMetricsError(MUSIC_LOOP_METRICS_CODES.AUDIO_INVALID, "Music loop metrics WAV sample is not finite");
  return value;
}

function assertInside(root, child) {
  const relativePath = relative(root, child);
  if (relativePath.startsWith("..") || isAbsolute(relativePath)) {
    throw new MusicLoopMetricsError(MUSIC_LOOP_METRICS_CODES.PATH_INVALID, "Music loop metrics source path must stay inside project root", { root, child });
  }
}

function assertReportValid(schema, report) {
  const validation = validateMusicLoopMetricsReport(schema, report);
  if (!validation.valid) {
    throw new MusicLoopMetricsError(MUSIC_LOOP_METRICS_CODES.REPORT_INVALID, `Music loop metrics report invalid: ${validation.errors.join("; ")}`, {
      errors: validation.errors,
      canonical: canonicalJson(report)
    });
  }
  return report;
}

function sha256Bytes(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function linearToDbfs(value) {
  if (!Number.isFinite(value) || value <= 0) return -120;
  return Math.max(-120, Math.min(12, roundDb(20 * Math.log10(value))));
}

function roundDb(value) {
  return Number(value.toFixed(3));
}

function roundMetric(value) {
  return Number(value.toFixed(9));
}

function toPosixRelative(root, child) {
  return relative(root, child).replaceAll("\\", "/");
}

async function main() {
  const [sourcePath, markerSessionPath] = process.argv.slice(2);
  if (!sourcePath || !markerSessionPath) throw new Error("Usage: music-loop-metrics <source.wav> <marker-session.json>");
  const [schema, markerSession] = await Promise.all([
    loadMusicLoopMetricsReportSchema(),
    readFile(markerSessionPath, "utf8").then(JSON.parse)
  ]);
  const report = await analyzeMusicLoopMetrics({ schema, sourcePath, markerSession });
  console.log(JSON.stringify(report, null, 2));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();
