import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  PX064_STATUS_ATTENTION,
  PX064_STATUS_BLOCKED,
  PX064_STATUS_READY,
  buildPx064SfxTechnicalQualityPack
} from "../../tools/sfx/sfx-technical-quality-pack.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const fixedNow = () => new Date("2026-07-19T10:30:00.000Z");

test("PX-064 stays blocked when PX-056 has no real SFX audio", async () => {
  const outputDir = await mkdtemp(join(tmpdir(), "px064-blocked-"));
  try {
    const manifest = await buildPx064SfxTechnicalQualityPack({
      projectRoot: root,
      outputDir,
      now: fixedNow
    });

    assert.equal(manifest.task, "PX-064");
    assert.equal(manifest.status, PX064_STATUS_BLOCKED);
    assert.equal(manifest.summary.generated_audio_count, 0);
    assert.equal(manifest.summary.analyzed_audio_count, 0);
    assert.equal(manifest.boundaries.active_model_inference_run, false);
    assert.equal(manifest.boundaries.ffmpeg_invoked, false);
    assert.equal(manifest.boundaries.network_required, false);
    assert.equal(manifest.boundaries.final_quality_claim, false);
  } finally {
    await rm(outputDir, { recursive: true, force: true });
  }
});

test("PX-064 analyzes synthetic modelpack SFX WAV candidates and keeps human review boundary", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px064-ready-"));
  try {
    await writeSfxBatch(tempRoot);
    const providerResultPath = await writeProviderResult(tempRoot, [
      await writeCandidateAudio({
        tempRoot,
        candidateId: "sfx-object-crate-drop-model-v01",
        briefId: "brief-impact",
        unityEventKey: "sfx.object.crate_drop.01",
        relativePath: "staging/sfx/object/crate-drop.wav",
        durationFrames: 34560,
        channels: 1,
        sampleForFrame: impactSample
      }),
      await writeCandidateAudio({
        tempRoot,
        candidateId: "sfx-ambience-ac-loop-model-v01",
        briefId: "brief-ambience",
        unityEventKey: "sfx.ambience.air_conditioner_room_loop.01",
        relativePath: "staging/sfx/ambience/ac-loop.wav",
        durationFrames: 96000,
        channels: 2,
        sampleForFrame: (frame, channel) => Math.sin((2 * Math.PI * 120 * frame) / 48000 + channel * 0.02) * 0.12
      }),
      await writeCandidateAudio({
        tempRoot,
        candidateId: "sfx-human-cry-short-model-v01",
        briefId: "brief-human",
        unityEventKey: "sfx.human.nonverbal_cry_short.01",
        relativePath: "staging/sfx/human/cry-short.wav",
        durationFrames: 57600,
        channels: 1,
        sampleForFrame: humanNonverbalSample
      })
    ]);

    const manifest = await buildPx064SfxTechnicalQualityPack({
      projectRoot: tempRoot,
      providerResultPath,
      providerResultBaseDir: tempRoot,
      outputDir: ".project-evidence/tests/PX-064-sfx-technical-quality",
      now: fixedNow
    });

    assert.equal(manifest.status, PX064_STATUS_READY);
    assert.equal(manifest.summary.analyzed_audio_count, 3);
    assert.equal(manifest.summary.technical_pass_count, 3);
    assert.equal(manifest.summary.human_nonverbal_count, 1);
    assert.equal(manifest.summary.loop_candidate_count, 1);
    assert.equal(manifest.boundaries.provider_green, false);
    assert.ok(manifest.candidates.every((candidate) => candidate.review_status === "technical_screen_pass_needs_human_review"));

    const human = manifest.candidates.find((candidate) => candidate.review_profile === "human_nonverbal");
    assert.ok(human.risk_flags.includes("human_nonverbal_manual_review_required"));
    assert.equal(human.review_boundary.high_risk_human_review_required, true);

    const ambience = manifest.candidates.find((candidate) => candidate.review_profile === "loop_ambience");
    assert.ok(ambience.technical_metrics.loop_boundary_mismatch_dbfs <= -36);
    assert.equal(ambience.risk_flags.includes("loop_boundary_mismatch_proxy"), false);

    await stat(resolve(tempRoot, ".project-evidence/tests/PX-064-sfx-technical-quality/manifest.json"));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-064-sfx-technical-quality/README.md"));
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-064 marks slow/transient-poor one-shot SFX as technical attention", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px064-attention-"));
  try {
    await writeSfxBatch(tempRoot);
    const providerResultPath = await writeProviderResult(tempRoot, [
      await writeCandidateAudio({
        tempRoot,
        candidateId: "sfx-object-crate-drop-model-bad",
        briefId: "brief-impact",
        unityEventKey: "sfx.object.crate_drop.01",
        relativePath: "staging/sfx/object/crate-drop-bad.wav",
        durationFrames: 48000,
        channels: 1,
        sampleForFrame: slowTailSample
      })
    ]);

    const manifest = await buildPx064SfxTechnicalQualityPack({
      projectRoot: tempRoot,
      providerResultPath,
      providerResultBaseDir: tempRoot,
      outputDir: ".project-evidence/tests/PX-064-sfx-technical-quality",
      now: fixedNow
    });

    assert.equal(manifest.status, PX064_STATUS_ATTENTION);
    assert.equal(manifest.summary.attention_count, 1);
    assert.ok(manifest.candidates[0].risk_flags.includes("weak_or_slow_transient_one_shot_proxy"));
    assert.ok(manifest.candidates[0].risk_flags.includes("excessive_tail_one_shot_proxy"));
    assert.equal(manifest.boundaries.final_quality_claim, false);
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-064 source stays local-only and does not run workers, models, FFmpeg or network calls", async () => {
  const source = await readFile(resolve(root, "tools/sfx/sfx-technical-quality-pack.mjs"), "utf8");
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(source, /from_pretrained|run_acestep_spike/iu);
  assert.match(source, /ffmpeg_invoked: false/u);
  assert.match(source, /network_required: false/u);
  assert.match(source, /final_quality_claim: false/u);
});

