import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

import { compileProjectDocument } from "../../tools/schema/validate-project-document.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const json = async (path) => JSON.parse(await readFile(resolve(root, path), "utf8"));
const canonical = (value) => {
  if (value === null || typeof value !== "object") return JSON.stringify(value);
  if (Array.isArray(value)) return `[${value.map(canonical).join(",")}]`;
  return `{${Object.keys(value).sort().map((key) => `${JSON.stringify(key)}:${canonical(value[key])}`).join(",")}}`;
};

const validPass = {
  contract: "timbre_system_interaction_candidate_preflight_v1",
  theme_id: "clean_digital",
  anchor_event_id: "data_sync_completed",
  candidate_event_id: "verified_state_lock",
  anchor_score_sha256: "9".repeat(64),
  candidate_score_sha256: "a".repeat(64),
  engine_source_sha256: "b".repeat(64),
  candidate_wav_sha256: "c".repeat(64),
  causal_audibility_registry_sha256: "d".repeat(64),
  causal_phase_legibility_passed: true,
  causal_radiation_passed: true,
  detected_onset_times_ms: [0],
  passed: true,
  review_pack_allowed: true,
  error_codes: [],
};

test("Batch 57 preflight receipt freezes machine-pass to review-pack authority", async () => {
  const schema = await json("schemas/sfx/system-interaction-candidate-preflight-receipt.v1.schema.json");
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  assert.equal(validate(validPass), true, JSON.stringify(validate.errors));

  for (const mutate of [
    (value) => { value.future = true; },
    (value) => { value.review_pack_allowed = false; },
    (value) => { value.error_codes = ["audio_contract_invalid"]; },
    (value) => { value.engine_source_sha256 = null; },
    (value) => { value.candidate_wav_sha256 = null; },
    (value) => { value.causal_audibility_registry_sha256 = null; },
    (value) => { value.causal_phase_legibility_passed = false; },
    (value) => { value.causal_radiation_passed = false; },
  ]) {
    const changed = structuredClone(validPass);
    mutate(changed);
    assert.equal(validate(changed), false, JSON.stringify(changed));
  }

  const blocked = {
    ...validPass,
    engine_source_sha256: null,
    candidate_wav_sha256: null,
    causal_audibility_registry_sha256: null,
    causal_phase_legibility_passed: false,
    causal_radiation_passed: false,
    detected_onset_times_ms: [],
    passed: false,
    review_pack_allowed: false,
    error_codes: ["score_driven_renderer_failed"],
  };
  assert.equal(validate(blocked), true, JSON.stringify(validate.errors));
  blocked.review_pack_allowed = true;
  assert.equal(validate(blocked), false);
});

test("Batch 57 application owns rendering, source hashing, audio audit and review byte release", async () => {
  const [source, legacyRenderer, skill] = await Promise.all([
    readFile(resolve(root, "crates/application/src/system_interaction_candidate_pipeline.rs"), "utf8"),
    readFile(resolve(root, ".codex/skills/timbre-system-sound-design/scripts/render_theme_native_expansion.py"), "utf8"),
    readFile(resolve(root, ".codex/skills/timbre-system-sound-design/SKILL.md"), "utf8"),
  ]);
  assert.match(source, /trait SystemInteractionScoreDrivenRendererPort/);
  assert.match(source, /canonical_sha256\(candidate\)/);
  assert.match(source, /sha256_hex\(&rendered\.engine_source_bytes\)/);
  assert.match(source, /audio_activity_outside_declared_phases/);
  assert.match(source, /declared_phase_inaudible/);
  assert.match(source, /machine-blocked system interaction candidate cannot enter a listening pack/);
  assert.doesNotMatch(source, /pub\s+review_wav_bytes/);
  const retiredIndex = legacyRenderer.indexOf("legacy Python listening-pack creation is retired");
  const htmlIndex = legacyRenderer.indexOf('(output / "review.html").write_text');
  assert.ok(retiredIndex > 0 && htmlIndex > retiredIndex);
  assert.match(skill, /SystemInteractionCandidateReviewPackV1::build/);
  const [candidate, rendererBytes] = await Promise.all([
    json("tests/fixtures/sfx/system-interaction-event-score.candidate.v1.json"),
    readFile(resolve(root, "crates/application/src/system_interaction_candidate_renderer.rs")),
  ]);
  assert.equal(
    createHash("sha256").update(canonical(candidate)).digest("hex"),
    "f8fae392070a61035bdea516cf1d7f260859e84143eb9acd11fb9c3caa246f4e",
  );
  assert.equal(createHash("sha256").update(rendererBytes).digest("hex"), candidate.engine_source_sha256);
});

