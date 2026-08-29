import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

const root = resolve(import.meta.dirname, "..", "..");
const readText = (path) => readFile(resolve(root, path), "utf8");
const readJson = async (path) => JSON.parse(await readText(path));

test("Batch 50 stores measurements rather than external reference audio", async () => {
  const analysis = await readJson("outputs/sfx-batch50/product-conventionality-calibration/reference-analysis.json");
  assert.equal(analysis.contract, "timbre_product_sound_reference_measurements_v1");
  assert.equal(analysis.reference_audio_copied, false);
  assert.equal(analysis.overall.reference_count, 12);
  assert.equal(analysis.overall.duration_ms.median, 530.1);
  assert.equal(analysis.overall.active_duration_ms.median, 394.1);
  assert.deepEqual(analysis.overall.onset_count, { min: 0, median: 1, max: 2 });
});

test("Batch 50 freezes four concise product-conventional independent anchors", async () => {
  const manifest = await readJson("outputs/sfx-batch50/product-conventional-style-anchor-v1/manifest.json");
  assert.equal(manifest.contract, "timbre_product_style_anchor_review_v2");
  assert.equal(manifest.common_event_id, "setting_applied");
  assert.equal(manifest.candidate_count, 4);
  assert.equal(manifest.production_reachable, false);
  assert.equal(manifest.automatic_aesthetic_qualification_granted, false);
  assert.equal(manifest.shared_identity_renderer, false);
  for (const field of ["style_id", "engine_id", "graph_id", "engine_implementation_sha256", "wav_sha256"]) {
    assert.equal(new Set(manifest.items.map((item) => item[field])).size, 4, `${field} must be unique`);
  }
  assert.ok(manifest.items.every((item) => item.causal_phases.length >= 1 && item.causal_phases.length <= 2));
  assert.ok(manifest.items.every((item) => item.duration_ms >= 250 && item.duration_ms <= 650));
  assert.ok(manifest.items.every((item) => item.technical_metrics.onset_count <= 2));
  assert.ok(manifest.items.every((item) => item.technical_passed && item.byte_stable_source));
  assert.ok(manifest.items.every((item) => item.production_qualified === false));
});

test("Batch 50 review independently records all six human dimensions", async () => {
  const [review, server, report] = await Promise.all([
    readText("outputs/sfx-batch50/product-conventional-style-anchor-v1/review.html"),
    readText(".codex/skills/timbre-system-sound-design/scripts/serve_product_style_review.py"),
    readText("plan/sfx-production-platform/BATCH50-product-conventional-style-anchor-implementation-report.md"),
  ]);
  for (const field of ["event_clarity", "causal_coherence", "theme_identity", "comfort", "repetition", "production_usability"]) {
    assert.match(review, new RegExp(field));
    assert.match(server, new RegExp(field));
  }
  assert.match(review, /fetch\('\/submit'/);
  assert.doesNotMatch(review, /download=/);
  assert.match(server, /negative or uncertain responses require at least four note characters/);
  assert.match(report, /development_pack_ready_pending_human/);
  assert.match(report, /机器没有授予审美、语义、风格或生产资格/);
});

test("Batch 50 human result accepts three anchors and isolates one pacing repair", async () => {
  const [response, analysis] = await Promise.all([
    readJson("outputs/sfx-batch50/product-conventional-style-anchor-v1/human-response.json"),
    readText("plan/sfx-production-platform/BATCH50-product-conventional-style-anchor-analysis-report.md"),
  ]);
  assert.equal(response.responses.length, 4);
  assert.ok(response.responses.every(({ event_clarity }) => event_clarity === "clear"));
  assert.ok(response.responses.every(({ causal_coherence }) => causal_coherence === "coherent"));
  assert.ok(response.responses.every(({ theme_identity }) => theme_identity === "distinct"));
  assert.ok(response.responses.every(({ comfort }) => comfort === "comfortable"));
  const accepted = response.responses.filter(({ repetition, production_usability }) => repetition === "suitable" && production_usability === "usable");
  assert.equal(accepted.length, 3);
  const repair = response.responses.find(({ item_id }) => item_id === "setting_applied--clean_digital");
  assert.equal(repair.repetition, "uncertain");
  assert.equal(repair.production_usability, "uncertain");
  assert.match(repair.notes, /太短，太快/);
  assert.match(analysis, /three_anchors_accepted_one_pacing_repair_required/);
  assert.match(analysis, /只做一次 pacing 修复/);
});
