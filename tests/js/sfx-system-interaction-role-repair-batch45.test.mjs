import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

const root = resolve(import.meta.dirname, "..", "..");
const readJson = async (path) => JSON.parse(await readFile(resolve(root, path), "utf8"));
const readText = (path) => readFile(resolve(root, path), "utf8");

const repairedEvents = [
  "toggle_on",
  "toggle_off",
  "hover",
  "progress_increment",
  "workflow_step_advanced",
];

test("Batch 45 binds exactly five A-family repairs to real production timelines", async () => {
  const [analysis, manifest] = await Promise.all([
    readJson("outputs/sfx-batch45/a-family-role-repair-run-a/automatic-analysis.json"),
    readJson("outputs/sfx-batch45/a-family-role-repair-run-a/review-manifest.json"),
  ]);
  assert.deepEqual(analysis.summary, {
    candidate_count: 5,
    technical_pass_count: 5,
    byte_stable_count: 5,
    unique_audio_count: 5,
    production_sha_binding_pass_count: 5,
    production_activity_timeline_pass_count: 5,
    a_family_identity_pass_count: 5,
    retired_b_family_used: false,
    third_family_created: false,
    semantic_quality_granted_by_machine: false,
    suite_style_standard_granted: false,
  });
  assert.deepEqual(analysis.items.map(({ event_id }) => event_id), repairedEvents);
  assert.ok(analysis.items.every((item) =>
    JSON.stringify(item.candidate_activity_regions_ms) === JSON.stringify(item.production_activity_regions_ms)));
  assert.ok(analysis.items.every((item) => item.family_id === "coherent-clear-resonant-v1"));
  assert.equal(new Set(analysis.items.map(({ family_fingerprint_sha256 }) => family_fingerprint_sha256)).size, 1);
  assert.equal(manifest.review_contract, "role_repair_v1");
  assert.equal(manifest.item_count, 5);
  assert.equal(manifest.items.length, 5);
  assert.equal(manifest.human_review_complete, false);
  assert.equal(manifest.qualification_granted, false);
});

test("Batch 45 keeps the five accepted A references byte-frozen and optional", async () => {
  const analysis = await readJson("outputs/sfx-batch45/a-family-role-repair-run-a/automatic-analysis.json");
  assert.equal(analysis.accepted_a_reference_count, 5);
  assert.deepEqual(analysis.accepted_a_references.map(({ event_id }) => event_id), [
    "panel_open",
    "panel_close",
    "delete_commit",
    "denied",
    "achievement",
  ]);
  assert.match(analysis.batch44_human_response_sha256, /^[0-9a-f]{64}$/u);
  assert.ok(analysis.accepted_a_references.every(({ audio_path }) => audio_path.startsWith("accepted-a-reference/")));
});

test("Batch 45 candidate route stays isolated and submission cannot extend or self-promote", async () => {
  const [candidateRenderer, productionRenderer, server, review] = await Promise.all([
    readText("crates/application/src/system_interaction_template_v2.rs"),
    readText("crates/application/src/system_interaction_template.rs"),
    readText("tools/sfx/serve_local_blind_review.py"),
    readText("outputs/sfx-batch45/a-family-role-repair-run-a/review.html"),
  ]);
  assert.match(candidateRenderer, /render_system_interaction_role_repair_candidate/);
  assert.match(candidateRenderer, /production_activity_regions_ms/);
  assert.doesNotMatch(productionRenderer, /render_system_interaction_role_repair_candidate/,
    "unreviewed repairs must not enter production rendering");
  assert.match(server, /review_contract.*role_repair_v1/);
  assert.match(server, /len\(expected_items\) == 5/);
  assert.match(review, /不会生成B或第三套，也不会在失败后自动追加/);
  assert.match(review, /qualification_granted:false/);
});

test("Batch 45 human review preserves semantics and family but exposes one shared pacing gap", async () => {
  const response = await readJson("outputs/sfx-batch45/a-family-role-repair-run-a/human-response.json");
  assert.equal(response.human_review_complete, true);
  assert.equal(response.qualification_granted, false);
  assert.equal(response.decisions.length, 5);
  assert.ok(response.decisions.every((decision) => decision.semantic_identity === "pass"));
  assert.ok(response.decisions.every((decision) => decision.event_structure === "pass"));
  assert.ok(response.decisions.every((decision) => decision.production_usable));
  assert.ok(response.decisions.every((decision) => decision.a_family_match));
  assert.deepEqual(response.decisions.map(({ timbre_comfort }) => timbre_comfort), [4, 4, 3, 3, 3]);
  assert.ok(response.decisions.every(({ notes }) => notes === "音效太快了，可能会出现遗漏"));
});
