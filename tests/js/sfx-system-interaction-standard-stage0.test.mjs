import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import {
  validateActionLibrary,
  validateActionEvidence,
  validateActionOntologyEvidenceClosure,
  validateActionOntologyPolicy,
  validateActionOntologyRecord,
  validateActionOntologyCandidateScore,
  validateApprovalManifest,
  validateAtomicActionReview,
  validateAtomicExtractionPlan,
  validateAtomicCandidateReviewPack,
  validateAtomicReviewPack,
  validateAtomicReviewSubmission,
  validateAtomicTechnicalReceipt,
  validateGateDatasetRegistry,
  validateReferenceCorpusEntry,
  validateRequiredProfile,
  validateSealedHoldoutCommitment,
  validateSlotCatalog,
  validateThemeGraph,
} from "../../tools/sfx/system-interaction-standard-contract.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const json = async (path) => JSON.parse(await readFile(resolve(root, path), "utf8"));
const clone = (value) => structuredClone(value);

const paths = {
  approval: "schemas/sfx/qualification/system-interaction-standard-approval-manifest.v1.json",
  catalog: "schemas/sfx/qualification/system-interaction-slot-catalog.v1.json",
  profile: "schemas/sfx/qualification/system-interaction-required-profile.flagship-general.v1.json",
  graph: "tests/fixtures/sfx/system-interaction-theme-derivation-graph.fixture.v1.json",
  actions: "schemas/sfx/qualification/system-interaction-validated-action-library.v1.json",
  ontologyPolicy: "schemas/sfx/qualification/system-interaction-action-ontology-policy.v1.json",
  ontologyFixture: "tests/fixtures/sfx/system-interaction-action-ontology.fixture.v1.json",
  productionOntology: "schemas/sfx/qualification/system-interaction-action-ontology.clean-digital-service-link-established.v1.json",
  productEvidence: "schemas/sfx/qualification/evidence/system-interaction-action.clean-digital-service-link-established.product-behavior.v1.json",
  schedulingEvidence: "schemas/sfx/qualification/evidence/system-interaction-action.clean-digital-service-link-established.scheduling-integration.v1.json",
  serviceLinkScore: "schemas/sfx/qualification/system-interaction-event-score.clean-digital-service-link-established.v1.json",
  gate: "schemas/sfx/qualification/system-interaction-gate-dataset-registry.v1.json",
  atomicPlan: "schemas/sfx/qualification/system-interaction-atomic-action-extraction-plan.v1.json",
  atomicPack: "outputs/sfx-batch65/system-interaction-atomic-action-review-v1/review-pack.json",
  atomicCandidatePack: "outputs/sfx-batch66/system-interaction-independent-atomic-action-review-v1/review-pack.json",
};

test("Stage 0 approval, 28-slot catalog, flagship profile, graph and empty action library close", async () => {
  const [approval, catalog, profile, graph, actions, gate] = await Promise.all([
    paths.approval, paths.catalog, paths.profile, paths.graph, paths.actions, paths.gate,
  ].map(json));
  assert.deepEqual(validateApprovalManifest(approval), []);
  assert.deepEqual(validateSlotCatalog(catalog), []);
  assert.deepEqual(validateRequiredProfile(profile), []);
  assert.deepEqual(validateThemeGraph(graph, catalog, profile), []);
  assert.deepEqual(validateActionLibrary(actions), []);
  assert.deepEqual(validateGateDatasetRegistry(gate), []);
  assert.equal(catalog.slots.length, 28);
  assert.equal(profile.requiredSlots.length, 20);
  assert.deepEqual(profile.minimumAudibleSlots, ["confirm_light", "notify", "warning", "error_blocked", "complete"]);
  assert.deepEqual(actions.entries, []);
  assert.equal(approval.automatic_audio_qualification_granted, false);
  assert.equal(gate.knownRegressionSet.length, 10);
  assert.ok(gate.knownRegressionSet.some(({ batchId }) => batchId === "batch71"));
  assert.equal(gate.calibrationSet.aGradeAnchors.length, 1);
  assert.equal(gate.calibrationSet.aGradeAnchors[0].legacyEventId, "item_docked");
  assert.deepEqual(gate.calibrationSet.referenceCorpusEntries, []);
  assert.equal(gate.sealedHoldout.status, "not_constructed");
});

