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

test("Batch 53 freezes three new repairs and one unchanged quality-only anchor", async () => {
  const manifest = await json("outputs/sfx-batch53/theme-blocker-closure-v1/manifest.json");
  assert.equal(manifest.contract, "timbre_theme_blocker_closure_review_v1");
  assert.equal(manifest.item_count, 4);
  assert.equal(manifest.new_audio_count, 3);
  assert.equal(manifest.unchanged_existing_audio_count, 1);
  assert.equal(manifest.accepted_native_events_regenerated, false);
  assert.equal(manifest.production_reachable, false);
  assert.equal(manifest.automatic_quality_qualification_granted, false);
  const generated = manifest.items.filter(({ new_audio_generated }) => new_audio_generated);
  assert.equal(generated.length, 3);
  assert.ok(generated.every(({ technical_passed, byte_stable_source, production_qualified }) => technical_passed && byte_stable_source && production_qualified === false));
  const dry = manifest.items.find(({ theme_id }) => theme_id === "dry_tactile");
  assert.equal(dry.review_kind, "quality_only_existing_anchor");
  assert.equal(dry.wav_sha256, "4f5e8a580cb8ab6cdfef4478e3d3be561ed907b825e8634a5d3260c6942dd85d");
  assert.equal(await sha(`outputs/sfx-batch53/theme-blocker-closure-v1/${dry.wav}`), dry.wav_sha256);
});

test("Batch 53 closes the exact soft, digital, and warm structural blockers", async () => {
  const manifest = await json("outputs/sfx-batch53/theme-blocker-closure-v1/manifest.json");
  const soft = manifest.items.find(({ theme_id }) => theme_id === "soft_resonant");
  assert.equal(soft.structural_gate.single_modal_bank, true);
  assert.equal(soft.structural_gate.minimum_modal_spacing_hz, 428);
  assert.equal(soft.structural_gate.overlapping_low_mid_bank_count, 0);
  assert.equal(soft.structural_gate.excitation_low_cut_hz, 260);
  const digital = manifest.items.find(({ theme_id }) => theme_id === "clean_digital");
  assert.equal(digital.reference.wav_sha256, "9cd341d9cbb4a56a679c5fe7cef6749299b26e27fe272bfe9fac66f190f062a2");
  assert.equal(digital.structural_gate.scan_count, 0);
  assert.equal(digital.structural_gate.melody_phrase_count, 0);
  const warm = manifest.items.find(({ theme_id }) => theme_id === "warm_analog");
  assert.equal(warm.technical_metrics.onset_count, 1);
  assert.deepEqual(warm.technical_metrics.onset_times_ms, [555]);
  assert.equal(warm.structural_gate.explicit_ready_closure, true);
  assert.equal(warm.structural_gate.success_chime_fallback, false);
});

test("Batch 53 review uses full judgments for repairs and quality-only fields for the unchanged anchor", async () => {
  const [review, server, report] = await Promise.all([
    text("outputs/sfx-batch53/theme-blocker-closure-v1/review.html"),
    text(".codex/skills/timbre-system-sound-design/scripts/serve_theme_blocker_closure_review.py"),
    text("plan/sfx-production-platform/BATCH53-theme-blocker-closure-implementation-report.md"),
  ]);
  assert.match(review, /quality_only_existing_anchor/);
  assert.match(review, /任何 marginal 都不晋级/);
  assert.match(review, /fetch\('\/submit'/);
  assert.doesNotMatch(review, /download=/);
  assert.match(server, /QUALITY_ALLOWED/);
  assert.match(server, /FULL_ALLOWED/);
  assert.match(report, /bounded_three_repairs_one_quality_capture_ready_pending_human/);
});

test("Batch 53 human result rejects all four blockers and replaces the common-anchor prerequisite", async () => {
  const [response, status, contract, analysis, plan] = await Promise.all([
    json("outputs/sfx-batch53/theme-blocker-closure-v1/human-response.json"),
    json(".codex/skills/timbre-system-sound-design/references/theme-vocabulary-review-status.v2.json"),
    text(".codex/skills/timbre-system-sound-design/references/theme-vocabulary-contract.md"),
    text("plan/sfx-production-platform/BATCH53-theme-blocker-closure-analysis-report.md"),
    text("plan/sfx-production-platform/00-development-plan.md"),
  ]);
  assert.equal(await sha("outputs/sfx-batch53/theme-blocker-closure-v1/human-response.json"), "59343bdeb43a5399719e74a72f07851995aae92a2cb699aa050765093c6be5c9");
  assert.equal(response.responses.length, 4);
  assert.equal(response.responses.filter(({ quality_tier }) => ["solid", "exceptional"].includes(quality_tier)).length, 0);
  assert.equal(status.policy_correction, "theme_native_anchor_replaces_common_anchor_requirement");
  assert.equal(status.qualified_complete_theme_count, 0);
  assert.deepEqual(status.accepted_native_anchors.map(({ event_id }) => event_id), ["data_sync_completed", "item_docked"]);
  assert.ok(status.themes.filter(({ status: themeStatus }) => themeStatus === "paused_after_two_failed_architectures").length === 2);
  assert.equal(status.human_review_required_now, false);
  assert.match(contract, /diagnostic comparison, not a required common anchor/);
  assert.match(contract, /unsupported theme\/event bindings fail closed/);
  assert.match(analysis, /zero_repairs_accepted_common_anchor_requirement_rejected/);
  assert.match(plan, /Batch 53 人工结果为 0\/4 达到质量线/);
});
