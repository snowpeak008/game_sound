import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

const root = resolve(import.meta.dirname, "..", "..");
const readJson = async (path) => JSON.parse(await readFile(resolve(root, path), "utf8"));
const readText = (path) => readFile(resolve(root, path), "utf8");

const styles = ["soft_round--balanced", "crystal_tech--balanced", "mechanical_tactile--balanced", "warm_analog--balanced"];
const events = ["save_complete", "undo_applied", "connection_established", "drag_drop_committed"];

test("Batch 48 preserves proxy differences without claiming perceptual independence", async () => {
  const analysis = await readJson("outputs/sfx-batch48/independent-style-function-run-a/automatic-analysis.json");
  assert.deepEqual(analysis.summary, {
    style_count: 4,
    new_function_count: 4,
    candidate_count: 16,
    technical_pass_count: 16,
    byte_stable_count: 16,
    unique_audio_count: 16,
    independent_content_profile_event_count: 4,
    independent_structure_event_count: 4,
    independent_timing_skeleton_event_count: 4,
    automatic_pollution_proxy_pass_count: 16,
    max_absolute_cross_style_waveform_correlation: analysis.summary.max_absolute_cross_style_waveform_correlation,
    semantic_quality_granted_by_machine: false,
    style_function_qualification_granted: false,
  });
  assert.ok(analysis.summary.max_absolute_cross_style_waveform_correlation < 0.96);
  assert.deepEqual(analysis.items.map(({ event_id, style_id }) => [event_id, style_id]),
    events.flatMap((event) => styles.map((style) => [event, style])));
  for (const event of events) {
    const items = analysis.items.filter(({ event_id }) => event_id === event);
    assert.equal(new Set(items.map(({ content_profile_id }) => content_profile_id)).size, 4);
    assert.equal(new Set(items.map(({ event_structure_id }) => event_structure_id)).size, 4);
    assert.equal(new Set(items.map(({ planned_activity_regions_ms }) => JSON.stringify(planned_activity_regions_ms))).size, 4);
  }
});

test("Batch 48 pollution proxies are clean but cannot grant human quality", async () => {
  const analysis = await readJson("outputs/sfx-batch48/independent-style-function-run-a/automatic-analysis.json");
  assert.ok(analysis.items.every(({ pollution_proxies }) => pollution_proxies.automatic_pollution_proxy_passed));
  assert.ok(analysis.items.every(({ pollution_proxies }) => pollution_proxies.outside_planned_region_peak === 0));
  assert.ok(analysis.items.every(({ metrics }) => metrics.clip_sample_count === 0));
  assert.ok(analysis.items.every(({ metrics }) =>
    metrics.sample_rate_hz === 48000 && metrics.channels === 2 && metrics.sample_width_bits === 24));
  assert.equal(analysis.summary.semantic_quality_granted_by_machine, false);
  assert.equal(analysis.summary.style_function_qualification_granted, false);
});

test("Batch 48 review is strict, bounded, and isolated from production", async () => {
  const [manifest, server, review, production, rejection] = await Promise.all([
    readJson("outputs/sfx-batch48/independent-style-function-run-a/review-manifest.json"),
    readText("tools/sfx/serve_local_blind_review.py"),
    readText("outputs/sfx-batch48/independent-style-function-run-a/review.html"),
    readText("crates/application/src/system_interaction_template.rs"),
    readText("plan/sfx-production-platform/BATCH48-independent-style-functional-expansion-analysis-report.md"),
  ]);
  assert.equal(manifest.review_contract, "independent_style_function_v1");
  assert.equal(manifest.item_count, 16);
  assert.deepEqual(manifest.style_ids, styles);
  assert.deepEqual(manifest.event_ids, events);
  assert.equal(manifest.qualification_granted, false);
  assert.match(server, /review_contract.*independent_style_function_v1/);
  assert.match(server, /len\(expected_items\) == 16/);
  assert.match(server, /len\(suites\) == 4/);
  assert.match(review, /提交后不会追加第17条/);
  assert.match(review, /声音内容必须独立/);
  assert.doesNotMatch(production, /render_system_interaction_style_function_candidate/);
  assert.match(rejection, /rejected_by_human_architecture_invalid/);
  assert.match(rejection, /render_system_interaction_style_function_candidate.*render_samples.*source_sample/s);
  assert.match(rejection, /16 条候选全部不得进入生产/);
});
