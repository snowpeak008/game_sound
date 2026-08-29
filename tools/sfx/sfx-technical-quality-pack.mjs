import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DEFAULT_SFX_BATCH = ".project-evidence/tests/PX-056-sfx-modelpack-batch/manifest.json";
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-064-sfx-technical-quality";
const TASK_ID = "PX-064";
const SAMPLE_RATE_HZ = 48000;
const LOOP_BOUNDARY_WINDOW_MS = 50;
const ZERO_SHA256 = "0".repeat(64);

export const PX064_STATUS_BLOCKED = "px064_sfx_technical_quality_blocked_no_generated_audio";
export const PX064_STATUS_READY = "px064_sfx_technical_quality_ready_needs_human_review";
export const PX064_STATUS_ATTENTION = "px064_sfx_technical_quality_attention_needs_edit_or_regeneration";

export async function buildPx064SfxTechnicalQualityPack({
  projectRoot = REPO_ROOT,
  sfxBatchPath = DEFAULT_SFX_BATCH,
  providerResultPath = null,
  providerResultBaseDir = null,
  outputDir = DEFAULT_OUTPUT,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const outputRoot = resolve(root, outputDir);
  await mkdir(outputRoot, { recursive: true });

  const sfxBatch = await readOptionalJsonWithHash(resolveInput(root, sfxBatchPath));
  const providerResults = await loadProviderResults({ root, providerResultPath, providerResultBaseDir });
  const briefIndex = buildBriefIndex(sfxBatch?.json);
  const sourceSummary = summarizeSources({ sfxBatch, providerResults });
  const candidates = [];
  for (const providerResult of providerResults) {
    for (const candidate of providerResult.json.candidates ?? []) {
      candidates.push(
        await analyzeCandidate({
          root,
          providerResult,
          candidate,
          brief: briefIndex.get(candidate.brief_id) ?? briefIndex.get(candidate.unity_event_key) ?? null
        })
      );
    }
  }
  const summary = summarizeCandidates(candidates, sourceSummary);
  const status = statusFor(summary);
  const manifest = {
    schema_version: 1,
    task: TASK_ID,
    status,
    generated_at: now().toISOString(),
    source: {
      sfx_batch_path: sfxBatch ? toProjectPath(root, resolveInput(root, sfxBatchPath)) : null,
      sfx_batch_sha256: sfxBatch?.sha256 ?? null,
      provider_result_paths: providerResults.map((result) => ({
        path: toProjectPath(root, result.path),
        sha256: result.sha256,
        base_dir: toProjectPath(root, result.baseDir)
      }))
    },
    analysis_policy: {
      policy_id: "px064-local-sfx-technical-screen-v1",
      sample_rate_hz: SAMPLE_RATE_HZ,
      loop_boundary_window_ms: LOOP_BOUNDARY_WINDOW_MS,
      checks: [
        "wav_contract",
        "sha256",
        "duration_contract",
        "peak_rms_crest",
        "clipping_proxy",
        "dc_offset_proxy",
        "near_silence_proxy",
        "one_shot_attack_tail_proxy",
        "loop_boundary_proxy",
        "human_nonverbal_manual_review_flag"
      ],
      external_reference_catalog_used: false,
      human_review_required_before_quality_claim: true
    },
    candidates,
    summary,
    next_development_steps: nextDevelopmentSteps(summary),
    boundaries: {
      local_offline_source_development: true,
      active_model_inference_run: false,
      worker_spawned: false,
      ffmpeg_invoked: false,
      network_required: false,
      download_attempted: false,
      external_copyright_database_checked: false,
      legal_clearance_claim: false,
      human_review_required: true,
      final_quality_claim: false,
      provider_green: false,
      can_replace_mg003: false
    }
  };

  await writeJson(join(outputRoot, "manifest.json"), manifest);
  await writeFile(join(outputRoot, "README.md"), buildReadme(manifest), "utf8");
  return manifest;
}

async function loadProviderResults({ root, providerResultPath, providerResultBaseDir }) {
  const inputs = Array.isArray(providerResultPath)
    ? providerResultPath.filter(Boolean)
    : providerResultPath
      ? [providerResultPath]
      : [];
  const results = [];
  for (const input of inputs) {
    const path = resolveInput(root, input);
    const baseDir = providerResultBaseDir ? resolveInput(root, providerResultBaseDir) : root;
    assertInside(root, path, "provider result path must stay inside project root");
    assertInside(root, baseDir, "provider result base dir must stay inside project root");
    const loaded = await readJsonWithHash(path);
    results.push({ ...loaded, path, baseDir });
  }
  return results;
}

function buildBriefIndex(sfxBatch) {
  const index = new Map();
  for (const attempt of sfxBatch?.attempts ?? []) {
    const brief = {
      family_id: attempt.family_id ?? null,
      suite_id: attempt.suite_id ?? null,
      brief_id: attempt.brief_id ?? null,
      unity_event_key: attempt.unity_event_key ?? null,
      loop: attempt.validation?.brief?.loop ?? null,
      duration: attempt.validation?.brief?.duration ?? null,
      high_risk: attempt.validation?.brief?.extensions?.high_risk ?? null,
      prompt_text: attempt.validation?.brief?.user_intent?.prompt_text ?? null
    };
    if (brief.brief_id) index.set(brief.brief_id, brief);
    if (brief.unity_event_key) index.set(brief.unity_event_key, brief);
  }
  return index;
}

async function analyzeCandidate({ root, providerResult, candidate, brief }) {
  const output = (candidate.outputs ?? []).find((item) => item.role === "candidate_wav") ?? null;
  if (!output) {
    return candidateWithoutAudio({ candidate, providerResult, brief, riskFlags: ["missing_candidate_wav_output"] });
  }
  const outputPath = resolveSafeRelative(providerResult.baseDir, output.relative_path);
  assertInside(providerResult.baseDir, outputPath, "provider output path must stay inside provider result base dir");
  const bytes = await readFile(outputPath);
  const sha256 = sha256Bytes(bytes);
  const decoded = decodeWav(bytes);
  const mono = downmixMono(decoded);
  const metrics = analyzeAudio({ decoded, mono, bytes, output, sha256 });
  const family = inferFamily(candidate, brief);
  const risk_flags = riskFlagsFor({ candidate, output, brief, decoded, metrics, sha256, family });
  const technicalRiskFlags = risk_flags.filter((flag) => !flag.endsWith("_manual_review_required"));
  const review_status =
    technicalRiskFlags.length > 0
      ? "technical_attention_needs_edit_or_regeneration"
      : "technical_screen_pass_needs_human_review";
  return {
    audit_item_id: safeId(`${candidate.candidate_id}-px064`),
    candidate_id: candidate.candidate_id,
    brief_id: candidate.brief_id,
    unity_event_key: candidate.unity_event_key,
    display_name: candidate.display_name,
    provider_id: providerResult.json.provider_id ?? candidate.provenance?.provider_id ?? null,
    modelpack_ref: providerResult.json.provenance?.modelpack_ref ?? null,
    family_id: family.family_id,
    review_profile: family.profile,
    source_kind: candidate.source_kind ?? candidate.provenance?.source_kind ?? null,
    output: {
      relative_path: output.relative_path,
      project_path: toProjectPath(root, outputPath),
      expected_sha256: output.sha256 ?? null,
      sha256,
      sha256_match: output.sha256 ? output.sha256 === sha256 : true,
      expected_bytes: output.bytes ?? null,
      bytes: bytes.byteLength,
      bytes_match: output.bytes ? output.bytes === bytes.byteLength : true
    },
    audio: {
      codec: decoded.codec,
      sample_rate_hz: decoded.sample_rate_hz,
      channels: decoded.channels,
      bits_per_sample: decoded.bits_per_sample,
      frame_count: decoded.frame_count,
      duration_ms: round((decoded.frame_count / decoded.sample_rate_hz) * 1000, 3)
    },
    expected_contract: {
      sample_rate_hz: output.sample_rate_hz ?? candidate.sample_rate_hz ?? null,
      channels: output.channels ?? candidate.channels ?? null,
      duration_frames: output.duration_frames ?? candidate.duration_frames ?? null,
      loop: brief?.loop ?? null,
      hard_min_ms: brief?.duration?.hard_min_ms ?? null,
      hard_max_ms: brief?.duration?.hard_max_ms ?? null
    },
    technical_metrics: metrics,
    risk_flags,
    review_status,
    review_boundary: {
      human_listening_required: true,
      high_risk_human_review_required: family.profile === "human_nonverbal",
      final_quality_claim: false,
      provider_green: false
    }
  };
}

function candidateWithoutAudio({ candidate, providerResult, brief, riskFlags }) {
  const family = inferFamily(candidate, brief);
  return {
    audit_item_id: safeId(`${candidate.candidate_id ?? "missing-candidate"}-px064`),
    candidate_id: candidate.candidate_id ?? null,
    brief_id: candidate.brief_id ?? null,
    unity_event_key: candidate.unity_event_key ?? null,
    display_name: candidate.display_name ?? null,
    provider_id: providerResult.json.provider_id ?? candidate.provenance?.provider_id ?? null,
    modelpack_ref: providerResult.json.provenance?.modelpack_ref ?? null,
    family_id: family.family_id,
    review_profile: family.profile,
    source_kind: candidate.source_kind ?? candidate.provenance?.source_kind ?? null,
    output: null,
    audio: null,
    expected_contract: {
      loop: brief?.loop ?? null,
      hard_min_ms: brief?.duration?.hard_min_ms ?? null,
      hard_max_ms: brief?.duration?.hard_max_ms ?? null
    },
    technical_metrics: null,
    risk_flags: riskFlags,
    review_status: "technical_attention_needs_edit_or_regeneration",
    review_boundary: {
      human_listening_required: true,
      high_risk_human_review_required: family.profile === "human_nonverbal",
      final_quality_claim: false,
      provider_green: false
    }
  };
}

function analyzeAudio({ decoded, mono, bytes, output, sha256 }) {
  let peak = 0;
  let sumSquares = 0;
  let sum = 0;
  let clipped = 0;
  let crossings = 0;
  let previous = mono[0] ?? 0;
  for (let index = 0; index < mono.length; index += 1) {
    const sample = mono[index] ?? 0;
    const abs = Math.abs(sample);
    peak = Math.max(peak, abs);
    sumSquares += sample * sample;
    sum += sample;
    if (abs >= 0.999) clipped += 1;
    if ((sample >= 0 && previous < 0) || (sample < 0 && previous >= 0)) crossings += 1;
    previous = sample;
  }
  const rms = Math.sqrt(sumSquares / Math.max(1, mono.length));
  const dcOffset = sum / Math.max(1, mono.length);
  const peakDb = linearToDbfs(peak);
  const rmsDb = linearToDbfs(rms);
  const envelope = analyzeEnvelope(mono, peak);
  const boundary = analyzeLoopBoundary(mono, decoded.sample_rate_hz);
  const tail = analyzeTail(mono, decoded.sample_rate_hz);
  const blocks = analyzeBlocks(mono, 64);
  return {
    sha256,
    bytes: bytes.byteLength,
    expected_sha256_match: output.sha256 ? output.sha256 === sha256 : true,
    expected_bytes_match: output.bytes ? output.bytes === bytes.byteLength : true,
    peak_linear: round(peak, 9),
    peak_dbfs: peakDb,
    rms_dbfs: rmsDb,
    crest_factor_db: round(peakDb - rmsDb, 3),
    dc_offset: round(dcOffset, 9),
    clipped_sample_ratio: round(clipped / Math.max(1, mono.length), 9),
    zero_crossing_rate: round(crossings / Math.max(1, mono.length), 9),
    attack_frame: envelope.attack_frame,
    attack_ms: envelope.attack_ms,
    early_energy_ratio_120ms: envelope.early_energy_ratio_120ms,
    tail_rms_dbfs: tail.tail_rms_dbfs,
    tail_to_integrated_delta_db: round(tail.tail_rms_dbfs - rmsDb, 3),
    near_silence_block_ratio: blocks.near_silence_block_ratio,
    rms_range_db: blocks.rms_range_db,
    loop_boundary_mismatch_dbfs: boundary.loop_boundary_mismatch_dbfs,
    loop_boundary_window_frames: boundary.window_frames
  };
}

function analyzeEnvelope(mono, peak) {
  const threshold = Math.max(0.015, peak * 0.55);
  let attackFrame = null;
  let earlySquares = 0;
  let totalSquares = 0;
  const earlyFrames = Math.min(mono.length, Math.round(SAMPLE_RATE_HZ * 0.12));
  for (let index = 0; index < mono.length; index += 1) {
    const sample = mono[index] ?? 0;
    const square = sample * sample;
    totalSquares += square;
    if (index < earlyFrames) earlySquares += square;
    if (attackFrame === null && Math.abs(sample) >= threshold) attackFrame = index;
  }
  const frame = attackFrame ?? mono.length;
  return {
    attack_frame: frame,
    attack_ms: round((frame / SAMPLE_RATE_HZ) * 1000, 3),
    early_energy_ratio_120ms: round(earlySquares / Math.max(Number.EPSILON, totalSquares), 9)
  };
}

function analyzeTail(mono, sampleRateHz) {
  const tailFrames = Math.max(1, Math.min(mono.length, Math.round(sampleRateHz * 0.25), Math.floor(mono.length * 0.25)));
  let sumSquares = 0;
  for (let index = mono.length - tailFrames; index < mono.length; index += 1) {
    const sample = mono[index] ?? 0;
    sumSquares += sample * sample;
  }
  return { tail_rms_dbfs: linearToDbfs(Math.sqrt(sumSquares / tailFrames)) };
}

function analyzeLoopBoundary(mono, sampleRateHz) {
  const windowFrames = Math.max(1, Math.min(Math.round((sampleRateHz * LOOP_BOUNDARY_WINDOW_MS) / 1000), Math.floor(mono.length / 4)));
  let sumSquares = 0;
  for (let index = 0; index < windowFrames; index += 1) {
    const left = mono[index] ?? 0;
    const right = mono[mono.length - windowFrames + index] ?? 0;
    const delta = left - right;
    sumSquares += delta * delta;
  }
  return {
    window_frames: windowFrames,
    loop_boundary_mismatch_dbfs: linearToDbfs(Math.sqrt(sumSquares / windowFrames))
  };
}

function analyzeBlocks(mono, blockCount) {
  const rmsValues = [];
  for (let block = 0; block < blockCount; block += 1) {
    const start = Math.floor((mono.length * block) / blockCount);
    const end = Math.max(start + 1, Math.floor((mono.length * (block + 1)) / blockCount));
    let sumSquares = 0;
    for (let index = start; index < end; index += 1) {
      const sample = mono[index] ?? 0;
      sumSquares += sample * sample;
    }
    rmsValues.push(linearToDbfs(Math.sqrt(sumSquares / Math.max(1, end - start))));
  }
  return {
    near_silence_block_ratio: round(rmsValues.filter((value) => value <= -60).length / blockCount, 9),
    rms_range_db: round(Math.max(...rmsValues) - Math.min(...rmsValues), 3)
  };
}

function riskFlagsFor({ candidate, output, brief, decoded, metrics, sha256, family }) {
  const flags = [];
  if (output.sha256 && output.sha256 !== sha256) flags.push("sha256_mismatch");
  if (output.bytes && output.bytes !== metrics.bytes) flags.push("bytes_mismatch");
  if (decoded.sample_rate_hz !== SAMPLE_RATE_HZ) flags.push("sample_rate_not_48000");
  if (![1, 2].includes(decoded.channels)) flags.push("unsupported_channel_count");
  if (decoded.bits_per_sample !== 24) flags.push("bits_per_sample_not_24");
  if (output.duration_frames && Math.abs(output.duration_frames - decoded.frame_count) > 0) flags.push("duration_frame_mismatch");
  if (candidate.duration_frames && Math.abs(candidate.duration_frames - decoded.frame_count) > 0) flags.push("candidate_duration_frame_mismatch");
  if (metrics.peak_dbfs >= -0.1 || metrics.clipped_sample_ratio > 0.0005) flags.push("clipping_proxy");
  if (metrics.rms_dbfs <= -55 || metrics.near_silence_block_ratio > 0.75) flags.push("near_silence_proxy");
  if (Math.abs(metrics.dc_offset) > 0.02) flags.push("dc_offset_proxy");
  if (brief?.duration?.hard_min_ms && (decoded.frame_count / decoded.sample_rate_hz) * 1000 < brief.duration.hard_min_ms) {
    flags.push("duration_below_brief_hard_min");
  }
  if (brief?.duration?.hard_max_ms && (decoded.frame_count / decoded.sample_rate_hz) * 1000 > brief.duration.hard_max_ms) {
    flags.push("duration_above_brief_hard_max");
  }
  if (family.profile === "loop_ambience") {
    if (metrics.loop_boundary_mismatch_dbfs > -36) flags.push("loop_boundary_mismatch_proxy");
    if (metrics.rms_range_db > 18) flags.push("ambience_motion_too_dynamic_proxy");
  } else {
    const attackLimitMs = family.profile === "foley" ? 140 : 100;
    if (metrics.attack_ms > attackLimitMs) flags.push("weak_or_slow_transient_one_shot_proxy");
    if (metrics.early_energy_ratio_120ms < 0.12 && family.profile !== "human_nonverbal") {
      flags.push("weak_early_energy_one_shot_proxy");
    }
    if (metrics.tail_rms_dbfs > -38 && metrics.tail_to_integrated_delta_db > -10 && decoded.frame_count > SAMPLE_RATE_HZ * 0.45) {
      flags.push("excessive_tail_one_shot_proxy");
    }
  }
  if (family.profile === "human_nonverbal") flags.push("human_nonverbal_manual_review_required");
  return [...new Set(flags)];
}

function summarizeSources({ sfxBatch, providerResults }) {
  const px056Generated = Number(sfxBatch?.json?.summary?.generated_audio_count ?? 0);
  return {
    px056_generated_audio_count: px056Generated,
    provider_result_count: providerResults.length,
    provider_result_candidate_count: providerResults.reduce((sum, result) => sum + (result.json.candidates?.length ?? 0), 0)
  };
}

function summarizeCandidates(candidates, sourceSummary) {
  const analyzed = candidates.filter((candidate) => candidate.audio);
  const attention = analyzed.filter((candidate) => candidate.review_status === "technical_attention_needs_edit_or_regeneration");
  return {
    ...sourceSummary,
    generated_audio_count: analyzed.length,
    analyzed_audio_count: analyzed.length,
    technical_pass_count: analyzed.length - attention.length,
    attention_count: attention.length,
    human_nonverbal_count: analyzed.filter((candidate) => candidate.review_profile === "human_nonverbal").length,
    loop_candidate_count: analyzed.filter((candidate) => candidate.review_profile === "loop_ambience").length,
    missing_audio_candidate_count: candidates.filter((candidate) => !candidate.audio).length,
    local_technical_screen_ready: analyzed.length > 0,
    external_copyright_clearance: false,
    final_quality_claim: false,
    provider_green: false
  };
}

function statusFor(summary) {
  if (summary.analyzed_audio_count <= 0) return PX064_STATUS_BLOCKED;
  if (summary.attention_count > 0 || summary.missing_audio_candidate_count > 0) return PX064_STATUS_ATTENTION;
  return PX064_STATUS_READY;
}

function nextDevelopmentSteps(summary) {
  if (summary.analyzed_audio_count <= 0) {
    return [
      {
        order: 1,
        task_target: "PX-063",
        action: "prepare_authorized_local_sfx_modelpack_then_run_real_sfx_batch",
        reason: "PX-064 has no real SFX WAV candidates to screen yet."
      }
    ];
  }
  return [
    {
      order: 1,
      task_target: "PX-064-human-review-pack",
      action: "listen_to_technical_pass_candidates_and_mark_accept_reject_remediate",
      reason: "Local metrics can catch technical defects, but subjective quality still requires human listening."
    },
    {
      order: 2,
      task_target: "PX-065",
      action: "rerun_or_edit_attention_candidates_before_asset_intake",
      reason: "Candidates with technical attention flags should not enter ProjectDocument intake as approved assets."
    }
  ];
}

function inferFamily(candidate, brief) {
  const raw = String(brief?.family_id ?? candidate.family_id ?? candidate.unity_event_key ?? "").toLowerCase();
  if (raw.includes("ambience") || raw.includes("loop")) return { family_id: brief?.family_id ?? "ambience_loop", profile: "loop_ambience" };
  if (raw.includes("footstep") || raw.includes("foley")) return { family_id: brief?.family_id ?? "foley", profile: "foley" };
  if (raw.includes("human") || raw.includes("nonverbal") || raw.includes("cry")) {
    return { family_id: brief?.family_id ?? "human_nonverbal_voice_sfx", profile: "human_nonverbal" };
  }
  if (raw.includes("weapon") || raw.includes("firearm") || raw.includes("gun")) return { family_id: brief?.family_id ?? "weapon_firearm", profile: "weapon" };
  if (raw.includes("object") || raw.includes("impact") || raw.includes("drop")) return { family_id: brief?.family_id ?? "object_impact", profile: "impact" };
  return { family_id: brief?.family_id ?? "generic_sfx", profile: "impact" };
}

function decodeWav(buffer) {
  if (buffer.length < 44 || buffer.toString("ascii", 0, 4) !== "RIFF" || buffer.toString("ascii", 8, 12) !== "WAVE") {
    throw new Error("not a RIFF/WAVE file");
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
  const samples = new Float64Array(frameCount * format.channels);
  const bytesPerSample = format.bits_per_sample / 8;
  let sampleIndex = 0;
  for (let frame = 0; frame < frameCount; frame += 1) {
    const frameOffset = dataStart + frame * format.block_align;
    for (let channel = 0; channel < format.channels; channel += 1) {
      samples[sampleIndex] = readSample(buffer, frameOffset + channel * bytesPerSample, format);
      sampleIndex += 1;
    }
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

function downmixMono(decoded) {
  const mono = new Float64Array(decoded.frame_count);
  for (let frame = 0; frame < decoded.frame_count; frame += 1) {
    let sum = 0;
    for (let channel = 0; channel < decoded.channels; channel += 1) {
      sum += decoded.samples[frame * decoded.channels + channel] ?? 0;
    }
    mono[frame] = sum / decoded.channels;
  }
  return mono;
}

function isSupportedWav(format) {
  if (![1, 2].includes(format.channels)) return false;
  if (format.audio_format === 1) return [16, 24, 32].includes(format.bits_per_sample);
  if (format.audio_format === 3) return format.bits_per_sample === 32;
  return false;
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

function buildReadme(manifest) {
  const rows =
    manifest.candidates
      .map(
        (candidate) =>
          `| ${candidate.candidate_id ?? "unknown"} | ${candidate.review_profile ?? "unknown"} | ${candidate.review_status} | ${
            candidate.audio?.duration_ms ?? "n/a"
          } | ${candidate.technical_metrics?.peak_dbfs ?? "n/a"} | ${candidate.risk_flags.join(", ") || "none"} |`
      )
      .join("\n") || "| none | n/a | blocked | n/a | n/a | no real SFX audio |";
  return `# PX-064 SFX Technical Quality Pack

Status: \`${manifest.status}\`

PX-064 adds a local source-stage technical screen for true modelpack SFX WAV
candidates. It checks WAV contract, hashes, peak/RMS, clipping, DC offset,
near-silence, one-shot attack/tail proxies, loop boundary proxies and
human-nonverbal manual review flags. It does not run a model, invoke FFmpeg,
download assets, use an external copyright database, approve final quality,
pass MG-003, or make any provider green.

| Candidate | Profile | Status | Duration ms | Peak dBFS | Risk Flags |
|---|---|---|---:|---:|---|
${rows}

Analyzed audio count: \`${manifest.summary.analyzed_audio_count}\`
Technical attention count: \`${manifest.summary.attention_count}\`
Final quality claim: \`${manifest.boundaries.final_quality_claim}\`
`;
}

function resolveSafeRelative(baseDir, relativePath) {
  const normalized = String(relativePath ?? "").replaceAll("\\", "/");
  if (
    !normalized ||
    isAbsolute(normalized) ||
    /^[a-zA-Z]:/u.test(normalized) ||
    normalized.split("/").includes("..") ||
    !normalized.endsWith(".wav") ||
    !/^[A-Za-z0-9._/-]+$/u.test(normalized)
  ) {
    throw new Error(`unsafe provider output relative path: ${relativePath}`);
  }
  return resolve(baseDir, ...normalized.split("/"));
}

function resolveInput(root, input) {
  return isAbsolute(input) ? resolve(input) : resolve(root, input);
}

function assertInside(root, child, message) {
  const relativePath = relative(root, child);
  if (relativePath.startsWith("..") || isAbsolute(relativePath)) throw new Error(message);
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

function toProjectPath(root, absolutePath) {
  return relative(root, absolutePath).replaceAll("\\", "/");
}

function safeId(value) {
  return String(value)
    .toLowerCase()
    .replace(/[^a-z0-9._-]+/gu, "-")
    .replace(/^[._-]+|[._-]+$/gu, "")
    .slice(0, 128) || "px064-sfx";
}

function linearToDbfs(value) {
  if (value <= 0 || !Number.isFinite(value)) return -120;
  return round(20 * Math.log10(value), 3);
}

function round(value, digits = 3) {
  return Number(Number(value).toFixed(digits));
}

function parseArgs(argv) {
  const args = { providerResultPath: [] };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--sfx-batch") args.sfxBatchPath = argv[++index];
    else if (arg === "--provider-result") args.providerResultPath.push(argv[++index]);
    else if (arg === "--provider-base-dir") args.providerResultBaseDir = argv[++index];
    else if (arg === "--output") args.outputDir = argv[++index];
    else throw new Error(`Unknown argument: ${arg}`);
  }
  if (args.providerResultPath.length === 0) args.providerResultPath = null;
  return args;
}

async function main() {
  const manifest = await buildPx064SfxTechnicalQualityPack(parseArgs(process.argv.slice(2)));
  console.log(JSON.stringify({ status: manifest.status, summary: manifest.summary }, null, 2));
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
