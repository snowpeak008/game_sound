import { createHash } from "node:crypto";
import { mkdir, readFile, rename, rm, stat, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { pathToFileURL } from "node:url";

import Ajv2020 from "ajv/dist/2020.js";

import { canonicalJson, sha256Canonical } from "../jobs/generation-job-ledger.mjs";

export const SFX_POSTPROCESS_SCHEMA_VERSION = "1.0.0";
export const SFX_POSTPROCESS_POLICY_VERSION = "p2-012-sfx-postprocess-v1";

export const SFX_POSTPROCESS_CODES = Object.freeze({
  AUDIO_INVALID: "SFX_POSTPROCESS_AUDIO_INVALID",
  CATEGORY_UNKNOWN: "SFX_POSTPROCESS_CATEGORY_UNKNOWN",
  OUTPUT_EXISTS: "SFX_POSTPROCESS_OUTPUT_EXISTS",
  OUTPUT_PROMOTE_FAILED: "SFX_POSTPROCESS_OUTPUT_PROMOTE_FAILED",
  PATH_INVALID: "SFX_POSTPROCESS_PATH_INVALID",
  REPORT_INVALID: "SFX_POSTPROCESS_REPORT_INVALID",
  REQUEST_INVALID: "SFX_POSTPROCESS_REQUEST_INVALID",
  ROLLBACK_FAILED: "SFX_POSTPROCESS_ROLLBACK_FAILED",
  TRIM_INVALID: "SFX_POSTPROCESS_TRIM_INVALID"
});

export const SFX_CATEGORY_LOUDNESS_POLICIES = Object.freeze({
  ui: Object.freeze({ category: "ui", mode: "peak_dbfs", target_dbfs: -6, ceiling_peak_dbfs: -1, max_gain_db: 18 }),
  impact: Object.freeze({ category: "impact", mode: "peak_dbfs", target_dbfs: -3, ceiling_peak_dbfs: -1, max_gain_db: 12 }),
  foley: Object.freeze({ category: "foley", mode: "peak_dbfs", target_dbfs: -9, ceiling_peak_dbfs: -2, max_gain_db: 18 }),
  ambience: Object.freeze({ category: "ambience", mode: "rms_dbfs", target_dbfs: -24, ceiling_peak_dbfs: -6, max_gain_db: 12 })
});

const DEFAULT_SCHEMA_URL = new URL("../../schemas/sfx/sfx-postprocess-batch.v1.schema.json", import.meta.url);
const ZERO_SHA256 = "0".repeat(64);

export class SfxPostprocessError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "SfxPostprocessError";
    this.code = code;
    this.details = details;
  }
}

export async function loadSfxPostprocessBatchSchema(schemaUrl = DEFAULT_SCHEMA_URL) {
  return JSON.parse(await readFile(schemaUrl, "utf8"));
}

export function validateSfxPostprocessBatchReport(schema, report) {
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const valid = validate(report);
  return {
    valid,
    errors: valid ? [] : (validate.errors ?? []).map((error) => `${error.instancePath || "/"} ${error.message}`)
  };
}

export async function runSfxPostprocessBatch({
  schema,
  projectRoot,
  items,
  stagingRoot = null,
  replace_output = false,
  now = () => new Date(),
  faultInjection = null
}) {
  const request = normalizeRequest({ projectRoot, items, stagingRoot, replace_output });
  const batchId = `sfx-post-${sha256Canonical(request.items.map((item) => item.fingerprintShape)).slice(0, 16)}`;
  const stageDir = resolve(request.stagingRoot, `.${batchId}-${process.pid}`);
  await rm(stageDir, { recursive: true, force: true });
  await mkdir(stageDir, { recursive: true });

  let staged = [];
  try {
    staged = [];
    for (const item of request.items) {
      staged.push(await processItem({ item, stageDir }));
    }
    await promoteStagedOutputs({ staged, replaceOutput: request.replaceOutput, faultInjection });
  } catch (error) {
    await rm(stageDir, { recursive: true, force: true }).catch(() => {});
    if (error instanceof SfxPostprocessError) throw error;
    throw new SfxPostprocessError(SFX_POSTPROCESS_CODES.AUDIO_INVALID, "SFX postprocess batch failed", {
      message: error instanceof Error ? error.message : String(error)
    });
  }
  await rm(stageDir, { recursive: true, force: true });

  const report = {
    schema_version: SFX_POSTPROCESS_SCHEMA_VERSION,
    batch_id: batchId,
    status: "succeeded",
    policy_version: SFX_POSTPROCESS_POLICY_VERSION,
    generated_at: now().toISOString(),
    outputs: staged.map((item) => item.report),
    fingerprint: ZERO_SHA256
  };
  report.fingerprint = sha256Canonical({ ...report, fingerprint: null });
  return assertReportValid(schema, report);
}