test("catalog semantic mutations and profile minimum-audible drift fail closed", async () => {
  const [catalog, profile] = await Promise.all([json(paths.catalog), json(paths.profile)]);
  const changed = clone(catalog);
  changed.slots[0].attributes.weight = "w3_committed";
  assert.match(validateSlotCatalog(changed).join("\n"), /frozen slot payload hash/);

  const duplicate = clone(catalog);
  duplicate.slots[1] = clone(duplicate.slots[0]);
  assert.notDeepEqual(validateSlotCatalog(duplicate), []);

  const weakened = clone(profile);
  weakened.slotClosurePolicy.allowedBySlot.warning = ["native", "silent"];
  assert.notDeepEqual(validateRequiredProfile(weakened), []);

  const cased = clone(profile);
  cased.minimumAudibleSlots[0] = "Confirm_Light";
  assert.notDeepEqual(validateRequiredProfile(cased), []);
});

test("graph status self-claims, incomplete closure, cycles and trigger-frequency operations fail closed", async () => {
  const [catalog, profile, canonical] = await Promise.all([json(paths.catalog), json(paths.profile), json(paths.graph)]);
  const status = clone(canonical);
  status.nodes[0].status = "qualified_A";
  assert.notDeepEqual(validateThemeGraph(status, catalog, profile), []);

  const missing = clone(canonical);
  missing.unsupportedClosures.pop();
  assert.match(validateThemeGraph(missing, catalog, profile).join("\n"), /not explicitly closed/);

  const trigger = clone(canonical);
  trigger.nodes[1].nodeKind = "derived";
  trigger.nodes[1].scoreFamilyId = trigger.nodes[0].scoreFamilyId;
  trigger.primaryEdges.push({
    edgeId: "bad_trigger_edge",
    fromSlot: "confirm_light",
    toSlot: "notify",
    primaryRelationKind: "state_transition",
    semanticOperations: [{ dimension: "triggerFrequency", fromValue: "frequent", toValue: "occasional" }],
    transformId: "fixture_transform",
    audibleCueBindings: { triggerFrequency: { primaryCue: "pitch_contour_down" } },
    machineToleranceContract: { contractId: "fixture_tolerance", contractSha256: "1".repeat(64) },
    requiredHumanQuestion: "能否听出语义变化？",
  });
  assert.notDeepEqual(validateThemeGraph(trigger, catalog, profile), []);
});

test("action status self-claims and dishonest accepted atomic review fail closed", async () => {
  const actions = await json(paths.actions);
  const claimed = clone(actions);
  claimed.status = "validated";
  assert.notDeepEqual(validateActionLibrary(claimed), []);
  const ontologyBypass = clone(actions);
  ontologyBypass.entries.push({
    actionId: "fixture_action", themeId: "clean_digital", meaning: "Fixture action meaning",
    exemplarWavSha256: "1".repeat(64), realizationSha256: "2".repeat(64),
    atomicReviewReceiptSha256: "3".repeat(64), reviewProtocolVersion: "system_interaction_atomic_action_review_v1",
  });
  assert.notDeepEqual(validateActionLibrary(ontologyBypass), []);

  const review = {
    contract: "system_interaction_atomic_action_review_v1",
    actionId: "muted_contact",
    themeId: "dry_tactile",
    ontologyRecordSha256: "0".repeat(64),
    exemplarWavSha256: "1".repeat(64),
    realizationSha256: "2".repeat(64),
    decision: "accepted_for_reference",
    meaningRecognizable: false,
    materialBelievable: true,
    unexpectedSourceAbsent: true,
    reusableWithinTheme: true,
    repetitionComfortScore: 4,
    combinationAuthorizationGranted: false,
    notes: "声音动作不能被稳定识别",
  };
  assert.notDeepEqual(validateAtomicActionReview(review), []);
  review.decision = "rejected";
  assert.deepEqual(validateAtomicActionReview(review), []);
});

