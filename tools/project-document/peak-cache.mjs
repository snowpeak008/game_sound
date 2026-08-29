import { createHash } from "node:crypto";
import { mkdir, open, readFile, rename, rm, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";

export const PEAK_CACHE_SCHEMA_VERSION = 1;
export const PEAK_CACHE_ALGORITHM_VERSION = "p1-014-streaming-wav-peaks-v1";
export const DEFAULT_PEAK_LEVELS = Object.freeze([512, 2048, 8192, 32768]);

export const PEAK_CACHE_ERROR = Object.freeze({
  INVALID_ARGUMENT: "PEAK_CACHE_INVALID_ARGUMENT",
  SOURCE_OUTSIDE_PROJECT: "PEAK_CACHE_SOURCE_OUTSIDE_PROJECT",
  CACHE_ESCAPE: "PEAK_CACHE_ESCAPE",
  BAD_AUDIO: "PEAK_CACHE_BAD_AUDIO",
  UNSUPPORTED_AUDIO: "PEAK_CACHE_UNSUPPORTED_AUDIO",
  CACHE_INVALID: "PEAK_CACHE_INVALID",
  CACHE_WRITE_FAILED: "PEAK_CACHE_WRITE_FAILED",
});

export class PeakCacheError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "PeakCacheError";
    this.code = code;
    this.details = details;
  }
}

export async function generatePeakCache({
  sourcePath,
  projectRoot,
  assetId,
  mediaSha256,
  levels = DEFAULT_PEAK_LEVELS,
  cacheRoot = null,
  algorithmVersion = PEAK_CACHE_ALGORITHM_VERSION,
  chunkBytes = 1024 * 1024,
  now = () => new Date(),
}) {
  const options = normalizeGenerateOptions({
    sourcePath,
    projectRoot,
    assetId,
    mediaSha256,
    levels,
    cacheRoot,
    algorithmVersion,
    chunkBytes,
  });

  const metadata = await probeWavFile(options.sourcePath);
  const cacheKey = computePeakCacheKey({
    assetId: options.assetId,
    mediaSha256: options.mediaSha256,
    algorithmVersion: options.algorithmVersion,
    levels: options.levels,
    format: formatSignature(metadata),
  });
  const cachePath = resolve(options.cacheRoot, sanitizePathSegment(options.algorithmVersion), `${cacheKey}.peaks.v1.json`);
  assertInside(options.projectRoot, cachePath, PEAK_CACHE_ERROR.CACHE_ESCAPE, "peak cache path escaped the project root");
  const relativePath = toPosixRelative(options.projectRoot, cachePath);

  const cached = await readUsablePeakCache(cachePath, {
    cacheKey,
    mediaSha256: options.mediaSha256,
    algorithmVersion: options.algorithmVersion,
    levels: options.levels,
    metadata,
  });
  if (cached) {
    return {
      cacheHit: true,
      path: cachePath,
      relativePath,
      cacheKey,
      manifest: cached,
    };
  }

  const generated = await streamWavPeaks({
    sourcePath: options.sourcePath,
    metadata,
    levels: options.levels,
    chunkBytes: options.chunkBytes,
  });
  const manifest = {
    schema_version: PEAK_CACHE_SCHEMA_VERSION,
    kind: "waveform-peaks",
    cache_key: cacheKey,
    algorithm_version: options.algorithmVersion,
    generated_at: now().toISOString(),
    source: {
      asset_id: options.assetId,
      media_sha256: options.mediaSha256,
      relative_path: toPosixRelative(options.projectRoot, options.sourcePath),
      byte_size: metadata.fileSize,
      container: "wav",
      codec: metadata.codec,
      sample_rate_hz: metadata.sample_rate_hz,
      channels: metadata.channels,
      bits_per_sample: metadata.bits_per_sample,
      frame_count: metadata.frame_count,
      data_offset: metadata.data_offset,
      data_bytes: metadata.data_bytes,
    },
    levels: generated.levels,
    stats: generated.stats,
  };

  await writePeakCacheAtomically(cachePath, manifest);
  return {
    cacheHit: false,
    path: cachePath,
    relativePath,
    cacheKey,
    manifest,
  };
}

export async function readPeakCache(cachePath) {
  let text;
  try {
    text = await readFile(cachePath, "utf8");
  } catch (error) {
    throw error;
  }

  let manifest;
  try {
    manifest = JSON.parse(text);
  } catch (error) {
    throw new PeakCacheError(PEAK_CACHE_ERROR.CACHE_INVALID, "peak cache JSON is invalid", {
      cachePath,
      message: error instanceof Error ? error.message : String(error),
    });
  }
  validatePeakCacheShape(manifest, cachePath);
  return manifest;
}

