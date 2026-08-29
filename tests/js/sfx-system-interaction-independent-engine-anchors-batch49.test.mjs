import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

const root = resolve(import.meta.dirname, "..", "..");
const readText = (path) => readFile(resolve(root, path), "utf8");
const readJson = async (path) => JSON.parse(await readText(path));

test("Batch 49 uses a project skill with architecture-level theme boundaries", async () => {
  const [skill, routing, learning] = await Promise.all([
    readText(".codex/skills/timbre-system-sound-design/SKILL.md"),
    readText(".codex/skills/timbre-system-sound-design/references/engine-routing.md"),
    readText(".codex/skills/timbre-system-sound-design/references/open-source-learning.md"),
  ]);
  assert.match(skill, /A theme is not a preset on one global synthesizer/);
  assert.match(skill, /Stop a review immediately/);
  assert.match(routing, /source_sample\(engine_enum/);
  assert.match(learning, /No external audio asset or implementation code is copied/);
});

test("Batch 49 freezes four development-only independent engine anchors", async () => {
  const manifest = await readJson("outputs/sfx-batch49/independent-engine-anchor-v1/manifest.json");
  assert.equal(manifest.contract, "timbre_system_style_anchor_review_v1");
  assert.equal(manifest.candidate_count, 4);
  assert.equal(manifest.common_event_id, "device_added");
  assert.equal(manifest.production_reachable, false);
  assert.equal(manifest.automatic_theme_qualification_granted, false);
  assert.equal(manifest.shared_identity_renderer, false);
  for (const field of ["style_id", "engine_id", "graph_id", "engine_module", "engine_implementation_sha256", "wav_sha256"]) {
    assert.equal(new Set(manifest.items.map((item) => item[field])).size, 4, `${field} must be unique`);
  }
  assert.ok(manifest.items.every((item) => item.technical_passed && item.byte_stable_source));
  assert.ok(manifest.items.every((item) => item.sample_rate_hz === 48000 && item.channels === 2 && item.sample_width_bits === 24));
  assert.ok(manifest.items.every((item) => item.production_qualified === false && item.human_theme_identity === "pending"));
});

test("Batch 49 review saves feedback to the project instead of browser downloads", async () => {
  const [review, server] = await Promise.all([
    readText("outputs/sfx-batch49/independent-engine-anchor-v1/review.html"),
    readText(".codex/skills/timbre-system-sound-design/scripts/serve_style_anchor_review.py"),
  ]);
  assert.match(review, /fetch\('\/submit'/);
  assert.doesNotMatch(review, /download=/);
  assert.match(server, /human-response\.json/);
  assert.match(server, /response identity\/order mismatch/);
});

test("Batch 49 human result separates engine independence from sound usability", async () => {
  const [response, analysis] = await Promise.all([
    readJson("outputs/sfx-batch49/independent-engine-anchor-v1/human-response.json"),
    readText("plan/sfx-production-platform/BATCH49-independent-engine-style-anchor-analysis-report.md"),
  ]);
  assert.equal(response.responses.length, 4);
  assert.ok(response.responses.every(({ verdict }) => verdict === "distinct"));
  assert.match(analysis, /engine_independence_confirmed_sound_design_rejected/);
  assert.match(analysis, /distinct=true.*usable=true/);
  assert.match(analysis, /扇翅膀.*敲瓷器/);
  assert.match(analysis, /4\/4 不可用/);
});
