import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import {
  ACE_STEP_MUSIC_PROVIDER_ID,
  AceStepMusicProvider,
  createMusicProviders,
  MusicProviderError,
  MUSIC_PROVIDER_CODES,
  validateMusicProviderResult
} from "../../tools/music/music-provider.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const readText = async (path) => readFile(resolve(root, path), "utf8");
const readJson = async (path) => JSON.parse(await readText(path));
const bgmBrief = await readJson("tests/fixtures/music/audio-brief-bgm.v1.json");
const sfxBrief = await readJson("tests/fixtures/music/non-music-audio-brief.v1.json");

test("P2-013 fake and fixture MusicProviders produce the standard DTO contract", async () => {
  const { fake, fixture, schemas } = await createMusicProviders();
  assert.equal(fake.probe().ready, true);
  assert.equal(fixture.probe().ready, true);

  const fakeResult = await fake.run({ job_id: "music-job-fake", brief: bgmBrief, candidate_count: 2 });
  const fixtureResult = await fixture.run({ job_id: "music-job-fixture", brief: bgmBrief, candidate_count: 2 });

  for (const result of [fakeResult, fixtureResult]) {
    const validation = validateMusicProviderResult(schemas.resultSchema, result);
    assert.equal(validation.valid, true, validation.errors.join("; "));
    assert.equal(result.schema_version, "1.0.0");
    assert.equal(result.status, "succeeded");
    assert.equal(result.candidate_count, 2);
    assert.equal(result.audio_contract.sample_rate_hz, 48000);
    assert.deepEqual(result.audio_contract.channels, [2]);
    assert.ok(result.resource_contract.estimated_frames > 0);
    assert.ok(result.provenance.manual_gates_remaining.includes("MG-003"));
    assert.deepEqual(Object.keys(result.candidates[0]).sort(), [
      "approval",
      "bpm",
      "brief_id",
      "candidate_id",
      "channels",
      "descriptor_sha256",
      "display_name",
      "duration_frames",
      "key",
      "outputs",
      "provenance",
      "render_plan",
      "sample_rate_hz",
      "seed",
      "segments",
      "source_kind",
      "structure",
      "time_signature",
      "unity_event_key"
    ]);
    assert.equal(result.candidates[0].approval.human_approved, false);
    assert.equal(result.candidates[0].structure, "intro_loop_outro");
    assert.deepEqual(result.candidates[0].segments.map((segment) => segment.role), ["intro", "loop", "outro"]);
  }

  assert.equal(fakeResult.audio_contract.output_mode, "descriptor_only");
  assert.equal(fakeResult.candidates[0].outputs.length, 0);
  assert.equal(fixtureResult.audio_contract.output_mode, "fixture_existing_audio");
  assert.equal(fixtureResult.candidates[0].source_kind, "p0_020_fixture_descriptor");
  assert.equal(fixtureResult.candidates[0].outputs.length, 2);
  assert.equal(fixtureResult.candidates[0].outputs[0].output_kind, "normalized_master");
});

test("P2-013 MusicProvider validation accepts only BGM AudioBriefs", async () => {
  const { fake } = await createMusicProviders();
  assert.equal(fake.validate(bgmBrief).valid, true);
  const rejected = fake.validate(sfxBrief);
  assert.equal(rejected.valid, false);
  assert.ok(rejected.errors.some((error) => error.includes("kind=bgm")));

  await assert.rejects(
    () => fake.run({ job_id: "music-job-sfx", brief: sfxBrief }),
    (error) => error instanceof MusicProviderError && error.code === MUSIC_PROVIDER_CODES.UNSUPPORTED_BRIEF
  );
});

test("P2-013 MusicProvider handles cancellation and resource limits with stable errors", async () => {
  const { fake } = await createMusicProviders();
  const controller = new AbortController();
  controller.abort();

  await assert.rejects(
    () => fake.run({ job_id: "music-job-cancel", brief: bgmBrief }, { signal: controller.signal }),
    (error) => error instanceof MusicProviderError && error.code === MUSIC_PROVIDER_CODES.CANCELLED
  );

  await assert.rejects(
    () => fake.run({ job_id: "music-job-resource", brief: bgmBrief, resource_limits: { cpu_slots: 0 } }),
    (error) => error instanceof MusicProviderError && error.code === MUSIC_PROVIDER_CODES.RESOURCE_LIMIT
  );
});

test("P2-013 ACE-Step MusicProvider remains blocked by Phase 0 decision and declares GPU limits", async () => {
  const { aceStep } = await createMusicProviders();
  const probe = aceStep.probe();
  assert.equal(probe.provider_id, ACE_STEP_MUSIC_PROVIDER_ID);
  assert.equal(probe.ready, false);
  assert.equal(probe.code, MUSIC_PROVIDER_CODES.PROVIDER_BLOCKED);

  const estimate = aceStep.estimate({ brief: bgmBrief, candidate_count: 1 });
  assert.equal(estimate.requires_modelpack, true);
  assert.equal(estimate.requires_gpu, true);
  assert.equal(estimate.resources.gpu_slots, 1);
  assert.ok(estimate.resources.vram_mib >= 6900);

  await assert.rejects(
    () => aceStep.run({ job_id: "music-job-acestep", brief: bgmBrief, resource_limits: { gpu_slots: 0, vram_mib: 32768, ram_mib: 32768, cpu_slots: 4 } }),
    (error) => error instanceof MusicProviderError && error.code === MUSIC_PROVIDER_CODES.RESOURCE_LIMIT
  );
  await assert.rejects(
    () => aceStep.run({ job_id: "music-job-acestep", brief: bgmBrief, resource_limits: { gpu_slots: 1, vram_mib: 32768, ram_mib: 32768, cpu_slots: 4 } }),
    (error) => error instanceof MusicProviderError && error.code === MUSIC_PROVIDER_CODES.PROVIDER_BLOCKED
  );
});

test("P2-013 gated music modelpacks require MG-002 before provider approval is considered", async () => {
  const { schemas } = await createMusicProviders();
  const provider = new AceStepMusicProvider({
    audioBriefSchema: schemas.audioBriefSchema,
    resultSchema: schemas.resultSchema,
    runtimeManifest: { release_status: "technical_candidate_not_human_approved", runtime: { performance: { max_cuda_reserved_bytes: 8 * 1024 ** 3 } } },
    providerDecision: { decision: "approved", approval_scope: "test_only" },
    modelGate: { requires_mg002: true, mg002_approved: false }
  });
  const probe = provider.probe();
  assert.equal(probe.ready, false);
  assert.equal(probe.code, MUSIC_PROVIDER_CODES.MG002_REQUIRED);
});

test("P2-013 music provider source does not spawn workers or use network calls", async () => {
  const source = await readText("tools/music/music-provider.mjs");
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(source, /saveProjectDocument|writeFile/u);
});