test("Batch 57 review, positive human decision and reviewed asset contracts are strict", async () => {
  const ajv = new Ajv2020({ allErrors: true, strict: true });
  const [targetSchema, scoreSchema, preflightSchema, packSchema, reviewSchema, receiptSchema, lineageSchema, extensionSchema, anchorScore, candidateScore] = await Promise.all([
    json("schemas/sfx/system-interaction-production-cell-target.v1.schema.json"),
    json("schemas/sfx/system-interaction-event-score.v1.schema.json"),
    json("schemas/sfx/system-interaction-candidate-preflight-receipt.v1.schema.json"),
    json("schemas/sfx/system-interaction-candidate-review-pack.v1.schema.json"),
    json("schemas/sfx/system-interaction-candidate-human-review.v1.schema.json"),
    json("schemas/sfx/system-interaction-reviewed-candidate-asset-receipt.v1.schema.json"),
    json("schemas/project/system-interaction-reviewed-candidate-lineage.v1.schema.json"),
    json("schemas/project/system-interaction-reviewed-assets-extension.v1.schema.json"),
    json("tests/fixtures/sfx/system-interaction-event-score.anchor.v1.json"),
    json("tests/fixtures/sfx/system-interaction-event-score.candidate.v1.json"),
  ]);
  for (const schema of [targetSchema, scoreSchema, preflightSchema, packSchema, reviewSchema, receiptSchema, lineageSchema, extensionSchema]) ajv.addSchema(schema);
  const validatePack = ajv.getSchema(packSchema.$id);
  const validateReview = ajv.getSchema(reviewSchema.$id);
  const validateReceipt = ajv.getSchema(receiptSchema.$id);
  const validateExtension = ajv.getSchema(extensionSchema.$id);
  assert.ok(validatePack && validateReview && validateReceipt && validateExtension);
  const productionTarget = { eventId: "confirm", styleId: "crystal_tech--balanced" };
  const anchorScoreSha256 = createHash("sha256").update(canonical(anchorScore)).digest("hex");
  const candidateScoreSha256 = createHash("sha256").update(canonical(candidateScore)).digest("hex");
  const preflightReceipt = {
    ...validPass,
    anchor_score_sha256: anchorScoreSha256,
    candidate_score_sha256: candidateScoreSha256,
    engine_source_sha256: candidateScore.engine_source_sha256,
    candidate_wav_sha256: "b".repeat(64),
  };
  const preflightReceiptSha256 = createHash("sha256").update(canonical(preflightReceipt)).digest("hex");
  const item = {
    slotId: "candidate_01",
    candidateEventId: "verified_state_lock",
    candidateScoreSha256,
    candidateWavSha256: "b".repeat(64),
    preflightReceiptSha256,
  };
  const pack = {
    contract: "timbre_system_interaction_candidate_review_pack_v1",
    packageId: "system_review_0000000000000000",
    packageSha256: "0".repeat(64),
    themeId: "clean_digital",
    anchorEventId: "data_sync_completed",
    productionTarget,
    productionReachable: false,
    items: [item],
  };
  const packageSha256 = createHash("sha256").update(canonical({
    contract: pack.contract,
    themeId: pack.themeId,
    anchorEventId: pack.anchorEventId,
    productionTarget: pack.productionTarget,
    productionReachable: pack.productionReachable,
    items: pack.items,
  })).digest("hex");
  pack.packageSha256 = packageSha256;
  pack.packageId = `system_review_${packageSha256.slice(0, 16)}`;
  assert.equal(validatePack(pack), true, JSON.stringify(validatePack.errors));
  const review = {
    contract: "timbre_system_interaction_candidate_human_review_v1",
    reviewId: "review_01",
    reviewerId: "human_reviewer",
    packageId: pack.packageId,
    packageSha256: pack.packageSha256,
    slotId: item.slotId,
    candidateScoreSha256: item.candidateScoreSha256,
    candidateWavSha256: item.candidateWavSha256,
    preflightReceiptSha256: item.preflightReceiptSha256,
    productionTarget,
    eventClarity: true,
    causalCoherence: true,
    comfort: true,
    repetitionSuitable: true,
    productionUsable: true,
    themeCohesive: true,
    qualityTier: "solid",
    decisionConfidence: "high",
    notes: "clear causal system interaction",
  };
  const humanReviewSha256 = createHash("sha256").update(canonical(review)).digest("hex");
  assert.equal(validateReview(review), true, JSON.stringify(validateReview.errors));
  const receipt = {
    schemaVersion: "1.0.0",
    themeId: pack.themeId,
    anchorEventId: pack.anchorEventId,
    candidateEventId: item.candidateEventId,
    assetId: "550e8400-e29b-51d4-a716-446655440000",
    mediaSha256: item.candidateWavSha256,
    anchorScoreSha256,
    candidateScoreSha256: item.candidateScoreSha256,
    engineSourceSha256: candidateScore.engine_source_sha256,
    preflightReceiptSha256: item.preflightReceiptSha256,
    reviewPackSha256: pack.packageSha256,
    humanReviewSha256,
    projectRevision: 7,
    idempotentReplay: false,
    productionReady: false,
    productionRegistryUpdateRequired: true,
  };
  assert.equal(validateReceipt(receipt), true, JSON.stringify(validateReceipt.errors));
  const lineage = {
    schemaVersion: "1.0.0",
    assetId: receipt.assetId,
    mediaSha256: receipt.mediaSha256,
    themeId: receipt.themeId,
    anchorEventId: receipt.anchorEventId,
    candidateEventId: receipt.candidateEventId,
    anchorScoreSha256: receipt.anchorScoreSha256,
    candidateScoreSha256: receipt.candidateScoreSha256,
    engineSourceSha256: receipt.engineSourceSha256,
    preflightReceiptSha256: receipt.preflightReceiptSha256,
    reviewPackSha256: receipt.reviewPackSha256,
    humanReviewSha256: receipt.humanReviewSha256,
    productionTarget,
    anchorScore,
    candidateScore,
    preflightReceipt,
    reviewPackManifest: pack,
    humanReview: review,
    productionReady: false,
  };
  const extension = { schemaVersion: "1.0.0", assets: { [receipt.assetId]: lineage } };
  assert.equal(validateExtension(extension), true, JSON.stringify(validateExtension.errors));

  const projectSchema = await json("schemas/project/project-document.v1.schema.json");
  const project = await json("tests/fixtures/project-document/valid-minimal.json");
  project.assets[receipt.assetId] = {
    asset_id: receipt.assetId,
    kind: "generated",
    relative_path: "assets/generated/system-interaction-reviewed.wav",
    media_sha256: receipt.mediaSha256,
    rights_record_id: "877c4475-6380-41ef-9056-259657496c91",
    sample_rate_hz: 48000,
    channels: 2,
    frame_count: 24000,
  };
  project.extensions["timbre.system-interaction-reviewed-assets"] = extension;
  const validateProject = compileProjectDocument(projectSchema);
  assert.deepEqual(validateProject(project), { valid: true, errors: [] });
  for (const mutate of [
    (changed) => { delete changed.extensions["timbre.system-interaction-reviewed-assets"].assets[receipt.assetId].anchorScoreSha256; },
    (changed) => { changed.extensions["timbre.system-interaction-reviewed-assets"].assets[receipt.assetId].mediaSha256 = "0".repeat(64); },
    (changed) => { changed.extensions["timbre.system-interaction-reviewed-assets"].assets[receipt.assetId].assetId = "550e8400-e29b-51d4-a716-446655440001"; },
    (changed) => { changed.extensions["timbre.system-interaction-reviewed-assets"].assets[receipt.assetId].productionReady = true; },
    (changed) => { changed.extensions["timbre.system-interaction-reviewed-assets"].assets[receipt.assetId].anchorScore.phases[0].material_motion = "drifted_anchor_motion"; },
    (changed) => { changed.extensions["timbre.system-interaction-reviewed-assets"].assets[receipt.assetId].candidateScore.phases[0].material_motion = "drifted_motion"; },
    (changed) => { changed.extensions["timbre.system-interaction-reviewed-assets"].assets[receipt.assetId].preflightReceipt.detected_onset_times_ms = [0, 120]; },
    (changed) => { changed.extensions["timbre.system-interaction-reviewed-assets"].assets[receipt.assetId].reviewPackManifest.productionReachable = true; },
    (changed) => { changed.extensions["timbre.system-interaction-reviewed-assets"].assets[receipt.assetId].humanReview.notes = "changed after review"; },
  ]) {
    const changed = structuredClone(project);
    mutate(changed);
    assert.equal(validateProject(changed).valid, false, JSON.stringify(changed));
  }

  for (const [validate, value, mutate] of [
    [validatePack, pack, (changed) => { changed.productionReachable = true; }],
    [validateReview, review, (changed) => { changed.causalCoherence = false; }],
    [validateReview, review, (changed) => { changed.notes = "unsafe\nnotes"; }],
    [validateReceipt, receipt, (changed) => { changed.productionReady = true; }],
    [validateReceipt, receipt, (changed) => { changed.future = true; }],
    [validateExtension, extension, (changed) => { changed.assets[receipt.assetId].productionReady = true; }],
    [validateExtension, extension, (changed) => { changed.assets[receipt.assetId].future = true; }],
  ]) {
    const changed = structuredClone(value);
    mutate(changed);
    assert.equal(validate(changed), false, JSON.stringify(changed));
  }

  const rust = await readFile(
    resolve(root, "crates/application/src/system_interaction_candidate_review.rs"),
    "utf8",
  );
  assert.match(rust, /Vec<SystemInteractionMachineApprovedReviewCandidateV1>/);
  assert.match(rust, /production_registry_update_required: true/);
  assert.match(rust, /production_ready: false/);
  const [projectSchemaText, projectValidator] = await Promise.all([
    readFile(resolve(root, "schemas/project/project-document.v1.schema.json"), "utf8"),
    readFile(resolve(root, "tools/schema/validate-project-document.mjs"), "utf8"),
  ]);
  assert.match(projectSchemaText, /timbre\.system-interaction-reviewed-assets/);
  assert.match(projectValidator, /lineage\.mediaSha256 !== asset\.media_sha256/);
});