async function writeSfxBatch(tempRoot) {
  const outputPath = resolve(tempRoot, ".project-evidence/tests/PX-056-sfx-modelpack-batch/manifest.json");
  await mkdir(resolve(outputPath, ".."), { recursive: true });
  await writeFile(
    outputPath,
    JSON.stringify(
      {
        schema_version: 1,
        task: "PX-056",
        status: "px056_sfx_batch_ready_fixture",
        summary: { generated_audio_count: 3 },
        attempts: [
          briefAttempt({
            familyId: "object_impact",
            briefId: "brief-impact",
            unityEventKey: "sfx.object.crate_drop.01",
            loop: "none",
            hardMinMs: 250,
            hardMaxMs: 1400
          }),
          briefAttempt({
            familyId: "ambience_loop",
            briefId: "brief-ambience",
            unityEventKey: "sfx.ambience.air_conditioner_room_loop.01",
            loop: "seamless",
            hardMinMs: 1000,
            hardMaxMs: 3000
          }),
          briefAttempt({
            familyId: "human_nonverbal_voice_sfx",
            briefId: "brief-human",
            unityEventKey: "sfx.human.nonverbal_cry_short.01",
            loop: "none",
            hardMinMs: 800,
            hardMaxMs: 3200,
            highRisk: {
              category: "human_nonverbal_voice_sfx",
              requires_explicit_human_review: true
            }
          })
        ]
      },
      null,
      2
    ),
    "utf8"
  );
}

function briefAttempt({ familyId, briefId, unityEventKey, loop, hardMinMs, hardMaxMs, highRisk = null }) {
  return {
    family_id: familyId,
    suite_id: `${familyId}-fixture`,
    brief_id: briefId,
    unity_event_key: unityEventKey,
    status: "succeeded",
    output_audio_count: 1,
    validation: {
      brief: {
        brief_id: briefId,
        loop,
        duration: { target_ms: Math.round((hardMinMs + hardMaxMs) / 2), hard_min_ms: hardMinMs, hard_max_ms: hardMaxMs },
        extensions: { high_risk: highRisk },
        user_intent: { prompt_text: `${unityEventKey} fixture` }
      }
    }
  };
}

async function writeProviderResult(tempRoot, candidates) {
  const providerResult = {
    schema_version: "1.0.0",
    job_id: "px064-fixture-provider-result",
    brief_id: "brief-impact",
    provider_id: "sfx.modelpack.audio_generation_candidate_v1",
    adapter_kind: "modelpack",
    status: "succeeded",
    candidate_count: candidates.length,
    audio_contract: {
      sample_rate_hz: 48000,
      format: "wav_pcm24",
      channels: [1, 2],
      output_mode: "modelpack_generated_audio"
    },
    provenance: {
      input_sha256: "1".repeat(64),
      normalized_input_sha256: "1".repeat(64),
      parameters_sha256: "2".repeat(64),
      provider_id: "sfx.modelpack.audio_generation_candidate_v1",
      modelpack_ref: "modelpack://stable-audio-3-small-sfx-fixture",
      policy_version: "phase2.sfx-provider-result.v1",
      external_source_assets: 0,
      model_artifacts: 1
    },
    candidates
  };
  const outputPath = resolve(tempRoot, ".project-evidence/tests/PX-063-sfx-modelpack-batch/provider-result.fixture.json");
  await mkdir(resolve(outputPath, ".."), { recursive: true });
  await writeFile(outputPath, JSON.stringify(providerResult, null, 2), "utf8");
  return outputPath;
}

