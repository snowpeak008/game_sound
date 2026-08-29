import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import {
  validateRootAnchorBinding,
  validateRootAnchorBrief,
  validateRootAnchorHumanReview,
  validateRootAnchorPreflight,
  validateRootAnchorReviewPack,
} from "../../tools/sfx/system-interaction-standard-contract.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const output = "outputs/sfx-batch71/chip-retro-menu-select-root-anchor-v1";
const text = async (path) => readFile(resolve(root, path), "utf8");
const json = async (path) => JSON.parse(await text(path));
const sha = async (path) => createHash("sha256").update(await readFile(resolve(root, path))).digest("hex");

const paths = {
  brief: "schemas/sfx/qualification/system-interaction-root-anchor-brief.chip-retro-menu-item-selected.v1.json",
  score: "schemas/sfx/qualification/system-interaction-event-score.chip-retro-menu-item-selected-root.v1.json",
  binding: "schemas/sfx/qualification/system-interaction-root-anchor-binding.chip-retro-menu-item-selected.v1.json",
};

test("Batch 71 freezes a one-action root brief without a rejected audio comparator", async () => {
  const [brief, score, binding, vocabulary, status] = await Promise.all([
    json(paths.brief), json(paths.score), json(paths.binding),
    json(".codex/skills/timbre-system-sound-design/references/theme-vocabularies.v2.json"),
    json(".codex/skills/timbre-system-sound-design/references/theme-vocabulary-review-status.v3.json"),
  ]);
  assert.deepEqual(validateRootAnchorBrief(brief), []);
  assert.deepEqual(validateRootAnchorBinding(binding, brief, score), []);
  assert.equal(brief.causalPhases.length, 1);
  assert.equal(brief.referencePolicy, "new_root_no_audio_anchor_no_rejected_reference");
  assert.equal(score.anchor_event_id, score.event_id);
  assert.deepEqual(score.declared_topology_change_dimensions, []);
  const theme = vocabulary.themes.find(({ theme_id }) => theme_id === "chip_retro");
  assert.deepEqual(theme.supported_event_inventory, []);
  assert.equal(theme.root_anchor_brief.brief_sha256, await sha(paths.brief));
  assert.equal(status.themes.find(({ theme_id }) => theme_id === "chip_retro").status, "batch71_root_anchor_human_rejected");
  assert.equal(status.accepted_a_grade_native_anchor_count, 1);
});

test("Batch 71 Rust preflight and review pack close to exact root identities", async () => {
  const [brief, score, binding, receipt, pack, publicManifest] = await Promise.all([
    json(paths.brief), json(paths.score), json(paths.binding),
    json(`${output}/machine-preflight-receipt.json`),
    json(`${output}/rust-review-pack-manifest.json`),
    json(`${output}/review-manifest.json`),
  ]);
  assert.deepEqual(validateRootAnchorPreflight(receipt), []);
  assert.deepEqual(validateRootAnchorReviewPack(pack, binding, brief, score), []);
  assert.equal(receipt.passed, true);
  assert.equal(receipt.review_pack_allowed, true);
  assert.equal(pack.item.wavSha256, await sha(`${output}/candidate_01.wav`));
  assert.equal(publicManifest.referenceAudioIncluded, false);
  assert.equal(publicManifest.rejectedReferenceUsed, false);
  assert.equal(publicManifest.productionQualificationGranted, false);
});

test("Batch 71 root human rejection is strict, exactly bound, and cannot grant production", async () => {
  const [brief, score, binding, pack, actual, page, server] = await Promise.all([
    json(paths.brief), json(paths.score), json(paths.binding),
    json(`${output}/rust-review-pack-manifest.json`),
    json(`${output}/human-response.json`),
    text(`${output}/review.html`), text("tools/sfx/serve_local_blind_review.py"),
  ]);
  const response = {
    contract: "timbre_system_interaction_root_anchor_human_review_v1",
    reviewId: "root_review_01", reviewerId: "human_reviewer",
    reviewedAtUtc: "2026-08-23T00:00:00.000Z",
    packageId: pack.packageId, packageSha256: pack.packageSha256,
    slotId: pack.item.slotId, scoreSha256: pack.item.scoreSha256,
    wavSha256: pack.item.wavSha256,
    preflightReceiptSha256: pack.item.preflightReceiptSha256,
    rootTarget: pack.rootTarget,
    eventClarity: true, causalCoherence: true, themeIdentityClear: true,
    comfort: true, repetitionSuitable: true, productionUsable: true,
    qualityTier: "solid", decisionConfidence: "high", notes: "fixture",
    humanReviewComplete: true, productionQualificationGranted: false,
  };
  assert.deepEqual(validateRootAnchorHumanReview(response, pack, binding, brief, score), []);
  assert.deepEqual(validateRootAnchorHumanReview(actual, pack, binding, brief, score), []);
  assert.equal(await sha(`${output}/human-response.json`), "7656171346d0ac157f4ae05c358f655a7fcee32dc94f45b7e8730fef2ca482ba");
  assert.deepEqual({
    eventClarity: actual.eventClarity,
    causalCoherence: actual.causalCoherence,
    themeIdentityClear: actual.themeIdentityClear,
    comfort: actual.comfort,
    repetitionSuitable: actual.repetitionSuitable,
    productionUsable: actual.productionUsable,
  }, {
    eventClarity: false,
    causalCoherence: true,
    themeIdentityClear: false,
    comfort: false,
    repetitionSuitable: false,
    productionUsable: false,
  });
  assert.equal(actual.qualityTier, "reject");
  assert.equal(actual.decisionConfidence, "high");
  assert.equal(actual.notes, "质量非常差的一声电子音，");
  assert.equal(actual.productionQualificationGranted, false);
  const rebound = structuredClone(response);
  rebound.rootTarget.slotId = "confirm_light";
  assert.notDeepEqual(validateRootAnchorHumanReview(rebound, pack, binding, brief, score), []);
  const dishonest = structuredClone(response);
  dishonest.productionQualificationGranted = true;
  assert.notDeepEqual(validateRootAnchorHumanReview(dishonest, pack, binding, brief, score), []);
  assert.match(page, /无参考音频/);
  assert.doesNotMatch(page, /data_sync_completed/);
  assert.match(server, /system_interaction_root_anchor_v1/);
});