export async function probeWavFile(sourcePath) {
  const file = await open(sourcePath, "r");
  try {
    const { size } = await file.stat();
    if (size < 44) throw new PeakCacheError(PEAK_CACHE_ERROR.BAD_AUDIO, "WAV file is too small", { sourcePath });
    const riff = await readExact(file, 0, 12);
    if (riff.toString("ascii", 0, 4) !== "RIFF" || riff.toString("ascii", 8, 12) !== "WAVE") {
      throw new PeakCacheError(PEAK_CACHE_ERROR.BAD_AUDIO, "file is not a RIFF/WAVE audio file", { sourcePath });
    }

    let offset = 12;
    let format = null;
    let data = null;
    while (offset + 8 <= size) {
      const chunkHeader = await readExact(file, offset, 8);
      const chunkId = chunkHeader.toString("ascii", 0, 4);
      const chunkSize = chunkHeader.readUInt32LE(4);
      const chunkStart = offset + 8;
      const chunkEnd = chunkStart + chunkSize;
      if (chunkEnd > size) {
        throw new PeakCacheError(PEAK_CACHE_ERROR.BAD_AUDIO, "WAV chunk exceeds file length", { chunkId, chunkSize });
      }

      if (chunkId === "fmt ") {
        if (chunkSize < 16) throw new PeakCacheError(PEAK_CACHE_ERROR.BAD_AUDIO, "WAV fmt chunk is too small");
        const fmt = await readExact(file, chunkStart, Math.min(chunkSize, 40));
        format = {
          audio_format: fmt.readUInt16LE(0),
          channels: fmt.readUInt16LE(2),
          sample_rate_hz: fmt.readUInt32LE(4),
          byte_rate: fmt.readUInt32LE(8),
          block_align: fmt.readUInt16LE(12),
          bits_per_sample: fmt.readUInt16LE(14),
        };
      } else if (chunkId === "data") {
        data = {
          data_offset: chunkStart,
          data_bytes: chunkSize,
        };
      }

      if (format && data) break;
      offset = chunkEnd + (chunkSize % 2);
    }

    if (!format || !data) throw new PeakCacheError(PEAK_CACHE_ERROR.BAD_AUDIO, "WAV file is missing fmt or data chunks");
    if (!matchesSupportedWavFormat(format)) {
      throw new PeakCacheError(PEAK_CACHE_ERROR.UNSUPPORTED_AUDIO, "WAV format is not supported for peak cache", { format });
    }
    if (format.sample_rate_hz !== 48_000) {
      throw new PeakCacheError(PEAK_CACHE_ERROR.UNSUPPORTED_AUDIO, "peak cache currently requires 48000 Hz WAV", { format });
    }
    if (data.data_bytes % format.block_align !== 0) {
      throw new PeakCacheError(PEAK_CACHE_ERROR.BAD_AUDIO, "WAV data chunk is not aligned to frames", { dataBytes: data.data_bytes });
    }

    return {
      fileSize: size,
      container: "wav",
      codec: format.audio_format === 3 ? "pcm_f32le" : `pcm_s${format.bits_per_sample}le`,
      audio_format: format.audio_format,
      sample_rate_hz: format.sample_rate_hz,
      channels: format.channels,
      bits_per_sample: format.bits_per_sample,
      block_align: format.block_align,
      frame_count: data.data_bytes / format.block_align,
      data_offset: data.data_offset,
      data_bytes: data.data_bytes,
    };
  } finally {
    await file.close();
  }
}

export function computePeakCacheKey(payload) {
  return createHash("sha256").update(JSON.stringify(canonicalCacheKeyPayload(payload))).digest("hex");
}