test("Batch 67 action ontology blocks internal phases before any renderer or listening pack", async () => {
  const [policy, ontology] = await Promise.all([json(paths.ontologyPolicy), json(paths.ontologyFixture)]);
  assert.deepEqual(validateActionOntologyPolicy(policy), []);
  assert.deepEqual(validateActionOntologyRecord(ontology, policy), []);

  const statusClaim = clone(ontology);
  statusClaim.status = "qualified";
  assert.notDeepEqual(validateActionOntologyRecord(statusClaim, policy), []);

  const phaseLineage = clone(ontology);
  phaseLineage.lineage.derivedFromEventPhase = true;
  phaseLineage.lineage.sourceEventId = "data_sync_completed";
  phaseLineage.lineage.sourcePhaseId = "data_register";
  assert.notDeepEqual(validateActionOntologyRecord(phaseLineage, policy), []);

  const knownOldPhase = clone(ontology);
  knownOldPhase.actionId = "data_register";
  knownOldPhase.ontologyId = "action_ontology_clean_digital_data_register_v1";
  assert.match(validateActionOntologyRecord(knownOldPhase, policy).join("\n"), /internal event phase/);

  const renamedParentPhase = clone(ontology);
  renamedParentPhase.actionId = "renamed_parent_phase";
  renamedParentPhase.ontologyId = "action_ontology_clean_digital_renamed_parent_phase_v1";
  renamedParentPhase.anchorContrasts[0].forbiddenPhaseIds.push("renamed_parent_phase");
  assert.match(validateActionOntologyRecord(renamedParentPhase, policy).join("\n"), /forbidden parent phase/);

  const parentDependent = clone(ontology);
  parentDependent.scheduling.coherentWithoutParentEvent = false;
  parentDependent.audibleStructure.completeArcWithoutParentContext = false;
  assert.notDeepEqual(validateActionOntologyRecord(parentDependent, policy), []);

  const copiedMeaning = clone(ontology);
  copiedMeaning.completedOutcome = copiedMeaning.causalStateTransition;
  assert.match(validateActionOntologyRecord(copiedMeaning, policy).join("\n"), /core meanings are duplicated/);

  const unscheduled = clone(ontology);
  unscheduled.scheduling.useCases[0].eventId = "unregistered_event";
  assert.match(validateActionOntologyRecord(unscheduled, policy).join("\n"), /outside the allowed reuse scope/);

  const incompleteEvidence = clone(ontology);
  incompleteEvidence.evidenceRequirements.evidenceRefs.pop();
  assert.match(validateActionOntologyRecord(incompleteEvidence, policy).join("\n"), /exactly cover required kinds/);

  const driftedPolicy = clone(policy);
  [driftedPolicy.forbiddenStandaloneIdentities[0], driftedPolicy.forbiddenStandaloneIdentities[1]] =
    [driftedPolicy.forbiddenStandaloneIdentities[1], driftedPolicy.forbiddenStandaloneIdentities[0]];
  assert.match(validateActionOntologyPolicy(driftedPolicy).join("\n"), /identities drifted/);

  const anchor = await json("tests/fixtures/sfx/system-interaction-event-score.anchor.v1.json");
  const distinctScore = await json("tests/fixtures/sfx/system-interaction-event-score.candidate.v1.json");
  distinctScore.event_id = ontology.actionId;
  assert.deepEqual(validateActionOntologyCandidateScore(ontology, policy, distinctScore, [anchor]), []);

  const oldPhaseScore = await json("tests/fixtures/sfx/system-interaction-event-score.atomic-data-register.v1.json");
  oldPhaseScore.event_id = ontology.actionId;
  oldPhaseScore.phases[0].phase_id = "renamed_registration_phase";
  oldPhaseScore.phases[0].render_functions = ["_render_renamed_registration_phase"];
  assert.match(
    validateActionOntologyCandidateScore(ontology, policy, oldPhaseScore, [anchor]).join("\n"),
    /near-recreates a forbidden parent phase/,
  );
});

