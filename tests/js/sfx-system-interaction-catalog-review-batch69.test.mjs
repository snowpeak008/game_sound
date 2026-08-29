import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import {
  sha256Canonical,
  validateCatalogCandidateHumanReview,
  validateCatalogCandidateReviewPack,
  validateCatalogReviewTarget,
  validateEventSlotReviewBinding,
} from "../../tools/sfx/system-interaction-standard-contract.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const output = "outputs/sfx-batch69/clean-digital-service-link-catalog-review-v1";
const text = async (path) => readFile(resolve(root, path), "utf8");
const json = async (path) => JSON.parse(await text(path));
const sha = async (path) => createHash("sha256").update(await readFile(resolve(root, path))).digest("hex");

test("Batch 69 closes the service-link candidate to Catalog connect without a legacy Confirm alias", async () => {
  const [binding, catalog, profile, targetSchema, rustSource, legacySource] = await Promise.all([
    json("schemas/sfx/qualification/system-interaction-event-slot-review-binding.clean-digital-service-link-established.v1.json"),
    json("schemas/sfx/qualification/system-interaction-slot-catalog.v1.json"),
    json("schemas/sfx/qualification/system-interaction-required-profile.flagship-general.v1.json"),
    json("schemas/sfx/system-interaction-catalog-review-target.v1.schema.json"),
    text("crates/application/src/system_interaction_catalog_candidate_review.rs"),
    text("crates/application/src/system_interaction_candidate_review.rs"),
  ]);
  assert.deepEqual(validateEventSlotReviewBinding(binding), []);
  assert.equal(binding.slotId, "connect");
  assert.equal(binding.candidateEventId, "service_link_established");
  assert.ok(catalog.slots.some(({ slotId }) => slotId === binding.slotId));
  assert.ok(profile.requiredSlots.includes(binding.slotId));
  assert.equal(binding.catalogVersion, catalog.catalogVersion);
  assert.equal(binding.requiredProfileId, profile.profileId);
  assert.equal(targetSchema.properties.contract.const, "timbre_system_interaction_catalog_review_target_v1");
  assert.match(rustSource, /SystemInteractionCatalogCandidateReviewPackV1/);
  assert.match(rustSource, /SystemInteractionSlotCatalogV1::parse_json/);
  assert.match(rustSource, /SystemInteractionRequiredProfileV1::parse_json/);
  assert.match(legacySource, /timbre_system_interaction_candidate_review_pack_v1/);
  assert.doesNotMatch(legacySource, /service_link_established|slot_id:\s*"connect"/);
});

test("Batch 69 Rust review manifest has exact cross-language hash and target closure", async () => {
  const [binding, manifest, publicManifest, receipt, score] = await Promise.all([
    json("schemas/sfx/qualification/system-interaction-event-slot-review-binding.clean-digital-service-link-established.v1.json"),
    json(`${output}/rust-review-pack-manifest.json`),
    json(`${output}/review-manifest.json`),
    json(`${output}/machine-preflight-receipt.json`),
    json(`${output}/candidate-event-score.json`),
  ]);
  assert.deepEqual(validateCatalogReviewTarget(manifest.catalogTarget, binding), []);
  assert.deepEqual(validateCatalogCandidateReviewPack(manifest, binding), []);
  assert.equal(manifest.catalogTarget.bindingSha256, sha256Canonical(binding));
  assert.equal(manifest.catalogTarget.candidateScoreSha256, sha256Canonical(score));
  assert.equal(manifest.items[0].preflightReceiptSha256, sha256Canonical(receipt));
  assert.equal(manifest.items[0].candidateWavSha256, await sha(`${output}/candidate_01.wav`));
  assert.equal(publicManifest.reviewContract, "system_interaction_catalog_candidate_v1");
  assert.deepEqual(publicManifest.catalogTarget, manifest.catalogTarget);
  assert.equal(publicManifest.packageSha256, manifest.packageSha256);
  assert.equal(publicManifest.productionReachable, false);
  assert.equal(publicManifest.productionQualificationGranted, false);

  const rebound = structuredClone(manifest.catalogTarget);
  rebound.slotId = "confirm_light";
  assert.notDeepEqual(validateCatalogReviewTarget(rebound, binding), []);
});

