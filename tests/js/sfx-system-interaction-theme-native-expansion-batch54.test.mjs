import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

const root = resolve(import.meta.dirname, "..", "..");
const read = (path) => readFile(resolve(root, path));
const text = async (path) => (await read(path)).toString("utf8");
const json = async (path) => JSON.parse(await text(path));
const sha = async (path) => createHash("sha256").update(await read(path)).digest("hex");

test("Batch 54 evidence remains immutable while current vocabulary is normalized to the approved slot catalog", async () => {
  const [vocabulary, design, listening] = await Promise.all([
    json(".codex/skills/timbre-system-sound-design/references/theme-vocabularies.v2.json"),
    text(".codex/skills/timbre-system-sound-design/references/design-contract.md"),
    text(".codex/skills/timbre-system-sound-design/references/listening-gate.md"),
  ]);
  assert.equal(vocabulary.contract, "timbre_system_theme_vocabularies_v2");
  assert.equal(vocabulary.policy, "approved_slot_catalog_required_profile_and_theme_dag_no_automatic_qualification");
  assert.equal(vocabulary.production_reachable, false);
  const active = vocabulary.themes.filter(({ development_status }) => development_status === "a_grade_native_anchor_retained_theme_incomplete");
  assert.deepEqual(active.map(({ theme_id }) => theme_id), ["dry_tactile"]);
  assert.deepEqual(active.map(({ native_anchor_evidence }) => native_anchor_evidence.slot_id), ["drag_drop"]);
  assert.ok(active.every(({ native_anchor_evidence }) => native_anchor_evidence.regraded_standard_grade === "A" && native_anchor_evidence.decision_confidence === "high"));
  assert.deepEqual(vocabulary.event_slot_mappings.map(({ event_id, slot_id }) => [event_id, slot_id]), [
    ["credential_verified", "confirm_light"],
    ["data_sync_completed", "complete"],
    ["item_docked", "drag_drop"],
    ["service_link_established", "connect"],
  ]);
  assert.equal(vocabulary.validated_action_library.validated_entry_count, 0);
  assert.equal(vocabulary.themes.filter(({ development_status }) => development_status === "paused_after_two_failed_architectures").length, 2);
  assert.match(design, /cross-theme common event is diagnostic only/);
  assert.match(listening, /exact accepted native anchor/);
});

test("Batch 54 binds two byte-stable candidates to their accepted native anchors", async () => {
  const manifest = await json("outputs/sfx-batch54/theme-native-expansion-v1/manifest.json");
  assert.equal(manifest.contract, "timbre_theme_native_expansion_review_v1");
  assert.equal(manifest.candidate_count, 2);
  assert.deepEqual(manifest.participating_theme_ids, ["clean_digital", "dry_tactile"]);
  assert.deepEqual(manifest.paused_theme_ids, ["soft_resonant", "warm_analog"]);
  assert.equal(manifest.common_event_required, false);
  assert.equal(manifest.accepted_native_anchors_rejudged, false);
  assert.equal(manifest.hidden_retry_count, 0);
  assert.equal(manifest.production_reachable, false);
  for (const item of manifest.items) {
    assert.equal(item.technical_passed, true);
    assert.equal(item.byte_stable_source, true);
    assert.equal(item.production_qualified, false);
    assert.deepEqual(item.supported_events, [item.event_id]);
    assert.equal(item.accepted_native_anchor.rejudged, false);
    assert.equal(await sha(`outputs/sfx-batch54/theme-native-expansion-v1/${item.wav}`), item.wav_sha256);
    assert.equal(await sha(`outputs/sfx-batch54/theme-native-expansion-v1/${item.accepted_native_anchor.wav}`), item.accepted_native_anchor.wav_sha256);
    assert.notEqual(item.wav_sha256, item.accepted_native_anchor.wav_sha256);
  }
});

