import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

import {
  sha256Canonical,
  validateSystemInteractionProductionRegistry,
  validateSystemInteractionProductionRevisionProposal,
} from "../../tools/sfx/system-interaction-production-registry-contract.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const json = async (path) => JSON.parse(await readFile(resolve(root, path), "utf8"));
const sha = async (path) => createHash("sha256").update(await readFile(resolve(root, path))).digest("hex");
const canonical = (value) => {
  if (value === null || typeof value !== "object") return JSON.stringify(value);
  if (Array.isArray(value)) return `[${value.map(canonical).join(",")}]`;
  return `{${Object.keys(value).sort().map((key) => `${JSON.stringify(key)}:${canonical(value[key])}`).join(",")}}`;
};

async function contracts() {
  const schemas = await Promise.all([
    json("schemas/sfx/system-interaction-production-cell-target.v1.schema.json"),
    json("schemas/sfx/system-interaction-event-score.v1.schema.json"),
    json("schemas/sfx/system-interaction-candidate-preflight-receipt.v1.schema.json"),
    json("schemas/sfx/system-interaction-candidate-review-pack.v1.schema.json"),
    json("schemas/sfx/system-interaction-candidate-human-review.v1.schema.json"),
    json("schemas/project/system-interaction-reviewed-candidate-lineage.v1.schema.json"),
    json("schemas/sfx/qualification/system-interaction-production-cell-registry.v2.schema.json"),
    json("schemas/sfx/system-interaction-production-registry-revision-proposal.v1.schema.json"),
  ]);
  const ajv = new Ajv2020({ allErrors: true, strict: true });
  for (const schema of schemas) ajv.addSchema(schema);
  return Object.fromEntries(schemas.map((schema) => [schema.$id, ajv.getSchema(schema.$id)]));
}

async function evidence() {
  const [anchorScore, candidateScore] = await Promise.all([
    json("tests/fixtures/sfx/system-interaction-event-score.anchor.v1.json"),
    json("tests/fixtures/sfx/system-interaction-event-score.candidate.v1.json"),
  ]);
  const target = { eventId: "confirm", styleId: "crystal_tech--balanced" };
  const mediaSha256 = "b".repeat(64);
  const anchorScoreSha256 = createHash("sha256").update(canonical(anchorScore)).digest("hex");
  const candidateScoreSha256 = createHash("sha256").update(canonical(candidateScore)).digest("hex");
  const preflightReceipt = {
    contract: "timbre_system_interaction_candidate_preflight_v1",
    theme_id: "clean_digital",
    anchor_event_id: "data_sync_completed",
    candidate_event_id: "verified_state_lock",
    anchor_score_sha256: anchorScoreSha256,
    candidate_score_sha256: candidateScoreSha256,
    engine_source_sha256: candidateScore.engine_source_sha256,
    candidate_wav_sha256: mediaSha256,
    causal_audibility_registry_sha256: "d".repeat(64),
    causal_phase_legibility_passed: true,
    causal_radiation_passed: true,
    detected_onset_times_ms: [0],
    passed: true,
    review_pack_allowed: true,
    error_codes: [],
  };
  const preflightReceiptSha256 = createHash("sha256").update(canonical(preflightReceipt)).digest("hex");
  const item = {
    slotId: "candidate_01",
    candidateEventId: "verified_state_lock",
    candidateScoreSha256,
    candidateWavSha256: mediaSha256,
    preflightReceiptSha256,
  };
  const reviewPackManifest = {
    contract: "timbre_system_interaction_candidate_review_pack_v1",
    packageId: "system_review_0000000000000000",
    packageSha256: "0".repeat(64),
    themeId: "clean_digital",
    anchorEventId: "data_sync_completed",
    productionTarget: target,
    productionReachable: false,
    items: [item],
  };
  const reviewPackSha256 = sha256Canonical({
    contract: reviewPackManifest.contract,
    themeId: reviewPackManifest.themeId,
    anchorEventId: reviewPackManifest.anchorEventId,
    productionTarget: reviewPackManifest.productionTarget,
    productionReachable: reviewPackManifest.productionReachable,
    items: reviewPackManifest.items,
  });
  reviewPackManifest.packageSha256 = reviewPackSha256;
  reviewPackManifest.packageId = `system_review_${reviewPackSha256.slice(0, 16)}`;
  const humanReview = {
    contract: "timbre_system_interaction_candidate_human_review_v1",
    reviewId: "review_01",
    reviewerId: "test_human_fixture",
    packageId: reviewPackManifest.packageId,
    packageSha256: reviewPackManifest.packageSha256,
    slotId: item.slotId,
    candidateScoreSha256,
    candidateWavSha256: mediaSha256,
    preflightReceiptSha256,
    productionTarget: target,
    eventClarity: true,
    causalCoherence: true,
    comfort: true,
    repetitionSuitable: true,
    productionUsable: true,
    themeCohesive: true,
    qualityTier: "solid",
    decisionConfidence: "high",
    notes: "test-only positive fixture",
  };
  const humanReviewSha256 = sha256Canonical(humanReview);
  return {
    target,
    lineage: {
      schemaVersion: "1.0.0",
      assetId: "550e8400-e29b-51d4-a716-446655440000",
      mediaSha256,
      themeId: "clean_digital",
      anchorEventId: "data_sync_completed",
      candidateEventId: "verified_state_lock",
      anchorScoreSha256,
      candidateScoreSha256,
      engineSourceSha256: candidateScore.engine_source_sha256,
      preflightReceiptSha256,
      reviewPackSha256,
      humanReviewSha256,
      productionTarget: target,
      anchorScore,
      candidateScore,
      preflightReceipt,
      reviewPackManifest,
      humanReview,
      productionReady: false,
    },
  };
}

