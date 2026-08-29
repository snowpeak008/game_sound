import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { dirname, isAbsolute, relative, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import Ajv2020 from "ajv/dist/2020.js";

import { sha256Canonical } from "../jobs/generation-job-ledger.mjs";
import { assertMusicDesignPlanValid, loadMusicDesignPlanSchema } from "./music-design-plan.mjs";

export const MUSIC_PLAN_QUALITY_REPORT_SCHEMA_VERSION = "1.0.0";
export const MUSIC_PLAN_QUALITY_ALGORITHM_VERSION = "music-plan-quality-report-v1";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DEFAULT_SCHEMA_URL = new URL("../../schemas/music/music-plan-quality-report.v1.schema.json", import.meta.url);
const SILENCE_RMS_DBFS = -48;
const MAX_SILENCE_SPAN_SECONDS = 3;
const MAX_PEAK = 0.995;
const MIN_SECTION_RMS_RANGE_DB = 2.0;
const MIN_INTENSITY_AUDIO_CORRELATION = 0.2;

export async function loadMusicPlanQualityReportSchema(schemaUrl = DEFAULT_SCHEMA_URL) {
  return JSON.parse(await readFile(schemaUrl, "utf8"));
}

export function validateMusicPlanQualityReport(schema, report) {
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const valid = validate(report);
  return {
    valid,
    errors: valid ? [] : (validate.errors ?? []).map((error) => `${error.instancePath || "/"} ${error.message}`)
  };
}

export async function buildMusicPlanQualityReport({
  projectRoot = REPO_ROOT,
  designPlan,
  audioPath = null,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const designSchema = await loadMusicDesignPlanSchema();
  assertMusicDesignPlanValid(designPlan, { schema: designSchema });
  const designSha256 = sha256Canonical(designPlan);
  const planChecks = analyzePlan(designPlan);
  const audioChecks = audioPath
    ? analyzeAudioAgainstPlan({
        root,
        audioPath: resolveInput(root, audioPath),
        designPlan
      })
    : unavailableAudioChecks();
  const repairRecommendations = buildRepairRecommendations({ designPlan, audioChecks });
  const machinePassed = planChecks.passed && (!audioChecks.available || audioChecks.passed);
  const classification = classify({ planChecks, audioChecks });
  const report = {
    schema_version: MUSIC_PLAN_QUALITY_REPORT_SCHEMA_VERSION,
    report_id: `music-plan-quality-${sha256Canonical({
      algorithm: MUSIC_PLAN_QUALITY_ALGORITHM_VERSION,
      designSha256,
      audioSha256: audioChecks.audio_sha256 ?? null
    }).slice(0, 16)}`,
    music_design_plan_id: designPlan.plan_id,
    music_design_plan_sha256: designSha256,
    generated_at: now().toISOString(),
    source: {
      audio_path: audioChecks.audio_path ?? null,
      audio_sha256: audioChecks.audio_sha256 ?? null,
      analysis_mode: audioChecks.available ? "assembled_audio" : "plan_only"
    },
    plan_checks: planChecks,
    audio_checks: stripAudioSourceFields(audioChecks),
    repair_recommendations: repairRecommendations,
    classification,
    quality_gate: {
      machine_passed: machinePassed,
      human_listening_required: true,
      can_claim_final_quality: false
    },
    boundaries: {
      model_generation_not_run_by_this_tool: true,
      network_required: false,
      final_quality_claim: false,
      sfx_scope_deferred: true,
      ui_scope_deferred: true
    }
  };
  return report;
}

function analyzePlan(plan) {
  const intensityValues = plan.sections.map((section) => Number(section.intensity));
  const tensionValues = plan.sections.map((section) => Number(section.tension));
  const layerFamilies = uniqueStrings(plan.sections.flatMap((section) => section.required_layers));
  const motifRecurrenceCount = motifCounts(plan.sections).filter(([, count]) => count >= 2).length;
  const sparseSections = plan.sections.filter((section) => section.required_layers.length < 3).map((section) => section.section_id);
  const checks = {
    section_count: plan.sections.length,
    track_count: plan.tracks.length,
    intensity_range: round(range(intensityValues), 3),
    tension_range: round(range(tensionValues), 3),
    layer_family_count: layerFamilies.length,
    motif_recurrence_count: motifRecurrenceCount,
    sections_with_too_few_layers: sparseSections,
    passed: false
  };
  checks.passed =
    checks.section_count >= 4 &&
    checks.track_count >= 5 &&
    checks.intensity_range >= 0.25 &&
    checks.tension_range >= 0.25 &&
    checks.layer_family_count >= 5 &&
    checks.motif_recurrence_count >= 1 &&
    sparseSections.length === 0;
  return checks;
}

function analyzeAudioAgainstPlan({ root, audioPath, designPlan }) {
  const bytes = readFileSync(audioPath);
  const audioSha256 = createHash("sha256").update(bytes).digest("hex");
  const audio = decodeWav(bytes);
  const mono = toMono(audio);
  const durationSeconds = audio.frame_count / audio.sample_rate_hz;
  const peak = maxAbs(audio.samples);
  const rmsValue = rms(audio.samples);
  const clippedSampleCount = countClipped(audio.samples, MAX_PEAK);
  const sectionMetrics = designPlan.sections.map((section) =>
    sectionMetricsForAudio(mono, audio.sample_rate_hz, durationSeconds, designPlan.musical_form.natural_duration_seconds, section)
  );
  const sectionRmsValues = sectionMetrics.map((section) => section.rms_dbfs);
  const sectionRmsRangeDb = round(range(sectionRmsValues), 3);
  const maxNearSilenceSpanSeconds = maxNearSilenceSpan(mono, audio.sample_rate_hz);
  const plannedIntensityAudioCorrelation = correlation(
    designPlan.sections.map((section) => section.intensity),
    sectionRmsValues.map((value) => Math.max(-80, value))
  );
  const passed =
    audio.sample_rate_hz === 48000 &&
    audio.channels === 2 &&
    Math.abs(durationSeconds - designPlan.musical_form.natural_duration_seconds) <= Math.max(4, designPlan.musical_form.natural_duration_seconds * 0.08) &&
    peak < MAX_PEAK &&
    clippedSampleCount === 0 &&
    maxNearSilenceSpanSeconds <= MAX_SILENCE_SPAN_SECONDS &&
    sectionRmsRangeDb >= MIN_SECTION_RMS_RANGE_DB &&
    (plannedIntensityAudioCorrelation === null || plannedIntensityAudioCorrelation >= MIN_INTENSITY_AUDIO_CORRELATION);
  return {
    available: true,
    audio_path: toProjectPath(root, audioPath),
    audio_sha256: audioSha256,
    sample_rate_hz: audio.sample_rate_hz,
    channels: audio.channels,
    duration_seconds: round(durationSeconds, 3),
    peak: round(peak, 6),
    peak_dbfs: linearToDbfs(peak),
    rms_dbfs: linearToDbfs(rmsValue),
    clipped_sample_count: clippedSampleCount,
    max_near_silence_span_seconds: round(maxNearSilenceSpanSeconds, 3),
    section_rms_range_db: sectionRmsRangeDb,
    planned_intensity_audio_correlation: plannedIntensityAudioCorrelation === null ? null : round(plannedIntensityAudioCorrelation, 3),
    section_metrics: sectionMetrics,
    passed
  };
}

function unavailableAudioChecks() {
  return {
    available: false,
    audio_path: null,
    audio_sha256: null,
    sample_rate_hz: null,
    channels: null,
    duration_seconds: null,
    peak: null,
    peak_dbfs: null,
    rms_dbfs: null,
    clipped_sample_count: 0,
    max_near_silence_span_seconds: null,
    section_rms_range_db: null,
    planned_intensity_audio_correlation: null,
    section_metrics: [],
    passed: true
  };
}

function stripAudioSourceFields(audioChecks) {
  const { audio_path, audio_sha256, ...rest } = audioChecks;
  return rest;
}

function buildRepairRecommendations({ designPlan, audioChecks }) {
  const recommendations = [];
  if (!audioChecks.available) return recommendations;
  if (audioChecks.max_near_silence_span_seconds > MAX_SILENCE_SPAN_SECONDS) {
    recommendations.push(repairWindow("silence-gap", "near-silence span exceeds 3 seconds", 0, Math.min(designPlan.musical_form.natural_duration_seconds, audioChecks.max_near_silence_span_seconds + 3)));
  }
  if (audioChecks.clipped_sample_count > 0 || Number(audioChecks.peak) >= MAX_PEAK) {
    recommendations.push(repairWindow("clipping", "clipping or broken transient risk", 0, designPlan.musical_form.natural_duration_seconds));
  }
  for (const metric of audioChecks.section_metrics) {
    if (metric.near_silence_seconds > MAX_SILENCE_SPAN_SECONDS) {
      recommendations.push(
        repairWindow(
          `section-${metric.section_id}`,
          `section ${metric.section_id} contains too much near silence`,
          Math.max(0, metric.planned_start_seconds - 1.5),
          Math.min(designPlan.musical_form.natural_duration_seconds, metric.planned_end_seconds + 1.5)
        )
      );
    }
  }
  return recommendations;
}

function repairWindow(id, reason, start, end) {
  return {
    repair_id: safeRepairId(`repair-${id}`),
    reason,
    start_seconds: round(start, 3),
    end_seconds: round(Math.max(start + 1, end), 3),
    recommended_task_type: "repaint"
  };
}

function classify({ planChecks, audioChecks }) {
  if (!planChecks.passed) return "needs_plan_revision";
  if (!audioChecks.available) return "plan_ready_for_generation";
  return audioChecks.passed ? "audio_candidate_machine_pass_needs_listening" : "audio_candidate_needs_regeneration";
}

function sectionMetricsForAudio(mono, sampleRateHz, audioDurationSeconds, planDurationSeconds, section) {
  const durationRatio = audioDurationSeconds / Math.max(1, planDurationSeconds);
  const startSeconds = Number(section.start_seconds) * durationRatio;
  const endSeconds = Number(section.end_seconds) * durationRatio;
  const startFrame = Math.max(0, Math.min(mono.length - 1, Math.floor(startSeconds * sampleRateHz)));
  const endFrame = Math.max(startFrame + 1, Math.min(mono.length, Math.floor(endSeconds * sampleRateHz)));
  const samples = mono.subarray(startFrame, endFrame);
  return {
    section_id: section.section_id,
    planned_start_seconds: section.start_seconds,
    planned_end_seconds: section.end_seconds,
    planned_intensity: section.intensity,
    planned_tension: section.tension,
    rms_dbfs: linearToDbfs(rms(samples)),
    peak_dbfs: linearToDbfs(maxAbs(samples)),
    near_silence_seconds: round(nearSilenceSeconds(samples, sampleRateHz), 3)
  };
}

function decodeWav(buffer) {
  if (buffer.length < 44 || buffer.toString("ascii", 0, 4) !== "RIFF" || buffer.toString("ascii", 8, 12) !== "WAVE") {
    throw new Error("input is not a RIFF/WAVE file");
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
    if (chunkEnd > buffer.length) throw new Error(`WAV chunk exceeds file length: ${chunkId}`);
    if (chunkId === "fmt ") {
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
  if (!format || dataStart === null) throw new Error("WAV missing fmt or data chunk");
  if (![1, 2].includes(format.channels)) throw new Error("quality report supports mono/stereo WAV");
  if (!isSupportedWav(format)) throw new Error(`unsupported WAV format: ${format.audio_format}/${format.bits_per_sample}`);
  if (dataBytes % format.block_align !== 0) throw new Error("WAV data is not frame aligned");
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
    sample_rate_hz: format.sample_rate_hz,
    channels: format.channels,
    bits_per_sample: format.bits_per_sample,
    frame_count: frameCount,
    samples
  };
}

function isSupportedWav(format) {
  if (![16, 24, 32].includes(format.bits_per_sample)) return false;
  return format.audio_format === 1 || (format.audio_format === 3 && format.bits_per_sample === 32) || format.audio_format === 65534;
}

function readSample(buffer, offset, format) {
  if (format.audio_format === 3 && format.bits_per_sample === 32) return buffer.readFloatLE(offset);
  if (format.bits_per_sample === 16) return buffer.readInt16LE(offset) / 32768;
  if (format.bits_per_sample === 24) {
    let value = buffer[offset] | (buffer[offset + 1] << 8) | (buffer[offset + 2] << 16);
    if (value & 0x800000) value |= 0xff000000;
    return value / 8388608;
  }
  return buffer.readInt32LE(offset) / 2147483648;
}

function toMono(audio) {
  const mono = new Float64Array(audio.frame_count);
  for (let frame = 0; frame < audio.frame_count; frame += 1) {
    let sum = 0;
    for (let channel = 0; channel < audio.channels; channel += 1) sum += audio.samples[frame * audio.channels + channel];
    mono[frame] = sum / audio.channels;
  }
  return mono;
}

function nearSilenceSeconds(samples, sampleRateHz) {
  const windowFrames = Math.max(1, Math.floor(sampleRateHz * 0.25));
  let seconds = 0;
  for (let start = 0; start < samples.length; start += windowFrames) {
    const end = Math.min(samples.length, start + windowFrames);
    if (linearToDbfs(rms(samples.subarray(start, end))) <= SILENCE_RMS_DBFS) seconds += (end - start) / sampleRateHz;
  }
  return seconds;
}

function maxNearSilenceSpan(samples, sampleRateHz) {
  const windowFrames = Math.max(1, Math.floor(sampleRateHz * 0.25));
  let current = 0;
  let longest = 0;
  for (let start = 0; start < samples.length; start += windowFrames) {
    const end = Math.min(samples.length, start + windowFrames);
    const isSilent = linearToDbfs(rms(samples.subarray(start, end))) <= SILENCE_RMS_DBFS;
    if (isSilent) {
      current += (end - start) / sampleRateHz;
      longest = Math.max(longest, current);
    } else {
      current = 0;
    }
  }
  return longest;
}

function rms(samples) {
  let sumSquares = 0;
  for (const sample of samples) sumSquares += sample * sample;
  return Math.sqrt(sumSquares / Math.max(1, samples.length));
}

function maxAbs(samples) {
  let peak = 0;
  for (const sample of samples) peak = Math.max(peak, Math.abs(sample));
  return peak;
}

function countClipped(samples, threshold) {
  let count = 0;
  for (const sample of samples) {
    if (Math.abs(sample) >= threshold) count += 1;
  }
  return count;
}

function correlation(left, right) {
  if (left.length !== right.length || left.length < 2) return null;
  const leftMean = mean(left);
  const rightMean = mean(right);
  let numerator = 0;
  let leftSquares = 0;
  let rightSquares = 0;
  for (let index = 0; index < left.length; index += 1) {
    const x = left[index] - leftMean;
    const y = right[index] - rightMean;
    numerator += x * y;
    leftSquares += x * x;
    rightSquares += y * y;
  }
  const denominator = Math.sqrt(leftSquares * rightSquares);
  return denominator <= 0 ? null : numerator / denominator;
}

function mean(values) {
  return values.reduce((sum, value) => sum + value, 0) / Math.max(1, values.length);
}

function range(values) {
  const finite = values.map(Number).filter(Number.isFinite);
  if (finite.length === 0) return 0;
  return Math.max(...finite) - Math.min(...finite);
}

function uniqueStrings(values) {
  return [...new Set(values.map((value) => String(value).trim().toLowerCase()).filter(Boolean))];
}

function motifCounts(sections) {
  const counts = new Map();
  for (const motif of sections.flatMap((section) => section.lead_motifs ?? [])) {
    const key = String(motif).trim().toLowerCase();
    if (key) counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  return [...counts.entries()];
}

function linearToDbfs(value) {
  if (!Number.isFinite(value) || value <= 0) return -120;
  return round(Math.max(-120, Math.min(12, 20 * Math.log10(value))), 3);
}

function resolveInput(root, input) {
  return isAbsolute(input) ? resolve(input) : resolve(root, input);
}

function toProjectPath(root, absolutePath) {
  return relative(root, absolutePath).replaceAll("\\", "/");
}

function safeRepairId(value) {
  return String(value)
    .toLowerCase()
    .replace(/[^a-z0-9_-]+/gu, "-")
    .replace(/-{2,}/gu, "-")
    .replace(/^-|-$/gu, "")
    .slice(0, 80);
}

function round(value, digits = 3) {
  return Number(Number(value).toFixed(digits));
}

async function main() {
  const [designPlanPath, audioPath] = process.argv.slice(2);
  if (!designPlanPath) throw new Error("Usage: music-plan-quality-report <music-design-plan.json> [assembled.wav]");
  const designPlan = JSON.parse(await readFile(resolve(designPlanPath), "utf8"));
  const [schema, report] = await Promise.all([
    loadMusicPlanQualityReportSchema(),
    buildMusicPlanQualityReport({ designPlan, audioPath: audioPath ?? null })
  ]);
  const validation = validateMusicPlanQualityReport(schema, report);
  console.log(JSON.stringify({ valid: validation.valid, errors: validation.errors, report }, null, 2));
  if (!validation.valid) process.exitCode = 1;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();

export const DEFAULT_MUSIC_PLAN_QUALITY_REPORT_SCHEMA_PATH = DEFAULT_SCHEMA_URL;
