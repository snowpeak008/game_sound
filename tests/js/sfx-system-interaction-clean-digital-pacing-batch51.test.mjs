import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

const root = resolve(import.meta.dirname, "..", "..");
const readText = (path) => readFile(resolve(root, path), "utf8");
const readJson = async (path) => JSON.parse(await readText(path));

test("Batch 51 freezes one targeted clean-digital pacing repair", async () => {
  const manifest = await readJson("outputs/sfx-batch51/clean-digital-pacing-repair-v1/manifest.json");
  assert.equal(manifest.contract, "timbre_clean_digital_pacing_repair_review_v1");
  assert.equal(manifest.candidate_count, 1);
  assert.equal(manifest.retry_budget_remaining_after_this_pack, 0);
  assert.equal(manifest.other_accepted_anchors_retested, false);
  assert.equal(manifest.automatic_qualification_granted, false);
  assert.deepEqual(manifest.item.preserved_human_passes, ["event_clarity", "causal_coherence", "theme_identity", "comfort"]);
  assert.equal(manifest.item.repair_scope, "duration_and_decay_only");
  assert.equal(manifest.item.parent_engine_id, "clean_digital_product_v2");
  assert.equal(manifest.item.duration_ms, 560);
  assert.equal(manifest.item.technical_metrics.active_duration_ms, 370);
  assert.equal(manifest.item.technical_metrics.onset_count, 1);
  assert.equal(manifest.item.technical_passed, true);
  assert.equal(manifest.item.production_qualified, false);
});

test("Batch 51 preserves FM identity and does not restore scans or decoration", async () => {
  const engine = await readText(".codex/skills/timbre-system-sound-design/scripts/engines_product_v3/clean_digital_pacing.py");
  assert.match(engine, /carrier_hz = 684\.0/);
  assert.match(engine, /modulator_hz = carrier_hz \* 1\.503/);
  assert.match(engine, /modulation_index = 0\.72/);
  assert.match(engine, /REPAIR_SCOPE = "duration_and_decay_only"/);
  assert.doesNotMatch(engine, /scan|melody|second_gesture/);
});

test("Batch 51 asks only the three affected human questions and saves locally", async () => {
  const [review, server, report] = await Promise.all([
    readText("outputs/sfx-batch51/clean-digital-pacing-repair-v1/review.html"),
    readText(".codex/skills/timbre-system-sound-design/scripts/serve_clean_digital_pacing_review.py"),
    readText("plan/sfx-production-platform/BATCH51-clean-digital-pacing-repair-implementation-report.md"),
  ]);
  for (const field of ["pacing", "repetition", "production_usability"]) {
    assert.match(review, new RegExp(field));
    assert.match(server, new RegExp(field));
  }
  assert.doesNotMatch(review, /event_clarity|causal_coherence|theme_identity|comfort/);
  assert.match(review, /fetch\('\/submit'/);
  assert.doesNotMatch(review, /download=/);
  assert.match(server, /human-response\.json/);
  assert.match(report, /single_targeted_repair_ready_pending_human/);
});

test("Batch 51 human result accepts the repaired anchor and closes the four-anchor set", async () => {
  const [response, analysis] = await Promise.all([
    readJson("outputs/sfx-batch51/clean-digital-pacing-repair-v1/human-response.json"),
    readText("plan/sfx-production-platform/BATCH51-clean-digital-pacing-repair-analysis-report.md"),
  ]);
  assert.equal(response.response.item_id, "setting_applied--clean_digital--pacing_v3");
  assert.equal(response.response.pacing, "right");
  assert.equal(response.response.repetition, "suitable");
  assert.equal(response.response.production_usability, "usable");
  assert.equal(response.response.notes, "");
  assert.match(analysis, /clean_digital_anchor_accepted_all_four_product_anchors_closed/);
  assert.match(analysis, /尚未批准四套完整声音主题/);
});