async function writeCandidateAudio({ tempRoot, candidateId, briefId, unityEventKey, relativePath, durationFrames, channels, sampleForFrame }) {
  const wav = makeWavPcm24({ frameCount: durationFrames, channels, sampleForFrame });
  const outputPath = resolve(tempRoot, ...relativePath.split("/"));
  await mkdir(resolve(outputPath, ".."), { recursive: true });
  await writeFile(outputPath, wav);
  const sha256 = sha256Bytes(wav);
  return {
    candidate_id: candidateId,
    brief_id: briefId,
    unity_event_key: unityEventKey,
    display_name: `${unityEventKey} fixture candidate`,
    duration_frames: durationFrames,
    sample_rate_hz: 48000,
    channels,
    seed: 64000,
    descriptor_sha256: "3".repeat(64),
    source_kind: "modelpack_generated_audio",
    editable: false,
    layers: [],
    render_plan: {
      plan_kind: "modelpack_generated_audio_file",
      codec: "pcm_s24le",
      sample_rate_hz: 48000,
      channels,
      duration_frames: durationFrames,
      layer_count: 0
    },
    outputs: [
      {
        role: "candidate_wav",
        relative_path: relativePath,
        sha256,
        bytes: wav.byteLength,
        sample_rate_hz: 48000,
        channels,
        format: "wav_pcm24",
        duration_frames: durationFrames
      }
    ],
    approval: {
      status: "candidate",
      human_approved: false,
      reason: "requires_human_review"
    },
    provenance: {
      provider_id: "sfx.modelpack.audio_generation_candidate_v1",
      adapter_kind: "modelpack",
      source_kind: "modelpack_generated_audio",
      algorithm: "px064-fixture",
      seed: 64000,
      input_sha256: "1".repeat(64),
      normalized_input_sha256: "1".repeat(64),
      external_source_assets: 0,
      model_artifacts: 1,
      release_status: "technical_candidate_not_human_approved"
    }
  };
}

function impactSample(frame) {
  const hit = Math.exp(-frame / 3200) * Math.sin((2 * Math.PI * 180 * frame) / 48000) * 0.62;
  const click = frame < 90 ? (1 - frame / 90) * 0.5 : 0;
  return hit + click;
}

function humanNonverbalSample(frame) {
  const env = Math.exp(-frame / 9000);
  return Math.sin((2 * Math.PI * 260 * frame) / 48000) * 0.24 * env + Math.sin((2 * Math.PI * 410 * frame) / 48000) * 0.08 * env;
}

function slowTailSample(frame) {
  const ramp = Math.min(1, frame / 16000);
  return Math.sin((2 * Math.PI * 110 * frame) / 48000) * 0.24 * ramp;
}

function makeWavPcm24({ frameCount, channels, sampleForFrame }) {
  const sampleRate = 48000;
  const bitsPerSample = 24;
  const blockAlign = channels * (bitsPerSample / 8);
  const byteRate = sampleRate * blockAlign;
  const dataBytes = frameCount * blockAlign;
  const fmtOffset = 12;
  const dataOffset = fmtOffset + 8 + 16;
  const buffer = Buffer.alloc(dataOffset + 8 + dataBytes);
  buffer.write("RIFF", 0, "ascii");
  buffer.writeUInt32LE(buffer.byteLength - 8, 4);
  buffer.write("WAVE", 8, "ascii");
  buffer.write("fmt ", fmtOffset, "ascii");
  buffer.writeUInt32LE(16, fmtOffset + 4);
  buffer.writeUInt16LE(1, fmtOffset + 8);
  buffer.writeUInt16LE(channels, fmtOffset + 10);
  buffer.writeUInt32LE(sampleRate, fmtOffset + 12);
  buffer.writeUInt32LE(byteRate, fmtOffset + 16);
  buffer.writeUInt16LE(blockAlign, fmtOffset + 20);
  buffer.writeUInt16LE(bitsPerSample, fmtOffset + 22);
  buffer.write("data", dataOffset, "ascii");
  buffer.writeUInt32LE(dataBytes, dataOffset + 4);
  for (let frame = 0; frame < frameCount; frame += 1) {
    for (let channel = 0; channel < channels; channel += 1) {
      const sample = Math.round(Math.max(-0.95, Math.min(0.95, sampleForFrame(frame, channel))) * 8_000_000);
      buffer.writeIntLE(sample, dataOffset + 8 + frame * blockAlign + channel * 3, 3);
    }
  }
  return buffer;
}

function sha256Bytes(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}