test("Batch 58 registry v2 keeps all current bytes and admits only a complete score-bound cell", async () => {
  const [registry, legacyV1, validators, fixture] = await Promise.all([
    json("schemas/sfx/qualification/system-interaction-production-cell-registry.v2.json"),
    json("schemas/sfx/qualification/system-interaction-production-cell-registry.v1.json"),
    contracts(),
    evidence(),
  ]);
  const validate = validators["https://timbre.local/schemas/sfx/qualification/system-interaction-production-cell-registry.v2.schema.json"];
  assert.deepEqual(validateSystemInteractionProductionRegistry(validate, registry), { valid: true, errors: [] });
  assert.equal(registry.previous_registry_sha256, await sha("schemas/sfx/qualification/system-interaction-production-cell-registry.v1.json"));
  assert.equal(registry.legacy_exact_cell_count, 30);
  assert.equal(registry.event_score_cell_count, 0);
  assert.equal(validateSystemInteractionProductionRegistry(validate, legacyV1).valid, false);
  assert.deepEqual(
    registry.cells.map(({ reviewed_lineage: _reviewed, ...cell }) => cell),
    legacyV1.cells,
    "Batch 58 registry revision must not alter any of the 30 production cell bindings",
  );

  const compiled = structuredClone(registry);
  compiled.revision_number = 2;
  compiled.previous_registry_sha256 = await sha("schemas/sfx/qualification/system-interaction-production-cell-registry.v2.json");
  compiled.legacy_exact_cell_count = 29;
  compiled.event_score_cell_count = 1;
  const cell = compiled.cells.find(({ event_id, style_id }) => event_id === "confirm" && style_id === "crystal_tech--balanced");
  Object.assign(cell, {
    renderer_family_id: "score-driven-v1",
    production_wav_sha256: fixture.lineage.mediaSha256,
    human_evidence_sha256: fixture.lineage.humanReviewSha256,
    binding_kind: "event_score_v1",
    event_score_sha256: fixture.lineage.candidateScoreSha256,
    reviewed_lineage: fixture.lineage,
  });
  assert.deepEqual(validateSystemInteractionProductionRegistry(validate, compiled), { valid: true, errors: [] });

  for (const mutate of [
    (value) => { value.automatic_apply_allowed = true; },
    (value) => { value.event_score_cell_count = 0; },
    (value) => { value.cells.find((entry) => entry.binding_kind === "event_score_v1").reviewed_lineage = null; },
    (value) => { value.cells.find((entry) => entry.binding_kind === "event_score_v1").reviewed_lineage.productionReady = true; },
    (value) => { value.cells.find((entry) => entry.binding_kind === "event_score_v1").reviewed_lineage.productionTarget.styleId = "mechanical_tactile--balanced"; },
    (value) => { value.cells.push(structuredClone(value.cells[0])); },
  ]) {
    const changed = structuredClone(compiled);
    mutate(changed);
    assert.equal(validateSystemInteractionProductionRegistry(validate, changed).valid, false, JSON.stringify(changed));
  }
});

