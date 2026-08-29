import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

const root = resolve(import.meta.dirname, "..", "..");
const readText = (path) => readFile(resolve(root, path), "utf8");
const json = async (path) => JSON.parse(await readText(path));

test("Batch 64 freezes a continuous credential lock instead of a two-note anchor variant", async () => {
  const [scoreSchema, registrySchema, score, registry, renderer, plan] = await Promise.all([
    json("schemas/sfx/system-interaction-event-score.v1.schema.json"),
    json("schemas/sfx/system-interaction-causal-audibility-registry.v1.schema.json"),
    json("tests/fixtures/sfx/system-interaction-event-score.clean-credential-lock-candidate.v1.json"),
    json("schemas/sfx/qualification/system-interaction-causal-audibility-registry.v1.json"),
    readFile(resolve(root, "crates/application/src/system_interaction_candidate_renderer_clean_credential.rs")),
    readText("plan/sfx-production-platform/BATCH64-clean-digital-credential-topology-repair-plan.md"),
  ]);
  const ajv = new Ajv2020({ allErrors: true, strict: true });
  assert.equal(ajv.compile(scoreSchema)(score), true);
  assert.equal(ajv.compile(registrySchema)(registry), true);
  assert.equal(createHash("sha256").update(renderer).digest("hex"), score.engine_source_sha256);
  assert.equal(score.phase_topology, "continuous_state_transition");
  assert.equal(score.transitions[0].energy_relation, "continuous_transfer");
  assert.deepEqual(new Set(score.phases.map((phase) => phase.state_model_id)),
    new Set(["credential_phase_lock_state"]));
  assert.deepEqual(score.declared_topology_change_dimensions,
    ["phase_topology", "energy_transfer", "material_motion"]);
  assert.equal(score.frozen_noise_seed, null);

  const record = registry.records.find((entry) =>
    entry.engine_render_function === "render_credential_phase_lock");
  assert.deepEqual(record?.phases.map((phase) => phase.phase_id),
    ["credential_alignment", "authorization_lock"]);
  assert.equal(record?.transitions[0].rms_contrast_millidb.maximum, 8000);
  assert.match(plan, /禁止调整旧候选的 carrier、响度、间隔、EQ/);
  assert.match(plan, /只做了音调和强调变化/);
});

test("Batch 64 renderer contains no random, noise, sweep, or independent closure source", async () => {
  const renderer = await readText(
    "crates/application/src/system_interaction_candidate_renderer_clean_credential.rs",
  );
  assert.match(renderer, /render_credential_phase_lock/);
  assert.match(renderer, /phase_error/);
  assert.match(renderer, /continuous lock must not reproduce|one oscillator state|no second onset/);
  assert.doesNotMatch(renderer, /rand::|thread_rng|filtered_noise|white_noise|sweep_hz/);
  assert.equal((renderer.match(/fn render_credential_phase_lock/g) ?? []).length, 1);
});

test("Batch 64 exposes exactly one machine-approved nonproduction credential review item", async () => {
  const output = "outputs/sfx-batch64/clean-digital-credential-lock-v1-review";
  const [receiptSchema, receipt, manifest, rustManifest, html, candidate, anchor, example] =
    await Promise.all([
      json("schemas/sfx/system-interaction-candidate-preflight-receipt.v1.schema.json"),
      json(`${output}/machine-preflight-receipt.json`),
      json(`${output}/review-manifest.json`),
      json(`${output}/rust-review-pack-manifest.json`),
      readText(`${output}/review.html`),
      readFile(resolve(root, output, "candidate_01.wav")),
      readFile(resolve(root, output, "anchor-data-sync-completed.wav")),
      readText("crates/application/examples/system_interaction_clean_credential_candidate_review.rs"),
    ]);
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(receiptSchema);
  assert.equal(validate(receipt), true, JSON.stringify(validate.errors));
  assert.equal(receipt.passed, true);
  assert.equal(receipt.review_pack_allowed, true);
  assert.equal(receipt.causal_phase_legibility_passed, true);
  assert.equal(receipt.causal_radiation_passed, true);
  assert.deepEqual(receipt.detected_onset_times_ms, [40]);
  assert.deepEqual(receipt.error_codes, []);
  assert.equal(manifest.items.length, 1);
  assert.equal(manifest.package_id, "system_review_2c5d6a54a6dcda7a");
  assert.equal(manifest.production_reachable, false);
  assert.equal(manifest.human_review_complete, false);
  assert.equal(manifest.internal_stable_quality_granted, false);
  assert.equal(rustManifest.productionReachable, false);
  assert.equal(createHash("sha256").update(candidate).digest("hex"),
    "9fdd86d6232c84e95bff218e23142436c869234079f42ef1d96cde4f77f9cad3");
  assert.equal(createHash("sha256").update(anchor).digest("hex"),
    "9cd341d9cbb4a56a679c5fe7cef6749299b26e27fe272bfe9fac66f190f062a2");
  assert.match(html, /凭据验证并授权/);
  assert.match(html, /同一信号的偏差连续收敛/);
  assert.match(html, /不能听成两次提示或仍在扫描/);
  assert.match(example, /CleanDigitalCredentialLockCandidateRenderer/);
  assert.match(example, /causal_radiation_passed/);
});

test("Batch 64 permanently freezes the high-confidence human rejection", async () => {
  const output = "outputs/sfx-batch64/clean-digital-credential-lock-v1-review";
  const [manifest, responseRaw, report] = await Promise.all([
    json(`${output}/review-manifest.json`),
    readText(`${output}/human-response.json`),
    readText("plan/sfx-production-platform/BATCH64-clean-digital-credential-topology-repair-report.md"),
  ]);
  const response = JSON.parse(responseRaw);
  assert.equal(createHash("sha256").update(responseRaw).digest("hex"),
    "9ebbc59cfedcb6aa86a443ee488b0935bb09b89b5a7cef541367018e92806f31");
  assert.equal(response.package_id, manifest.package_id);
  assert.equal(response.human_review_complete, true);
  assert.equal(response.internal_stable_quality_granted, false);
  assert.deepEqual(response.decisions[0], {
    slot_id: "candidate_01",
    event_clarity: false,
    causal_coherence: false,
    comfort: false,
    repetition_suitable: false,
    production_usable: false,
    theme_cohesive: false,
    quality_tier: "reject",
    decision_confidence: "high",
    notes: "质量特别差，无逻辑，有杂音，无法使用，毫无任何优点的垃圾",
  });
  assert.match(report, /production promotion：永久禁止/);
  assert.match(report, /不允许基于当前 FM phase-lock 架构继续调整/);
  assert.match(report, /没有形成可被人耳理解的事件因果/);
});