test("Batch 57 production Desktop composition exposes only the bounded candidate workflow", async () => {
  const [ipc, tauri, build, capability, desktopTypes, desktopIpc, panel] = await Promise.all([
    readFile(resolve(root, "crates/ipc/src/lib.rs"), "utf8"),
    readFile(resolve(root, "apps/desktop/src-tauri/src/lib.rs"), "utf8"),
    readFile(resolve(root, "apps/desktop/src-tauri/build.rs"), "utf8"),
    readFile(resolve(root, "apps/desktop/src-tauri/capabilities/default.json"), "utf8"),
    readFile(resolve(root, "apps/desktop/src/sfx-production/system-interaction-templates.ts"), "utf8"),
    readFile(resolve(root, "apps/desktop/src/sfx-production/ipc.ts"), "utf8"),
    readFile(resolve(root, "apps/desktop/src/sfx-production/SfxProductionPanel.tsx"), "utf8"),
  ]);
  for (const command of [
    "get_system_interaction_candidate_development_overview",
    "prepare_system_interaction_candidate_review",
    "get_system_interaction_candidate_review_audio",
    "submit_system_interaction_candidate_human_review",
  ]) {
    assert.match(ipc, new RegExp(`pub fn ${command}`));
    assert.match(tauri, new RegExp(`commands::${command}`));
    assert.match(build, new RegExp(`"${command}"`));
    assert.match(capability, new RegExp(`allow-${command.replaceAll("_", "-")}`));
    assert.match(desktopIpc, new RegExp(`"${command}"`));
  }
  assert.match(tauri, /with_system_interaction_candidate_development_service/);
  assert.match(desktopTypes, /productionReachable: false/);
  assert.match(desktopTypes, /productionReady: false/);
  assert.match(desktopTypes, /automaticProductionQualification: false/);
  assert.match(panel, /machine preflight required/);
  assert.match(panel, /automatic production qualification disabled/);
});
