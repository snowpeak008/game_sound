import { mkdir, lstat, readFile, realpath, writeFile } from "node:fs/promises";
import { basename, dirname, isAbsolute, join, relative, resolve } from "node:path";

export const SAFE_AUDIO_IMPORT_ERROR = Object.freeze({
  SOURCE_OUTSIDE_ALLOWED_ROOT: "SAFE_AUDIO_IMPORT_SOURCE_OUTSIDE_ALLOWED_ROOT",
  SOURCE_NOT_FILE: "SAFE_AUDIO_IMPORT_SOURCE_NOT_FILE",
  SOURCE_SYMLINK_BLOCKED: "SAFE_AUDIO_IMPORT_SOURCE_SYMLINK_BLOCKED",
  RESOURCE_LIMIT_EXCEEDED: "SAFE_AUDIO_IMPORT_RESOURCE_LIMIT_EXCEEDED",
  BAD_AUDIO: "SAFE_AUDIO_IMPORT_BAD_AUDIO",
  UNSUPPORTED_AUDIO: "SAFE_AUDIO_IMPORT_UNSUPPORTED_AUDIO",
  WORKCOPY_ESCAPE: "SAFE_AUDIO_IMPORT_WORKCOPY_ESCAPE",
  INVALID_ARGUMENT: "SAFE_AUDIO_IMPORT_INVALID_ARGUMENT",
});

export const SAFE_AUDIO_IMPORT_LIMITS = Object.freeze({
  MAX_SOURCE_BYTES: 1024 * 1024 * 1024,
  MAX_FRAME_COUNT: 48_000 * 60 * 60,
});

export class SafeAudioImportError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "SafeAudioImportError";
    this.code = code;
    this.details = details;
  }
}

export async function importAudioToWorkcopy({
  sourcePath,
  allowedRoots,
  projectRoot,
  blobStore,
  assetId,
  rightsRecordId,
}) {
  if (!sourcePath || !Array.isArray(allowedRoots) || allowedRoots.length === 0 || !projectRoot || !blobStore || !assetId || !rightsRecordId) {
    throw new SafeAudioImportError(SAFE_AUDIO_IMPORT_ERROR.INVALID_ARGUMENT, "safe audio import requires source, roots, projectRoot, blobStore, assetId and rightsRecordId");
  }

  const source = await resolveAllowedSource(sourcePath, allowedRoots);
  const sourceStat = await lstat(source.resolvedPath);
  if (sourceStat.isSymbolicLink()) {
    throw new SafeAudioImportError(SAFE_AUDIO_IMPORT_ERROR.SOURCE_SYMLINK_BLOCKED, "symbolic links are not accepted as import sources", {
      sourcePath,
    });
  }
  if (!sourceStat.isFile()) {
    throw new SafeAudioImportError(SAFE_AUDIO_IMPORT_ERROR.SOURCE_NOT_FILE, "import source must be a file", { sourcePath });
  }
  if (sourceStat.size > SAFE_AUDIO_IMPORT_LIMITS.MAX_SOURCE_BYTES) {
    throw new SafeAudioImportError(SAFE_AUDIO_IMPORT_ERROR.RESOURCE_LIMIT_EXCEEDED, "import source exceeds the safe audio byte budget", {
      sourcePath,
      bytes: sourceStat.size,
      maxBytes: SAFE_AUDIO_IMPORT_LIMITS.MAX_SOURCE_BYTES,
    });
  }

  const bytes = await readFile(source.realPath);
  const probe = probeWav(bytes);
  const safeName = safeFileName(basename(source.realPath));
  const relativePath = join("assets", "source", assetId, safeName).replaceAll("\\", "/");
  const workcopyPath = resolve(projectRoot, relativePath);
  assertInside(resolve(projectRoot), workcopyPath, SAFE_AUDIO_IMPORT_ERROR.WORKCOPY_ESCAPE, "workcopy path escaped the project root");

  await mkdir(dirname(workcopyPath), { recursive: true });
  await writeFile(workcopyPath, bytes, { flag: "wx" });
  const blob = await blobStore.putBytes(bytes, {
    reference: {
      assetId,
      rightsRecordId,
      purpose: "source-import",
      displayName: safeName,
    },
  });

  return {
    source: {
      realPath: source.realPath,
      allowedRoot: source.allowedRoot,
      originalBytes: sourceStat.size,
    },
    workcopy: {
      path: workcopyPath,
      relativePath,
      bytes: bytes.byteLength,
    },
    probe,
    blob,
    assetDraft: {
      asset_id: assetId,
      kind: "source",
      relative_path: relativePath,
      media_sha256: blob.hash,
      rights_record_id: rightsRecordId,
      sample_rate_hz: probe.sample_rate_hz,
      channels: probe.channels,
      frame_count: probe.frame_count,
    },
  };
}

export async function resolveAllowedSource(sourcePath, allowedRoots) {
  const resolvedSource = resolve(sourcePath);
  const sourceRealPath = await realpath(resolvedSource);
  for (const root of allowedRoots) {
    const rootRealPath = await realpath(resolve(root));
    if (isInside(rootRealPath, sourceRealPath)) {
      return {
        resolvedPath: resolvedSource,
        realPath: sourceRealPath,
        allowedRoot: rootRealPath,
      };
    }
  }
  throw new SafeAudioImportError(SAFE_AUDIO_IMPORT_ERROR.SOURCE_OUTSIDE_ALLOWED_ROOT, "import source is outside allowed roots", {
    sourcePath,
    resolvedSource,
  });
}

