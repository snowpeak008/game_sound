import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";


const root = resolve(import.meta.dirname, "..", "..");
const schemaPath = resolve(root, "schemas/sfx/sfx-mastering-profiles.v1.schema.json");
const registryPath = resolve(root, "workers/shared/sfx_mastering_profiles.v1.json");

async function load() {
  const [schema, registry] = await Promise.all([
    readFile(schemaPath, "utf8").then(JSON.parse),
    readFile(registryPath, "utf8").then(JSON.parse),
  ]);
  return { schema, registry, validate: new Ajv2020({ allErrors: true, strict: true }).compile(schema) };
}

test("SFX mastering registry defines typed profiles plus a transparent compatibility profile", async () => {
  const { registry, validate } = await load();
  assert.equal(validate(registry), true, validate.errors?.map((error) => `${error.instancePath} ${error.message}`).join("; "));
  assert.deepEqual(registry.profiles.map((profile) => profile.id), [
    "general_transparent",
    "ui_tonal_soft",
    "magic_energy",
    "projectile_whoosh",
    "impact_heavy",
    "material_bright",
    "ambience_natural",
    "foley_natural",
    "low_frequency_cinematic",
  ]);
  assert.equal(registry.policy_version, "timbre-sfx-mastering-v1");
  assert.equal(registry.sample_rate_hz, 48_000);
});

test("SFX mastering schema rejects profile drift, extra fields, amplification and malformed ranges", async () => {
  const { registry, validate } = await load();
  for (const mutate of [
    (value) => { value.profiles[0].unknown = true; },
    (value) => { value.profiles[0].id = "automatic_prompt_guess"; },
    (value) => { value.profiles[0].adaptive.presence_gain_db = 2; },
    (value) => { value.profiles[0].analysis_bands.body_hz = [250]; },
    (value) => { value.profiles.pop(); },
  ]) {
    const changed = structuredClone(registry);
    mutate(changed);
    assert.equal(validate(changed), false, JSON.stringify(changed));
  }
});