async function streamWavPeaks({ sourcePath, metadata, levels, chunkBytes }) {
  const file = await open(sourcePath, "r");
  try {
    const states = levels.map((framesPerPeak) => createLevelState(framesPerPeak, metadata.channels));
    const stats = {
      frames_processed: 0,
      data_bytes_read: 0,
      chunks_read: 0,
      max_read_bytes: 0,
      max_buffered_bytes: 0,
      max_decoded_frames_buffered: 0,
    };

    let position = metadata.data_offset;
    let remaining = metadata.data_bytes;
    let carry = Buffer.alloc(0);
    while (remaining > 0) {
      const bytesToRead = Math.min(chunkBytes, remaining);
      const readBuffer = Buffer.alloc(bytesToRead);
      const { bytesRead } = await file.read(readBuffer, 0, bytesToRead, position);
      if (bytesRead <= 0) throw new PeakCacheError(PEAK_CACHE_ERROR.BAD_AUDIO, "unexpected EOF while reading WAV data");

      position += bytesRead;
      remaining -= bytesRead;
      stats.data_bytes_read += bytesRead;
      stats.chunks_read += 1;
      stats.max_read_bytes = Math.max(stats.max_read_bytes, bytesRead);

      let chunk = bytesRead === readBuffer.byteLength ? readBuffer : readBuffer.subarray(0, bytesRead);
      if (carry.length > 0) chunk = Buffer.concat([carry, chunk]);
      const processBytes = Math.floor(chunk.length / metadata.block_align) * metadata.block_align;
      const data = chunk.subarray(0, processBytes);
      carry = chunk.subarray(processBytes);

      stats.max_buffered_bytes = Math.max(stats.max_buffered_bytes, chunk.length);
      stats.max_decoded_frames_buffered = Math.max(stats.max_decoded_frames_buffered, processBytes / metadata.block_align);
      if (data.length === 0) continue;

      if (bufferIsAllZero(data)) {
        const frameCount = data.length / metadata.block_align;
        addConstantFrames(states, metadata.channels, frameCount, 0);
        stats.frames_processed += frameCount;
      } else {
        stats.frames_processed += decodeFramesIntoPeaks(data, metadata, states);
      }
    }

    if (carry.length !== 0) throw new PeakCacheError(PEAK_CACHE_ERROR.BAD_AUDIO, "WAV data ended with a partial frame");
    if (stats.frames_processed !== metadata.frame_count) {
      throw new PeakCacheError(PEAK_CACHE_ERROR.BAD_AUDIO, "WAV frame count did not match processed frames", {
        expected: metadata.frame_count,
        actual: stats.frames_processed,
      });
    }

    return {
      levels: states.map(finalizeLevelState),
      stats,
    };
  } finally {
    await file.close();
  }
}

function decodeFramesIntoPeaks(data, metadata, states) {
  const bytesPerSample = metadata.bits_per_sample / 8;
  let frames = 0;
  for (let offset = 0; offset < data.length; offset += metadata.block_align) {
    for (let channel = 0; channel < metadata.channels; channel += 1) {
      const sample = readSample(data, offset + channel * bytesPerSample, metadata);
      addSample(states, channel, sample);
    }
    frames += 1;
  }
  return frames;
}

function addSample(states, channel, sample) {
  for (const state of states) addSampleToChannel(state.channels[channel], state.frames_per_peak, sample);
}

function addSampleToChannel(channelState, framesPerPeak, sample) {
  channelState.min = Math.min(channelState.min, sample);
  channelState.max = Math.max(channelState.max, sample);
  channelState.count += 1;
  if (channelState.count === framesPerPeak) flushChannel(channelState);
}

function addConstantFrames(states, channels, frameCount, sample) {
  for (const state of states) {
    for (let channel = 0; channel < channels; channel += 1) {
      addConstantFramesToChannel(state.channels[channel], state.frames_per_peak, frameCount, sample);
    }
  }
}

function addConstantFramesToChannel(channelState, framesPerPeak, frameCount, sample) {
  let remaining = frameCount;
  while (remaining > 0) {
    if (channelState.count === 0 && remaining >= framesPerPeak) {
      const fullPoints = Math.floor(remaining / framesPerPeak);
      for (let index = 0; index < fullPoints; index += 1) {
        channelState.min_values.push(roundPeak(sample));
        channelState.max_values.push(roundPeak(sample));
      }
      remaining -= fullPoints * framesPerPeak;
      continue;
    }

    const take = Math.min(remaining, framesPerPeak - channelState.count);
    channelState.min = Math.min(channelState.min, sample);
    channelState.max = Math.max(channelState.max, sample);
    channelState.count += take;
    remaining -= take;
    if (channelState.count === framesPerPeak) flushChannel(channelState);
  }
}

function flushChannel(channelState) {
  if (channelState.count === 0) return;
  channelState.min_values.push(roundPeak(channelState.min));
  channelState.max_values.push(roundPeak(channelState.max));
  channelState.min = Infinity;
  channelState.max = -Infinity;
  channelState.count = 0;
}