export function probeWav(bytes) {
  const buffer = Buffer.isBuffer(bytes) ? bytes : Buffer.from(bytes);
  if (buffer.length < 44 || buffer.toString("ascii", 0, 4) !== "RIFF" || buffer.toString("ascii", 8, 12) !== "WAVE") {
    throw new SafeAudioImportError(SAFE_AUDIO_IMPORT_ERROR.BAD_AUDIO, "file is not a RIFF/WAVE audio file");
  }

  let offset = 12;
  let format = null;
  let dataBytes = null;
  while (offset + 8 <= buffer.length) {
    const chunkId = buffer.toString("ascii", offset, offset + 4);
    const chunkSize = buffer.readUInt32LE(offset + 4);
    const chunkStart = offset + 8;
    const chunkEnd = chunkStart + chunkSize;
    if (chunkEnd > buffer.length) {
      throw new SafeAudioImportError(SAFE_AUDIO_IMPORT_ERROR.BAD_AUDIO, "WAV chunk exceeds file length", { chunkId });
    }

    if (chunkId === "fmt ") {
      if (chunkSize < 16) throw new SafeAudioImportError(SAFE_AUDIO_IMPORT_ERROR.BAD_AUDIO, "WAV fmt chunk is too small");
      format = {
        audio_format: buffer.readUInt16LE(chunkStart),
        channels: buffer.readUInt16LE(chunkStart + 2),
        sample_rate_hz: buffer.readUInt32LE(chunkStart + 4),
        byte_rate: buffer.readUInt32LE(chunkStart + 8),
        block_align: buffer.readUInt16LE(chunkStart + 12),
        bits_per_sample: buffer.readUInt16LE(chunkStart + 14),
      };
    } else if (chunkId === "data") {
      dataBytes = chunkSize;
    }
    offset = chunkEnd + (chunkSize % 2);
  }

  if (!format || dataBytes === null) {
    throw new SafeAudioImportError(SAFE_AUDIO_IMPORT_ERROR.BAD_AUDIO, "WAV file is missing fmt or data chunks");
  }
  if (!matchesSupportedWavFormat(format)) {
    throw new SafeAudioImportError(SAFE_AUDIO_IMPORT_ERROR.UNSUPPORTED_AUDIO, "WAV format is not supported for safe import", { format });
  }
  if (format.sample_rate_hz !== 48_000) {
    throw new SafeAudioImportError(SAFE_AUDIO_IMPORT_ERROR.UNSUPPORTED_AUDIO, "safe import currently requires 48000 Hz WAV", { format });
  }
  if (dataBytes > SAFE_AUDIO_IMPORT_LIMITS.MAX_SOURCE_BYTES) {
    throw new SafeAudioImportError(SAFE_AUDIO_IMPORT_ERROR.RESOURCE_LIMIT_EXCEEDED, "WAV data exceeds the safe audio byte budget", {
      dataBytes,
      maxBytes: SAFE_AUDIO_IMPORT_LIMITS.MAX_SOURCE_BYTES,
    });
  }
  if (dataBytes % format.block_align !== 0) {
    throw new SafeAudioImportError(SAFE_AUDIO_IMPORT_ERROR.BAD_AUDIO, "WAV data chunk is not aligned to frames", { dataBytes });
  }
  const frameCount = dataBytes / format.block_align;
  if (frameCount > SAFE_AUDIO_IMPORT_LIMITS.MAX_FRAME_COUNT) {
    throw new SafeAudioImportError(SAFE_AUDIO_IMPORT_ERROR.RESOURCE_LIMIT_EXCEEDED, "WAV data exceeds the safe audio frame budget", {
      frameCount,
      maxFrameCount: SAFE_AUDIO_IMPORT_LIMITS.MAX_FRAME_COUNT,
    });
  }

  return {
    container: "wav",
    codec: format.audio_format === 3 ? "pcm_f32le" : `pcm_s${format.bits_per_sample}le`,
    sample_rate_hz: format.sample_rate_hz,
    channels: format.channels,
    bits_per_sample: format.bits_per_sample,
    frame_count: frameCount,
  };
}

function matchesSupportedWavFormat(format) {
  if (!matchesInteger(format.channels, 1, 2)) return false;
  if (format.audio_format === 1 && [16, 24, 32].includes(format.bits_per_sample)) return true;
  return format.audio_format === 3 && format.bits_per_sample === 32;
}

function safeFileName(name) {
  const sanitized = name.normalize("NFC").replace(/[<>:"/\\|?*\u0000-\u001f]/gu, "_").replace(/[. ]+$/u, "");
  if (!sanitized || sanitized === "." || sanitized === "..") return "imported.wav";
  return sanitized;
}

function assertInside(root, child, code, message) {
  if (!isInside(root, child)) throw new SafeAudioImportError(code, message, { root, child });
}

function isInside(root, child) {
  const relativePath = relative(root, child);
  return relativePath === "" || (!relativePath.startsWith("..") && !isAbsolute(relativePath));
}

function matchesInteger(value, min, max) {
  return Number.isInteger(value) && value >= min && value <= max;
}