test("Batch 58 revision proposal is strict, source-control-only and cannot grant a theme", async () => {
  const [registry, validators, fixture] = await Promise.all([
    json("schemas/sfx/qualification/system-interaction-production-cell-registry.v2.json"),
    contracts(),
    evidence(),
  ]);
  const current = registry.cells.find(({ event_id, style_id }) => event_id === "confirm" && style_id === "crystal_tech--balanced");
  const proposal = {
    contract: "timbre_system_interaction_production_registry_revision_v1",
    proposalId: "system_registry_revision_0123456789abcdef",
    proposalSha256: "a".repeat(64),
    baseRegistrySha256: await sha("schemas/sfx/qualification/system-interaction-production-cell-registry.v2.json"),
    operation: "replace_exact_cell",
    target: fixture.target,
    currentCell: {
      eventId: current.event_id,
      styleId: current.style_id,
      rendererFamilyId: current.renderer_family_id,
      productionWavSha256: current.production_wav_sha256,
      humanEvidenceSha256: current.human_evidence_sha256,
      bindingKind: current.binding_kind,
      eventScoreSha256: current.event_score_sha256,
    },
    reviewedAssetId: fixture.lineage.assetId,
    reviewedLineage: fixture.lineage,
    automaticApplyAllowed: false,
    sourceControlCheckInRequired: true,
    themeQualificationGranted: false,
  };
  const seal = (value) => {
    const content = {
      contract: value.contract,
      baseRegistrySha256: value.baseRegistrySha256,
      operation: value.operation,
      target: value.target,
      currentCell: value.currentCell,
      reviewedAssetId: value.reviewedAssetId,
      reviewedLineage: value.reviewedLineage,
      automaticApplyAllowed: value.automaticApplyAllowed,
      sourceControlCheckInRequired: value.sourceControlCheckInRequired,
      themeQualificationGranted: value.themeQualificationGranted,
    };
    value.proposalSha256 = sha256Canonical(content);
    value.proposalId = `system_registry_revision_${value.proposalSha256.slice(0, 16)}`;
  };
  seal(proposal);
  const validate = validators["https://timbre.local/schemas/sfx/system-interaction-production-registry-revision-proposal.v1.schema.json"];
  assert.deepEqual(validateSystemInteractionProductionRevisionProposal(validate, proposal, registry), { valid: true, errors: [] });
  for (const mutate of [
    (value) => { value.automaticApplyAllowed = true; },
    (value) => { value.sourceControlCheckInRequired = false; },
    (value) => { value.themeQualificationGranted = true; },
    (value) => { value.operation = "append_theme"; },
    (value) => { value.future = true; },
  ]) {
    const changed = structuredClone(proposal);
    mutate(changed);
    assert.equal(validateSystemInteractionProductionRevisionProposal(validate, changed, registry).valid, false, JSON.stringify(changed));
  }
  for (const mutate of [
    (value) => { value.reviewedLineage.anchorScore.phases[0].material_motion = "drifted_anchor_motion"; },
    (value) => { value.reviewedLineage.candidateScore.phases[0].material_motion = "drifted_motion"; },
    (value) => { value.reviewedLineage.preflightReceipt.detected_onset_times_ms = [0, 120]; },
    (value) => { value.reviewedLineage.reviewPackManifest.productionReachable = true; },
    (value) => { value.reviewedLineage.humanReview.notes = "changed after review"; },
  ]) {
    const changed = structuredClone(proposal);
    mutate(changed);
    seal(changed);
    assert.equal(validateSystemInteractionProductionRevisionProposal(validate, changed, registry).valid, false, JSON.stringify(changed));
  }
});

test("Batch 58 Rust and Desktop route target-bound review without exposing automatic apply", async () => {
  const [revision, review, template, ipc, desktop, tauri, build, capability] = await Promise.all([
    readFile(resolve(root, "crates/application/src/system_interaction_production_revision.rs"), "utf8"),
    readFile(resolve(root, "crates/application/src/system_interaction_candidate_review.rs"), "utf8"),
    readFile(resolve(root, "crates/application/src/system_interaction_template.rs"), "utf8"),
    readFile(resolve(root, "crates/ipc/src/lib.rs"), "utf8"),
    readFile(resolve(root, "apps/desktop/src/sfx-production/ipc.ts"), "utf8"),
    readFile(resolve(root, "apps/desktop/src-tauri/src/lib.rs"), "utf8"),
    readFile(resolve(root, "apps/desktop/src-tauri/build.rs"), "utf8"),
    readFile(resolve(root, "apps/desktop/src-tauri/capabilities/default.json"), "utf8"),
  ]);
  assert.match(revision, /re-executed candidate preflight drifted/);
  assert.match(revision, /automatic_apply_allowed: false/);
  assert.match(review, /production_target/);
  assert.match(template, /compile_system_interaction_production_registry_revision/);
  assert.match(template, /render_score_bound_production_cell/);
  assert.match(ipc, /production_target: SystemInteractionProductionCellTargetV1/);
  assert.match(desktop, /productionTarget/);
  const proposalCommand = "build_system_interaction_production_registry_revision_proposal";
  assert.match(ipc, new RegExp(`pub fn ${proposalCommand}`));
  assert.match(desktop, new RegExp(`"${proposalCommand}"`));
  assert.match(tauri, new RegExp(`commands::${proposalCommand}`));
  assert.match(build, new RegExp(`"${proposalCommand}"`));
  assert.match(capability, /allow-build-system-interaction-production-registry-revision-proposal/);
  assert.match(tauri, /with_system_interaction_production_revision_service/);
  assert.doesNotMatch(desktop, /applySystemInteractionProductionRegistry/);
  assert.doesNotMatch(ipc, /pub fn apply_system_interaction_production_registry/);
});
