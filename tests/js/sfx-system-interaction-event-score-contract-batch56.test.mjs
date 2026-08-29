import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

const root = resolve(import.meta.dirname, "..", "..");
const json = async (path) => JSON.parse(await readFile(resolve(root, path), "utf8"));
const sha = async (path) => createHash("sha256").update(await readFile(resolve(root, path))).digest("hex");

test("Batch 56 event-score schema strict-compiles and accepts Rust and Skill fixtures", async () => {
  const schema = await json("schemas/sfx/system-interaction-event-score.v1.schema.json");
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const fixtures = [
    "tests/fixtures/sfx/system-interaction-event-score.anchor.v1.json",
    "tests/fixtures/sfx/system-interaction-event-score.candidate.v1.json",
    ".codex/skills/timbre-system-sound-design/references/event-scores/clean-digital-data-sync-completed.anchor.v1.json",
    ".codex/skills/timbre-system-sound-design/references/event-scores/clean-digital-credential-verified.rejected.v1.json",
    ".codex/skills/timbre-system-sound-design/references/event-scores/dry-tactile-item-docked.anchor.v1.json",
    ".codex/skills/timbre-system-sound-design/references/event-scores/dry-tactile-toggle-engaged.rejected.v1.json",
  ];
  for (const path of fixtures) {
    const value = await json(path);
    assert.equal(validate(value), true, `${path}: ${JSON.stringify(validate.errors)}`);
  }
});

test("Batch 56 Ajv contract rejects structural, token, transition, and noise-seed mutations", async () => {
  const schema = await json("schemas/sfx/system-interaction-event-score.v1.schema.json");
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const canonical = await json("tests/fixtures/sfx/system-interaction-event-score.candidate.v1.json");
  for (const mutate of [
    (value) => { value.future = true; },
    (value) => { value.theme_id = "Clean_Digital"; },
    (value) => { value.engine_render_function = "RenderCandidate"; },
    (value) => { value.phases[0].noise_weight_milli = 1001; },
    (value) => { value.declared_topology_change_dimensions.push("phase_count"); },
    (value) => { value.transitions.push({ from: "state_lock", to: "state_lock", energy_relation: "continuous_transfer" }); },
    (value) => { value.frozen_noise_seed = 7; },
  ]) {
    const changed = structuredClone(canonical);
    mutate(changed);
    assert.equal(validate(changed), false, JSON.stringify(changed));
  }

  const noisy = structuredClone(canonical);
  noisy.phases[0].noise_weight_milli = 1;
  assert.equal(validate(noisy), false);
  noisy.frozen_noise_seed = 7;
  assert.equal(validate(noisy), true, JSON.stringify(validate.errors));
});

test("Batch 56 formal contract is consumed by Rust and routed from the project Skill", async () => {
  const [rust, skill, contract] = await Promise.all([
    readFile(resolve(root, "crates/application/src/system_interaction_event_score.rs"), "utf8"),
    readFile(resolve(root, ".codex/skills/timbre-system-sound-design/SKILL.md"), "utf8"),
    readFile(resolve(root, ".codex/skills/timbre-system-sound-design/references/event-score-contract.md"), "utf8"),
  ]);
  assert.match(rust, /SYSTEM_INTERACTION_EVENT_SCORE_CONTRACT/);
  assert.match(rust, /compare_system_interaction_event_scores/);
  assert.match(rust, /candidate_reuses_anchor_audible_topology/);
  assert.match(skill, /event-score-contract\.md/);
  assert.match(contract, /timbre_system_sound_event_score_v1/);
});

test("Batch 56 freezes every currently exposed production cell to exact audio bytes", async () => {
  const [schema, registry, rust, targetSchema, scoreSchema, preflightSchema, packSchema, reviewSchema, lineageSchema] = await Promise.all([
    json("schemas/sfx/qualification/system-interaction-production-cell-registry.v2.schema.json"),
    json("schemas/sfx/qualification/system-interaction-production-cell-registry.v2.json"),
    readFile(resolve(root, "crates/application/src/system_interaction_template.rs"), "utf8"),
    json("schemas/sfx/system-interaction-production-cell-target.v1.schema.json"),
    json("schemas/sfx/system-interaction-event-score.v1.schema.json"),
    json("schemas/sfx/system-interaction-candidate-preflight-receipt.v1.schema.json"),
    json("schemas/sfx/system-interaction-candidate-review-pack.v1.schema.json"),
    json("schemas/sfx/system-interaction-candidate-human-review.v1.schema.json"),
    json("schemas/project/system-interaction-reviewed-candidate-lineage.v1.schema.json"),
  ]);
  const ajv = new Ajv2020({ allErrors: true, strict: true });
  for (const dependency of [targetSchema, scoreSchema, preflightSchema, packSchema, reviewSchema, lineageSchema]) ajv.addSchema(dependency);
  const validate = ajv.compile(schema);
  assert.equal(validate(registry), true, JSON.stringify(validate.errors));
  assert.equal(registry.schema_version, "2.0.0");
  assert.equal(registry.previous_registry_sha256, await sha("schemas/sfx/qualification/system-interaction-production-cell-registry.v1.json"));
  assert.equal(registry.cells.length, 30);
  assert.equal(new Set(registry.cells.map(({ event_id, style_id }) => `${event_id}:${style_id}`)).size, 30);
  assert.ok(registry.cells.every(({ binding_kind, event_score_sha256, reviewed_lineage }) => binding_kind === "legacy_exact_human_audio" && event_score_sha256 === null && reviewed_lineage === null));
  assert.match(rust, new RegExp(await sha("schemas/sfx/qualification/system-interaction-production-cell-registry.v2.json")));
  assert.match(rust, /rendered system interaction audio drifted from its exact production binding/);

  const forgedScore = structuredClone(registry);
  forgedScore.cells[0].binding_kind = "event_score_v1";
  assert.equal(validate(forgedScore), false);
  const missing = structuredClone(registry);
  missing.cells.pop();
  assert.equal(validate(missing), false);
  const future = structuredClone(registry);
  future.future = true;
  assert.equal(validate(future), false);
});
