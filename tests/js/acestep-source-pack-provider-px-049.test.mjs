import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import {
  ACE_STEP_MUSIC_PROVIDER_ID,
  AceStepSourcePackMusicProvider,
  loadDefaultAudioBriefSchema,
  loadMusicProviderResultSchema,
  MusicProviderError,
  MUSIC_PROVIDER_CODES,
  validateMusicProviderResult
} from "../../tools/music/music-provider.mjs";
import {
  generateMusicCandidateBatch,
  loadMusicCandidateBatchSchema,
  validateMusicCandidateBatch
} from "../../tools/music/music-candidate-workflow.mjs";
import { loadMusicBriefIntentSchema } from "../../tools/music/music-brief-parser.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const readText = async (path) => readFile(resolve(root, path), "utf8");
const readJson = async (path) => JSON.parse(await readText(path));
const bgmBrief = await readJson("tests/fixtures/music/audio-brief-bgm.v1.json");

async function context(overrides = {}) {
  const [audioBriefSchema, resultSchema, intentSchema, batchSchema] = await Promise.all([
    loadDefaultAudioBriefSchema(),
    loadMusicProviderResultSchema(),
    loadMusicBriefIntentSchema(),
    loadMusicCandidateBatchSchema()
  ]);
  const provider = new AceStepSourcePackMusicProvider({
    audioBriefSchema,
    resultSchema,
    runtimeManifest: runtimeManifestFixture(),
    sourcePack: sourcePackFixture(),
    sourceDevelopmentReview: sourceReviewFixture(),
    trackId: "party-reunion-60s-zh",
    ...overrides
  });
  return { provider, audioBriefSchema, resultSchema, intentSchema, batchSchema };
}

test("PX-049 ACE-Step source-pack provider maps existing local WAVs into MusicProvider DTO", async () => {
  const { provider, resultSchema } = await context();
  const probe = provider.probe();
  assert.equal(probe.provider_id, ACE_STEP_MUSIC_PROVIDER_ID);
  assert.equal(probe.ready, true);
  assert.equal(probe.requires_modelpack, false);
  assert.equal(probe.requires_gpu, false);
  assert.deepEqual(probe.audio_contract.output_modes, ["source_pack_existing_audio"]);

  const result = await provider.run({
    job_id: "px-049-party-provider",
    brief: bgmBrief,
    candidate_count: 2,
    resource_limits: { cpu_slots: 1, gpu_slots: 0, ram_mib: 256, vram_mib: 0 }
  });

  const validation = validateMusicProviderResult(resultSchema, result);
  assert.equal(validation.valid, true, validation.errors.join("; "));
  assert.equal(result.provider_id, ACE_STEP_MUSIC_PROVIDER_ID);
  assert.equal(result.adapter_kind, "modelpack");
  assert.equal(result.audio_contract.output_mode, "source_pack_existing_audio");
  assert.equal(result.provenance.approval_scope, "source_development_existing_audio_not_release_not_provider_green");
  assert.ok(result.provenance.manual_gates_remaining.includes("MG-003"));
  assert.equal(result.provenance.modelpack_ref, "ACE-Step/Ace-Step1.5@19671f406d603126926c1b7e2adc169acbcade22");
  assert.equal(result.candidate_count, 2);
  assert.deepEqual(result.candidates.map((candidate) => candidate.source_kind), ["modelpack_existing_audio", "modelpack_existing_audio"]);
  assert.deepEqual(result.candidates.map((candidate) => candidate.outputs[0].output_kind), ["normalized_master", "normalized_master"]);
  assert.ok(result.candidates[0].outputs[0].relative_path.startsWith(".project-evidence/tests/PX-048-vocal-listening-pack/audio/"));
  assert.equal(result.candidates[0].approval.human_approved, false);
  assert.equal(result.candidates[0].provenance.release_status, "technical_candidate_not_human_approved");
});