function normalizeRequest({ projectRoot, items, stagingRoot, replace_output }) {
  const root = projectRoot ? resolve(projectRoot) : "";
  if (!root || !Array.isArray(items) || items.length < 1 || items.length > 32) {
    throw new SfxPostprocessError(SFX_POSTPROCESS_CODES.REQUEST_INVALID, "SFX postprocess requires projectRoot and 1-32 items");
  }
  const resolvedStagingRoot = stagingRoot ? resolve(stagingRoot) : resolve(root, ".sfx-postprocess-staging");
  assertInside(root, resolvedStagingRoot, "staging root must stay inside the project root");
  const normalizedItems = items.map((item, index) => normalizeItem({ root, item, index }));
  return {
    projectRoot: root,
    stagingRoot: resolvedStagingRoot,
    replaceOutput: replace_output === true,
    items: normalizedItems
  };
}

function normalizeItem({ root, item, index }) {
  if (!item || typeof item !== "object") {
    throw new SfxPostprocessError(SFX_POSTPROCESS_CODES.REQUEST_INVALID, "SFX postprocess item must be an object", { index });
  }
  const itemId = safeId(item.item_id ?? `item-${index + 1}`);
  const candidateId = safeId(item.candidate_id ?? itemId);
  const compositionId = safeId(item.composition_id ?? itemId);
  const sourcePath = resolve(String(item.source_path ?? ""));
  assertInside(root, sourcePath, "source path must stay inside the project root");
  const outputRelativePath = normalizeOutputRelativePath(item.output_relative_path);
  const outputPath = resolve(root, ...outputRelativePath.split("/"));
  assertInside(root, outputPath, "output path must stay inside the project root");
  if (sourcePath === outputPath) {
    throw new SfxPostprocessError(SFX_POSTPROCESS_CODES.PATH_INVALID, "SFX postprocess source and output paths must differ", { item_id: itemId });
  }
  const category = String(item.category ?? "ui");
  const policy = loudnessPolicyForCategory(category);
  const trim = item.trim ?? {};
  const fade = item.fade ?? {};
  const normalized = {
    item_id: itemId,
    candidate_id: candidateId,
    composition_id: compositionId,
    category,
    sourcePath,
    outputPath,
    outputRelativePath,
    trim: {
      start_frame: maybeInteger(trim.start_frame, 0, "trim.start_frame"),
      end_frame: trim.end_frame === undefined ? null : maybeInteger(trim.end_frame, 1, "trim.end_frame")
    },
    fade: {
      in_frames: maybeInteger(fade.in_frames, 0, "fade.in_frames"),
      out_frames: maybeInteger(fade.out_frames, 0, "fade.out_frames")
    },
    loudnessPolicy: policy
  };
  normalized.fingerprintShape = {
    item_id: normalized.item_id,
    candidate_id: normalized.candidate_id,
    composition_id: normalized.composition_id,
    category: normalized.category,
    source_path: toPosixRelative(root, sourcePath),
    output_relative_path: normalized.outputRelativePath,
    trim: normalized.trim,
    fade: normalized.fade,
    loudness_policy: normalized.loudnessPolicy
  };
  return normalized;
}

export function loudnessPolicyForCategory(category) {
  const policy = SFX_CATEGORY_LOUDNESS_POLICIES[category];
  if (!policy) throw new SfxPostprocessError(SFX_POSTPROCESS_CODES.CATEGORY_UNKNOWN, `Unknown SFX postprocess category: ${category}`, { category });
  return structuredClone(policy);
}

