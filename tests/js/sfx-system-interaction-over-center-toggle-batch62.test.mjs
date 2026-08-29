import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

const root = resolve(import.meta.dirname, "..", "..");
const readText = (path) => readFile(resolve(root, path), "utf8");
const json = async (path) => JSON.parse(await readText(path));

test("Batch 62 freezes one researched over-center event score to exact renderer bytes", async () => {
  const [schema, score, renderer] = await Promise.all([
    json("schemas/sfx/system-interaction-event-score.v1.schema.json"),
    json("tests/fixtures/sfx/system-interaction-event-score.dry-toggle-over-center-candidate.v1.json"),
    readFile(resolve(root, "crates/application/src/system_interaction_candidate_renderer_dry_toggle_over_center.rs")),
  ]);
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  assert.equal(validate(score), true, JSON.stringify(validate.errors));
  assert.equal(createHash("sha256").update(renderer).digest("hex"), score.engine_source_sha256);
  assert.deepEqual(score.phases.map((phase) => phase.phase_id), ["control_press", "detent_engage"]);
  assert.deepEqual(score.phases.map((phase) => phase.state_model_id), [
    "over_center_switch_state",
    "over_center_switch_state",
  ]);
  assert.equal(score.transitions[0].energy_relation, "continuous_transfer");
  assert.equal(score.frozen_noise_seed, null);

  for (const mutate of [
    (value) => { value.future = true; },
    (value) => { value.theme_id = "Dry_Tactile"; },
    (value) => { value.phases[0].duration_ms = 0; },
    (value) => { value.transitions[0].energy_relation = "Continuous_Transfer"; },
  ]) {
    const changed = structuredClone(score);
    mutate(changed);
    assert.equal(validate(changed), false, JSON.stringify(changed));
  }
});

test("Batch 62 binds exact phase audibility thresholds and continuous-state onset semantics", async () => {
  const [registry, pipeline, rendererTest] = await Promise.all([
    json("schemas/sfx/qualification/system-interaction-causal-audibility-registry.v1.json"),
    readText("crates/application/src/system_interaction_candidate_pipeline.rs"),
    readText("crates/application/tests/system_interaction_dry_toggle_over_center_candidate.rs"),
  ]);
  const record = registry.records.find((entry) =>
    entry.theme_id === "dry_tactile"
      && entry.event_id === "toggle_engaged"
      && entry.engine_render_function === "render_toggle_over_center_contact");
  assert.ok(record);
  assert.deepEqual(record.active_duration_ms, { minimum: 90, maximum: 240 });
  assert.deepEqual(record.phases.map((phase) => phase.phase_id), ["control_press", "detent_engage"]);
  assert.equal(record.phases.every((phase) => phase.minimum_energy_share_milli > 0), true);
  assert.equal(record.phases.every((phase) => phase.minimum_active_duration_ms >= 45), true);
  assert.deepEqual(record.transitions[0].rms_contrast_millidb, { minimum: 2500, maximum: 12000 });
  assert.deepEqual(record.radiation, {
    minimum_highpass_300_energy_share_milli: 120,
    minimum_crest_millidb: 12000,
  });
  assert.match(pipeline, /ContinuousStateTransition/);
  assert.match(pipeline, /continuous_state_allows_internal_acoustic_transients_but_not_out_of_score_hits/);
  assert.match(pipeline, /last_phase_end\.saturating_add\(35\)/);
  assert.match(rendererTest, /detected_onset_times_ms, \[40, 85, 190\]/);
  assert.match(rendererTest, /causal_phase_legibility_passed/);
  assert.match(rendererTest, /causal_radiation_passed/);
  assert.match(rendererTest, /causal_radiation_highpass_energy_below_contract/);
});

test("Batch 62 research and review builder keep the retry bounded and non-promotable", async () => {
  const [research, example] = await Promise.all([
    readText("plan/sfx-production-platform/BATCH62-dry-tactile-toggle-physical-event-research.md"),
    readText("crates/application/examples/system_interaction_dry_toggle_over_center_candidate_review.rs"),
  ]);
  assert.match(research, /Technical Explanation for Basic Switches/);
  assert.match(research, /pretravel/);
  assert.match(research, /operating position/);
  assert.match(research, /overtravel/);
  assert.match(research, /任一门禁失败时禁止生成 review page/);
  assert.match(example, /causal_phase_legibility_passed/);
  assert.match(example, /production_reachable": false/);
  assert.match(example, /internal_stable_quality_granted": false/);
  assert.match(example, /output\.exists\(\)/);
});