function finalizeLevelState(state) {
  for (const channel of state.channels) flushChannel(channel);
  const channels = state.channels.map((channel, index) => ({
    channel_index: index,
    min: channel.min_values,
    max: channel.max_values,
  }));
  return {
    frames_per_peak: state.frames_per_peak,
    points_per_channel: channels[0]?.min.length ?? 0,
    channels,
  };
}

function createLevelState(framesPerPeak, channels) {
  return {
    frames_per_peak: framesPerPeak,
    channels: Array.from({ length: channels }, () => ({
      min: Infinity,
      max: -Infinity,
      count: 0,
      min_values: [],
      max_values: [],
    })),
  };
}

function readSample(data, offset, metadata) {
  let sample;
  if (metadata.audio_format === 3 && metadata.bits_per_sample === 32) {
    sample = data.readFloatLE(offset);
  } else if (metadata.bits_per_sample === 16) {
    sample = data.readInt16LE(offset) / 32768;
  } else if (metadata.bits_per_sample === 24) {
    let value = data[offset] | (data[offset + 1] << 8) | (data[offset + 2] << 16);
    if (value & 0x800000) value |= 0xff000000;
    sample = value / 8388608;
  } else if (metadata.bits_per_sample === 32) {
    sample = data.readInt32LE(offset) / 2147483648;
  }
  if (!Number.isFinite(sample)) throw new PeakCacheError(PEAK_CACHE_ERROR.BAD_AUDIO, "WAV sample is not finite");
  return sample;
}

async function readUsablePeakCache(cachePath, expected) {
  try {
    const manifest = await readPeakCache(cachePath);
    if (isUsablePeakCache(manifest, expected)) return manifest;
  } catch (error) {
    if (error?.code !== "ENOENT" && !(error instanceof PeakCacheError && error.code === PEAK_CACHE_ERROR.CACHE_INVALID)) {
      throw error;
    }
  }
  return null;
}

function isUsablePeakCache(manifest, expected) {
  if (manifest.cache_key !== expected.cacheKey) return false;
  if (manifest.algorithm_version !== expected.algorithmVersion) return false;
  if (manifest.source?.media_sha256 !== expected.mediaSha256) return false;
  if (manifest.source?.frame_count !== expected.metadata.frame_count) return false;
  if (manifest.source?.data_bytes !== expected.metadata.data_bytes) return false;
  const manifestLevels = manifest.levels.map((level) => level.frames_per_peak);
  return arraysEqual(manifestLevels, expected.levels);
}

function validatePeakCacheShape(manifest, cachePath) {
  if (!manifest || typeof manifest !== "object") {
    throw new PeakCacheError(PEAK_CACHE_ERROR.CACHE_INVALID, "peak cache manifest is not an object", { cachePath });
  }
  if (manifest.schema_version !== PEAK_CACHE_SCHEMA_VERSION || manifest.kind !== "waveform-peaks") {
    throw new PeakCacheError(PEAK_CACHE_ERROR.CACHE_INVALID, "peak cache schema is invalid", { cachePath });
  }
  if (!/^[0-9a-f]{64}$/u.test(String(manifest.cache_key))) {
    throw new PeakCacheError(PEAK_CACHE_ERROR.CACHE_INVALID, "peak cache key is invalid", { cachePath });
  }
  if (!Array.isArray(manifest.levels) || manifest.levels.length === 0) {
    throw new PeakCacheError(PEAK_CACHE_ERROR.CACHE_INVALID, "peak cache levels are invalid", { cachePath });
  }
}