async function processItem({ item, stageDir }) {
  const sourceBytes = await readFile(item.sourcePath);
  const sourceSha256 = sha256Bytes(sourceBytes);
  const decoded = decodeWav(sourceBytes);
  const trim = normalizeTrim(item.trim, decoded.frame_count);
  const fade = normalizeFade(item.fade, trim.end_frame - trim.start_frame);
  const trimmed = sliceFrames(decoded, trim.start_frame, trim.end_frame);
  const faded = applyFade(trimmed, fade);
  const beforeLoudness = analyzeSamples(faded.samples);
  const gainDb = gainForPolicy(beforeLoudness, item.loudnessPolicy);
  const outputAudio = applyGain(faded, gainDb);
  const afterLoudness = analyzeSamples(outputAudio.samples);
  const outputBytes = encodeWavPcm24(outputAudio);
  const outputSha256 = sha256Bytes(outputBytes);
  const stagePath = resolve(stageDir, `${String(item.item_id).padStart(3, "0")}-${safeId(item.item_id)}.wav`);
  await writeFile(stagePath, outputBytes, { flag: "wx" });
  const report = {
    item_id: item.item_id,
    candidate_id: item.candidate_id,
    composition_id: item.composition_id,
    category: item.category,
    source_sha256: sourceSha256,
    output_sha256: outputSha256,
    output_relative_path: item.outputRelativePath,
    audio: {
      container: "wav",
      codec: "pcm_s24le",
      sample_rate_hz: 48000,
      channels: outputAudio.channels,
      bits_per_sample: 24,
      frame_count: outputAudio.frame_count
    },
    trim,
    fade,
    loudness_policy: item.loudnessPolicy,
    analysis: {
      input_peak_dbfs: beforeLoudness.peak_dbfs,
      input_rms_dbfs: beforeLoudness.rms_dbfs,
      output_peak_dbfs: afterLoudness.peak_dbfs,
      output_rms_dbfs: afterLoudness.rms_dbfs,
      applied_gain_db: roundDb(gainDb)
    }
  };
  return {
    stagePath,
    outputPath: item.outputPath,
    report
  };
}

function normalizeTrim(trim, frameCount) {
  const start = trim.start_frame;
  const end = trim.end_frame ?? frameCount;
  if (start < 0 || end <= start || end > frameCount) {
    throw new SfxPostprocessError(SFX_POSTPROCESS_CODES.TRIM_INVALID, "SFX postprocess trim range is invalid", {
      start_frame: start,
      end_frame: end,
      frame_count: frameCount
    });
  }
  return { start_frame: start, end_frame: end };
}

function normalizeFade(fade, durationFrames) {
  if (fade.in_frames + fade.out_frames > durationFrames) {
    throw new SfxPostprocessError(SFX_POSTPROCESS_CODES.TRIM_INVALID, "SFX postprocess fades exceed trimmed duration", {
      fade,
      durationFrames
    });
  }
  return fade;
}

function applyFade(audio, fade) {
  const samples = Float64Array.from(audio.samples);
  for (let frame = 0; frame < audio.frame_count; frame += 1) {
    let gain = 1;
    if (fade.in_frames > 0 && frame < fade.in_frames) gain *= frame / fade.in_frames;
    if (fade.out_frames > 0 && frame >= audio.frame_count - fade.out_frames) {
      gain *= (audio.frame_count - frame - 1) / fade.out_frames;
    }
    if (gain !== 1) {
      for (let channel = 0; channel < audio.channels; channel += 1) {
        samples[frame * audio.channels + channel] *= gain;
      }
    }
  }
  return { ...audio, samples };
}

function gainForPolicy(analysis, policy) {
  const reference = policy.mode === "peak_dbfs" ? analysis.peak_dbfs : analysis.rms_dbfs;
  if (reference <= -120) return 0;
  let gain = policy.target_dbfs - reference;
  gain = Math.min(policy.max_gain_db, gain);
  if (analysis.peak_dbfs + gain > policy.ceiling_peak_dbfs) {
    gain = policy.ceiling_peak_dbfs - analysis.peak_dbfs;
  }
  return Math.max(-120, Math.min(policy.max_gain_db, gain));
}

function applyGain(audio, gainDb) {
  const gain = 10 ** (gainDb / 20);
  const samples = Float64Array.from(audio.samples, (sample) => clampSample(sample * gain));
  return { ...audio, samples };
}

