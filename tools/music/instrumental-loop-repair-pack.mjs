import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DEFAULT_STRUCTURE_PACK = ".project-evidence/tests/PX-052-structure-postprocess-pack/manifest.json";
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-059-instrumental-loop-repair";
const TASK_ID = "PX-059";
const SAMPLE_RATE_HZ = 48000;
const DEFAULT_WINDOW_FRAMES = 4096;
const LOOP_PROXY_LIMITS = Object.freeze({
  waveform_rms_delta_max: 0.03,
  energy_delta_db_max: 2
});

export async function buildPx059InstrumentalLoopRepairPack({
  projectRoot = REPO_ROOT,
  structurePackPath = DEFAULT_STRUCTURE_PACK,
  outputDir = DEFAULT_OUTPUT,
  windowFrames = DEFAULT_WINDOW_FRAMES,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const outputRoot = resolve(root, outputDir);
  await mkdir(outputRoot, { recursive: true });

  const structurePackAbsolutePath = resolve(root, structurePackPath);
  const structurePackBytes = await readFile(structurePackAbsolutePath);
  const structurePack = JSON.parse(structurePackBytes.toString("utf8"));
  const riskyInstrumentalItems = (structurePack.items ?? []).filter(isRiskyInstrumentalLoopItem);
  const items = [];
  for (const item of riskyInstrumentalItems) {
    items.push(await repairInstrumentalLoopItem({ root, outputRoot, item, windowFrames }));
  }

  const manifest = {
    schema_version: 1,
    task: TASK_ID,
    status:
      items.length > 0
        ? "px059_instrumental_loop_repair_pack_ready_needs_listening"
        : "px059_no_instrumental_loop_risks",
    generated_at: now().toISOString(),
    source: {
      structure_pack_path: structurePackPath,
      structure_pack_sha256: sha256Bytes(structurePackBytes),
      structure_pack_status: structurePack.status ?? null,
      selected_item_count: riskyInstrumentalItems.length
    },
    repair_policy: {
      algorithm: "endpoint-window-equal-power-match-v1",
      input_range: "instrumental loop playable_start_frame..playable_end_frame",
      output_audio: "loop-only 48 kHz stereo PCM24 WAV",
      window_frames: windowFrames,
      selection_rule: "source_task=PX-051 and loop_metrics.classification=machine_loop_proxy_risky_needs_edit",
      legacy_loop_proxy_limits: LOOP_PROXY_LIMITS,
      human_listening_required_before_quality_claim: true,
      notes: [
        "This is a deterministic local edit for loop endpoint proxy repair.",
        "It does not regenerate composition, improve musical taste by itself, or replace human listening."
      ]
    },
    items,
    summary: summarize(items),
    boundaries: {
      local_offline_source_development: true,
      active_model_inference_run: false,
      worker_spawned: false,
      ffmpeg_invoked: false,
      network_required: false,
      audio_rewrite_run_by_this_tool: items.length > 0,
      user_project_mutated: false,
      unity_project_mutated: false,
      final_quality_claim: false,
      can_replace_mg003: false,
      provider_green: false
    }
  };
  await writeJson(join(outputRoot, "manifest.json"), manifest);
  await writeFile(join(outputRoot, "README.md"), buildReadme(manifest), "utf8");
  return manifest;
}

function isRiskyInstrumentalLoopItem(item) {
  return (
    item?.source_task === "PX-051" &&
    item?.structure?.loop_segment &&
    item?.loop_metrics?.classification === "machine_loop_proxy_risky_needs_edit"
  );
}

async function repairInstrumentalLoopItem({ root, outputRoot, item, windowFrames }) {
  const sourceAudioPath = resolveAudioPath(root, item.source_audio_path);
  const sourceAudioBytes = await readFile(sourceAudioPath);
  const sourceSha256 = sha256Bytes(sourceAudioBytes);
  if (item.sha256 && item.sha256 !== sourceSha256) {
    throw new Error(`PX-059 source SHA-256 mismatch for ${item.item_id ?? item.track_id}`);
  }

  const audio = decodeWav(sourceAudioBytes);
  const loop = normalizeLoopSegment(item.structure.loop_segment, audio.frame_count);
  const loopSamples = extractFrames(audio.samples, audio.channels, loop.playable_start_frame, loop.playable_end_frame);
  const normalizedWindowFrames = normalizeWindowFrames(windowFrames, loopSamples.length / audio.channels);
  const sourceLoopMetrics = loopProxyMetrics(loopSamples, audio.channels, normalizedWindowFrames);
  const repair = repairEndpointWindow(loopSamples, audio.channels, normalizedWindowFrames);
  const repairedLoopMetrics = loopProxyMetrics(repair.samples, audio.channels, normalizedWindowFrames);
  const listeningRepair = repairWrappedCrossfade(loopSamples, audio.channels, normalizedWindowFrames);
  const wrappedCrossfadeMetrics = wrappedCrossfadeLoopMetrics(listeningRepair.samples, audio.channels, normalizedWindowFrames);
  const renderedWav = encodePcm24Wav({
    samples: repair.samples,
    channels: audio.channels,
    sampleRateHz: audio.sample_rate_hz
  });
  const listeningWav = encodePcm24Wav({
    samples: listeningRepair.samples,
    channels: audio.channels,
    sampleRateHz: audio.sample_rate_hz
  });
  const itemOutputDir = join(outputRoot, "audio", item.item_id);
  await mkdir(itemOutputDir, { recursive: true });
  const outputPath = join(itemOutputDir, "loop-repaired-24bit.wav");
  const listeningOutputPath = join(itemOutputDir, "loop-wrapped-crossfade-listening-24bit.wav");
  await writeFile(outputPath, renderedWav);
  await writeFile(listeningOutputPath, listeningWav);

  return {
    item_id: item.item_id,
    source_task: item.source_task,
    track_id: item.track_id,
    title: item.title,
    rank: item.rank,
    preset_id: item.preset_id,
    focus: item.focus,
    seed: item.seed,
    source_audio_path: toProjectPath(root, sourceAudioPath),
    source_sha256: sourceSha256,
    source_sha256_match: true,
    output_audio_path: toProjectPath(root, outputPath),
    output_sha256: sha256Bytes(renderedWav),
    output_bytes: renderedWav.byteLength,
    output_audio: {
      sample_rate_hz: audio.sample_rate_hz,
      channels: audio.channels,
      bits_per_sample: 24,
      frame_count: repair.samples.length / audio.channels,
      duration_seconds: round((repair.samples.length / audio.channels) / audio.sample_rate_hz, 3),
      codec: "pcm_s24le"
    },
    listening_audio_path: toProjectPath(root, listeningOutputPath),
    listening_sha256: sha256Bytes(listeningWav),
    listening_bytes: listeningWav.byteLength,
    listening_audio: {
      sample_rate_hz: audio.sample_rate_hz,
      channels: audio.channels,
      bits_per_sample: 24,
      frame_count: listeningRepair.samples.length / audio.channels,
      duration_seconds: round((listeningRepair.samples.length / audio.channels) / audio.sample_rate_hz, 3),
      codec: "pcm_s24le"
    },
    source_loop_segment: {
      ...loop,
      playable_frame_count: loop.playable_end_frame - loop.playable_start_frame
    },
    source_loop_metrics: sourceLoopMetrics,
    repaired_loop_metrics: repairedLoopMetrics,
    wrapped_crossfade_metrics: wrappedCrossfadeMetrics,
    repair: {
      algorithm: "endpoint-window-equal-power-match-v1",
      listening_algorithm: "wrapped-crossfade-overlap-add-v1",
      window_frames: repair.window_frames,
      samples_rewritten_per_channel: repair.window_frames * 2,
      listening_crossfade_frames: listeningRepair.crossfade_frames,
      output_kind: "loop_only_playable_region",
      artifact_risk: "machine_endpoint_edit_needs_human_listening"
    },
    quality_gate: {
      machine_loop_proxy_repaired:
        repairedLoopMetrics.classification === "machine_loop_proxy_ok_needs_listening",
      wrapped_crossfade_boundary_ready:
        wrappedCrossfadeMetrics.classification === "loop_boundary_crossfade_ok_needs_listening",
      human_listening_required: true,
      final_quality_claim: false,
      provider_green: false
    }
  };
}

function decodeWav(buffer) {
  if (buffer.byteLength < 44 || buffer.toString("ascii", 0, 4) !== "RIFF" || buffer.toString("ascii", 8, 12) !== "WAVE") {
    throw new Error("PX-059 input is not a RIFF/WAVE file");
  }
  let offset = 12;
  let format = null;
  let dataStart = null;
  let dataBytes = null;
  while (offset + 8 <= buffer.byteLength) {
    const chunkId = buffer.toString("ascii", offset, offset + 4);
    const chunkSize = buffer.readUInt32LE(offset + 4);
    const chunkStart = offset + 8;
    const chunkEnd = chunkStart + chunkSize;
    if (chunkEnd > buffer.byteLength) throw new Error(`PX-059 WAV chunk exceeds file length: ${chunkId}`);
    if (chunkId === "fmt ") {
      if (chunkSize < 16) throw new Error("PX-059 WAV fmt chunk is too small");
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
  if (!format || dataStart === null) throw new Error("PX-059 WAV file is missing fmt or data chunk");
  if (format.sample_rate_hz !== SAMPLE_RATE_HZ || ![1, 2].includes(format.channels)) {
    throw new Error("PX-059 requires 48 kHz mono/stereo WAV");
  }
  if (!isSupportedWav(format)) throw new Error(`PX-059 unsupported WAV format: ${format.audio_format}/${format.bits_per_sample}`);
  if (dataBytes % format.block_align !== 0) throw new Error("PX-059 WAV data is not frame aligned");

  const frameCount = dataBytes / format.block_align;
  const samples = new Float64Array(frameCount * format.channels);
  const bytesPerSample = format.bits_per_sample / 8;
  let writeIndex = 0;
  for (let frame = 0; frame < frameCount; frame += 1) {
    const frameOffset = dataStart + frame * format.block_align;
    for (let channel = 0; channel < format.channels; channel += 1) {
      samples[writeIndex] = readSample(buffer, frameOffset + channel * bytesPerSample, format);
      writeIndex += 1;
    }
  }
  return {
    sample_rate_hz: format.sample_rate_hz,
    channels: format.channels,
    bits_per_sample: format.bits_per_sample,
    codec: format.audio_format === 3 ? "pcm_f32le" : `pcm_s${format.bits_per_sample}le`,
    frame_count: frameCount,
    samples
  };
}

function isSupportedWav(format) {
  if (![16, 24, 32].includes(format.bits_per_sample)) return false;
  if (format.audio_format === 1) return true;
  if (format.audio_format === 3) return format.bits_per_sample === 32;
  return format.audio_format === 65534;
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
  if (!Number.isFinite(value)) throw new Error("PX-059 WAV sample is not finite");
  return value;
}

function extractFrames(samples, channels, startFrame, endFrame) {
  const frameCount = endFrame - startFrame;
  const output = new Float64Array(frameCount * channels);
  const startOffset = startFrame * channels;
  for (let index = 0; index < output.length; index += 1) output[index] = samples[startOffset + index] ?? 0;
  return output;
}

function repairEndpointWindow(samples, channels, windowFrames) {
  const frameCount = samples.length / channels;
  const output = new Float64Array(samples);
  for (let frame = 0; frame < windowFrames; frame += 1) {
    const ratio = windowFrames <= 1 ? 1 : frame / (windowFrames - 1);
    const headGain = Math.sin((ratio * Math.PI) / 2);
    const tailGain = Math.cos((ratio * Math.PI) / 2);
    for (let channel = 0; channel < channels; channel += 1) {
      const headIndex = frame * channels + channel;
      const tailIndex = (frameCount - windowFrames + frame) * channels + channel;
      const blended = clamp(samples[tailIndex] * tailGain + samples[headIndex] * headGain, -0.999999, 0.999999);
      output[headIndex] = blended;
      output[tailIndex] = blended;
    }
  }
  return { samples: output, window_frames: windowFrames };
}

function repairWrappedCrossfade(samples, channels, crossfadeFrames) {
  const frameCount = samples.length / channels;
  const normalizedCrossfadeFrames = normalizeWindowFrames(crossfadeFrames, frameCount);
  const outputFrameCount = frameCount - normalizedCrossfadeFrames;
  if (outputFrameCount <= normalizedCrossfadeFrames) throw new Error("PX-059 loop is too short for wrapped crossfade repair");
  const output = new Float64Array(outputFrameCount * channels);
  for (let index = 0; index < output.length; index += 1) output[index] = samples[index] ?? 0;
  for (let frame = 0; frame < normalizedCrossfadeFrames; frame += 1) {
    const ratio = normalizedCrossfadeFrames <= 1 ? 1 : frame / (normalizedCrossfadeFrames - 1);
    const headGain = Math.sin((ratio * Math.PI) / 2);
    const tailGain = Math.cos((ratio * Math.PI) / 2);
    for (let channel = 0; channel < channels; channel += 1) {
      const headIndex = frame * channels + channel;
      const tailIndex = (outputFrameCount + frame) * channels + channel;
      output[headIndex] = clamp(samples[tailIndex] * tailGain + samples[headIndex] * headGain, -0.999999, 0.999999);
    }
  }
  return { samples: output, crossfade_frames: normalizedCrossfadeFrames };
}

function loopProxyMetrics(samples, channels, requestedWindowFrames) {
  const frameCount = samples.length / channels;
  const windowFrames = normalizeWindowFrames(requestedWindowFrames, frameCount);
  let sumSquares = 0;
  let peak = 0;
  let headSquares = 0;
  let tailSquares = 0;
  for (let frame = 0; frame < windowFrames; frame += 1) {
    const head = monoFrame(samples, channels, frame);
    const tail = monoFrame(samples, channels, frameCount - windowFrames + frame);
    const diff = tail - head;
    sumSquares += diff * diff;
    peak = Math.max(peak, Math.abs(diff));
    headSquares += head * head;
    tailSquares += tail * tail;
  }
  const waveformRmsDelta = Math.sqrt(sumSquares / windowFrames);
  const headRmsDbfs = linearToDbfs(Math.sqrt(headSquares / windowFrames));
  const tailRmsDbfs = linearToDbfs(Math.sqrt(tailSquares / windowFrames));
  const energyDeltaDb = Math.abs(headRmsDbfs - tailRmsDbfs);
  const classification =
    waveformRmsDelta <= LOOP_PROXY_LIMITS.waveform_rms_delta_max && energyDeltaDb <= LOOP_PROXY_LIMITS.energy_delta_db_max
      ? "machine_loop_proxy_ok_needs_listening"
      : "machine_loop_proxy_risky_needs_edit";
  return {
    window_frames: windowFrames,
    waveform_rms_delta: round(waveformRmsDelta, 6),
    waveform_peak_delta: round(peak, 6),
    head_rms_dbfs: headRmsDbfs,
    tail_rms_dbfs: tailRmsDbfs,
    energy_delta_db: round(energyDeltaDb, 3),
    boundary_frame_peak_delta: boundaryFramePeakDelta(samples, channels),
    classification
  };
}

function wrappedCrossfadeLoopMetrics(samples, channels, requestedWindowFrames) {
  const frameCount = samples.length / channels;
  const windowFrames = normalizeWindowFrames(requestedWindowFrames, frameCount);
  const boundaryPeakDelta = boundaryFramePeakDelta(samples, channels);
  const crossfadeExitPeakDelta = framePairPeakDelta(samples, channels, windowFrames - 1, windowFrames);
  const stats = audioStats(samples);
  const classification =
    boundaryPeakDelta <= 0.08 && crossfadeExitPeakDelta <= 0.08
      ? "loop_boundary_crossfade_ok_needs_listening"
      : "loop_boundary_crossfade_attention_needs_listening";
  return {
    crossfade_frames: windowFrames,
    boundary_frame_peak_delta: boundaryPeakDelta,
    crossfade_exit_peak_delta: round(crossfadeExitPeakDelta, 6),
    output_peak_dbfs: stats.peak_dbfs,
    output_rms_dbfs: stats.rms_dbfs,
    classification
  };
}

function monoFrame(samples, channels, frame) {
  let sum = 0;
  const offset = frame * channels;
  for (let channel = 0; channel < channels; channel += 1) sum += samples[offset + channel] ?? 0;
  return sum / channels;
}

function boundaryFramePeakDelta(samples, channels) {
  const frameCount = samples.length / channels;
  let peak = 0;
  for (let channel = 0; channel < channels; channel += 1) {
    peak = Math.max(peak, Math.abs((samples[(frameCount - 1) * channels + channel] ?? 0) - (samples[channel] ?? 0)));
  }
  return round(peak, 6);
}

function framePairPeakDelta(samples, channels, leftFrame, rightFrame) {
  let peak = 0;
  for (let channel = 0; channel < channels; channel += 1) {
    peak = Math.max(peak, Math.abs((samples[leftFrame * channels + channel] ?? 0) - (samples[rightFrame * channels + channel] ?? 0)));
  }
  return peak;
}

function audioStats(samples) {
  let sumSquares = 0;
  let peak = 0;
  for (const sample of samples) {
    sumSquares += sample * sample;
    peak = Math.max(peak, Math.abs(sample));
  }
  return {
    peak_dbfs: linearToDbfs(peak),
    rms_dbfs: linearToDbfs(Math.sqrt(sumSquares / samples.length))
  };
}

function normalizeLoopSegment(loop, audioFrameCount) {
  const start = Number(loop.playable_start_frame);
  const end = Number(loop.playable_end_frame);
  if (!Number.isSafeInteger(start) || !Number.isSafeInteger(end) || start < 0 || end > audioFrameCount || end <= start) {
    throw new Error("PX-059 loop playable range is invalid");
  }
  return {
    segment_id: loop.segment_id ?? "loop",
    role: loop.role ?? "loop",
    start_frame: Number(loop.start_frame),
    end_frame: Number(loop.end_frame),
    playable_start_frame: start,
    playable_end_frame: end,
    handle_in_frames: Number(loop.handle_in_frames ?? 0),
    handle_out_frames: Number(loop.handle_out_frames ?? 0)
  };
}

function normalizeWindowFrames(value, frameCount) {
  const requested = Number(value);
  if (!Number.isSafeInteger(requested) || requested < 32) throw new Error("PX-059 window_frames must be an integer >= 32");
  const maxWindow = Math.floor(frameCount / 2);
  if (maxWindow < 32) throw new Error("PX-059 loop is too short for repair window");
  return Math.min(requested, maxWindow);
}

function encodePcm24Wav({ samples, channels, sampleRateHz }) {
  const frameCount = samples.length / channels;
  const bitsPerSample = 24;
  const bytesPerSample = bitsPerSample / 8;
  const blockAlign = channels * bytesPerSample;
  const byteRate = sampleRateHz * blockAlign;
  const dataBytes = frameCount * blockAlign;
  const buffer = Buffer.alloc(44 + dataBytes);
  buffer.write("RIFF", 0, "ascii");
  buffer.writeUInt32LE(buffer.byteLength - 8, 4);
  buffer.write("WAVE", 8, "ascii");
  buffer.write("fmt ", 12, "ascii");
  buffer.writeUInt32LE(16, 16);
  buffer.writeUInt16LE(1, 20);
  buffer.writeUInt16LE(channels, 22);
  buffer.writeUInt32LE(sampleRateHz, 24);
  buffer.writeUInt32LE(byteRate, 28);
  buffer.writeUInt16LE(blockAlign, 32);
  buffer.writeUInt16LE(bitsPerSample, 34);
  buffer.write("data", 36, "ascii");
  buffer.writeUInt32LE(dataBytes, 40);
  for (let frame = 0; frame < frameCount; frame += 1) {
    for (let channel = 0; channel < channels; channel += 1) {
      const offset = 44 + frame * blockAlign + channel * bytesPerSample;
      const sample = Math.round(clamp(samples[frame * channels + channel] ?? 0, -1, 0.999999) * 8388607);
      buffer.writeIntLE(sample, offset, 3);
    }
  }
  return buffer;
}

function summarize(items) {
  const repairedAudioCount = items.filter((item) => item.output_audio_path).length;
  const listeningAudioCount = items.filter((item) => item.listening_audio_path).length;
  const repairedLoopProxyOkCount = items.filter(
    (item) => item.repaired_loop_metrics.classification === "machine_loop_proxy_ok_needs_listening"
  ).length;
  const wrappedCrossfadeBoundaryOkCount = items.filter(
    (item) => item.wrapped_crossfade_metrics.classification === "loop_boundary_crossfade_ok_needs_listening"
  ).length;
  const sourceLoopProxyRiskyCount = items.filter(
    (item) => item.source_loop_metrics.classification === "machine_loop_proxy_risky_needs_edit"
  ).length;
  return {
    source_item_count: items.length,
    source_loop_proxy_risky_count: sourceLoopProxyRiskyCount,
    repaired_audio_count: repairedAudioCount,
    repaired_loop_proxy_ok_count: repairedLoopProxyOkCount,
    listening_audio_count: listeningAudioCount,
    wrapped_crossfade_boundary_ok_count: wrappedCrossfadeBoundaryOkCount,
    human_listening_required_count: items.length,
    final_quality_claim: false,
    provider_green: false
  };
}

function buildReadme(manifest) {
  const rows = manifest.items
    .map(
      (item) =>
        `| ${item.item_id} | ${item.title} | ${item.source_loop_metrics.energy_delta_db} | ${item.repaired_loop_metrics.energy_delta_db} | ${item.wrapped_crossfade_metrics.boundary_frame_peak_delta} | ${item.output_audio_path} | ${item.listening_audio_path} |`
    )
    .join("\n");
  return `# PX-059 Instrumental Loop Repair Pack

Status: \`${manifest.status}\`

This pack rewrites only the playable loop region for instrumental candidates
that PX-052/PX-057 marked as loop-proxy risky. It produces loop-only 48 kHz
stereo PCM24 WAV files and machine-readable before/after loop proxy metrics.

It does not run a model, worker, FFmpeg, Unity, network calls, or user project
mutation. It does not claim final music quality, MG-003 approval, provider green
status, or commercial/release readiness.

| Item | Title | Source Energy Delta dB | Repaired Energy Delta dB | Crossfade Boundary Delta | Proxy Output | Listening Output |
|---|---|---:|---:|---:|---|---|
${rows}
`;
}

function resolveAudioPath(root, value) {
  if (!value) throw new Error("PX-059 source audio path is missing");
  return isAbsolute(value) ? value : resolve(root, value);
}

async function writeJson(path, value) {
  await writeFile(path, JSON.stringify(value, null, 2) + "\n", "utf8");
}

function sha256Bytes(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function toProjectPath(root, absolutePath) {
  return relative(root, absolutePath).replaceAll("\\", "/");
}

function linearToDbfs(value) {
  if (value <= 0 || !Number.isFinite(value)) return -120;
  return round(20 * Math.log10(value), 3);
}

function round(value, digits = 3) {
  return Number(Number(value).toFixed(digits));
}

function clamp(value, min, max) {
  return Math.max(min, Math.min(max, value));
}

function parseArgs(argv) {
  const args = {};
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--structure-pack") args.structurePackPath = argv[++index];
    else if (arg === "--output") args.outputDir = argv[++index];
    else if (arg === "--window-frames") args.windowFrames = Number(argv[++index]);
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return args;
}

async function main() {
  const manifest = await buildPx059InstrumentalLoopRepairPack(parseArgs(process.argv.slice(2)));
  console.log(JSON.stringify({ status: manifest.status, summary: manifest.summary }, null, 2));
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
