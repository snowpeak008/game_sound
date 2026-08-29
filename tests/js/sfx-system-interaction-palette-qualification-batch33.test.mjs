import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

const root = resolve(import.meta.dirname, "..", "..");
const readJson = async (path) => JSON.parse(await readFile(resolve(root, path), "utf8"));

test("Batch 33 freezes the complete automatic palette qualification denominator", async () => {
  const [schema, protocol, candidateRuntime, productionRuntime] = await Promise.all([
    readJson("schemas/sfx/qualification/system-interaction-palette-qualification.v1.schema.json"),
    readJson("schemas/sfx/qualification/system-interaction-palette-qualification.v1.json"),
    readJson("schemas/sfx/qualification/system-interaction-style-candidate-runtime.v1.json"),
    readJson("schemas/sfx/qualification/system-interaction-style-runtime.v2.json"),
  ]);
  const validate = new Ajv2020({ strict: true, allErrors: true }).compile(schema);
  assert.equal(validate(protocol), true, JSON.stringify(validate.errors));
  assert.equal(candidateRuntime.profile_count, 128);
  assert.equal(candidateRuntime.qualification_granted, false);
  assert.equal(candidateRuntime.production_exposure_allowed, false);
  assert.equal(productionRuntime.profile_count, 16);
  assert.equal("production_exposure_allowed" in productionRuntime, false);
  assert.equal(protocol.expected_candidate_profile_count, 112);
  assert.equal(protocol.expected_trial_count_per_run, 384);
  assert.equal(protocol.expected_candidate_trial_count_per_run, 336);
  assert.equal(protocol.machine_scores_can_promote, false);
  assert.equal(protocol.production_exposure_allowed, false);

  const mutations = [];
  const promoted = structuredClone(protocol);
  promoted.machine_scores_can_promote = true;
  mutations.push(promoted);
  const exposed = structuredClone(protocol);
  exposed.production_exposure_allowed = true;
  mutations.push(exposed);
  const denominator = structuredClone(protocol);
  denominator.expected_candidate_profile_count = 111;
  mutations.push(denominator);
  const duplicate = structuredClone(protocol);
  duplicate.palette_ids[7] = "balanced";
  mutations.push(duplicate);
  const reordered = structuredClone(protocol);
  [reordered.event_ids[0], reordered.event_ids[1]] = [reordered.event_ids[1], reordered.event_ids[0]];
  mutations.push(reordered);
  const weaker = structuredClone(protocol);
  weaker.automatic_thresholds.maximum_absolute_correlation_with_balanced = 1;
  mutations.push(weaker);
  mutations.push({ ...protocol, future: true });
  for (const mutation of mutations) assert.equal(validate(mutation), false, JSON.stringify(mutation));
});

test("Batch 33 keeps automatic metrics but revokes the semantically invalid warning calibration", async () => {
  const [analysis, review, rejection] = await Promise.all([
    readJson("outputs/sfx-batch33/palette-qualification-analysis-v1.json"),
    readJson("outputs/sfx-batch33/palette-calibration-review-v1/review-manifest.json"),
    readJson("outputs/sfx-batch33/palette-calibration-review-v1/human-package-rejection.json"),
  ]);
  assert.deepEqual(analysis.automatic_summary, {
    trial_count_per_run: 384,
    technical_pass_count: 384,
    deterministic_audio_match_count: 384,
    unique_audio_count: 384,
    candidate_profile_count: 112,
    candidate_core_pass_count: 112,
    palette_gate_pass_count: 7,
    automatic_gate_passed: true,
  });
  assert.equal(analysis.machine_scores_can_promote, false);
  assert.equal(analysis.production_ready_profile_count_before_human_calibration, 16);
  assert.equal(analysis.registered_unqualified_profile_count, 112);
  assert.equal(analysis.calibration_selection.length, 7);
  assert.equal(review.review_contract, "palette_calibration_v1");
  assert.equal(review.pair_count, 7);
  assert.equal(review.audio_item_count, 14);
  assert.equal(review.qualification_granted, false);
  assert.equal(review.machine_scores_can_promote, false);
  assert.deepEqual(review.pairs.map((pair) => pair.palette_id), protocolPaletteIds());
  assert.equal(rejection.review_completion, "stopped_before_palette_decisions");
  assert.equal(rejection.disposition.review_package_valid, false);
  assert.equal(rejection.disposition.palette_decisions_recorded, false);
  assert.equal(rejection.disposition.warning_event_semantics_accepted, false);
  assert.equal(rejection.disposition.production_qualification_granted, false);
});

function protocolPaletteIds() {
  return ["soft_color", "bright_color", "dark_color", "compact", "spacious", "restrained", "expressive"];
}
