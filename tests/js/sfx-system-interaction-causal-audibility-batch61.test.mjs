import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

const root = resolve(import.meta.dirname, "..", "..");
const readText = (path) => readFile(resolve(root, path), "utf8");
const json = async (path) => JSON.parse(await readText(path));

test("Batch 61 freezes the causal audibility registry and strict wire contract", async () => {
  const [schema, rawRegistry] = await Promise.all([
    json("schemas/sfx/system-interaction-causal-audibility-registry.v1.schema.json"),
    readText("schemas/sfx/qualification/system-interaction-causal-audibility-registry.v1.json"),
  ]);
  const registry = JSON.parse(rawRegistry);
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  assert.equal(validate(registry), true, JSON.stringify(validate.errors));
  assert.equal(registry.records.length, 12);
  assert.equal(
    createHash("sha256").update(rawRegistry).digest("hex"),
    "bf65d1aa86b272314c919c6daf1564294c5ea8c8be2a0238905d775e2d096a8d",
  );
  assert.equal(
    new Set(registry.records.map((record) =>
      `${record.theme_id}:${record.event_id}:${record.engine_render_function}`)).size,
    registry.records.length,
  );

  for (const mutate of [
    (value) => { value.future = true; },
    (value) => { value.records[0].theme_id = "Clean_Digital"; },
    (value) => { delete value.records[0].phases[0].minimum_energy_share_milli; },
    (value) => { value.records[0].phases[0].minimum_active_duration_ms = 0; },
    (value) => { value.records[1].transitions[0].future = true; },
    (value) => { value.records[1].transitions[0].rms_contrast_millidb.maximum = 120001; },
    (value) => { value.records[4].radiation.minimum_highpass_300_energy_share_milli = 0; },
    (value) => { value.records[4].radiation.minimum_crest_millidb = 60001; },
    (value) => { value.records[4].radiation.future = true; },
  ]) {
    const changed = structuredClone(registry);
    mutate(changed);
    assert.equal(validate(changed), false, JSON.stringify(changed));
  }
});

test("Batch 61 preflight schema cannot claim a reviewable candidate without causal legibility", async () => {
  const schema = await json("schemas/sfx/system-interaction-candidate-preflight-receipt.v1.schema.json");
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const passed = {
    contract: "timbre_system_interaction_candidate_preflight_v1",
    theme_id: "clean_digital",
    anchor_event_id: "data_sync_completed",
    candidate_event_id: "verified_state_lock",
    anchor_score_sha256: "9".repeat(64),
    candidate_score_sha256: "a".repeat(64),
    engine_source_sha256: "b".repeat(64),
    candidate_wav_sha256: "c".repeat(64),
    causal_audibility_registry_sha256: "d".repeat(64),
    causal_phase_legibility_passed: true,
    causal_radiation_passed: true,
    detected_onset_times_ms: [0],
    passed: true,
    review_pack_allowed: true,
    error_codes: [],
  };
  assert.equal(validate(passed), true, JSON.stringify(validate.errors));

  for (const mutate of [
    (value) => { delete value.causal_phase_legibility_passed; },
    (value) => { value.causal_phase_legibility_passed = false; },
    (value) => { delete value.causal_radiation_passed; },
    (value) => { value.causal_radiation_passed = false; },
    (value) => { value.causal_audibility_registry_sha256 = null; },
  ]) {
    const changed = structuredClone(passed);
    mutate(changed);
    assert.equal(validate(changed), false, JSON.stringify(changed));
  }

  const blocked = {
    ...passed,
    engine_source_sha256: null,
    candidate_wav_sha256: null,
    causal_audibility_registry_sha256: null,
    causal_phase_legibility_passed: false,
    causal_radiation_passed: false,
    detected_onset_times_ms: [],
    passed: false,
    review_pack_allowed: false,
    error_codes: ["causal_phase_inaudible"],
  };
  assert.equal(validate(blocked), true, JSON.stringify(validate.errors));
  const radiationBlocked = structuredClone(blocked);
  radiationBlocked.causal_phase_legibility_passed = true;
  radiationBlocked.error_codes = ["causal_radiation_highpass_energy_below_contract"];
  assert.equal(validate(radiationBlocked), true, JSON.stringify(validate.errors));
});

test("Batch 61 keeps both human-rejected toggle failures as machine-blocking regressions", async () => {
  const [pipeline, audit, continuousRegression, snapRegression] = await Promise.all([
    readText("crates/application/src/system_interaction_candidate_pipeline.rs"),
    readText("crates/application/src/system_interaction_causal_audibility.rs"),
    readText("crates/application/tests/system_interaction_dry_toggle_candidate.rs"),
    readText("crates/application/tests/system_interaction_dry_toggle_snap_candidate.rs"),
  ]);
  assert.match(pipeline, /causal_audibility_contract_for_score/);
  assert.match(pipeline, /audit_causal_audibility/);
  assert.match(pipeline, /causal_phase_legibility_passed/);
  assert.match(audit, /causal_active_duration_outside_contract/);
  assert.match(audit, /causal_phase_energy_share_below_contract/);
  assert.match(audit, /causal_transition_contrast_outside_contract/);
  assert.match(continuousRegression, /human_rejected_continuous_toggle_is_now_machine_blocked/);
  assert.match(continuousRegression, /causal_active_duration_outside_contract/);
  assert.match(continuousRegression, /causal_transition_contrast_outside_contract/);
  assert.match(snapRegression, /human_rejected_single_snap_is_now_machine_blocked/);
  assert.match(snapRegression, /causal_phase_energy_share_below_contract/);
  assert.match(snapRegression, /causal_transition_contrast_outside_contract/);
});