async function promoteStagedOutputs({ staged, replaceOutput, faultInjection }) {
  const promoted = [];
  const backups = [];
  try {
    for (const item of staged) {
      await mkdir(dirname(item.outputPath), { recursive: true });
      const existing = await pathStat(item.outputPath);
      let backupPath = null;
      if (existing) {
        if (!replaceOutput) {
          throw new SfxPostprocessError(SFX_POSTPROCESS_CODES.OUTPUT_EXISTS, "SFX postprocess output already exists", {
            outputPath: item.outputPath
          });
        }
        if (!existing.isFile()) {
          throw new SfxPostprocessError(SFX_POSTPROCESS_CODES.PATH_INVALID, "SFX postprocess output path exists and is not a file", {
            outputPath: item.outputPath
          });
        }
        backupPath = `${item.outputPath}.p2-012-backup-${process.pid}`;
        await rm(backupPath, { force: true });
        await rename(item.outputPath, backupPath);
        backups.push({ finalPath: item.outputPath, backupPath });
      }
      await rename(item.stagePath, item.outputPath);
      promoted.push({ finalPath: item.outputPath, backupPath });
      if (faultInjection?.failAfterPromoted === promoted.length) {
        throw new SfxPostprocessError(SFX_POSTPROCESS_CODES.OUTPUT_PROMOTE_FAILED, "Injected SFX postprocess promote failure");
      }
    }
  } catch (error) {
    const rollbackErrors = [];
    for (const entry of promoted.toReversed()) {
      try {
        await rm(entry.finalPath, { force: true });
        if (entry.backupPath) await rename(entry.backupPath, entry.finalPath);
      } catch (rollbackError) {
        rollbackErrors.push(rollbackError instanceof Error ? rollbackError.message : String(rollbackError));
      }
    }
    for (const backup of backups) {
      if (!promoted.some((entry) => entry.backupPath === backup.backupPath)) {
        try {
          await rename(backup.backupPath, backup.finalPath);
        } catch (rollbackError) {
          rollbackErrors.push(rollbackError instanceof Error ? rollbackError.message : String(rollbackError));
        }
      }
    }
    if (rollbackErrors.length > 0) {
      throw new SfxPostprocessError(SFX_POSTPROCESS_CODES.ROLLBACK_FAILED, "SFX postprocess rollback failed", {
        rollbackErrors,
        cause: error instanceof Error ? error.message : String(error)
      });
    }
    if (error instanceof SfxPostprocessError) throw error;
    throw new SfxPostprocessError(SFX_POSTPROCESS_CODES.OUTPUT_PROMOTE_FAILED, "SFX postprocess output promotion failed", {
      message: error instanceof Error ? error.message : String(error)
    });
  }
  for (const backup of backups) await rm(backup.backupPath, { force: true }).catch(() => {});
}