test("PX-049 ACE-Step source-pack provider flows through Music candidate workflow", async () => {
  const { provider, audioBriefSchema, intentSchema, batchSchema } = await context();
  const batch = await generateMusicCandidateBatch({
    audioBriefSchema,
    intentSchema,
    batchSchema,
    provider,
    brief: bgmBrief,
    candidate_count: 2,
    job_id: "px-049-candidate-workflow",
    now: () => new Date("2026-07-19T13:30:00.000+08:00")
  });

  const validation = validateMusicCandidateBatch(batchSchema, batch);
  assert.equal(validation.valid, true, validation.errors.join("; "));
  assert.equal(batch.provider_id, ACE_STEP_MUSIC_PROVIDER_ID);
  assert.equal(batch.status, "needs_review");
  assert.deepEqual(batch.candidates.map((candidate) => candidate.provenance.source_kind), ["modelpack_existing_audio", "modelpack_existing_audio"]);
  assert.equal(batch.events[0].payload.auto_approved, false);
});

test("PX-049 ACE-Step source-pack provider requires explicit source-stage human acceptance", async () => {
  const { provider } = await context({
    sourceDevelopmentReview: {
      accepted_for_next_development: false,
      final_quality_approved: false,
      mg003_passed: false,
      provider_green: false
    }
  });

  const probe = provider.probe();
  assert.equal(probe.ready, false);
  assert.equal(probe.code, MUSIC_PROVIDER_CODES.PROVIDER_BLOCKED);

  await assert.rejects(
    () => provider.run({ job_id: "px-049-blocked", brief: bgmBrief, candidate_count: 1 }),
    (error) => error instanceof MusicProviderError && error.code === MUSIC_PROVIDER_CODES.PROVIDER_BLOCKED
  );
});

test("PX-049 ACE-Step source-pack provider rejects review records that overclaim final quality", async () => {
  const { provider } = await context({
    sourceDevelopmentReview: {
      accepted_for_next_development: true,
      final_quality_approved: true,
      mg003_passed: false,
      provider_green: false
    }
  });
  const probe = provider.probe();
  assert.equal(probe.ready, false);
  assert.equal(probe.code, MUSIC_PROVIDER_CODES.NOT_QUALIFIED);
});

test("PX-049 music-provider source still does not run model workers or network calls", async () => {
  const source = await readText("tools/music/music-provider.mjs");
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(source, /saveProjectDocument|writeFile/u);
});

function sourcePackFixture() {
  return {
    task: "PX-048",
    pack_root: ".project-evidence/tests/PX-048-vocal-listening-pack",
    boundaries: {
      final_quality_claim: false,
      provider_green: false
    },
    items: [
      sourcePackItem({ item_id: "party-reunion-60s-zh-rank-01", rank: 1, focus: "hook_and_groove", seed: 2026098837, sha256: "0".repeat(64) }),
      sourcePackItem({ item_id: "party-reunion-60s-zh-rank-02", rank: 2, focus: "vocal_clarity", seed: 2026109502, sha256: "1".repeat(64) }),
      sourcePackItem({ item_id: "love-after-separation-60s-zh-rank-01", rank: 1, track_id: "love-after-separation-60s-zh", title: "你走以后雨没有停", focus: "emotional_vocal", seed: 2026130523, sha256: "2".repeat(64) })
    ]
  };
}

function sourcePackItem({ item_id, rank, focus, seed, sha256, track_id = "party-reunion-60s-zh", title = "今晚把灯点亮" }) {
  return {
    item_id,
    track_id,
    title,
    rank,
    focus,
    seed,
    relative_path: `audio/${item_id}-${focus.replaceAll("_", "-")}-seed-${seed}.wav`,
    sha256,
    audio: {
      sample_rate_hz: 48000,
      channels: 2,
      frame_count: 2880000,
      duration_seconds: 60,
      codec: "pcm_s24le"
    }
  };
}

function sourceReviewFixture() {
  return {
    accepted_for_next_development: true,
    final_quality_approved: false,
    mg003_passed: false,
    provider_green: false
  };
}

function runtimeManifestFixture() {
  return {
    model: {
      repository: "ACE-Step/Ace-Step1.5",
      revision: "19671f406d603126926c1b7e2adc169acbcade22",
      artifacts: [{ name: "model.safetensors" }, { name: "vae.safetensors" }]
    }
  };
}