test("Batch 54 freezes architecture-specific pollution gates", async () => {
  const manifest = await json("outputs/sfx-batch54/theme-native-expansion-v1/manifest.json");
  const clean = manifest.items.find(({ theme_id }) => theme_id === "clean_digital");
  assert.equal(clean.architectural_gates.credential_mark_count, 1);
  assert.equal(clean.architectural_gates.authorization_seal_count, 1);
  assert.equal(clean.architectural_gates.scan_layer_count, 0);
  assert.equal(clean.architectural_gates.melody_phrase_count, 0);
  const dry = manifest.items.find(({ theme_id }) => theme_id === "dry_tactile");
  assert.equal(dry.architectural_gates.continuous_press_body_count, 1);
  assert.equal(dry.architectural_gates.over_center_detent_count, 1);
  assert.equal(dry.architectural_gates.ringing_metal_mode_count, 0);
  assert.equal(dry.architectural_gates.electronic_oscillator_count, 0);
  assert.equal(dry.architectural_gates.maximum_resonant_mode_hz, 780);
});

test("Batch 54 review exposes exact goals and saves strict project-local responses", async () => {
  const [review, server, report] = await Promise.all([
    text("outputs/sfx-batch54/theme-native-expansion-v1/review.html"),
    text(".codex/skills/timbre-system-sound-design/scripts/serve_theme_native_expansion_review.py"),
    text("plan/sfx-production-platform/BATCH54-theme-native-expansion-implementation-report.md"),
  ]);
  for (const field of ["event_clarity", "causal_coherence", "comfort", "repetition", "production_usability", "theme_cohesion", "quality_tier", "decision_confidence"]) {
    assert.match(review, new RegExp(field));
    assert.match(server, new RegExp(field));
  }
  assert.match(review, /设计目的/);
  assert.match(review, /不要重新评分/);
  assert.match(review, /fetch\('\/submit'/);
  assert.doesNotMatch(review, /download=/);
  assert.match(server, /timbre_theme_native_expansion_review_v1/);
  assert.match(report, /bounded_two_native_events_ready_pending_human/);
});

test("Batch 54 human result accepts no new event and freezes topology/source-model corrections", async () => {
  const [response, status, design, vocabularyContract, analysis, plan] = await Promise.all([
    json("outputs/sfx-batch54/theme-native-expansion-v1/human-response.json"),
    json(".codex/skills/timbre-system-sound-design/references/theme-vocabulary-review-status.v3.json"),
    text(".codex/skills/timbre-system-sound-design/references/design-contract.md"),
    text(".codex/skills/timbre-system-sound-design/references/theme-vocabulary-contract.md"),
    text("plan/sfx-production-platform/BATCH54-theme-native-expansion-analysis-report.md"),
    text("plan/sfx-production-platform/00-development-plan.md"),
  ]);
  assert.equal(await sha("outputs/sfx-batch54/theme-native-expansion-v1/human-response.json"), "0d68c0500979a98d69438a55426b93be2d6a3af31521f51988d18a3476e6570d");
  assert.deepEqual(response.responses.map(({ quality_tier }) => quality_tier), ["marginal", "reject"]);
  assert.ok(response.responses.every(({ decision_confidence }) => decision_confidence === "high"));
  assert.equal(status.new_a_grade_native_event_count, 0);
  assert.equal(status.accepted_a_grade_native_anchor_count, 1);
  assert.equal(status.validated_atomic_action_count, 0);
  assert.equal(status.qualified_complete_theme_count, 0);
  assert.equal(typeof status.human_review_required_now, "boolean");
  assert.equal(status.automatic_qualification_granted, false);
  assert.match(design, /audible topology against that anchor/);
  assert.match(vocabularyContract, /same content with a different pitch\/emphasis/);
  assert.match(analysis, /zero_new_native_events_accepted_topology_and_source_model_redesign_required/);
  assert.match(plan, /Batch 54 人工结果为 0\/2 达到质量线/);
});
