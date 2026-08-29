import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

const root = resolve(import.meta.dirname, "..", "..");
const readText = (path) => readFile(resolve(root, path), "utf8");
const json = async (path) => JSON.parse(await readText(path));

test("Batch 63 freezes the surface-velocity renderer and its exact radiation contract", async () => {
  const [scoreSchema, registrySchema, score, registry, renderer] = await Promise.all([
    json("schemas/sfx/system-interaction-event-score.v1.schema.json"),
    json("schemas/sfx/system-interaction-causal-audibility-registry.v1.schema.json"),
    json("tests/fixtures/sfx/system-interaction-event-score.dry-toggle-radiating-candidate.v1.json"),
    json("schemas/sfx/qualification/system-interaction-causal-audibility-registry.v1.json"),
    readFile(resolve(root, "crates/application/src/system_interaction_candidate_renderer_dry_toggle_radiating.rs")),
  ]);
  const ajv = new Ajv2020({ allErrors: true, strict: true });
  assert.equal(ajv.compile(scoreSchema)(score), true);
  assert.equal(ajv.compile(registrySchema)(registry), true);
  assert.equal(createHash("sha256").update(renderer).digest("hex"), score.engine_source_sha256);
  assert.equal(score.engine_render_function, "render_toggle_over_center_radiating_contact");
  assert.deepEqual(score.phases.map((phase) => phase.render_functions), [
    ["_over_center_radiating_state"],
    ["_over_center_radiating_state"],
  ]);

  const record = registry.records.find((entry) =>
    entry.engine_render_function === "render_toggle_over_center_radiating_contact");
  assert.deepEqual(record?.radiation, {
    minimum_highpass_300_energy_share_milli: 120,
    minimum_crest_millidb: 12000,
  });
});

test("Batch 63 gate is architectural rather than an EQ or pitch retry", async () => {
  const [renderer, audit, report, regression, humanReport, listeningGate] = await Promise.all([
    readText("crates/application/src/system_interaction_candidate_renderer_dry_toggle_radiating.rs"),
    readText("crates/application/src/system_interaction_causal_audibility.rs"),
    readText("plan/sfx-production-platform/BATCH62-dry-tactile-toggle-over-center-review-report.md"),
    readText("crates/application/tests/system_interaction_dry_toggle_over_center_candidate.rs"),
    readText("plan/sfx-production-platform/BATCH63-dry-tactile-toggle-radiating-human-review-report.md"),
    readText(".codex/skills/timbre-system-sound-design/references/listening-gate.md"),
  ]);
  assert.match(renderer, /advance_surface_velocity/);
  assert.match(renderer, /next_displacement - self\.previous_displacement/);
  assert.match(audit, /minimum_highpass_300_energy_share_milli/);
  assert.match(audit, /minimum_crest_millidb/);
  assert.match(report, /不要求用户立刻重复试听同一问题/);
  assert.match(regression, /permanently_blocked_by_the_human_discovered_radiation_gate/);
  assert.match(humanReport, /MARGINAL \/ NOT PROMOTABLE/);
  assert.match(humanReport, /像是在水里听声音/);
  assert.match(humanReport, /不通过提高音高、加 EQ/);
  assert.match(listeningGate, /muffled, occluded, or underwater transmission/);
});

test("Batch 63 exposes exactly one machine-approved nonproduction review item", async () => {
  const output = "outputs/sfx-batch63/dry-tactile-toggle-radiating-v1-review";
  const [receiptSchema, receipt, manifest, rustManifest, html, candidate, anchor, example] =
    await Promise.all([
      json("schemas/sfx/system-interaction-candidate-preflight-receipt.v1.schema.json"),
      json(`${output}/machine-preflight-receipt.json`),
      json(`${output}/review-manifest.json`),
      json(`${output}/rust-review-pack-manifest.json`),
      readText(`${output}/review.html`),
      readFile(resolve(root, output, "candidate_01.wav")),
      readFile(resolve(root, output, "anchor-item-docked.wav")),
      readText("crates/application/examples/system_interaction_dry_toggle_radiating_candidate_review.rs"),
    ]);
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(receiptSchema);
  assert.equal(validate(receipt), true, JSON.stringify(validate.errors));
  assert.equal(receipt.passed, true);
  assert.equal(receipt.review_pack_allowed, true);
  assert.equal(receipt.causal_phase_legibility_passed, true);
  assert.equal(receipt.causal_radiation_passed, true);
  assert.deepEqual(receipt.detected_onset_times_ms, [30, 105, 195]);
  assert.deepEqual(receipt.error_codes, []);
  assert.equal(manifest.items.length, 1);
  assert.equal(manifest.package_id, "system_review_2c8154dbf6ba4443");
  assert.equal(manifest.production_reachable, false);
  assert.equal(manifest.internal_stable_quality_granted, false);
  assert.equal(rustManifest.productionReachable, false);
  assert.equal(createHash("sha256").update(candidate).digest("hex"),
    "c29be386fa4d7e37c8b433a35b5c03b3268714f16e19b8d15ff22b2ba323e0d8");
  assert.equal(createHash("sha256").update(anchor).digest("hex"),
    "cf780365b3b37917165556fb9eb75367b261a0202fcf609de053e3917cada44b");
  assert.match(html, /辐射清晰度成立/);
  assert.match(html, /隔着遮挡物的闷感/);
  assert.match(html, /修复候选：拨动开关至开启/);
  assert.match(example, /causal_radiation_passed/);
  const humanResponseRaw = await readText(`${output}/human-response.json`);
  const humanResponse = JSON.parse(humanResponseRaw);
  assert.equal(createHash("sha256").update(humanResponseRaw).digest("hex"),
    "ae7ec9c6d96a33462fb572cc8b3b3a5fe4b4e65456cc0fd1b0fa1f8024653f44");
  assert.equal(humanResponse.package_id, manifest.package_id);
  assert.equal(humanResponse.human_review_complete, true);
  assert.equal(humanResponse.internal_stable_quality_granted, false);
  assert.equal(humanResponse.decisions.length, 1);
  assert.deepEqual(humanResponse.decisions[0], {
    slot_id: "candidate_01",
    event_clarity: true,
    causal_coherence: true,
    comfort: true,
    repetition_suitable: true,
    production_usable: false,
    theme_cohesive: false,
    quality_tier: "marginal",
    decision_confidence: "high",
    notes: "仍然像是隔着东西的闷感，这次像是在水里听声音，这个音效是从水里传过来的\n",
  });
});