async function writePeakCacheAtomically(cachePath, manifest) {
  await mkdir(dirname(cachePath), { recursive: true });
  const tempPath = `${cachePath}.${process.pid}.tmp`;
  try {
    await writeFile(tempPath, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
    await rename(tempPath, cachePath);
  } catch (error) {
    await rm(tempPath, { force: true }).catch(() => {});
    throw new PeakCacheError(PEAK_CACHE_ERROR.CACHE_WRITE_FAILED, "failed to write peak cache", {
      cachePath,
      message: error instanceof Error ? error.message : String(error),
    });
  }
}

function normalizeGenerateOptions(options) {
  const projectRoot = options.projectRoot ? resolve(options.projectRoot) : null;
  const sourcePath = options.sourcePath ? resolve(options.sourcePath) : null;
  const assetId = options.assetId ? String(options.assetId) : "";
  const mediaSha256 = normalizeHash(options.mediaSha256);
  const algorithmVersion = String(options.algorithmVersion ?? PEAK_CACHE_ALGORITHM_VERSION);
  const levels = normalizeLevels(options.levels);
  const chunkBytes = Number(options.chunkBytes);
  if (!projectRoot || !sourcePath || !assetId || !mediaSha256 || !algorithmVersion || !Number.isInteger(chunkBytes) || chunkBytes <= 0) {
    throw new PeakCacheError(PEAK_CACHE_ERROR.INVALID_ARGUMENT, "peak cache requires sourcePath, projectRoot, assetId, mediaSha256, algorithmVersion and positive chunkBytes");
  }
  assertInside(projectRoot, sourcePath, PEAK_CACHE_ERROR.SOURCE_OUTSIDE_PROJECT, "source path for peak cache must be inside the project root");
  const cacheRoot = options.cacheRoot ? resolve(options.cacheRoot) : resolve(projectRoot, "cache", "peaks");
  assertInside(projectRoot, cacheRoot, PEAK_CACHE_ERROR.CACHE_ESCAPE, "peak cache root escaped the project root");
  return {
    projectRoot,
    sourcePath,
    assetId,
    mediaSha256,
    algorithmVersion,
    levels,
    chunkBytes,
    cacheRoot,
  };
}

function normalizeLevels(levels) {
  if (!Array.isArray(levels) || levels.length === 0) {
    throw new PeakCacheError(PEAK_CACHE_ERROR.INVALID_ARGUMENT, "peak cache levels must be a non-empty array");
  }
  const normalized = [...new Set(levels.map((level) => Number(level)))].sort((a, b) => a - b);
  if (normalized.some((level) => !Number.isInteger(level) || level <= 0)) {
    throw new PeakCacheError(PEAK_CACHE_ERROR.INVALID_ARGUMENT, "peak cache levels must be positive integers");
  }
  return normalized;
}

function canonicalCacheKeyPayload(payload) {
  return {
    schema_version: PEAK_CACHE_SCHEMA_VERSION,
    asset_id: String(payload.assetId),
    media_sha256: normalizeHash(payload.mediaSha256),
    algorithm_version: String(payload.algorithmVersion),
    levels: normalizeLevels(payload.levels),
    format: payload.format,
  };
}

function formatSignature(metadata) {
  return {
    container: "wav",
    codec: metadata.codec,
    sample_rate_hz: metadata.sample_rate_hz,
    channels: metadata.channels,
    bits_per_sample: metadata.bits_per_sample,
    frame_count: metadata.frame_count,
    data_bytes: metadata.data_bytes,
  };
}

function matchesSupportedWavFormat(format) {
  if (!matchesInteger(format.channels, 1, 2)) return false;
  if (format.audio_format === 1 && [16, 24, 32].includes(format.bits_per_sample)) return true;
  return format.audio_format === 3 && format.bits_per_sample === 32;
}

async function readExact(file, position, length) {
  const buffer = Buffer.alloc(length);
  const { bytesRead } = await file.read(buffer, 0, length, position);
  if (bytesRead !== length) throw new PeakCacheError(PEAK_CACHE_ERROR.BAD_AUDIO, "unexpected EOF while reading WAV header");
  return buffer;
}

function bufferIsAllZero(buffer) {
  for (let index = 0; index < buffer.length; index += 1) {
    if (buffer[index] !== 0) return false;
  }
  return true;
}

function roundPeak(value) {
  const rounded = Number(value.toFixed(6));
  return Object.is(rounded, -0) ? 0 : rounded;
}

function normalizeHash(hash) {
  const value = String(hash ?? "").toLowerCase();
  if (!/^[0-9a-f]{64}$/u.test(value)) {
    throw new PeakCacheError(PEAK_CACHE_ERROR.INVALID_ARGUMENT, "mediaSha256 must be a 64-character lowercase or uppercase hex digest", { hash });
  }
  return value;
}

function sanitizePathSegment(value) {
  const sanitized = String(value).replace(/[^a-zA-Z0-9._-]/gu, "_");
  return sanitized.length > 0 ? sanitized : "peaks";
}

function assertInside(root, child, code, message) {
  if (!isInside(root, child)) throw new PeakCacheError(code, message, { root, child });
}

function isInside(root, child) {
  const relativePath = relative(root, child);
  return relativePath === "" || (!relativePath.startsWith("..") && !isAbsolute(relativePath));
}

function toPosixRelative(root, child) {
  return relative(root, child).replaceAll("\\", "/");
}

function matchesInteger(value, min, max) {
  return Number.isInteger(value) && value >= min && value <= max;
}

function arraysEqual(left, right) {
  return left.length === right.length && left.every((value, index) => value === right[index]);
}