function decodeWav(buffer) {
  if (buffer.length < 44 || buffer.toString("ascii", 0, 4) !== "RIFF" || buffer.toString("ascii", 8, 12) !== "WAVE") {
    throw new SfxPostprocessError(SFX_POSTPROCESS_CODES.AUDIO_INVALID, "SFX postprocess input is not a RIFF/WAVE file");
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
      throw new SfxPostprocessError(SFX_POSTPROCESS_CODES.AUDIO_INVALID, "SFX postprocess WAV chunk exceeds file length", { chunkId });
    }
    if (chunkId === "fmt ") {
      if (chunkSize < 16) throw new SfxPostprocessError(SFX_POSTPROCESS_CODES.AUDIO_INVALID, "SFX postprocess WAV fmt chunk is too small");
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
  if (!format || dataStart === null) throw new SfxPostprocessError(SFX_POSTPROCESS_CODES.AUDIO_INVALID, "SFX postprocess WAV is missing fmt or data");
  if (format.sample_rate_hz !== 48000 || ![1, 2].includes(format.channels)) {
    throw new SfxPostprocessError(SFX_POSTPROCESS_CODES.AUDIO_INVALID, "SFX postprocess supports only 48 kHz mono/stereo WAV", { format });
  }
  if (!((format.audio_format === 1 && [16, 24, 32].includes(format.bits_per_sample)) || (format.audio_format === 3 && format.bits_per_sample === 32))) {
    throw new SfxPostprocessError(SFX_POSTPROCESS_CODES.AUDIO_INVALID, "SFX postprocess WAV format is unsupported", { format });
  }
  if (dataBytes % format.block_align !== 0) {
    throw new SfxPostprocessError(SFX_POSTPROCESS_CODES.AUDIO_INVALID, "SFX postprocess WAV data is not frame aligned");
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
    frame_count: frameCount,
    samples
  };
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

function sliceFrames(audio, startFrame, endFrame) {
  const frameCount = endFrame - startFrame;
  const start = startFrame * audio.channels;
  const end = endFrame * audio.channels;
  return {
    sample_rate_hz: audio.sample_rate_hz,
    channels: audio.channels,
    frame_count: frameCount,
    samples: Float64Array.from(audio.samples.subarray(start, end))
  };
}

function analyzeSamples(samples) {
  let peak = 0;
  let sumSquares = 0;
  for (const sample of samples) {
    const abs = Math.abs(sample);
    peak = Math.max(peak, abs);
    sumSquares += sample * sample;
  }
  const rms = samples.length > 0 ? Math.sqrt(sumSquares / samples.length) : 0;
  return {
    peak_linear: roundLinear(peak),
    rms_linear: roundLinear(rms),
    peak_dbfs: linearToDbfs(peak),
    rms_dbfs: linearToDbfs(rms)
  };
}

function encodeWavPcm24(audio) {
  const bitsPerSample = 24;
  const blockAlign = audio.channels * 3;
  const dataBytes = audio.frame_count * blockAlign;
  const buffer = Buffer.alloc(44 + dataBytes);
  buffer.write("RIFF", 0, "ascii");
  buffer.writeUInt32LE(36 + dataBytes, 4);
  buffer.write("WAVE", 8, "ascii");
  buffer.write("fmt ", 12, "ascii");
  buffer.writeUInt32LE(16, 16);
  buffer.writeUInt16LE(1, 20);
  buffer.writeUInt16LE(audio.channels, 22);
  buffer.writeUInt32LE(48000, 24);
  buffer.writeUInt32LE(48000 * blockAlign, 28);
  buffer.writeUInt16LE(blockAlign, 32);
  buffer.writeUInt16LE(bitsPerSample, 34);
  buffer.write("data", 36, "ascii");
  buffer.writeUInt32LE(dataBytes, 40);
  let offset = 44;
  for (const sample of audio.samples) {
    writeInt24(buffer, offset, sample);
    offset += 3;
  }
  return buffer;
}

function writeInt24(buffer, offset, sample) {
  const clamped = clampSample(sample);
  let value = clamped <= -1 ? -8388608 : Math.round(clamped * 8388607);
  if (value < 0) value += 0x1000000;
  buffer[offset] = value & 0xff;
  buffer[offset + 1] = (value >> 8) & 0xff;
  buffer[offset + 2] = (value >> 16) & 0xff;
}

function maybeInteger(value, fallback, field) {
  if (value === undefined || value === null) return fallback;
  const number = Math.trunc(value);
  if (!Number.isSafeInteger(number) || number < 0) {
    throw new SfxPostprocessError(SFX_POSTPROCESS_CODES.REQUEST_INVALID, `SFX postprocess ${field} must be a non-negative integer`, {
      field,
      value
    });
  }
  return number;
}

function normalizeOutputRelativePath(value) {
  const output = String(value ?? "").replaceAll("\\", "/");
  if (
    !output ||
    isAbsolute(output) ||
    /^[a-zA-Z]:/u.test(output) ||
    output.split("/").includes("..") ||
    output.endsWith("/") ||
    !output.endsWith(".wav") ||
    !/^[A-Za-z0-9._/-]+$/u.test(output)
  ) {
    throw new SfxPostprocessError(SFX_POSTPROCESS_CODES.PATH_INVALID, "SFX postprocess output path must be a safe relative .wav path", {
      output_relative_path: value
    });
  }
  return output;
}

function assertInside(root, child, message) {
  const relativePath = relative(root, child);
  if (relativePath.startsWith("..") || isAbsolute(relativePath)) {
    throw new SfxPostprocessError(SFX_POSTPROCESS_CODES.PATH_INVALID, message, { root, child });
  }
}

async function pathStat(path) {
  try {
    return await stat(path);
  } catch (error) {
    if (error?.code === "ENOENT") return null;
    throw error;
  }
}

function assertReportValid(schema, report) {
  const validation = validateSfxPostprocessBatchReport(schema, report);
  if (!validation.valid) {
    throw new SfxPostprocessError(SFX_POSTPROCESS_CODES.REPORT_INVALID, `SFX postprocess report invalid: ${validation.errors.join("; ")}`, {
      errors: validation.errors,
      canonical: canonicalJson(report)
    });
  }
  return report;
}

function toPosixRelative(root, child) {
  return relative(root, child).replaceAll("\\", "/");
}

function safeId(value) {
  return String(value)
    .replace(/[^a-zA-Z0-9._-]+/gu, "-")
    .replace(/[._-]{2,}/gu, (match) => match[0])
    .replace(/^[._-]+|[._-]+$/gu, "")
    .slice(0, 128) || "sfx-postprocess";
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

function roundLinear(value) {
  return Number(value.toFixed(9));
}

function clampSample(value) {
  if (!Number.isFinite(value)) return 0;
  return Math.max(-1, Math.min(1, value));
}

async function main() {
  const [requestPath] = process.argv.slice(2);
  if (!requestPath) throw new Error("Usage: sfx-postprocess-batch <request.json>");
  const [schema, request] = await Promise.all([
    loadSfxPostprocessBatchSchema(),
    readFile(requestPath, "utf8").then(JSON.parse)
  ]);
  const report = await runSfxPostprocessBatch({ schema, ...request });
  console.log(JSON.stringify(report, null, 2));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();
