import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DEFAULT_STRUCTURE_PACK = ".project-evidence/tests/PX-052-structure-postprocess-pack/manifest.json";
const DEFAULT_SFX_BATCH = ".project-evidence/tests/PX-056-sfx-modelpack-batch/manifest.json";
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-057-audio-quality-audit";
const TASK_ID = "PX-057";
const SAMPLE_RATE_HZ = 48000;
const FINGERPRINT_BLOCKS = 32;

export async function buildPx057AudioQualityAuditPack({
  projectRoot = REPO_ROOT,
  structurePackPath = DEFAULT_STRUCTURE_PACK,
  sfxBatchPath = DEFAULT_SFX_BATCH,
  outputDir = DEFAULT_OUTPUT,
  similarityThreshold = 0.997,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const outputRoot = resolve(root, outputDir);
  await mkdir(outputRoot, { recursive: true });

  const structurePack = await readJsonWithHash(resolveInput(root, structurePackPath));
  const sfxBatch = await readOptionalJsonWithHash(resolveInput(root, sfxBatchPath));
  const musicItems = [];
  for (const item of structurePack.json.items ?? []) {
    if (item.source_audio_path) musicItems.push(await auditMusicItem({ root, item }));
  }
  const exactDuplicateGroups = buildExactDuplicateGroups(musicItems);
  const similarityPairs = buildSimilarityPairs(musicItems, similarityThreshold);
  const sfxAudit = buildSfxAudit(sfxBatch);
  const summary = summarize({ musicItems, exactDuplicateGroups, similarityPairs, sfxAudit });
  const manifest = {
    schema_version: 1,
    task: TASK_ID,
    status: statusFor(summary),
    generated_at: now().toISOString(),
    source: {
      structure_pack_path: toProjectPath(root, resolveInput(root, structurePackPath)),
      structure_pack_sha256: structurePack.sha256,
      sfx_batch_path: sfxBatch ? toProjectPath(root, resolveInput(root, sfxBatchPath)) : null,
      sfx_batch_sha256: sfxBatch?.sha256 ?? null
    },
    audit_policy: {
      fingerprint_algorithm: "local-energy-zcr-fingerprint-v1",
      fingerprint_blocks: FINGERPRINT_BLOCKS,
      duplicate_checks: ["exact_sha256", "local_proxy_similarity"],
      similarity_threshold: similarityThreshold,
      copyright_scope: "local_duplicate_and_similarity_preflight_only",
      external_reference_catalog_used: false,
      human_review_required_before_quality_claim: true
    },
    music_items: musicItems,
    exact_duplicate_groups: exactDuplicateGroups,
    similarity_pairs: similarityPairs,
    sfx_audit: sfxAudit,
    development_sequence_progress: [
      progressStep(11, "音乐/音效审核辅助", "implemented_source_stage", "PX-057 local fingerprint, duplicate and risk audit is available."),
      progressStep(12, "生成资产进入工程链路", "next", "Only candidates that pass source-stage review should be prepared for ProjectDocument/ExportProfile/Unity Bundle intake."),
      progressStep(13, "P1-024 桌面完整 E2E", "already_implemented_in_phase1", "Phase 1 E2E exists; current PX line still needs real generated assets to exercise it."),
      progressStep(14, "模型性能与失败恢复", "partially_covered", "Existing P2/P5 failure gates cover many cases; true SFX modelpack generation remains blocked."),
      progressStep(15, "MG-003 主观听审", "manual_later", "AI cannot approve subjective quality.")
    ],
    summary,
    boundaries: {
      local_offline_source_development: true,
      active_model_inference_run: false,
      worker_spawned: false,
      ffmpeg_invoked: false,
      network_required: false,
      external_copyright_database_checked: false,
      legal_clearance_claim: false,
      final_quality_claim: false,
      provider_green: false,
      can_replace_mg003: false
    }
  };
  await writeJson(join(outputRoot, "manifest.json"), manifest);
  await writeFile(join(outputRoot, "README.md"), buildReadme(manifest), "utf8");
  return manifest;
}

async function auditMusicItem({ root, item }) {
  const audioPath = resolveAudioPath(root, item.source_audio_path);
  const bytes = await readFile(audioPath);
  const sha256 = sha256Bytes(bytes);
  const audio = decodeWavToMono(bytes);
  const fingerprint = buildFingerprint(audio.samples);
  const risk_flags = riskFlagsFor({ item, audio, fingerprint, sha256 });
  return {
    audit_item_id: safeId(`${item.source_task}-${item.track_id}-rank-${item.rank}`),
    source_task: item.source_task,
    track_id: item.track_id,
    title: item.title,
    rank: item.rank,
    preset_id: item.preset_id,
    focus: item.focus ?? null,
    source_audio_path: toProjectPath(root, audioPath),
    expected_sha256: item.sha256 ?? null,
    sha256,
    sha256_match: item.sha256 ? item.sha256 === sha256 : true,
    audio: {
      sample_rate_hz: audio.sample_rate_hz,
      channels: audio.channels,
      bits_per_sample: audio.bits_per_sample,
      frame_count: audio.frame_count,
      duration_seconds: round(audio.frame_count / audio.sample_rate_hz, 3),
      codec: audio.codec
    },
    inherited_structure: {
      kind: item.structure?.kind ?? null,
      section_count: item.structure_summary?.section_count ?? item.structure?.sections?.length ?? null,
      section_motion_detected: item.structure_summary?.section_motion_detected ?? null,
      loop_proxy_classification: item.loop_metrics?.classification ?? null,
      machine_postprocess_passed: item.postprocess?.machine_checks_passed === true
    },
    audit_metrics: {
      integrated_rms_dbfs: fingerprint.integrated_rms_dbfs,
      peak_dbfs: fingerprint.peak_dbfs,
      crest_factor_db: fingerprint.crest_factor_db,
      rms_range_db: fingerprint.rms_range_db,
      zero_crossing_rate_mean: fingerprint.zero_crossing_rate_mean,
      near_silence_block_ratio: fingerprint.near_silence_block_ratio
    },
    fingerprint: {
      algorithm: "local-energy-zcr-fingerprint-v1",
      block_count: FINGERPRINT_BLOCKS,
      hash: fingerprint.hash,
      vector: fingerprint.vector
    },
    risk_flags,
    review_status: risk_flags.length > 0 ? "technical_attention_needs_edit_or_human_review" : "technical_audit_ready_needs_human_listening",
    review_boundary: {
      human_listening_required: true,
      external_copyright_check_required_for_release: true,
      final_quality_claim: false,
      provider_green: false
    }
  };
}

function riskFlagsFor({ item, audio, fingerprint, sha256 }) {
  const flags = [];
  if (item.sha256 && item.sha256 !== sha256) flags.push("sha256_mismatch");
  if (audio.sample_rate_hz !== SAMPLE_RATE_HZ) flags.push("sample_rate_not_48000");
  if (![1, 2].includes(audio.channels)) flags.push("unsupported_channel_count");
  if (item.postprocess?.machine_checks_passed !== true) flags.push("postprocess_attention");
  if (item.structure_summary?.section_motion_detected === false) flags.push("low_section_motion");
  if (item.loop_metrics?.classification === "machine_loop_proxy_risky_needs_edit") flags.push("loop_proxy_risky_needs_edit");
  if (fingerprint.near_silence_block_ratio > 0.25) flags.push("excess_near_silence_proxy");
  if (fingerprint.rms_range_db < 0.8) flags.push("low_dynamic_motion_proxy");
  return flags;
}

function buildExactDuplicateGroups(items) {
  const groups = new Map();
  for (const item of items) {
    const group = groups.get(item.sha256) ?? [];
    group.push(item.audit_item_id);
    groups.set(item.sha256, group);
  }
  return [...groups.entries()]
    .filter(([, ids]) => ids.length > 1)
    .map(([sha256, item_ids], index) => ({
      group_id: `exact-duplicate-${String(index + 1).padStart(2, "0")}`,
      sha256,
      item_ids,
      item_count: item_ids.length,
      review_action: "deduplicate_or_explain_before_asset_intake"
    }));
}

function buildSimilarityPairs(items, threshold) {
  const pairs = [];
  for (let leftIndex = 0; leftIndex < items.length; leftIndex += 1) {
    for (let rightIndex = leftIndex + 1; rightIndex < items.length; rightIndex += 1) {
      const left = items[leftIndex];
      const right = items[rightIndex];
      const similarity = cosineSimilarity(left.fingerprint.vector, right.fingerprint.vector);
      if (left.sha256 === right.sha256 || similarity >= threshold) {
        pairs.push({
          left_item_id: left.audit_item_id,
          right_item_id: right.audit_item_id,
          exact_sha256_match: left.sha256 === right.sha256,
          local_proxy_similarity: round(similarity, 6),
          threshold,
          review_action: left.sha256 === right.sha256 ? "deduplicate_exact_audio" : "listen_for_near_duplicate_or_template_reuse"
        });
      }
    }
  }
  return pairs.toSorted((left, right) => right.local_proxy_similarity - left.local_proxy_similarity || left.left_item_id.localeCompare(right.left_item_id));
}

function buildSfxAudit(sfxBatch) {
  if (!sfxBatch) {
    return {
      status: "blocked_missing_px056_manifest",
      can_audit_audio: false,
      generated_audio_count: 0,
      families: [],
      reason: "PX-056 SFX batch manifest is missing."
    };
  }
  const attempts = sfxBatch.json.attempts ?? [];
  const generatedAudioCount = Number(sfxBatch.json.summary?.generated_audio_count ?? 0);
  const families = [...new Map(attempts.map((attempt) => [attempt.family_id, familySummary(attempts, attempt.family_id)])).values()];
  if (generatedAudioCount <= 0) {
    return {
      status: "blocked_no_real_sfx_audio_to_audit",
      can_audit_audio: false,
      generated_audio_count: 0,
      provider_ready: sfxBatch.json.provider_slot?.probe?.ready === true,
      provider_code: sfxBatch.json.provider_slot?.probe?.code ?? null,
      provider_reason: sfxBatch.json.provider_slot?.probe?.reason ?? null,
      families,
      reason: "PX-056 did not generate SFX audio because the local modelpack provider is not ready."
    };
  }
  return {
    status: "ready_for_sfx_audio_audit",
    can_audit_audio: true,
    generated_audio_count: generatedAudioCount,
    provider_ready: sfxBatch.json.provider_slot?.probe?.ready === true,
    provider_code: sfxBatch.json.provider_slot?.probe?.code ?? null,
    provider_reason: sfxBatch.json.provider_slot?.probe?.reason ?? null,
    families,
    reason: "SFX audio exists and should be audited with the same local fingerprint policy."
  };
}

function familySummary(attempts, familyId) {
  const familyAttempts = attempts.filter((attempt) => attempt.family_id === familyId);
  return {
    family_id: familyId,
    attempt_count: familyAttempts.length,
    blocked_count: familyAttempts.filter((attempt) => String(attempt.status).startsWith("blocked")).length,
    generated_audio_count: familyAttempts.reduce((sum, attempt) => sum + Number(attempt.output_audio_count ?? 0), 0),
    high_risk_count: familyAttempts.filter((attempt) => attempt.validation?.brief?.extensions?.high_risk).length
  };
}

function summarize({ musicItems, exactDuplicateGroups, similarityPairs, sfxAudit }) {
  return {
    music_item_count: musicItems.length,
    music_attention_count: musicItems.filter((item) => item.risk_flags.length > 0).length,
    loop_proxy_risky_count: musicItems.filter((item) => item.risk_flags.includes("loop_proxy_risky_needs_edit")).length,
    exact_duplicate_group_count: exactDuplicateGroups.length,
    high_similarity_pair_count: similarityPairs.length,
    sfx_audit_status: sfxAudit.status,
    sfx_generated_audio_count: sfxAudit.generated_audio_count,
    local_audit_ready: musicItems.length > 0,
    external_copyright_clearance: false,
    final_quality_claim: false,
    provider_green: false
  };
}

function statusFor(summary) {
  if (summary.music_item_count === 0) return "px057_audio_quality_audit_no_music_audio";
  if (summary.sfx_generated_audio_count === 0) return "px057_audio_quality_audit_ready_partial_sfx_blocked";
  return "px057_audio_quality_audit_ready";
}

function buildFingerprint(samples) {
  const vectors = [];
  const rmsValues = [];
  const zcrValues = [];
  let totalSquares = 0;
  let peak = 0;
  for (const sample of samples) {
    totalSquares += sample * sample;
    peak = Math.max(peak, Math.abs(sample));
  }
  for (let block = 0; block < FINGERPRINT_BLOCKS; block += 1) {
    const start = Math.floor((samples.length * block) / FINGERPRINT_BLOCKS);
    const end = Math.max(start + 1, Math.floor((samples.length * (block + 1)) / FINGERPRINT_BLOCKS));
    const metrics = blockMetrics(samples, start, end);
    rmsValues.push(metrics.rms_dbfs);
    zcrValues.push(metrics.zero_crossing_rate);
    vectors.push(round(normalizeDb(metrics.rms_dbfs), 6), round(metrics.zero_crossing_rate, 6));
  }
  const integratedRms = Math.sqrt(totalSquares / Math.max(1, samples.length));
  const rmsRange = Math.max(...rmsValues) - Math.min(...rmsValues);
  const nearSilenceRatio = rmsValues.filter((value) => value <= -55).length / FINGERPRINT_BLOCKS;
  return {
    hash: sha256Canonical({ algorithm: "local-energy-zcr-fingerprint-v1", vectors }),
    vector: vectors,
    integrated_rms_dbfs: linearToDbfs(integratedRms),
    peak_dbfs: linearToDbfs(peak),
    crest_factor_db: round(linearToDbfs(peak) - linearToDbfs(integratedRms), 3),
    rms_range_db: round(rmsRange, 3),
    zero_crossing_rate_mean: round(zcrValues.reduce((sum, value) => sum + value, 0) / Math.max(1, zcrValues.length), 6),
    near_silence_block_ratio: round(nearSilenceRatio, 6)
  };
}

function blockMetrics(samples, start, end) {
  let sumSquares = 0;
  let crossings = 0;
  let previous = samples[start] ?? 0;
  for (let index = start; index < end; index += 1) {
    const sample = samples[index] ?? 0;
    sumSquares += sample * sample;
    if ((sample >= 0 && previous < 0) || (sample < 0 && previous >= 0)) crossings += 1;
    previous = sample;
  }
  const frameCount = Math.max(1, end - start);
  return {
    rms_dbfs: linearToDbfs(Math.sqrt(sumSquares / frameCount)),
    zero_crossing_rate: crossings / frameCount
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
  if (dataBytes % format.block_align !== 0) throw new Error("WAV data is not frame aligned");
  if (!isSupportedWav(format)) throw new Error(`unsupported WAV format: ${format.audio_format}/${format.bits_per_sample}`);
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

function progressStep(order, title, status, note) {
  return { order, title, status, note };
}

function normalizeDb(value) {
  return Math.max(0, Math.min(1, (value + 80) / 80));
}

function cosineSimilarity(left, right) {
  const length = Math.min(left.length, right.length);
  let dot = 0;
  let leftSquares = 0;
  let rightSquares = 0;
  for (let index = 0; index < length; index += 1) {
    dot += left[index] * right[index];
    leftSquares += left[index] * left[index];
    rightSquares += right[index] * right[index];
  }
  if (leftSquares <= 0 || rightSquares <= 0) return 0;
  return dot / Math.sqrt(leftSquares * rightSquares);
}

function buildReadme(manifest) {
  const musicRows = manifest.music_items
    .map(
      (item) =>
        `| ${item.audit_item_id} | ${item.title} | ${item.review_status} | ${item.audit_metrics.rms_range_db} | ${item.risk_flags.join(", ") || "none"} |`
    )
    .join("\n");
  return `# PX-057 Audio Quality Audit Pack

Status: \`${manifest.status}\`

PX-057 adds a local source-stage audit for generated music candidates. It
computes exact hashes, local energy/ZCR fingerprints, duplicate pairs and
machine risk flags. It does not use an external copyright database, run model
inference, invoke FFmpeg, approve final quality, pass MG-003, or make a provider
green.

| Item | Title | Status | RMS Range dB | Risk Flags |
|---|---|---|---:|---|
${musicRows}

SFX audit status: \`${manifest.sfx_audit.status}\`

External copyright clearance: \`${manifest.boundaries.external_copyright_database_checked}\`
`;
}

function resolveAudioPath(root, value) {
  if (!value) throw new Error("audio path is missing");
  return isAbsolute(value) ? value : resolve(root, value);
}

function resolveInput(root, input) {
  return isAbsolute(input) ? input : resolve(root, input);
}

async function readJsonWithHash(path) {
  const raw = await readFile(path, "utf8");
  return { json: JSON.parse(raw), sha256: sha256Text(raw) };
}

async function readOptionalJsonWithHash(path) {
  try {
    return await readJsonWithHash(path);
  } catch (error) {
    if (error?.code === "ENOENT") return null;
    throw error;
  }
}

async function writeJson(path, value) {
  await writeFile(path, JSON.stringify(value, null, 2) + "\n", "utf8");
}

function sha256Bytes(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function sha256Text(text) {
  return createHash("sha256").update(text, "utf8").digest("hex");
}

function sha256Canonical(value) {
  return sha256Text(stableStringify(value));
}

function stableStringify(value) {
  if (value === null || typeof value !== "object") return JSON.stringify(value);
  if (Array.isArray(value)) return `[${value.map((item) => stableStringify(item)).join(",")}]`;
  return `{${Object.keys(value)
    .sort()
    .map((key) => `${JSON.stringify(key)}:${stableStringify(value[key])}`)
    .join(",")}}`;
}

function toProjectPath(root, absolutePath) {
  return relative(root, absolutePath).replaceAll("\\", "/");
}

function safeId(value) {
  return String(value).toLowerCase().replace(/[^a-z0-9]+/gu, "-").replace(/^-|-$/gu, "") || "audio-item";
}

function linearToDbfs(value) {
  if (value <= 0 || !Number.isFinite(value)) return -120;
  return round(20 * Math.log10(value), 3);
}

function round(value, digits = 3) {
  return Number(Number(value).toFixed(digits));
}

function parseArgs(argv) {
  const args = {};
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--structure-pack") args.structurePackPath = argv[++index];
    else if (arg === "--sfx-batch") args.sfxBatchPath = argv[++index];
    else if (arg === "--output") args.outputDir = argv[++index];
    else if (arg === "--similarity-threshold") args.similarityThreshold = Number(argv[++index]);
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return args;
}

async function main() {
  const manifest = await buildPx057AudioQualityAuditPack(parseArgs(process.argv.slice(2)));
  console.log(JSON.stringify({ status: manifest.status, summary: manifest.summary }, null, 2));
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