test("Batch 68 service-link ontology binds real evidence and an independent one-action score", async () => {
  const [policy, ontology, product, scheduling, score, anchor] = await Promise.all([
    paths.ontologyPolicy, paths.productionOntology, paths.productEvidence, paths.schedulingEvidence,
    paths.serviceLinkScore, "tests/fixtures/sfx/system-interaction-event-score.anchor.v1.json",
  ].map(json));
  assert.deepEqual(validateActionEvidence(product), []);
  assert.deepEqual(validateActionEvidence(scheduling), []);
  assert.deepEqual(validateActionOntologyEvidenceClosure(ontology, policy, [product, scheduling]), []);
  assert.deepEqual(validateActionOntologyCandidateScore(ontology, policy, score, [anchor]), []);

  const staleProjectSource = clone(scheduling);
  staleProjectSource.sources[0].sourceContentSha256 = "0".repeat(64);
  assert.match(validateActionEvidence(staleProjectSource).join("\n"), /source hash drifted/);

  const reboundConclusion = clone(product);
  reboundConclusion.conclusions[0] = "A changed conclusion cannot inherit the frozen product-behavior evidence identity.";
  assert.match(
    validateActionOntologyEvidenceClosure(ontology, policy, [reboundConclusion, scheduling]).join("\n"),
    /canonical hash binding drifted/,
  );

  const wrongAction = clone(product);
  wrongAction.actionId = "service_link_tested";
  wrongAction.evidenceId = "action_evidence_clean_digital_service_link_tested_product_behavior_reference_v1";
  assert.match(
    validateActionOntologyEvidenceClosure(ontology, policy, [wrongAction, scheduling]).join("\n"),
    /theme, action, or kind binding/,
  );

  const selfClaimed = clone(product);
  selfClaimed.quality = "A";
  assert.notDeepEqual(validateActionEvidence(selfClaimed), []);

  const nearParent = clone(anchor);
  nearParent.event_id = ontology.actionId;
  nearParent.anchor_event_id = anchor.event_id;
  assert.match(
    validateActionOntologyCandidateScore(ontology, policy, nearParent, [anchor]).join("\n"),
    /near-recreates a forbidden parent phase/,
  );
});