test("Batch 69 human response accepts negative evidence but rejects every identity rebinding", async () => {
  const [binding, pack, page, server] = await Promise.all([
    json("schemas/sfx/qualification/system-interaction-event-slot-review-binding.clean-digital-service-link-established.v1.json"),
    json(`${output}/rust-review-pack-manifest.json`),
    text(`${output}/review.html`),
    text("tools/sfx/serve_local_blind_review.py"),
  ]);
  const item = pack.items[0];
  const response = {
    contract: "timbre_system_interaction_catalog_candidate_human_review_v1",
    reviewId: "review_01",
    reviewerId: "human_reviewer",
    reviewedAtUtc: "2026-08-23T00:00:00.000Z",
    packageId: pack.packageId,
    packageSha256: pack.packageSha256,
    slotId: item.slotId,
    candidateScoreSha256: item.candidateScoreSha256,
    candidateWavSha256: item.candidateWavSha256,
    preflightReceiptSha256: item.preflightReceiptSha256,
    catalogTarget: pack.catalogTarget,
    eventClarity: false,
    causalCoherence: false,
    comfort: true,
    repetitionSuitable: true,
    productionUsable: false,
    themeCohesive: true,
    qualityTier: "reject",
    decisionConfidence: "high",
    notes: "不通过仍是有效的人耳证据。",
    humanReviewComplete: true,
    productionQualificationGranted: false,
  };
  assert.deepEqual(validateCatalogCandidateHumanReview(response, pack, binding), []);
  for (const [field, value] of [
    ["packageSha256", "0".repeat(64)],
    ["candidateWavSha256", "0".repeat(64)],
    ["candidateScoreSha256", "0".repeat(64)],
  ]) {
    const mutation = structuredClone(response);
    mutation[field] = value;
    assert.notDeepEqual(validateCatalogCandidateHumanReview(mutation, pack, binding), []);
  }
  assert.match(page, /Catalog connect 唯一验收对象/);
  assert.match(page, /productionQualificationGranted:\s*false/);
  assert.match(server, /system_interaction_catalog_candidate_v1/);
  assert.match(server, /catalog candidate response contains unknown or incomplete fields/);
});

test("Batch 69 chat rejection revokes the candidate and the repeated commercial anchor without authorizing retry", async () => {
  const [rejection, status, vocabulary, gate] = await Promise.all([
    json(`${output}/human-package-rejection.json`),
    json(".codex/skills/timbre-system-sound-design/references/theme-vocabulary-review-status.v3.json"),
    json(".codex/skills/timbre-system-sound-design/references/theme-vocabularies.v2.json"),
    json("schemas/sfx/qualification/system-interaction-gate-dataset-registry.v1.json"),
  ]);
  assert.equal(await sha(`${output}/human-package-rejection.json`), "96b131ede71f46b1835df9d89bc90683a8e4cfadb310f447c79d61b834050547");
  assert.equal(rejection.candidateDecision, "rejected");
  assert.equal(rejection.referenceCommercialAnchorDecision, "revoked");
  assert.equal(rejection.retryAuthorized, false);
  assert.equal(status.accepted_a_grade_native_anchor_count, 1);
  assert.ok(!status.themes.find(({ theme_id }) => theme_id === "clean_digital").blockers.includes("service_link_human_review_pending"));
  const clean = vocabulary.themes.find(({ theme_id }) => theme_id === "clean_digital");
  assert.deepEqual(clean.supported_event_inventory, []);
  assert.equal(clean.historical_anchor_evidence.authorizes_future_expansion, false);
  assert.ok(gate.knownRegressionSet.some(({ batchId }) => batchId === "batch69"));
  assert.ok(gate.knownRegressionSet.some(({ batchId }) => batchId === "batch71"));
  assert.deepEqual(gate.calibrationSet.aGradeAnchors.map(({ legacyEventId }) => legacyEventId), ["item_docked"]);
});
