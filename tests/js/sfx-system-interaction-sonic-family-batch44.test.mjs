import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

const root = resolve(import.meta.dirname, "..", "..");
const readJson = async (path) => JSON.parse(await readFile(resolve(root, path), "utf8"));
const readText = (path) => readFile(resolve(root, path), "utf8");

test("Batch 44 freezes two complete families and ten unchanged event structures", async () => {
  const [analysis, manifest] = await Promise.all([
    readJson("outputs/sfx-batch44/sonic-family-run-a/automatic-analysis.json"),
    readJson("outputs/sfx-batch44/sonic-family-run-a/review-manifest.json"),
  ]);
  assert.deepEqual(analysis.family_side_mapping, {
    A: "coherent-clear-resonant-v1",
    B: "coherent-soft-tactile-v1",
  });
  assert.deepEqual(analysis.summary, {
    family_count: 2,
    event_count_per_family: 10,
    technical_pass_count: 20,
    byte_stable_count: 20,
    unique_audio_count: 20,
    shared_family_identity_pass_count: 2,
    frozen_event_structure_pair_pass_count: 10,
    five_dimension_difference_passed: true,
    max_absolute_cross_family_waveform_correlation: analysis.summary.max_absolute_cross_family_waveform_correlation,
    semantic_quality_granted_by_machine: false,
    suite_style_standard_granted: false,
  });
  assert.ok(analysis.summary.max_absolute_cross_family_waveform_correlation < 0.995);
  assert.equal(new Set(Object.values(analysis.family_fingerprint_sha256)).size, 2);
  assert.equal(analysis.shared_dimension_ids.A.length, 5);
  assert.ok(analysis.shared_dimension_ids.A.every((value, index) => value !== analysis.shared_dimension_ids.B[index]));
  assert.equal(manifest.review_contract, "sonic_family_ab_v1");
  assert.equal(manifest.pair_count, 10);
  assert.equal(manifest.pairs.length, 10);
  assert.equal(manifest.qualification_granted, false);
  assert.doesNotMatch(JSON.stringify(manifest), /coherent-(?:clear-resonant|soft-tactile)-v1/u,
    "public review must keep family identity blind");
});

test("Batch 44 candidate route remains isolated and human submission cannot self-promote", async () => {
  const [renderer, production, server, review] = await Promise.all([
    readText("crates/application/src/system_interaction_template_v2.rs"),
    readText("crates/application/src/system_interaction_template.rs"),
    readText("tools/sfx/serve_local_blind_review.py"),
    readText("outputs/sfx-batch44/sonic-family-run-a/review.html"),
  ]);
  assert.match(renderer, /render_system_interaction_sonic_family_candidate/);
  assert.match(renderer, /shared_dimension_ids/);
  assert.doesNotMatch(production, /render_system_interaction_sonic_family_candidate/,
    "unreviewed candidates must not enter production rendering");
  assert.match(server, /review_contract.*sonic_family_ab_v1/);
  assert.match(server, /value\.get\(grant_field\) is False/);
  assert.match(review, /两套都可以失败；提交后不会自动追加/);
  assert.match(review, /suite_assessment/);
});

test("Batch 44 human words retire B and retain A only as a partial reference", async () => {
  const response = await readJson("outputs/sfx-batch44/sonic-family-run-a/human-response.json");
  const summarize = (side) => {
    const variants = response.decisions.map((decision) => decision.variants[side]);
    return {
      semanticPass: variants.filter((variant) => variant.semantic_identity === "pass").length,
      structurePass: variants.filter((variant) => variant.event_structure === "pass").length,
      usable: variants.filter((variant) => variant.production_usable).length,
      comfortTotal: variants.reduce((sum, variant) => sum + variant.timbre_comfort, 0),
    };
  };
  assert.deepEqual(summarize("A"), { semanticPass: 8, structurePass: 10, usable: 5, comfortTotal: 31 });
  assert.deepEqual(summarize("B"), { semanticPass: 8, structurePass: 10, usable: 0, comfortTotal: 16 });
  assert.deepEqual(response.suite_assessment, {
    A: { style_coherent: true, event_distinctions_preserved: false, production_suite_usable: false },
    B: { style_coherent: true, event_distinctions_preserved: false, production_suite_usable: false },
    preference: "neither",
    notes: "部分可以，部分不可以，B的整套大部分都不可用，声音有嘈杂的乱声音问题需要解决，",
  });
  assert.equal(response.qualification_granted, false);
  assert.match(response.decisions.find(({ pair_id }) => pair_id.endsWith("workflow_step_advanced")).notes,
    /A的逻辑错误，音色可以/);
  assert.match(response.decisions.find(({ pair_id }) => pair_id.endsWith("denied")).notes, /B的音色很差，有杂音/);
});