test("reference corpus intake and sealed holdout commitments are rights-bound and leak-free", () => {
  const reference = {
    contract: "timbre_system_interaction_reference_corpus_entry_v1",
    entryId: "fixture_soft_contact", sourcePackageId: "fixture_package", category: "soft_impact",
    sourcePageUrl: "https://example.test/sounds/1", artifactDownloadUrl: "https://example.test/sounds/1.wav",
    originalFileName: "soft-contact.wav", artifactBytes: 1024, artifactSha256: "1".repeat(64),
    sourceMetadataSha256: "2".repeat(64), licenseId: "CC0-1.0",
    licenseUrl: "https://creativecommons.org/publicdomain/zero/1.0/", licenseEvidenceSha256: "3".repeat(64),
    creatorName: "Fixture Creator", attributionText: "Fixture Creator · CC0 1.0",
    intendedUse: "gate_calibration_reference_only", derivativeUseAllowed: true,
    sourcePackageSplit: "calibration_only", humanRightsReceiptSha256: "4".repeat(64),
  };
  assert.deepEqual(validateReferenceCorpusEntry(reference), []);
  const wrongLicense = clone(reference);
  wrongLicense.licenseUrl = "https://creativecommons.org/licenses/by/4.0/";
  assert.notDeepEqual(validateReferenceCorpusEntry(wrongLicense), []);

  const holdout = {
    contract: "timbre_system_interaction_sealed_holdout_commitment_v1",
    holdoutId: "system_holdout_v1", gateVersion: "system_interaction_gate_v1",
    preparedByRole: "independent_human_or_external_reviewer",
    constructionProtocolSha256: "5".repeat(64),
    encryptedArchiveRelativePath: ".project-evidence/qualification/system-interaction-holdout/v1.enc",
    encryptedArchiveSha256: "6".repeat(64), archiveBytes: 4096, entryCount: 12,
    positiveCount: 6, negativeCount: 6, identitiesDisclosed: false,
    contentsKnownToDevelopmentAgent: false, revealAllowed: false,
    humanPreparationReceiptSha256: "7".repeat(64), recordedAtUtc: "2026-08-23T12:00:00Z",
  };
  assert.deepEqual(validateSealedHoldoutCommitment(holdout), []);
  const leaked = clone(holdout);
  leaked.contentsKnownToDevelopmentAgent = true;
  assert.notDeepEqual(validateSealedHoldoutCommitment(leaked), []);
  const badCount = clone(holdout);
  badCount.negativeCount = 5;
  assert.notDeepEqual(validateSealedHoldoutCommitment(badCount), []);
});

test("Batch 65 atomic extraction and review package close without authorizing the action library", async () => {
  const [plan, pack] = await Promise.all([json(paths.atomicPlan), json(paths.atomicPack)]);
  assert.deepEqual(validateAtomicExtractionPlan(plan), []);
  assert.deepEqual(validateAtomicReviewPack(pack), []);
  assert.equal(pack.productionReachable, false);
  assert.equal(pack.combinationAuthorizationGranted, false);
  assert.equal(pack.validatedLibraryWriteAuthorized, false);
  assert.deepEqual(pack.items.map(({ actionId }) => actionId), ["data_register", "checksum_settle", "muted_contact", "latch_commit"]);
  for (const item of pack.items) {
    const receipt = await json(item.technicalAuditReceipt);
    assert.deepEqual(validateAtomicTechnicalReceipt(receipt), []);
    assert.equal(receipt.humanMeaningQualificationGranted, false);
    assert.equal(receipt.validatedLibraryWriteAuthorized, false);
  }

  const submission = {
    contract: "timbre_system_interaction_atomic_action_review_submission_v1",
    packageId: pack.packageId, packageContentSha256: pack.contentSha256,
    reviewer: { kind: "human", reviewedAtUtc: "2026-08-23T12:00:00Z" },
    decisions: pack.items.map(({ actionId }) => ({
      actionId, decision: "rejected", meaningRecognizable: false, materialBelievable: false,
      unexpectedSourceAbsent: false, reusableWithinTheme: false, repetitionComfortScore: 2,
      notes: "fixture rejection",
    })),
    humanReviewComplete: true, combinationAuthorizationGranted: false,
    validatedLibraryWriteAuthorized: false,
  };
  assert.deepEqual(validateAtomicReviewSubmission(submission, pack), []);
  const rebinding = clone(submission);
  rebinding.packageContentSha256 = "9".repeat(64);
  assert.notDeepEqual(validateAtomicReviewSubmission(rebinding, pack), []);
  const dishonest = clone(submission);
  dishonest.decisions[0].decision = "accepted_for_reference";
  assert.notDeepEqual(validateAtomicReviewSubmission(dishonest, pack), []);
});

