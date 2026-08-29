import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";
import Ajv2020 from "ajv/dist/2020.js";

const root = resolve(import.meta.dirname, "..", "..");
const readJson = async (path) => JSON.parse(await readFile(resolve(root, path), "utf8"));
const readText = (path) => readFile(resolve(root, path), "utf8");

test("Batch 46 changes audible occupancy without changing total response duration or topology", async () => {
  const analysis = await readJson("outputs/sfx-batch46/perceptual-pacing-run-a/automatic-analysis.json");
  assert.deepEqual(analysis.summary, {
    candidate_count: 5,
    human_anchor_count: 3,
    technical_pass_count: 5,
    byte_stable_count: 5,
    unique_audio_count: 5,
    source_sha_binding_pass_count: 5,
    total_duration_preserved_count: 5,
    topology_onset_count_preserved_count: 5,
    minimum_active_ratio_pass_count: 5,
    finished_wav_time_stretch_used: false,
    pitch_only_speed_change_used: false,
    semantic_quality_granted_by_machine: false,
    pacing_standard_granted: false,
  });
  assert.ok(analysis.items.every((item) => item.active_ratio_permille >= 550));
  assert.ok(analysis.items.every((item) => item.candidate_activity_regions_ms.length === item.source_activity_regions_ms.length));
  assert.ok(analysis.items.every((item) => item.metrics.frames === item.frames));
  assert.ok(analysis.items.every((item) =>
    item.target_activity_regions_ms.reduce((sum, [start, end]) => sum + end - start, 0)
      > item.source_activity_regions_ms.reduce((sum, [start, end]) => sum + end - start, 0)));
});

test("Batch 46 limits human calibration to three representative pacing anchors", async () => {
  const manifest = await readJson("outputs/sfx-batch46/perceptual-pacing-run-a/review-manifest.json");
  assert.equal(manifest.review_contract, "pacing_calibration_v1");
  assert.equal(manifest.item_count, 3);
  assert.deepEqual(manifest.items.map(({ event_id }) => event_id), [
    "toggle_on",
    "hover",
    "workflow_step_advanced",
  ]);
  assert.deepEqual(manifest.items.map(({ source_active_ratio_permille, candidate_active_ratio_permille }) =>
    [source_active_ratio_permille, candidate_active_ratio_permille]), [[297, 559], [166, 555], [340, 597]]);
  assert.equal(manifest.human_review_complete, false);
  assert.equal(manifest.qualification_granted, false);
});

test("Batch 46 strict submission cannot add samples or grant itself", async () => {
  const [server, review, production] = await Promise.all([
    readText("tools/sfx/serve_local_blind_review.py"),
    readText("outputs/sfx-batch46/perceptual-pacing-run-a/review.html"),
    readText("crates/application/src/system_interaction_template.rs"),
  ]);
  assert.match(server, /review_contract.*pacing_calibration_v1/);
  assert.match(server, /len\(expected_items\) == 3/);
  assert.match(server, /speed_appropriate.*too_fast.*too_slow/);
  assert.match(review, /只验3个锚点/);
  assert.match(review, /失败后不会自动追加第二档速度/);
  assert.match(review, /qualification_granted:false/);
  assert.doesNotMatch(production, /render_system_interaction_pacing_repair_candidate/);
});

test("Batch 46 human evidence accepts micro and binary pacing but rejects one global ratio", async () => {
  const response = await readJson("outputs/sfx-batch46/perceptual-pacing-run-a/human-response.json");
  assert.equal(response.human_review_complete, true);
  assert.equal(response.qualification_granted, false);
  assert.deepEqual(response.decisions.map((decision) => ({
    item_id: decision.item_id,
    speed: decision.speed_appropriate,
    semantic: decision.semantic_identity,
    structure: decision.event_structure,
    comfort: decision.timbre_comfort,
    usable: decision.production_usable,
    notes: decision.notes,
  })), [
    { item_id: "pacing-repair-toggle_on", speed: "appropriate", semantic: "pass", structure: "pass", comfort: 4, usable: true, notes: "变好了" },
    { item_id: "pacing-repair-hover", speed: "appropriate", semantic: "pass", structure: "pass", comfort: 4, usable: true, notes: "变好了" },
    { item_id: "pacing-repair-workflow_step_advanced", speed: "too_slow", semantic: "pass", structure: "pass", comfort: 4, usable: true, notes: "" },
  ]);
});

test("Batch 47 role-class pacing authority is exact across Ajv and Rust-facing data", async () => {
  const [authority, schema, renderer] = await Promise.all([
    readJson("schemas/sfx/qualification/system-interaction-role-class-pacing-authority.v1.json"),
    readJson("schemas/sfx/qualification/system-interaction-role-class-pacing-authority.v1.schema.json"),
    readText("crates/application/src/system_interaction_template_v2.rs"),
  ]);
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  assert.equal(validate(authority), true, JSON.stringify(validate.errors));
  assert.equal(authority.global_active_ratio_rule_granted, false);
  assert.deepEqual(authority.roles.map(({ role_class, production_pacing_allowed }) =>
    [role_class, production_pacing_allowed]), [
    ["binary_state_change_v1", true],
    ["micro_touch_v1", true],
    ["discrete_progress_v1", false],
    ["multi_stage_transition_v1", false],
  ]);
  for (const mutate of [
    (value) => { value.global_active_ratio_rule_granted = true; },
    (value) => { value.roles[2].production_pacing_allowed = true; },
    (value) => { value.roles[3].upper_bound_permille = 500; },
    (value) => { value.roles.reverse(); },
  ]) {
    const candidate = structuredClone(authority);
    mutate(candidate);
    assert.equal(validate(candidate), false, "forged pacing authority must fail Ajv");
  }
  assert.match(renderer, /system_interaction_pacing_authority/);
  assert.match(renderer, /global_active_ratio_rule_granted/);
  assert.match(renderer, /pacing production permission is not bound to exact candidate bytes/);
});