test("SFX public clients and worker carry the explicit profile and return mastering audit metadata", async () => {
  const [application, engine, worker, desktop, mcp] = await Promise.all([
    readFile(resolve(root, "crates/application/src/generation.rs"), "utf8"),
    readFile(resolve(root, "crates/infrastructure/src/generation_engine.rs"), "utf8"),
    readFile(resolve(root, "workers/sfx/worker.py"), "utf8"),
    readFile(resolve(root, "apps/desktop/src/sfx-production/contracts.ts"), "utf8"),
    readFile(resolve(root, "crates/mcp-server/src/lib.rs"), "utf8"),
  ]);
  assert.match(application, /pub mastering_profile: SfxMasteringProfile/u);
  assert.match(application, /pub mastering: Option<SfxMasteringReport>/u);
  assert.match(engine, /mastering_profile: params\.mastering_profile/u);
  assert.match(worker, /apply_mastering\(/u);
  assert.match(worker, /\.raw\.wav/u);
  assert.match(worker, /\.mastering\.json/u);
  assert.match(desktop, /readonly masteringProfile: SfxMasteringProfile/u);
  assert.match(mcp, /"masteringProfile"/u);
  assert.doesNotMatch(worker, /\bfetch\s*\(/u);
  assert.doesNotMatch(worker, /requests\./u);
  assert.doesNotMatch(worker, /subprocess/u);
});

test("SFX mastering audit is a strict raw-to-master provenance contract", async () => {
  const schema = JSON.parse(await readFile(resolve(root, "schemas/sfx/sfx-mastering-audit.v1.schema.json"), "utf8"));
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const sha = "a".repeat(64);
  const audio = { sample_rate_hz: 48_000, channels: 2, sample_width_bits: 24, frames: 48_000, bytes: 288_044, sha256: sha };
  const metrics = { peak_dbfs: -4, rms_dbfs: -20, clip_sample_count: 0, sub_bass_ratio: 0.05, body_ratio: 0.5, presence_ratio: 0.2, harsh_band_ratio: 0.18, harsh_center_hz: 1500, dominant_frequency_hz: 700 };
  const audit = {
    schema_version: "1.0.0",
    policy_version: "timbre-sfx-mastering-v1",
    profile: "ui_tonal_soft",
    profile_fingerprint: sha,
    engine: "stable_audio_3",
    runtime_revision: "runtime",
    model_revision: "model",
    request_fingerprint: sha,
    raw_file_name: "job.raw.wav",
    raw_sha256: sha,
    raw_audio: audio,
    mastered_file_name: "job.wav",
    mastered_sha256: sha,
    mastered_audio: audio,
    raw_metrics: metrics,
    final_metrics: metrics,
    actions: [
      { type: "dc_remove_and_highpass", cutoff_hz: 70 },
      { type: "lowpass", cutoff_hz: 7500 },
      { type: "cosine_squared_fade", fade_in_frames: 240, fade_out_frames: 2400, fade_in_ms: 5, fade_out_ms: 50 },
    ],
    passed: true,
    failure_reasons: [],
  };
  assert.equal(validate(audit), true, validate.errors?.map((error) => `${error.instancePath} ${error.message}`).join("; "));
  const monoAudit = structuredClone(audit);
  monoAudit.raw_audio.channels = 1;
  monoAudit.mastered_audio.channels = 1;
  assert.equal(validate(monoAudit), true, validate.errors?.map((error) => `${error.instancePath} ${error.message}`).join("; "));
  for (const mutate of [
    (value) => { value.unknown = true; },
    (value) => { value.passed = false; },
    (value) => { value.actions[0].gain_db = 2; },
    (value) => { delete value.final_metrics.clip_sample_count; },
    (value) => { value.final_metrics.unknown = 0; },
    (value) => { value.raw_file_name = "../raw.wav"; },
  ]) {
    const changed = structuredClone(audit);
    mutate(changed);
    assert.equal(validate(changed), false);
  }
});

test("SFX 50-step calibration manifest remains blind, local and human-gated", async () => {
  const schema = JSON.parse(await readFile(resolve(root, "schemas/sfx/sfx-mastering-calibration.v1.schema.json"), "utf8"));
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const sha = "b".repeat(64);
  const profiles = [
    "general_transparent",
    "ui_tonal_soft",
    "magic_energy",
    "projectile_whoosh",
    "impact_heavy",
    "material_bright",
    "ambience_natural",
    "foley_natural",
    "low_frequency_cinematic",
  ];
  const audio = { sample_rate_hz: 48_000, channels: 2, sample_width_bits: 24, frames: 96_000, bytes: 576_044, sha256: sha };
  const artifact = (path) => ({ path, sha256: sha, bytes: audio.bytes, audio });
  const manifest = {
    schema_version: "1.0.0",
    calibration_version: "timbre-sfx-mastering-calibration-50step-v1",
    batch_id: "sfx-mastering-calibration-test-run",
    created_at_utc: "2026-08-13T08:00:00Z",
    purpose: "human_calibration_only",
    quality_status: "awaiting_human_review",
    technical_status: "all_passed",
    model: {
      engine: "stable_audio_3",
      model_revision: "model",
      runtime_revision: "runtime",
      model_sha256: sha,
      t5_sha256: sha,
      local_hashes_verified: true,
    },
    generation: {
      steps: 50,
      cfg_scale: 1,
      sampler_type: "pingpong",
      batch_size: 1,
      chunked_decode: true,
      source_sample_rate_hz: 44_100,
      delivery_sample_rate_hz: 48_000,
      delivery_format: "wav_pcm24_stereo",
      seeds_per_scenario: 1,
      scenario_count: 9,
    },
    mastering: {
      policy_version: "timbre-sfx-mastering-v1",
      profile_registry_sha256: sha,
      automatic_approval: false,
    },
    items: profiles.map((profile, index) => {
      const number = String(index + 1).padStart(2, "0");
      const scenario = `scenario-${number}`;
      const caseId = `${scenario}-seed-${86101 + index}`;
      return {
        case_id: caseId,
        scenario_id: scenario,
        profile,
        profile_fingerprint: sha,
        prompt: "Single isolated representative game sound effect with a clear event and controlled tail.",
        negative_prompt: "music, speech, clipping",
        duration_seconds: 2,
        seed: 86101 + index,
        request_fingerprint: sha,
        generation_seconds: 12.5,
        raw: artifact(`raw/${caseId}.raw.wav`),
        mastered: artifact(`mastered/${caseId}.mastered.wav`),
        audit: { path: `audits/${caseId}.mastering.json`, sha256: sha, bytes: 500 },
        blind_pair: {
          pair_id: `${number}-${scenario}`,
          a: artifact(`blind/${number}-${scenario}-A.wav`),
          b: artifact(`blind/${number}-${scenario}-B.wav`),
        },
        mastering_action_count: 3,
        mastering_passed: true,
        mastering_failure_reasons: [],
      };
    }),
    answer_key: { path: "answer-key.json", sha256: sha, bytes: 100 },
    review_template: { path: "review-template.zh.json", sha256: sha, bytes: 100 },
    readme: { path: "README.md", sha256: sha, bytes: 100 },
    batch_fingerprint: sha,
  };
  assert.equal(validate(manifest), true, validate.errors?.map((error) => `${error.instancePath} ${error.message}`).join("; "));
  for (const mutate of [
    (value) => { value.generation.steps = 8; },
    (value) => { value.quality_status = "approved"; },
    (value) => { value.mastering.automatic_approval = true; },
    (value) => { value.items[0].mastering_passed = false; },
    (value) => { value.items[0].raw.path = "../escaped.wav"; },
    (value) => { value.unknown = true; },
  ]) {
    const changed = structuredClone(manifest);
    mutate(changed);
    assert.equal(validate(changed), false);
  }
});

test("SFX calibration audit retains technical rejection evidence without becoming a production pass", async () => {
  const schema = JSON.parse(await readFile(resolve(root, "schemas/sfx/sfx-mastering-calibration-audit.v1.schema.json"), "utf8"));
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const sha = "c".repeat(64);
  const audio = { sample_rate_hz: 48_000, channels: 2, sample_width_bits: 24, frames: 96_000, bytes: 576_044, sha256: sha };
  const metrics = { peak_dbfs: -12, rms_dbfs: -52, clip_sample_count: 0, sub_bass_ratio: 0.01, body_ratio: 0.1, presence_ratio: 0.6, harsh_band_ratio: 0.4, harsh_center_hz: 2400, dominant_frequency_hz: 1800 };
  const audit = {
    schema_version: "1.0.0",
    audit_type: "calibration_only",
    policy_version: "timbre-sfx-mastering-v1",
    profile: "ui_tonal_soft",
    profile_fingerprint: sha,
    engine: "stable_audio_3",
    runtime_revision: "runtime",
    model_revision: "model",
    request_fingerprint: sha,
    raw_file_name: "ui.raw.wav",
    raw_sha256: sha,
    raw_audio: audio,
    mastered_file_name: "ui.mastered.wav",
    mastered_sha256: sha,
    mastered_audio: audio,
    raw_metrics: metrics,
    final_metrics: metrics,
    actions: [
      { type: "dc_remove_and_highpass", cutoff_hz: 70 },
      { type: "lowpass", cutoff_hz: 7500 },
      { type: "cosine_squared_fade", fade_in_frames: 240, fade_out_frames: 2400, fade_in_ms: 5, fade_out_ms: 50 },
    ],
    passed: false,
    failure_reasons: ["minimum_rms", "body_ratio", "presence_ratio", "harsh_band_ratio"],
  };
  assert.equal(validate(audit), true, validate.errors?.map((error) => `${error.instancePath} ${error.message}`).join("; "));
  const disguised = structuredClone(audit);
  disguised.passed = true;
  assert.equal(validate(disguised), false);
  const productionShaped = structuredClone(audit);
  delete productionShaped.audit_type;
  assert.equal(validate(productionShaped), false);
});
