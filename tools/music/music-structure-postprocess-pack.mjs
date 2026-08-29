import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DEFAULT_VOCAL_SCREENING = ".project-evidence/tests/PX-047-vocal-batch-screening/screening-report.json";
const DEFAULT_INSTRUMENTAL_SCREENING = ".project-evidence/tests/PX-051-instrumental-batch-screening/screening-report.json";
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-052-structure-postprocess-pack";
const TASK_ID = "PX-052";
const SAMPLE_RATE_HZ = 48000;

export async function buildPx052StructurePostprocessPack({
  projectRoot = REPO_ROOT,
  vocalScreeningPath = DEFAULT_VOCAL_SCREENING,
  instrumentalScreeningPath = DEFAULT_INSTRUMENTAL_SCREENING,
  outputDir = DEFAULT_OUTPUT,
  maxRankPerTrack = 2,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const outputRoot = resolve(root, outputDir);
  await mkdir(outputRoot, { recursive: true });

  const screenings = await readAvailableScreenings(root, [
    { kind: "vocal_song", path: vocalScreeningPath },
    { kind: "instrumental_loop", path: instrumentalScreeningPath }
  ]);
  const items = [];
  for (const screening of screenings) {
    for (const track of screening.report.tracks ?? []) {
      for (const candidate of (track.selected_candidates ?? []).filter((item) => Number(item.rank) <= maxRankPerTrack)) {
        items.push(await analyzeCandidate({ root, screening, track, candidate }));
      }
    }
  }

  const manifest = {
    schema_version: 1,
    task: TASK_ID,
    status: items.length > 0 ? "px052_structure_postprocess_pack_ready" : "px052_no_candidates",
    generated_at: now().toISOString(),
    source: {
      vocal_screening_path: vocalScreeningPath,
      instrumental_screening_path: instrumentalScreeningPath,
      loaded_screenings: screenings.map((screening) => ({
        task: screening.report.task,
        kind: screening.kind,
        path: screening.path,
        status: screening.report.status
      }))
    },
    analysis_policy: {
      max_rank_per_track: maxRankPerTrack,
      section_energy_required: true,
      postprocess_checks: ["sha256_match", "duration", "sample_rate", "channels", "peak_guard", "rms_review_range", "fade_tail_proxy"],
      instrumental_loop_checks: ["loop_head_tail_waveform_delta", "loop_head_tail_energy_delta"],
      human_review_required_before_quality_claim: true
    },
    items,
    summary: summarize(items),
    boundaries: {
      local_offline_source_development: true,
      model_generation_not_run_by_this_tool: true,
      audio_rewrite_not_run_by_this_tool: true,
      final_quality_claim: false,
      can_replace_mg003: false,
      provider_green: false
    }
  };
  await writeJson(join(outputRoot, "manifest.json"), manifest);
  await writeFile(join(outputRoot, "README.md"), buildReadme(manifest), "utf8");
  return manifest;
}

async function readAvailableScreenings(root, inputs) {
  const screenings = [];
  for (const input of inputs) {
    const absolutePath = resolve(root, input.path);
    try {
      screenings.push({ ...input, report: await readJson(absolutePath) });
    } catch (error) {
      if (error?.code !== "ENOENT") throw error;
    }
  }
  return screenings;
}

async function analyzeCandidate({ root, screening, track, candidate }) {
  const audioPath = resolveAudioPath(root, candidate.normalized_audio?.path);
  const bytes = await readFile(audioPath);
  const actualSha256 = sha256Bytes(bytes);
  const audio = decodeWavToMono(bytes);
  const structure = structurePlan({ kind: screening.kind, frameCount: audio.frame_count });
  const sectionMetrics = structure.sections.map((section) => sectionEnergy(audio.samples, section));
  const postprocess = postprocessChecks({
    expectedSha256: candidate.normalized_audio?.sha256,
    actualSha256,
    bytes: bytes.byteLength,
    audio,
    qa: candidate.qa,
    sectionMetrics
  });
  return {
    item_id: safeId(`${screening.report.task}-${track.track_id}-rank-${candidate.rank}`),
    source_task: screening.report.task,
    track_id: track.track_id,
    title: track.title,
    rank: candidate.rank,
    preset_id: candidate.preset_id,
    focus: candidate.focus,
    seed: candidate.seed,
    source_audio_path: toProjectPath(root, audioPath),
    sha256: actualSha256,
    audio: {
      sample_rate_hz: audio.sample_rate_hz,
      channels: audio.channels,
      bits_per_sample: audio.bits_per_sample,
      frame_count: audio.frame_count,
      duration_seconds: round(audio.frame_count / audio.sample_rate_hz, 3),
      codec: audio.codec
    },
    structure,
    section_metrics: sectionMetrics,
    structure_summary: structureSummary(sectionMetrics),
    loop_metrics: screening.kind === "instrumental_loop" ? loopProxyMetrics(audio.samples, structure.loop_segment) : null,
    postprocess,
    quality_gate: {
      machine_structure_postprocess_passed: postprocess.machine_checks_passed,
      human_listening_required: true,
      final_quality_claim: false,
      provider_green: false
    }
  };
}

function structurePlan({ kind, frameCount }) {
  if (kind === "instrumental_loop") {
    const introEnd = frameAtRatio(frameCount, 0.15);
    const loopEnd = frameAtRatio(frameCount, 0.85);
    const handle = Math.min(SAMPLE_RATE_HZ * 2, Math.max(256, Math.floor((loopEnd - introEnd) * 0.05)));
    const loop = {
      segment_id: "loop",
      role: "loop",
      start_frame: introEnd,
      end_frame: loopEnd,
      playable_start_frame: introEnd + handle,
      playable_end_frame: loopEnd - handle,
      handle_in_frames: handle,
      handle_out_frames: handle
    };
    return {
      kind: "intro_loop_outro_candidate",
      sections: [
        section("intro", 0, introEnd),
        section("loop", introEnd, loopEnd),
        section("outro", loopEnd, frameCount)
      ],
      loop_segment: loop
    };
  }
  return {
    kind: "vocal_song_full_form_candidate",
    sections: [
      section("intro", 0, frameAtRatio(frameCount, 0.15)),
      section("verse", frameAtRatio(frameCount, 0.15), frameAtRatio(frameCount, 0.4)),
      section("pre_chorus_or_lift", frameAtRatio(frameCount, 0.4), frameAtRatio(frameCount, 0.55)),
      section("chorus_or_hook", frameAtRatio(frameCount, 0.55), frameAtRatio(frameCount, 0.85)),
      section("outro", frameAtRatio(frameCount, 0.85), frameCount)
    ],
    loop_segment: null
  };
}

function section(label, startFrame, endFrame) {
  return {
    section_id: label,
    label,
    start_frame: startFrame,
    end_frame: Math.max(startFrame + 1, endFrame)
  };
}

function sectionEnergy(samples, sectionShape) {
  const start = sectionShape.start_frame;
  const end = Math.min(samples.length, sectionShape.end_frame);
  let sumSquares = 0;
  let peak = 0;
  for (let frame = start; frame < end; frame += 1) {
    const value = samples[frame] ?? 0;
    sumSquares += value * value;
    peak = Math.max(peak, Math.abs(value));
  }
  const frameCount = Math.max(1, end - start);
  return {
    ...sectionShape,
    frame_count: frameCount,
    rms_dbfs: linearToDbfs(Math.sqrt(sumSquares / frameCount)),
    peak_dbfs: linearToDbfs(peak)
  };
}

function structureSummary(sectionMetrics) {
  const rmsValues = sectionMetrics.map((sectionItem) => sectionItem.rms_dbfs).filter(Number.isFinite);
  const dynamicRangeDb = round(Math.max(...rmsValues) - Math.min(...rmsValues), 3);
  return {
    section_count: sectionMetrics.length,
    section_rms_range_db: dynamicRangeDb,
    section_motion_detected: dynamicRangeDb >= 1,
    loudest_section: maxBy(sectionMetrics, (item) => item.rms_dbfs)?.label ?? null,
    quietest_section: minBy(sectionMetrics, (item) => item.rms_dbfs)?.label ?? null
  };
}

function loopProxyMetrics(samples, loop) {
  const windowFrames = Math.min(4096, Math.max(256, Math.floor((loop.playable_end_frame - loop.playable_start_frame) / 8)));
  const headStart = loop.playable_start_frame;
  const tailStart = loop.playable_end_frame - windowFrames;
  let sumSquares = 0;
  let peak = 0;
  let headSquares = 0;
  let tailSquares = 0;
  for (let offset = 0; offset < windowFrames; offset += 1) {
    const head = samples[headStart + offset] ?? 0;
    const tail = samples[tailStart + offset] ?? 0;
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
  return {
    window_frames: windowFrames,
    waveform_rms_delta: round(waveformRmsDelta, 6),
    waveform_peak_delta: round(peak, 6),
    head_rms_dbfs: headRmsDbfs,
    tail_rms_dbfs: tailRmsDbfs,
    energy_delta_db: round(energyDeltaDb, 3),
    classification: waveformRmsDelta <= 0.03 && energyDeltaDb <= 2 ? "machine_loop_proxy_ok_needs_listening" : "machine_loop_proxy_risky_needs_edit"
  };
}

function postprocessChecks({ expectedSha256, actualSha256, bytes, audio, qa, sectionMetrics }) {
  const qaPeak = Number(qa?.peak_dbfs ?? NaN);
  const qaRms = Number(qa?.rms_dbfs ?? NaN);
  const tail = sectionMetrics.at(-1);
  const beforeTail = sectionMetrics.at(-2) ?? tail;
  const tailReductionDb = beforeTail && tail ? round(beforeTail.rms_dbfs - tail.rms_dbfs, 3) : null;
  const checks = {
    sha256_match: expectedSha256 ? expectedSha256 === actualSha256 : true,
    bytes_match: Number.isSafeInteger(bytes) && bytes > 44,
    sample_rate_48000: audio.sample_rate_hz === 48000,
    stereo: audio.channels === 2,
    duration_review_range: audio.frame_count >= 48_000 * 3,
    peak_guard: Number.isFinite(qaPeak) ? qaPeak <= -2.5 : false,
    rms_review_range: Number.isFinite(qaRms) ? qaRms >= -24 && qaRms <= -12 : false,
    fade_tail_proxy: Number.isFinite(tailReductionDb) ? tailReductionDb >= -3 : false
  };
  return {
    checks,
    target: {
      normalization: "48k stereo pcm_s24le, loudnorm I=-16 TP=-3 LRA=11",
      fade_tail_proxy_note: "tail section should not be louder than the preceding section by more than 3 dB"
    },
    qa_peak_dbfs: Number.isFinite(qaPeak) ? qaPeak : null,
    qa_rms_dbfs: Number.isFinite(qaRms) ? qaRms : null,
    tail_reduction_db: tailReductionDb,
    machine_checks_passed: Object.values(checks).every(Boolean)
  };
}

function summarize(items) {
  return {
    item_count: items.length,
    machine_postprocess_pass_count: items.filter((item) => item.postprocess.machine_checks_passed).length,
    loop_proxy_risky_count: items.filter((item) => item.loop_metrics?.classification === "machine_loop_proxy_risky_needs_edit").length,
    final_quality_claim: false,
    provider_green: false
  };
}

function decodeWavToMono(buffer) {
  if (buffer.toString("ascii", 0, 4) !== "RIFF" || buffer.toString("ascii", 8, 12) !== "WAVE") throw new Error("not a RIFF/WAVE file");
  let offset = 12;
  let format = null;
  let dataStart = null;
  let dataBytes = null;
  while (offset + 8 <= buffer.byteLength) {
    const chunkId = buffer.toString("ascii", offset, offset + 4);
    const chunkSize = buffer.readUInt32LE(offset + 4);
    const chunkStart = offset + 8;
    const chunkEnd = chunkStart + chunkSize;
    if (chunkEnd > buffer.byteLength) throw new Error(`WAV chunk exceeds file length: ${chunkId}`);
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
  if (!format || dataStart === null) throw new Error("WAV file missing fmt or data chunk");
  if (format.sample_rate_hz !== SAMPLE_RATE_HZ || ![1, 2].includes(format.channels)) throw new Error("PX-052 requires 48 kHz mono/stereo WAV");
  if (!isSupportedWav(format)) throw new Error(`PX-052 unsupported WAV format: ${format.audio_format}/${format.bits_per_sample}`);
  if (dataBytes % format.block_align !== 0) throw new Error("WAV data is not frame aligned");

  const frameCount = dataBytes / format.block_align;
  const samples = new Float32Array(frameCount);
  const bytesPerSample = format.bits_per_sample / 8;
  for (let frame = 0; frame < frameCount; frame += 1) {
    let sum = 0;
    for (let channel = 0; channel < format.channels; channel += 1) {
      sum += readSample(buffer, dataStart + frame * format.block_align + channel * bytesPerSample, format);
    }
    samples[frame] = sum / format.channels;
  }
  return {
    codec: format.audio_format === 3 ? "pcm_f32le" : `pcm_s${format.bits_per_sample}le`,
    sample_rate_hz: format.sample_rate_hz,
    channels: format.channels,
    bits_per_sample: format.bits_per_sample,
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
  if (format.audio_format === 3 && format.bits_per_sample === 32) return buffer.readFloatLE(offset);
  if (format.bits_per_sample === 16) return buffer.readInt16LE(offset) / 32768;
  if (format.bits_per_sample === 24) {
    let value = buffer[offset] | (buffer[offset + 1] << 8) | (buffer[offset + 2] << 16);
    if (value & 0x800000) value |= 0xff000000;
    return value / 8388608;
  }
  return buffer.readInt32LE(offset) / 2147483648;
}

function frameAtRatio(frameCount, ratio) {
  return Math.max(0, Math.min(frameCount - 1, Math.round(frameCount * ratio)));
}

function resolveAudioPath(root, value) {
  if (!value) throw new Error("candidate normalized audio path is missing");
  return isAbsolute(value) ? value : resolve(root, value);
}

function buildReadme(manifest) {
  const rows = manifest.items
    .map(
      (item) =>
        `| ${item.item_id} | ${item.title} | ${item.rank} | ${item.structure.kind} | ${item.structure_summary.section_rms_range_db} | ${item.postprocess.machine_checks_passed} | ${item.loop_metrics?.classification ?? "n/a"} |`
    )
    .join("\n");
  return `# PX-052 Structure And Postprocess Pack

Status: \`${manifest.status}\`

This pack adds machine-readable structure and postprocess evidence for selected
vocal and instrumental music candidates. It does not rewrite audio, run model
inference, approve subjective music quality, pass MG-003, or make a provider green.

| Item | Title | Rank | Structure | Section RMS Range dB | Postprocess Pass | Loop Proxy |
|---|---|---:|---|---:|---|---|
${rows}
`;
}

async function readJson(path) {
  return JSON.parse(await readFile(path, "utf8"));
}

async function writeJson(path, value) {
  await writeFile(path, JSON.stringify(value, null, 2) + "\n", "utf8");
}

function sha256Bytes(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function safeId(value) {
  return String(value).toLowerCase().replace(/[^a-z0-9]+/gu, "-").replace(/^-|-$/gu, "");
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

function maxBy(items, selector) {
  return items.reduce((best, item) => (best === null || selector(item) > selector(best) ? item : best), null);
}

function minBy(items, selector) {
  return items.reduce((best, item) => (best === null || selector(item) < selector(best) ? item : best), null);
}

function parseArgs(argv) {
  const args = {};
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--vocal-screening") args.vocalScreeningPath = argv[++index];
    else if (arg === "--instrumental-screening") args.instrumentalScreeningPath = argv[++index];
    else if (arg === "--output") args.outputDir = argv[++index];
    else if (arg === "--max-rank-per-track") args.maxRankPerTrack = Number(argv[++index]);
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return args;
}

async function main() {
  const manifest = await buildPx052StructurePostprocessPack(parseArgs(process.argv.slice(2)));
  console.log(JSON.stringify({ status: manifest.status, item_count: manifest.items.length, summary: manifest.summary }, null, 2));
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
