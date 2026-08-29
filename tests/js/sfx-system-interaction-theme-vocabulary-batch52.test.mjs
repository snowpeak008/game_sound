import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

const root = resolve(import.meta.dirname, "..", "..");
const read = (path) => readFile(resolve(root, path));
const readText = async (path) => (await read(path)).toString("utf8");
const readJson = async (path) => JSON.parse(await readText(path));
const sha = async (path) => createHash("sha256").update(await read(path)).digest("hex");

test("Batch 52 freezes four distinct executable theme vocabularies", async () => {
  const vocabulary = await readJson(".codex/skills/timbre-system-sound-design/references/theme-vocabularies.v1.json");
  assert.equal(vocabulary.contract, "timbre_system_theme_vocabularies_v1");
  assert.equal(vocabulary.production_reachable, false);
  assert.equal(vocabulary.themes.length, 4);
  assert.equal(new Set(vocabulary.themes.map(({ theme_id }) => theme_id)).size, 4);
  assert.equal(new Set(vocabulary.themes.map(({ representative_native_event }) => representative_native_event.event_id)).size, 4);
  for (const theme of vocabulary.themes) {
    assert.ok(theme.material_palette.length >= 2 && theme.material_palette.length <= 4);
    assert.ok(theme.action_lexicon.length >= 2);
    assert.ok(theme.pollution_boundaries.length >= 4);
    const actions = new Set(theme.action_lexicon.map(({ action }) => action));
    assert.ok(theme.representative_native_event.score.every((action) => actions.has(action)));
  }
  const digital = vocabulary.themes.find(({ theme_id }) => theme_id === "clean_digital");
  assert.equal(digital.anchor_evidence.quality_tier, "marginal");
  assert.equal(digital.anchor_evidence.decision_confidence, "low");
});

test("Batch 52 binds four independent native renders to exact heard anchors", async () => {
  const manifest = await readJson("outputs/sfx-batch52/theme-vocabulary-representative-v1/manifest.json");
  assert.equal(manifest.contract, "timbre_theme_vocabulary_representative_review_v1");
  assert.equal(manifest.candidate_count, 4);
  assert.equal(manifest.new_candidate_count_per_theme, 1);
  assert.equal(manifest.existing_anchors_rejudged, false);
  assert.equal(manifest.production_reachable, false);
  assert.equal(manifest.automatic_quality_qualification_granted, false);
  for (const field of ["theme_id", "event_id", "engine_id", "graph_id", "engine_implementation_sha256", "wav_sha256"]) {
    assert.equal(new Set(manifest.items.map((item) => item[field])).size, 4, `${field} must be unique`);
  }
  for (const item of manifest.items) {
    assert.equal(item.technical_passed, true);
    assert.equal(item.byte_stable_source, true);
    assert.equal(item.production_qualified, false);
    assert.equal(await sha(`outputs/sfx-batch52/theme-vocabulary-representative-v1/${item.wav}`), item.wav_sha256);
    assert.equal(await sha(`outputs/sfx-batch52/theme-vocabulary-representative-v1/${item.anchor.wav}`), item.anchor.wav_sha256);
  }
});

test("Batch 52 review captures quality tier and confidence without browser downloads", async () => {
  const [review, server, report] = await Promise.all([
    readText("outputs/sfx-batch52/theme-vocabulary-representative-v1/review.html"),
    readText(".codex/skills/timbre-system-sound-design/scripts/serve_theme_vocabulary_review.py"),
    readText("plan/sfx-production-platform/BATCH52-theme-vocabulary-representative-implementation-report.md"),
  ]);
  for (const field of ["event_clarity", "causal_coherence", "comfort", "repetition", "production_usability", "theme_cohesion", "quality_tier", "decision_confidence"]) {
    assert.match(review, new RegExp(field));
    assert.match(server, new RegExp(field));
  }
  assert.match(review, /marginal.*都不会晋级/);
  assert.match(review, /fetch\('\/submit'/);
  assert.doesNotMatch(review, /download=/);
  assert.match(server, /human-response\.json/);
  assert.match(report, /bounded_theme_vocabulary_pack_ready_pending_human/);
});

test("Batch 52 human result accepts two native events and qualifies no complete theme", async () => {
  const [response, status, analysis] = await Promise.all([
    readJson("outputs/sfx-batch52/theme-vocabulary-representative-v1/human-response.json"),
    readJson(".codex/skills/timbre-system-sound-design/references/theme-vocabulary-review-status.v1.json"),
    readText("plan/sfx-production-platform/BATCH52-theme-vocabulary-representative-analysis-report.md"),
  ]);
  assert.equal(response.responses.length, 4);
  assert.ok(response.responses.every(({ decision_confidence }) => decision_confidence === "high"));
  assert.ok(response.responses.every(({ event_clarity }) => event_clarity === "clear"));
  assert.ok(response.responses.every(({ theme_cohesion }) => theme_cohesion === "cohesive"));
  assert.deepEqual(response.responses.map(({ quality_tier }) => quality_tier), ["reject", "exceptional", "solid", "reject"]);
  assert.equal(status.qualified_theme_count, 0);
  assert.equal(status.solid_or_better_native_event_count, 2);
  assert.match(analysis, /two_native_events_accepted_zero_complete_themes_qualified/);
  assert.match(analysis, /浑浊不是“柔和”必然带来的/);
  assert.match(analysis, /自动 onset 检测为 0.*没有一个可听的“准备完成”边界/);
});