test("Batch 66, Batch 69 and Batch 71 remain rejected while Batch 72 review is independently pending", async () => {
  const [pack, status] = await Promise.all([
    json(paths.atomicCandidatePack),
    json(".codex/skills/timbre-system-sound-design/references/theme-vocabulary-review-status.v3.json"),
  ]);
  assert.deepEqual(validateAtomicCandidateReviewPack(pack), []);
  assert.equal(pack.supersedesPackageId, "system_interaction_atomic_action_review_batch65_v1");
  assert.equal(pack.productionReachable, false);
  assert.equal(pack.combinationAuthorizationGranted, false);
  assert.equal(pack.validatedLibraryWriteAuthorized, false);
  assert.deepEqual(pack.items.map(({ actionId }) => actionId), [
    "data_register", "checksum_settle", "muted_contact", "latch_commit",
  ]);
  assert.ok(pack.items.every(({ independentRender }) => independentRender));
  assert.ok(pack.items.every(({ sourceWavSlicingUsed }) => !sourceWavSlicingUsed));
  const clean = status.themes.find(({ theme_id }) => theme_id === "clean_digital");
  const dry = status.themes.find(({ theme_id }) => theme_id === "dry_tactile");
  assert.equal(clean.status, "batch69_service_link_human_rejected_data_sync_anchor_commercial_reference_revoked");
  assert.ok(!clean.blockers.includes("service_link_review_target_catalog_bridge_pending"));
  assert.ok(!clean.blockers.includes("service_link_human_review_pending"));
  assert.ok(clean.blockers.includes("clean_digital_native_anchor_revoked"));
  assert.ok(clean.blockers.includes("service_link_wrong_causal_logic_human_rejected"));
  const chip = status.themes.find(({ theme_id }) => theme_id === "chip_retro");
  assert.equal(chip.status, "batch71_root_anchor_human_rejected");
  assert.ok(chip.blockers.includes("root_anchor_human_rejected"));
  assert.equal(chip.quality_tier, "reject");
  assert.equal(chip.decision_confidence, "high");
  assert.equal(chip.authorizes_native_anchor, false);
  assert.equal(chip.authorizes_supported_event, false);
  assert.equal(dry.status, "a_grade_native_anchor_retained_batch66_action_atom_architecture_rejected");
  assert.ok(dry.blockers.includes("batch66_perceptual_nonindependence_human_rejected"));
  const submission = {
    contract: "timbre_system_interaction_atomic_action_review_submission_v1",
    packageId: pack.packageId,
    packageContentSha256: pack.contentSha256,
    reviewer: { kind: "human", reviewedAtUtc: "2026-08-23T12:00:00Z" },
    decisions: pack.items.map(({ actionId }) => ({
      actionId,
      decision: "rejected",
      meaningRecognizable: false,
      materialBelievable: false,
      unexpectedSourceAbsent: false,
      reusableWithinTheme: false,
      repetitionComfortScore: 2,
      notes: "independent candidate fixture rejection",
    })),
    humanReviewComplete: true,
    combinationAuthorizationGranted: false,
    validatedLibraryWriteAuthorized: false,
  };
  assert.deepEqual(validateAtomicReviewSubmission(submission, pack), []);

  const sliced = clone(pack);
  sliced.items[2].sourceWavSlicingUsed = true;
  assert.notDeepEqual(validateAtomicCandidateReviewPack(sliced, { verifyFiles: false }), []);
  const rebound = clone(pack);
  rebound.items[3].candidateWavSha256 = "9".repeat(64);
  assert.notDeepEqual(validateAtomicCandidateReviewPack(rebound), []);
});

test("gate layers cannot fit regressions, reveal holdout, or claim automatic qualification", async () => {
  const gate = await json(paths.gate);
  const fitted = clone(gate);
  fitted.knownRegressionSet[0].usedForThresholdFitting = true;
  assert.notDeepEqual(validateGateDatasetRegistry(fitted, { verifyFiles: false }), []);

  const revealed = clone(gate);
  revealed.sealedHoldout.revealAllowed = true;
  assert.notDeepEqual(validateGateDatasetRegistry(revealed, { verifyFiles: false }), []);

  const automatic = clone(gate);
  automatic.automaticQualificationGranted = true;
  assert.notDeepEqual(validateGateDatasetRegistry(automatic, { verifyFiles: false }), []);
});
