import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";


const root = resolve(import.meta.dirname, "..", "..");

async function readJson(path) {
  return JSON.parse(await readFile(resolve(root, path), "utf8"));
}

async function validators() {
  const schemas = await Promise.all([
    "schemas/sfx/sfx-production-intent.v1.schema.json",
    "schemas/sfx/sfx-provider-capability.v1.schema.json",
    "schemas/sfx/sfx-prompt-plan.v1.schema.json",
    "schemas/sfx/sfx-production-request.v1.schema.json",
    "schemas/sfx/sfx-production-candidate.v1.schema.json",
  ].map(readJson));
  const ajv = new Ajv2020({ allErrors: true, strict: true });
  for (const schema of schemas) ajv.addSchema(schema);
  return {
    request: ajv.getSchema("https://schemas.local.timbre.dev/sfx/sfx-production-request/v1.json"),
    candidate: ajv.getSchema("https://schemas.local.timbre.dev/sfx/sfx-production-candidate/v1.json"),
  };
}

test("Batch 1 public request is strict and provider-neutral", async () => {
  const { request: validate } = await validators();
  const fixture = await readJson("tests/fixtures/sfx/sfx-production-request.valid.v1.json");
  assert.equal(validate(fixture), true, JSON.stringify(validate.errors));

  for (const mutate of [
    (value) => { value.prompt = "provider prompt"; },
    (value) => { value.negative_prompt = "noise"; },
    (value) => { value.seed = 17; },
    (value) => { value.steps = 50; },
    (value) => { value.cfg = 7; },
    (value) => { value.sampler = "fast"; },
    (value) => { value.model_path = "model"; },
    (value) => { value.checkpoint = "checkpoint"; },
    (value) => { value.provider_id = "provider"; },
    (value) => { delete value.workflow_id; },
    (value) => { delete value.intent.design.energy_character; },
    (value) => { value.candidate_count = 1; },
    (value) => { value.candidate_count = 9; },
    (value) => { value.candidate_count = 2.5; },
  ]) {
    const changed = structuredClone(fixture);
    mutate(changed);
    assert.equal(validate(changed), false, JSON.stringify(changed));
  }
});

test("Batch 1 durable candidate schema is strict and composes the frozen parent contracts", async () => {
  const { candidate: validate } = await validators();
  const intent = (await readJson("tests/fixtures/sfx/sfx-production-request.valid.v1.json")).intent;
  const categories = ["ui", "action", "skill", "weapon", "impact", "foley", "ambience"];
  const capability = {
    schema_version: "1.0.0",
    capability_id: "fake-local-sfx-standard-v1",
    provider_id: "sfx.local.fake",
    display_name: "Fake local SFX provider",
    adapter_id: "fake-sfx-adapter-v1",
    locality: "local_offline",
    model: { pack_id: "fake-sfx-model", revision: "model-revision-1", sha256: "a".repeat(64) },
    runtime: { profile_id: "fake-sfx-standard-8step", revision: "runtime-revision-1", sha256: "b".repeat(64) },
    prompt: {
      positive_prompt: "supported",
      negative_prompt: "unsupported_no_effect",
      strategies: ["official_caption_short"],
      duration_control: "approximate",
      deterministic_seed: "supported_internal_only",
    },
    runtime_control_owner: "verified_provider_profile",
    category_routes: categories.map((category) => ({
      category,
      status: category === "ui" ? "source_development_qualified" : "diagnostic_only",
      qualification_report_id: category === "ui" ? "qualification-ui-01" : null,
      qualification_report_sha256: category === "ui" ? "c".repeat(64) : null,
    })),
    network_audio_allowed: false,
    no_implicit_provider_fallback: true,
  };
  const promptPlan = {
    schema_version: "1.0.0",
    prompt_plan_id: "fake-ui-plan-9101",
    intent_id: intent.intent_id,
    intent_sha256: "d".repeat(64),
    capability_id: capability.capability_id,
    capability_sha256: "e".repeat(64),
    provider_id: capability.provider_id,
    category: "ui",
    strategy: "official_caption_short",
    segments: {
      core_source: intent.design.source,
      action: intent.design.action,
      material_or_energy: intent.design.materials.join(", "),
      temporal_shape: "rounded onset, rising notes, short decay",
      perspective: intent.design.perspective,
      space: intent.design.space,
      recording_character: "clean close dry game interface recording",
    },
    compiled_positive_text: "Compact two-note game interface confirmation.",
    negative_prompt: {
      status: "omitted_unsupported_no_effect",
      text: null,
      source_constraints_preserved_in_review: true,
    },
    runtime_binding: {
      seed: 9101,
      duration_ms: 900,
      runtime_profile_id: capability.runtime.profile_id,
      runtime_profile_sha256: capability.runtime.sha256,
      controls_owned_by: "verified_provider_profile",
    },
    capability_translations: [{
      capability: "negative_prompt",
      source_value: "speech, harsh whistle",
      provider_value: "not sent because provider declares no effect",
      status: "omitted_unsupported",
    }],
    no_implicit_provider_fallback: true,
    human_review_required: true,
  };
  const candidate = {
    schemaVersion: "1.0.0",
    parentRequestId: "sfx-production-ui-enter-001",
    parentRequestFingerprintSha256: "f".repeat(64),
    workflowId: "ui-system-audition",
    candidateIndex: 1,
    candidateCount: 3,
    intent,
    intentSha256: "d".repeat(64),
    capability,
    capabilitySha256: "e".repeat(64),
    promptPlan,
    promptPlanSha256: "1".repeat(64),
    runtimeSettings: { steps: 8, cfg_milli: 6000 },
  };
  assert.equal(validate(candidate), true, JSON.stringify(validate.errors));

  for (const mutate of [
    (value) => { delete value.promptPlan; },
    (value) => { value.runtimeSettings.seed = 4; },
    (value) => { value.runtimeSettings.steps = 0; },
    (value) => { value.runtimeSettings.cfg_milli = 30001; },
    (value) => { value.candidateIndex = 9; },
    (value) => { delete value.workflowId; },
    (value) => { delete value.capability.category_routes[1].qualification_report_id; },
    (value) => { delete value.promptPlan.negative_prompt.text; },
  ]) {
    const changed = structuredClone(candidate);
    mutate(changed);
    assert.equal(validate(changed), false, JSON.stringify(changed));
  }
});
