import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { TextDecoder } from "node:util";
import Ajv2020 from "ajv/dist/2020.js";

const root = resolve(import.meta.dirname, "..", "..");
const readJson = (path) => JSON.parse(readFileSync(resolve(root, path), "utf8"));
const ajv = new Ajv2020({ strict: true, allErrors: true });
const catalogReviewTargetSchema = readJson("schemas/sfx/system-interaction-catalog-review-target.v1.schema.json");
ajv.addSchema(catalogReviewTargetSchema);
const rootAnchorTargetSchema = readJson("schemas/sfx/system-interaction-root-anchor-review-target.v1.schema.json");
ajv.addSchema(rootAnchorTargetSchema);
const rootAnchorPackSchema = readJson("schemas/sfx/system-interaction-root-anchor-review-pack.v1.schema.json");
ajv.addSchema(rootAnchorPackSchema);
const rootAnchorHumanReviewSchema = readJson("schemas/sfx/system-interaction-root-anchor-human-review.v1.schema.json");
ajv.addSchema(rootAnchorHumanReviewSchema);
const rootComparisonPackSchema = readJson("schemas/sfx/system-interaction-root-comparison-review-pack.v1.schema.json");
ajv.addSchema(rootComparisonPackSchema);
const rootComparisonHumanReviewSchema = readJson("schemas/sfx/system-interaction-root-comparison-human-review.v1.schema.json");
ajv.addSchema(rootComparisonHumanReviewSchema);

const validators = {
  approval: ajv.compile(readJson("schemas/sfx/qualification/system-interaction-standard-approval-manifest.v1.schema.json")),
  catalog: ajv.compile(readJson("schemas/sfx/system-interaction-slot-catalog.v1.schema.json")),
  profile: ajv.compile(readJson("schemas/sfx/system-interaction-required-profile.v1.schema.json")),
  graph: ajv.compile(readJson("schemas/sfx/system-interaction-theme-derivation-graph.v1.schema.json")),
  gateRegistry: ajv.compile(readJson("schemas/sfx/system-interaction-gate-dataset-registry.v1.schema.json")),
  actionOntologyPolicy: ajv.compile(readJson("schemas/sfx/system-interaction-action-ontology-policy.v1.schema.json")),
  actionOntologyRecord: ajv.compile(readJson("schemas/sfx/system-interaction-action-ontology-record.v1.schema.json")),
  actionEvidence: ajv.compile(readJson("schemas/sfx/system-interaction-action-evidence.v1.schema.json")),
  eventScore: ajv.compile(readJson("schemas/sfx/system-interaction-event-score.v1.schema.json")),
  eventSlotReviewBinding: ajv.compile(readJson("schemas/sfx/system-interaction-event-slot-review-binding.v1.schema.json")),
  catalogReviewTarget: ajv.getSchema(catalogReviewTargetSchema.$id),
  catalogCandidateReviewPack: ajv.compile(readJson("schemas/sfx/system-interaction-catalog-candidate-review-pack.v1.schema.json")),
  catalogCandidateHumanReview: ajv.compile(readJson("schemas/sfx/system-interaction-catalog-candidate-human-review.v1.schema.json")),
  rootAnchorBrief: ajv.compile(readJson("schemas/sfx/system-interaction-root-anchor-brief.v1.schema.json")),
  rootAnchorBinding: ajv.compile(readJson("schemas/sfx/system-interaction-root-anchor-binding.v1.schema.json")),
  rootAnchorPreflight: ajv.compile(readJson("schemas/sfx/system-interaction-root-anchor-preflight-receipt.v1.schema.json")),
  rootAnchorTarget: ajv.getSchema(rootAnchorTargetSchema.$id),
  rootAnchorPack: ajv.getSchema(rootAnchorPackSchema.$id),
  rootAnchorHumanReview: ajv.getSchema(rootAnchorHumanReviewSchema.$id),
  rootComparisonPack: ajv.getSchema(rootComparisonPackSchema.$id),
  rootComparisonHumanReview: ajv.getSchema(rootComparisonHumanReviewSchema.$id),
  actionLibrary: ajv.compile(readJson("schemas/sfx/system-interaction-validated-action-library.v1.schema.json")),
  atomicActionReview: ajv.compile(readJson("schemas/sfx/system-interaction-atomic-action-review.v1.schema.json")),
  referenceCorpusEntry: ajv.compile(readJson("schemas/sfx/system-interaction-reference-corpus-entry.v1.schema.json")),
  sealedHoldoutCommitment: ajv.compile(readJson("schemas/sfx/system-interaction-sealed-holdout-commitment.v1.schema.json")),
  atomicExtractionPlan: ajv.compile(readJson("schemas/sfx/system-interaction-atomic-action-extraction-plan.v1.schema.json")),
  atomicReviewPack: ajv.compile(readJson("schemas/sfx/system-interaction-atomic-action-review-pack.v1.schema.json")),
  atomicCandidateReviewPack: ajv.compile(readJson("schemas/sfx/system-interaction-atomic-action-candidate-review-pack.v1.schema.json")),
  atomicReviewSubmission: ajv.compile(readJson("schemas/sfx/system-interaction-atomic-action-review-submission.v1.schema.json")),
  atomicTechnicalReceipt: ajv.compile(readJson("schemas/sfx/system-interaction-atomic-action-technical-receipt.v1.schema.json")),
};

const FROZEN_SLOTS_SHA256 = "e3b5182c0be22a69ea032adbccb1b5474a9e99c79e265b724aef986da7167cd9";
const FORBIDDEN_STANDALONE_IDENTITIES = [
  ["clean_digital", "data_register", "data_sync_completed", "data_register"],
  ["clean_digital", "checksum_settle", "data_sync_completed", "checksum_settle"],
  ["dry_tactile", "muted_contact", "item_docked", "muted_contact"],
  ["dry_tactile", "latch_commit", "item_docked", "latch_commit"],
];
const ONTOLOGY_POLICY_EVIDENCE = [
  [
    "system_interaction_atomic_action_review_batch65_v1",
    "b30ff79ec2dec69755b8de8c7734d119bc94c40bda473cc9f9fb91495a681bda",
    "mixed_human_adjudication_not_standalone_authority",
  ],
  [
    "system_interaction_atomic_candidate_6551739ffbaf1290",
    "6551739ffbaf1290c42209501db0e6a49d3e80ece9e486fa4dcea3ff9dcc47dd",
    "human_rejected_perceptual_nonindependence",
  ],
];
const ONTOLOGY_REQUIRED_IDENTITIES = [[
  "clean_digital",
  "service_link_established",
  "action_ontology_clean_digital_service_link_established_v1",
  "ddd5ed9cc001ac18a2715df2d78748c994cab48d2ec4de46f2e0e152b9e60a24",
]];
const ROOT_ANCHOR_REGISTRY = new Map([
  ["chip_retro_menu_item_selected_root_to_select_v1", {
    themeId: "chip_retro", briefId: "chip_retro_menu_item_selected_root_v1",
    styleId: "retro_pixel--balanced",
    briefPath: "schemas/sfx/qualification/system-interaction-root-anchor-brief.chip-retro-menu-item-selected.v1.json",
  }],
  ["polymer_dimple_menu_item_selected_root_to_select_v1", {
    themeId: "polymer_dimple", briefId: "polymer_dimple_menu_item_selected_root_v1",
    styleId: "soft_round--balanced",
    briefPath: "schemas/sfx/qualification/system-interaction-root-anchor-brief.polymer-dimple-menu-item-selected.v1.json",
  }],
  ["porcelain_point_menu_item_selected_root_to_select_v1", {
    themeId: "porcelain_point", briefId: "porcelain_point_menu_item_selected_root_v1",
    styleId: "luxury_glass--balanced",
    briefPath: "schemas/sfx/qualification/system-interaction-root-anchor-brief.porcelain-point-menu-item-selected.v1.json",
  }],
  ["raster_logic_menu_item_selected_root_to_select_v1", {
    themeId: "raster_logic", briefId: "raster_logic_menu_item_selected_root_v1",
    styleId: "retro_pixel--balanced",
    briefPath: "schemas/sfx/qualification/system-interaction-root-anchor-brief.raster-logic-menu-item-selected.v1.json",
  }],
]);
const ROOT_ANCHOR_AUTHORITY_PATHS = new Map([
  ["chip_retro_menu_item_selected_root_to_select_v1", {
    bindingPath: "schemas/sfx/qualification/system-interaction-root-anchor-binding.chip-retro-menu-item-selected.v1.json",
    briefPath: "schemas/sfx/qualification/system-interaction-root-anchor-brief.chip-retro-menu-item-selected.v1.json",
    scorePath: "schemas/sfx/qualification/system-interaction-event-score.chip-retro-menu-item-selected-root.v1.json",
  }],
  ["polymer_dimple_menu_item_selected_root_to_select_v1", {
    bindingPath: "schemas/sfx/qualification/system-interaction-root-anchor-binding.polymer-dimple-menu-item-selected.v1.json",
    briefPath: "schemas/sfx/qualification/system-interaction-root-anchor-brief.polymer-dimple-menu-item-selected.v1.json",
    scorePath: "schemas/sfx/qualification/system-interaction-event-score.polymer-dimple-menu-item-selected-root.v1.json",
  }],
  ["porcelain_point_menu_item_selected_root_to_select_v1", {
    bindingPath: "schemas/sfx/qualification/system-interaction-root-anchor-binding.porcelain-point-menu-item-selected.v1.json",
    briefPath: "schemas/sfx/qualification/system-interaction-root-anchor-brief.porcelain-point-menu-item-selected.v1.json",
    scorePath: "schemas/sfx/qualification/system-interaction-event-score.porcelain-point-menu-item-selected-root.v1.json",
  }],
  ["raster_logic_menu_item_selected_root_to_select_v1", {
    bindingPath: "schemas/sfx/qualification/system-interaction-root-anchor-binding.raster-logic-menu-item-selected.v1.json",
    briefPath: "schemas/sfx/qualification/system-interaction-root-anchor-brief.raster-logic-menu-item-selected.v1.json",
    scorePath: "schemas/sfx/qualification/system-interaction-event-score.raster-logic-menu-item-selected-root.v1.json",
  }],
]);
const ROOT_COMPARISON_EXPECTED_ITEMS = [
  {
    reviewItemId: "style_a",
    bindingId: "polymer_dimple_menu_item_selected_root_to_select_v1",
    themeId: "polymer_dimple",
    styleId: "soft_round--balanced",
    audioFile: "01-polymer-dimple.wav",
    displayName: "柔毡陷扣",
  },
  {
    reviewItemId: "style_b",
    bindingId: "porcelain_point_menu_item_selected_root_to_select_v1",
    themeId: "porcelain_point",
    styleId: "luxury_glass--balanced",
    audioFile: "02-porcelain-point.wav",
    displayName: "瓷点轻触",
  },
  {
    reviewItemId: "style_c",
    bindingId: "raster_logic_menu_item_selected_root_to_select_v1",
    themeId: "raster_logic",
    styleId: "retro_pixel--balanced",
    audioFile: "03-raster-logic.wav",
    displayName: "栅格逻辑",
  },
];

export function validateApprovalManifest(value, { verifyFiles = true } = {}) {
  const errors = schemaErrors(validators.approval, value);
  if (errors.length || !verifyFiles) return errors;
  for (const document of value.approved_documents) {
    if (document.relative_path.includes("\\") || document.relative_path.startsWith("/") || document.relative_path.split("/").some((part) => part === "" || part === "." || part === "..")) {
      errors.push(`approved document has unsafe relative path: ${document.relative_path}`);
      continue;
    }
    const actual = createHash("sha256").update(readFileSync(resolve(root, document.relative_path))).digest("hex");
    if (actual !== document.sha256) errors.push(`approved document hash drifted: ${document.document_id}`);
  }
  return errors;
}

export function validateSlotCatalog(value) {
  const errors = schemaErrors(validators.catalog, value);
  if (errors.length) return errors;
  const actual = sha256Canonical(value.slots);
  if (value.frozenSlotsSha256 !== FROZEN_SLOTS_SHA256 || actual !== FROZEN_SLOTS_SHA256) {
    errors.push("frozen slot payload hash does not close");
  }
  const ids = value.slots.map(({ slotId }) => slotId);
  if (new Set(ids).size !== 28) errors.push("slotId values are not unique");
  const counts = Object.fromEntries(["T0_core", "T1_extended", "T2_scenario"].map((tier) => [tier, value.slots.filter((slot) => slot.tier === tier).length]));
  if (counts.T0_core !== 8 || counts.T1_extended !== 12 || counts.T2_scenario !== 8) errors.push("slot tiers are not 8/12/8");
  return errors;
}

export function validateRequiredProfile(value) {
  const errors = schemaErrors(validators.profile, value);
  if (errors.length) return errors;
  const core = new Set(value.minimumAudibleSlots);
  for (const [slot, allowed] of Object.entries(value.slotClosurePolicy.allowedBySlot)) {
    if (new Set(allowed).size !== allowed.length) errors.push(`closure policy duplicated for ${slot}`);
    if (core.has(slot) && allowed.some((kind) => kind === "silent" || kind === "unsupported")) {
      errors.push(`minimum audible slot permits non-audible closure: ${slot}`);
    }
  }
  return errors;
}

export function validateThemeGraph(graph, catalog, profile) {
  const errors = [
    ...schemaErrors(validators.graph, graph),
    ...validateSlotCatalog(catalog).map((error) => `catalog: ${error}`),
    ...validateRequiredProfile(profile).map((error) => `profile: ${error}`),
  ];
  if (errors.length) return errors;
  if (graph.catalogVersion !== catalog.catalogVersion || graph.profileId !== profile.profileId) errors.push("graph catalog/profile binding drifted");
  const slotMap = new Map(catalog.slots.map((slot) => [slot.slotId, slot]));
  const nodeMap = new Map();
  const closed = new Set();
  for (const node of graph.nodes) {
    if (!slotMap.has(node.slotId) || nodeMap.has(node.slotId) || closed.has(node.slotId)) errors.push(`invalid or duplicate graph node: ${node.slotId}`);
    nodeMap.set(node.slotId, node);
    closed.add(node.slotId);
    const slot = slotMap.get(node.slotId);
    if (slot?.attributes.playbackLifecycle === "loop_with_lifecycle" ? node.lifecycleContractSha256 === null : node.lifecycleContractSha256 !== null) {
      errors.push(`lifecycle contract mismatch: ${node.slotId}`);
    }
    if (node.slotId === "delete_commit" && node.nodeKind !== "root") errors.push("delete_commit must be a root");
    const refs = node.evidenceRefs;
    if (refs.machinePreflightReceiptSha256 !== null && refs.wavSha256 === null || refs.humanReviewReceiptSha256 !== null && refs.machinePreflightReceiptSha256 === null) {
      errors.push(`evidence chain is incomplete: ${node.slotId}`);
    }
  }
  const allowed = profile.slotClosurePolicy.allowedBySlot;
  const reuseRules = new Map(profile.reuseTargets.map((rule) => [rule.slotId, new Set(rule.allowedTargetSlotIds)]));
  for (const closure of graph.reuseClosures) {
    closeOnce(closure.slotId, closed, errors);
    if (!allowed[closure.slotId]?.includes("reuse") || !nodeMap.has(closure.targetSlotId) || !reuseRules.get(closure.slotId)?.has(closure.targetSlotId)) errors.push(`invalid reuse closure: ${closure.slotId}`);
  }
  for (const [kind, closures] of [["silent", graph.silentClosures], ["unsupported", graph.unsupportedClosures]]) {
    for (const closure of closures) {
      closeOnce(closure.slotId, closed, errors);
      if (!allowed[closure.slotId]?.includes(kind)) errors.push(`forbidden ${kind} closure: ${closure.slotId}`);
    }
  }
  if (closed.size !== profile.requiredSlots.length || profile.requiredSlots.some((slot) => !closed.has(slot))) errors.push("required profile is not explicitly closed exactly once");

  const incoming = new Map(graph.nodes.map(({ slotId }) => [slotId, 0]));
  const adjacency = new Map(graph.nodes.map(({ slotId }) => [slotId, []]));
  const edgeIds = new Set();
  for (const edge of graph.primaryEdges) {
    if (edgeIds.has(edge.edgeId) || edge.fromSlot === edge.toSlot || !nodeMap.has(edge.fromSlot) || !nodeMap.has(edge.toSlot)) {
      errors.push(`invalid primary edge: ${edge.edgeId}`);
      continue;
    }
    edgeIds.add(edge.edgeId);
    incoming.set(edge.toSlot, incoming.get(edge.toSlot) + 1);
    adjacency.get(edge.fromSlot).push(edge.toSlot);
    if (nodeMap.get(edge.fromSlot).scoreFamilyId !== nodeMap.get(edge.toSlot).scoreFamilyId) errors.push(`edge crosses score family: ${edge.edgeId}`);
    validateEdge(edge, slotMap.get(edge.fromSlot), slotMap.get(edge.toSlot), nodeMap.get(edge.toSlot), errors);
  }
  for (const node of graph.nodes) {
    const expected = node.nodeKind === "root" ? 0 : 1;
    if (incoming.get(node.slotId) !== expected) errors.push(`incoming edge count mismatch: ${node.slotId}`);
  }
  const queue = [...incoming].filter(([, degree]) => degree === 0).map(([slot]) => slot);
  let visited = 0;
  while (queue.length) {
    const slot = queue.shift();
    visited += 1;
    for (const child of adjacency.get(slot)) {
      incoming.set(child, incoming.get(child) - 1);
      if (incoming.get(child) === 0) queue.push(child);
    }
  }
  if (visited !== graph.nodes.length) errors.push("theme derivation graph contains a cycle");
  return errors;
}

export function validateActionLibrary(value) {
  const errors = schemaErrors(validators.actionLibrary, value);
  if (errors.length) return errors;
  const identities = value.entries.map((entry) => `${entry.themeId}:${entry.actionId}`);
  if (new Set(identities).size !== identities.length) errors.push("action identity is duplicated");
  return errors;
}

export function validateActionOntologyPolicy(value) {
  const errors = schemaErrors(validators.actionOntologyPolicy, value);
  if (errors.length) return errors;
  const actual = value.forbiddenStandaloneIdentities.map((item) => [
    item.themeId, item.actionId, item.sourceEventId, item.sourcePhaseId,
  ]);
  if (JSON.stringify(actual) !== JSON.stringify(FORBIDDEN_STANDALONE_IDENTITIES)) {
    errors.push("forbidden standalone phase identities drifted");
  }
  const evidence = value.evidencePackages.map(({ packageId, contentSha256, decision }) => [packageId, contentSha256, decision]);
  if (JSON.stringify(evidence) !== JSON.stringify(ONTOLOGY_POLICY_EVIDENCE)) {
    errors.push("ontology policy evidence package binding drifted");
  }
  const required = value.ontologyRequiredStandaloneIdentities.map((item) => [
    item.themeId, item.actionId, item.ontologyId, item.ontologyRecordSha256,
  ]);
  if (JSON.stringify(required) !== JSON.stringify(ONTOLOGY_REQUIRED_IDENTITIES)) {
    errors.push("ontology-required standalone identities drifted");
  }
  return errors;
}

export function validateActionOntologyRecord(value, policy) {
  const errors = schemaErrors(validators.actionOntologyRecord, value);
  if (!policy) {
    errors.push("action ontology policy is required");
    return errors;
  }
  errors.push(...validateActionOntologyPolicy(policy).map((error) => `policy: ${error}`));
  if (errors.length) return errors;

  const expectedOntologyId = `action_ontology_${value.themeId}_${value.actionId}_v1`;
  if (value.ontologyId !== expectedOntologyId) errors.push("action ontology identity does not bind theme and action");
  if (!policy.registeredThemeIds.includes(value.themeId)) errors.push("action ontology theme is not registered");
  if (policy.forbiddenStandaloneIdentities.some(({ themeId, actionId }) => (
    themeId === value.themeId && actionId === value.actionId
  ))) errors.push("known internal event phase cannot become a standalone action");

  const coreTexts = [
    value.observableTrigger, value.precondition, value.causalStateTransition,
    value.completedOutcome, value.standaloneMeaning,
  ].map(normalizeText);
  if (new Set(coreTexts).size !== coreTexts.length) errors.push("action ontology core meanings are duplicated");
  const audibleRoles = [
    value.audibleStructure.onsetRole,
    value.audibleStructure.bodyRole,
    value.audibleStructure.closureRole,
  ].map(normalizeText);
  if (new Set(audibleRoles).size !== audibleRoles.length) errors.push("audible onset/body/closure roles are duplicated");

  const useCaseIds = value.scheduling.useCases.map(({ eventId }) => eventId);
  if (new Set(useCaseIds).size !== useCaseIds.length) errors.push("scheduling use case event identity is duplicated");
  if (useCaseIds.some((eventId) => !value.reuseScope.allowedEventIds.includes(eventId))) {
    errors.push("scheduling use case is outside the allowed reuse scope");
  }
  if (value.reuseScope.allowedEventIds.some((eventId) => value.reuseScope.forbiddenEventIds.includes(eventId))) {
    errors.push("allowed and forbidden reuse scopes overlap");
  }

  const anchorIds = value.anchorContrasts.map(({ anchorEventId }) => anchorEventId);
  if (new Set(anchorIds).size !== anchorIds.length) errors.push("anchor contrast identity is duplicated");
  for (const contrast of value.anchorContrasts) {
    if (!value.reuseScope.forbiddenEventIds.includes(contrast.anchorEventId)) {
      errors.push(`anchor is not excluded from reuse scope: ${contrast.anchorEventId}`);
    }
    if (contrast.forbiddenPhaseIds.includes(value.actionId)) {
      errors.push(`action identity reuses a forbidden parent phase: ${contrast.anchorEventId}`);
    }
  }

  const requiredKinds = value.evidenceRequirements.requiredKinds;
  const evidenceKinds = value.evidenceRequirements.evidenceRefs.map(({ kind }) => kind);
  if (new Set(evidenceKinds).size !== evidenceKinds.length
      || requiredKinds.length !== evidenceKinds.length
      || requiredKinds.some((kind) => !evidenceKinds.includes(kind))) {
    errors.push("action ontology evidence does not exactly cover required kinds");
  }
  return errors;
}

export function validateActionEvidence(value, { verifyProjectSources = true } = {}) {
  const errors = schemaErrors(validators.actionEvidence, value);
  if (errors.length) return errors;
  const expectedId = `action_evidence_${value.themeId}_${value.actionId}_${value.kind}_v1`;
  if (value.evidenceId !== expectedId) errors.push("action evidence identity does not bind theme, action, and kind");
  const sourceIdentities = value.sources.map(({ locator, symbol }) => `${locator}:${symbol ?? ""}`);
  if (new Set(sourceIdentities).size !== sourceIdentities.length) errors.push("action evidence source identity is duplicated");
  for (const source of value.sources) {
    if (source.sourceType === "project_source") {
      if (source.sourceContentSha256 === null) {
        errors.push(`project source hash is missing: ${source.locator}`);
      } else if (verifyProjectSources) {
        let actual;
        try {
          actual = createHash("sha256").update(readFileSync(resolve(root, source.locator))).digest("hex");
        } catch {
          errors.push(`project source cannot be read: ${source.locator}`);
          continue;
        }
        if (actual !== source.sourceContentSha256) errors.push(`project source hash drifted: ${source.locator}`);
      }
    } else if (source.sourceContentSha256 !== null) {
      errors.push(`official guidance must not claim an unarchived page-content hash: ${source.locator}`);
    }
  }
  return errors;
}

export function validateActionOntologyEvidenceClosure(value, policy, evidenceDocuments, options = {}) {
  const errors = validateActionOntologyRecord(value, policy);
  if (!Array.isArray(evidenceDocuments)) {
    errors.push("action evidence documents are required");
    return errors;
  }
  for (const evidence of evidenceDocuments) {
    errors.push(...validateActionEvidence(evidence, options).map((error) => `evidence: ${error}`));
  }
  if (errors.length) return errors;
  if (evidenceDocuments.length !== value.evidenceRequirements.evidenceRefs.length) {
    errors.push("action evidence document count does not close ontology references");
    return errors;
  }
  const evidenceByKind = new Map();
  for (const evidence of evidenceDocuments) {
    if (evidence.themeId !== value.themeId || evidence.actionId !== value.actionId || evidenceByKind.has(evidence.kind)) {
      errors.push("action evidence theme, action, or kind binding is invalid");
      continue;
    }
    evidenceByKind.set(evidence.kind, evidence);
  }
  for (const reference of value.evidenceRequirements.evidenceRefs) {
    const evidence = evidenceByKind.get(reference.kind);
    if (!evidence || sha256Canonical(evidence) !== reference.evidenceSha256) {
      errors.push(`action evidence canonical hash binding drifted: ${reference.kind}`);
    }
  }
  return errors;
}

export function validateActionOntologyCandidateScore(value, policy, candidateScore, anchorScores) {
  const errors = [
    ...validateActionOntologyRecord(value, policy),
    ...schemaErrors(validators.eventScore, candidateScore).map((error) => `candidate score: ${error}`),
  ];
  if (!Array.isArray(anchorScores) || anchorScores.length === 0) {
    errors.push("at least one exact anchor score is required");
    return errors;
  }
  for (const anchor of anchorScores) {
    errors.push(...schemaErrors(validators.eventScore, anchor).map((error) => `anchor score: ${error}`));
  }
  if (errors.length) return errors;
  if (candidateScore.theme_id !== value.themeId || candidateScore.event_id !== value.actionId) {
    errors.push("candidate score does not bind the ontology theme/action identity");
  }
  if (!value.anchorContrasts.some(({ anchorEventId }) => anchorEventId === candidateScore.anchor_event_id)) {
    errors.push("candidate score anchor is outside the ontology contrast set");
  }
  for (const contrast of value.anchorContrasts) {
    const anchor = anchorScores.find((score) => score.event_id === contrast.anchorEventId
      && sha256Canonical(score) === contrast.anchorScoreSha256);
    if (!anchor || anchor.theme_id !== value.themeId) {
      errors.push(`exact anchor score binding is missing: ${contrast.anchorEventId}`);
      continue;
    }
    const forbidden = anchor.phases.filter(({ phase_id: phaseId }) => contrast.forbiddenPhaseIds.includes(phaseId));
    if (forbidden.length !== contrast.forbiddenPhaseIds.length) {
      errors.push(`forbidden anchor phase binding is incomplete: ${contrast.anchorEventId}`);
      continue;
    }
    for (const candidatePhase of candidateScore.phases) {
      if (forbidden.some((anchorPhase) => isNearParentPhase(candidatePhase, anchorPhase))) {
        errors.push(`candidate score near-recreates a forbidden parent phase: ${contrast.anchorEventId}`);
      }
    }
  }
  return errors;
}

export function validateEventSlotReviewBinding(value) {
  return schemaErrors(validators.eventSlotReviewBinding, value);
}

export function validateCatalogReviewTarget(value, binding) {
  const errors = schemaErrors(validators.catalogReviewTarget, value);
  if (!binding) {
    errors.push("registered event-slot review binding is required");
    return errors;
  }
  errors.push(...validateEventSlotReviewBinding(binding).map((error) => `binding: ${error}`));
  if (errors.length) return errors;
  const expected = {
    bindingId: binding.bindingId,
    bindingSha256: sha256Canonical(binding),
    approvalManifestId: binding.approvalManifestId,
    catalogId: binding.catalogId,
    catalogVersion: binding.catalogVersion,
    requiredProfileId: binding.requiredProfileId,
    slotId: binding.slotId,
    themeId: binding.themeId,
    candidateEventId: binding.candidateEventId,
    candidateScoreSha256: binding.candidateScoreSha256,
    actionOntologyId: binding.actionOntologyId,
    actionOntologySha256: binding.actionOntologySha256,
  };
  for (const [field, expectedValue] of Object.entries(expected)) {
    if (value[field] !== expectedValue) errors.push(`catalog review target binding drifted at ${field}`);
  }
  const allowedStyle = value.themeId === "clean_digital" ? "crystal_tech--balanced"
    : value.themeId === "dry_tactile" ? "mechanical_tactile--balanced" : null;
  if (value.styleId !== allowedStyle) errors.push("catalog review target style is not authorized for theme");
  return errors;
}

export function validateCatalogCandidateReviewPack(value, binding) {
  const errors = schemaErrors(validators.catalogCandidateReviewPack, value);
  if (errors.length) return errors;
  errors.push(...validateCatalogReviewTarget(value.catalogTarget, binding).map((error) => `target: ${error}`));
  if (errors.length) return errors;
  const item = value.items[0];
  if (value.themeId !== value.catalogTarget.themeId
      || item.candidateEventId !== value.catalogTarget.candidateEventId
      || item.candidateScoreSha256 !== value.catalogTarget.candidateScoreSha256) {
    errors.push("catalog review pack candidate does not close to target");
  }
  const content = {
    contract: value.contract,
    themeId: value.themeId,
    anchorEventId: value.anchorEventId,
    catalogTarget: value.catalogTarget,
    productionReachable: value.productionReachable,
    items: value.items,
  };
  const expectedHash = sha256Canonical(content);
  if (value.packageSha256 !== expectedHash
      || value.packageId !== `system_catalog_review_${expectedHash.slice(0, 16)}`) {
    errors.push("catalog review pack package identity drifted");
  }
  return errors;
}

export function validateCatalogCandidateHumanReview(value, pack, binding) {
  const errors = schemaErrors(validators.catalogCandidateHumanReview, value);
  if (!pack) {
    errors.push("catalog review pack is required");
    return errors;
  }
  errors.push(...validateCatalogCandidateReviewPack(pack, binding).map((error) => `pack: ${error}`));
  if (errors.length) return errors;
  const item = pack.items[0];
  for (const [field, expected] of Object.entries({
    packageId: pack.packageId,
    packageSha256: pack.packageSha256,
    slotId: item.slotId,
    candidateScoreSha256: item.candidateScoreSha256,
    candidateWavSha256: item.candidateWavSha256,
    preflightReceiptSha256: item.preflightReceiptSha256,
  })) {
    if (value[field] !== expected) errors.push(`catalog human review binding drifted at ${field}`);
  }
  if (JSON.stringify(value.catalogTarget) !== JSON.stringify(pack.catalogTarget)) {
    errors.push("catalog human review target binding drifted");
  }
  return errors;
}

export function validateEventScore(value) {
  return schemaErrors(validators.eventScore, value);
}

export function validateRootAnchorBrief(value) {
  const errors = schemaErrors(validators.rootAnchorBrief, value);
  if (errors.length) return errors;
  const { minimum, target, maximum } = value.durationMs;
  if (!(minimum <= target && target <= maximum)) errors.push("root anchor duration range is not ordered");
  if (value.causalPhases.length < 1 || value.causalPhases.length > 2) errors.push("bounded root anchor must use one or two causal phases");
  return errors;
}

export function validateRootAnchorBinding(value, brief, score) {
  const errors = schemaErrors(validators.rootAnchorBinding, value);
  if (errors.length) return errors;
  errors.push(...validateRootAnchorBrief(brief).map((error) => `brief: ${error}`));
  errors.push(...validateEventScore(score).map((error) => `score: ${error}`));
  if (errors.length) return errors;
  const registration = ROOT_ANCHOR_REGISTRY.get(value.bindingId);
  if (!registration) {
    errors.push("root anchor binding is not registered");
    return errors;
  }
  const briefBytes = readFileSync(resolve(root, registration.briefPath));
  if (value.briefSha256 !== createHash("sha256").update(briefBytes).digest("hex")) errors.push("root anchor brief byte hash drifted");
  if (value.scoreSha256 !== sha256Canonical(score)) errors.push("root anchor score canonical hash drifted");
  if (score.anchor_event_id !== score.event_id || score.declared_topology_change_dimensions.length !== 0) errors.push("root anchor score borrows a comparator");
  if (brief.causalPhases.length !== score.phases.length) {
    errors.push("root anchor brief/score causal phase denominator drifted");
  }
  const activeStartMs = Math.min(...score.phases.map(({ start_ms: startMs }) => startMs));
  const activeEndMs = Math.max(...score.phases.map(({ start_ms: startMs, duration_ms: durationMs }) => (
    startMs + durationMs
  )));
  const activeSpanMs = activeEndMs - activeStartMs;
  if (activeSpanMs < brief.durationMs.minimum || activeSpanMs > brief.durationMs.maximum) {
    errors.push("root anchor score active span falls outside brief duration range");
  }
  for (const [field, expected] of Object.entries({
    themeId: brief.themeId,
    eventId: brief.eventId,
    slotId: brief.slotId,
    briefId: brief.briefId,
  })) {
    if (value[field] !== expected) errors.push(`root anchor binding drifted at ${field}`);
  }
  for (const [field, expected] of Object.entries(registration)) {
    if (field !== "briefPath" && value[field] !== expected) errors.push(`root anchor registration drifted at ${field}`);
  }
  if (score.theme_id !== value.themeId || score.event_id !== value.eventId) errors.push("root anchor score identity does not close to binding");
  return errors;
}

export function validateRootAnchorPreflight(value) {
  return schemaErrors(validators.rootAnchorPreflight, value);
}

export function validateRootAnchorTarget(value, binding, brief, score) {
  const errors = schemaErrors(validators.rootAnchorTarget, value);
  errors.push(...validateRootAnchorBinding(binding, brief, score).map((error) => `binding: ${error}`));
  if (errors.length) return errors;
  const expected = {
    contract: "timbre_system_interaction_root_anchor_review_target_v1",
    bindingId: binding.bindingId,
    bindingSha256: sha256Canonical(binding),
    approvalManifestId: binding.approvalManifestId,
    catalogId: binding.catalogId,
    catalogVersion: binding.catalogVersion,
    requiredProfileId: binding.requiredProfileId,
    slotId: binding.slotId,
    themeId: binding.themeId,
    eventId: binding.eventId,
    scoreSha256: binding.scoreSha256,
    briefId: binding.briefId,
    briefSha256: binding.briefSha256,
    styleId: binding.styleId,
  };
  if (sha256Canonical(value) !== sha256Canonical(expected)) errors.push("root anchor target is stale or rebound");
  return errors;
}

export function validateRootAnchorReviewPack(value, binding, brief, score) {
  const errors = schemaErrors(validators.rootAnchorPack, value);
  errors.push(...validateRootAnchorTarget(value.rootTarget, binding, brief, score).map((error) => `target: ${error}`));
  if (errors.length) return errors;
  if (value.item.eventId !== value.rootTarget.eventId || value.item.scoreSha256 !== value.rootTarget.scoreSha256) errors.push("root anchor pack item does not close to target");
  const content = {
    contract: value.contract,
    rootTarget: value.rootTarget,
    productionReachable: value.productionReachable,
    item: value.item,
  };
  const expectedHash = sha256Canonical(content);
  if (value.packageSha256 !== expectedHash || value.packageId !== `system_root_review_${expectedHash.slice(0, 16)}`) errors.push("root anchor package identity drifted");
  return errors;
}

export function validateRootAnchorHumanReview(value, pack, binding, brief, score) {
  const errors = schemaErrors(validators.rootAnchorHumanReview, value);
  errors.push(...validateRootAnchorReviewPack(pack, binding, brief, score).map((error) => `pack: ${error}`));
  if (errors.length) return errors;
  for (const [field, expected] of Object.entries({
    packageId: pack.packageId,
    packageSha256: pack.packageSha256,
    slotId: pack.item.slotId,
    scoreSha256: pack.item.scoreSha256,
    wavSha256: pack.item.wavSha256,
    preflightReceiptSha256: pack.item.preflightReceiptSha256,
  })) {
    if (value[field] !== expected) errors.push(`root anchor human review drifted at ${field}`);
  }
  if (sha256Canonical(value.rootTarget) !== sha256Canonical(pack.rootTarget)) errors.push("root anchor review target rebinding");
  return errors;
}

export function validateRootComparisonReviewPack(
  value,
  { verifyFiles = true, rootPackManifestPaths = {} } = {},
) {
  const errors = schemaErrors(validators.rootComparisonPack, value);
  if (errors.length) return errors;
  const reviewItemIds = value.items.map(({ reviewItemId }) => reviewItemId);
  if (new Set(reviewItemIds).size !== 3) errors.push("root comparison review item ids are not unique");
  for (const [index, item] of value.items.entries()) {
    const expected = ROOT_COMPARISON_EXPECTED_ITEMS[index];
    for (const [field, actual, registered] of [
      ["review item", item.reviewItemId, expected.reviewItemId],
      ["order", item.order, index + 1],
      ["binding", item.rootPack.rootTarget.bindingId, expected.bindingId],
      ["theme", item.rootPack.rootTarget.themeId, expected.themeId],
      ["style", item.rootPack.rootTarget.styleId, expected.styleId],
      ["audio file", item.audioFile, expected.audioFile],
      ["display name", item.displayName, expected.displayName],
    ]) {
      if (actual !== registered) errors.push(`root comparison ${field} order/identity drifted`);
    }
  }
  for (const [field, values] of Object.entries({
    "root package": value.items.map(({ rootPack }) => rootPack.packageSha256),
    "root WAV": value.items.map(({ rootPack }) => rootPack.item.wavSha256),
    "root binding": value.items.map(({ rootPack }) => rootPack.rootTarget.bindingId),
    "root theme": value.items.map(({ rootPack }) => rootPack.rootTarget.themeId),
    "root score": value.items.map(({ rootPack }) => rootPack.item.scoreSha256),
  })) {
    if (new Set(values).size !== 3) errors.push(`root comparison ${field} identities are not unique`);
  }
  const engineSourceSha256s = [];
  for (const item of value.items) {
    const authority = loadRootAnchorAuthority(item.rootPack.rootTarget.bindingId, errors, item.reviewItemId);
    if (authority) {
      engineSourceSha256s.push(authority.score.engine_source_sha256);
      errors.push(...validateRootAnchorReviewPack(
        item.rootPack,
        authority.binding,
        authority.brief,
        authority.score,
      ).map((error) => `${item.reviewItemId} root pack: ${error}`));
    }
    if (verifyFiles) {
      validateRootPackManifestFile(item, rootPackManifestPaths, errors);
    }
  }
  if (engineSourceSha256s.length === 3 && new Set(engineSourceSha256s).size !== 3) {
    errors.push("root comparison engine source identities are not unique");
  }
  const content = {
    contract: value.contract,
    eventId: value.eventId,
    catalogSlotId: value.catalogSlotId,
    productionReachable: value.productionReachable,
    items: value.items,
  };
  const expectedHash = sha256Canonical(content);
  if (value.packageSha256 !== expectedHash
      || value.packageId !== `system_root_comparison_${expectedHash.slice(0, 16)}`) {
    errors.push("root comparison package identity drifted");
  }
  return errors;
}

export function validateRootComparisonHumanReview(
  value,
  pack,
  { verifyFiles = true, rootPackManifestPaths = {} } = {},
) {
  const errors = schemaErrors(validators.rootComparisonHumanReview, value);
  if (!pack) {
    errors.push("root comparison review pack is required");
    return errors;
  }
  errors.push(...validateRootComparisonReviewPack(
    pack,
    { verifyFiles, rootPackManifestPaths },
  ).map((error) => `pack: ${error}`));
  if (errors.length) return errors;
  if (value.packageId !== pack.packageId || value.packageSha256 !== pack.packageSha256) {
    errors.push("root comparison human review package binding drifted");
  }
  const expectedIds = pack.items.map(({ reviewItemId }) => reviewItemId);
  if (value.reviews.some(({ reviewItemId }, index) => reviewItemId !== expectedIds[index])) {
    errors.push("root comparison human review identity/order drifted");
  }
  if (new Set(value.reviews.map(({ rootReview }) => rootReview.reviewId)).size !== 3) {
    errors.push("root comparison nested review ids are not unique");
  }
  for (const [index, review] of value.reviews.entries()) {
    const item = pack.items[index];
    const authority = loadRootAnchorAuthority(item.rootPack.rootTarget.bindingId, errors, item.reviewItemId);
    if (authority) {
      errors.push(...validateRootAnchorHumanReview(
        review.rootReview,
        item.rootPack,
        authority.binding,
        authority.brief,
        authority.score,
      ).map((error) => `${item.reviewItemId} root review: ${error}`));
    }
    if (review.rootReview.reviewerId !== value.reviewerId
        || review.rootReview.reviewedAtUtc !== value.reviewedAtUtc) {
      errors.push(`${item.reviewItemId} nested reviewer/time drifted`);
    }
  }
  const expectedPairs = [
    [expectedIds[0], expectedIds[1]],
    [expectedIds[0], expectedIds[2]],
    [expectedIds[1], expectedIds[2]],
  ];
  if (value.sameFamilyPairs.some(({ left, right }, index) => (
    left !== expectedPairs[index][0] || right !== expectedPairs[index][1]
  ))) {
    errors.push("root comparison same-family pair identity/order drifted");
  }
  return errors;
}

export function validateGateDatasetRegistry(value, { verifyFiles = true } = {}) {
  const errors = schemaErrors(validators.gateRegistry, value);
  if (errors.length) return errors;
  const batchIds = value.knownRegressionSet.map(({ batchId }) => batchId);
  if (new Set(batchIds).size !== 10) errors.push("known regression batches are not unique");
  const regressionHashes = new Set(value.knownRegressionSet.map(({ evidenceSha256 }) => evidenceSha256));
  const calibrationHashes = new Set([
    ...value.calibrationSet.referenceCorpusEntries.map(({ artifactSha256 }) => artifactSha256),
    ...value.calibrationSet.aGradeAnchors.flatMap(({ wavSha256, humanEvidenceSha256 }) => [wavSha256, humanEvidenceSha256]),
  ]);
  if ([...regressionHashes].some((hash) => calibrationHashes.has(hash))) errors.push("regression evidence leaked into calibration identity");
  if (value.gateVersion !== "unfrozen_stage0" || value.sealedHoldout.entries.length !== 0 || value.sealedHoldout.revealAllowed) errors.push("unfrozen gate exposes holdout data");
  if (verifyFiles) {
    for (const item of [
      ...value.knownRegressionSet.map(({ evidencePath: path, evidenceSha256: sha256 }) => ({ path, sha256 })),
      ...value.calibrationSet.aGradeAnchors.flatMap(({ wavPath, wavSha256, humanEvidencePath, humanEvidenceSha256 }) => [
        { path: wavPath, sha256: wavSha256 }, { path: humanEvidencePath, sha256: humanEvidenceSha256 },
      ]),
    ]) {
      const actual = createHash("sha256").update(readFileSync(resolve(root, item.path))).digest("hex");
      if (actual !== item.sha256) errors.push(`gate evidence hash drifted: ${item.path}`);
    }
  }
  return errors;
}

export function validateAtomicActionReview(value) {
  return schemaErrors(validators.atomicActionReview, value);
}

export function validateReferenceCorpusEntry(value) {
  return schemaErrors(validators.referenceCorpusEntry, value);
}

export function validateSealedHoldoutCommitment(value) {
  const errors = schemaErrors(validators.sealedHoldoutCommitment, value);
  if (errors.length) return errors;
  if (value.positiveCount + value.negativeCount !== value.entryCount) errors.push("holdout class counts do not close to entryCount");
  if (!value.encryptedArchiveRelativePath.startsWith(".project-evidence/qualification/system-interaction-holdout/")) {
    errors.push("holdout archive is outside the evidence root");
  }
  return errors;
}

const exactAtomicItems = [
  { order: 1, actionId: "data_register", themeId: "clean_digital", sourceEventId: "data_sync_completed", sourcePhaseId: "data_register", phaseStartFrame: 2304, phaseEndFrame: 9744, sliceStartFrame: 0, sliceEndFrame: 9840 },
  { order: 2, actionId: "checksum_settle", themeId: "clean_digital", sourceEventId: "data_sync_completed", sourcePhaseId: "checksum_settle", phaseStartFrame: 9840, phaseEndFrame: 28320, sliceStartFrame: 9840, sliceEndFrame: 33600 },
  { order: 3, actionId: "muted_contact", themeId: "dry_tactile", sourceEventId: "item_docked", sourcePhaseId: "muted_contact", phaseStartFrame: 2256, phaseEndFrame: 2928, sliceStartFrame: 0, sliceEndFrame: 7680 },
  { order: 4, actionId: "latch_commit", themeId: "dry_tactile", sourceEventId: "item_docked", sourcePhaseId: "latch_commit", phaseStartFrame: 8544, phaseEndFrame: 9216, sliceStartFrame: 7680, sliceEndFrame: 22080 },
];

export function validateAtomicExtractionPlan(value) {
  const errors = schemaErrors(validators.atomicExtractionPlan, value);
  if (errors.length) return errors;
  for (const [index, expected] of exactAtomicItems.entries()) {
    const item = value.items[index];
    for (const [key, expectedValue] of Object.entries(expected)) {
      if (item[key] !== expectedValue) errors.push(`atomic extraction item ${index + 1} drifted at ${key}`);
    }
    if (!(item.sliceStartFrame <= item.phaseStartFrame && item.phaseEndFrame <= item.sliceEndFrame)) {
      errors.push(`atomic extraction item ${index + 1} does not contain its source phase`);
    }
  }
  return errors;
}

export function validateAtomicReviewPack(value, { verifyFiles = true } = {}) {
  const errors = schemaErrors(validators.atomicReviewPack, value);
  if (errors.length) return errors;
  const content = structuredClone(value);
  delete content.contentSha256;
  if (sha256Canonical(content) !== value.contentSha256) errors.push("atomic review pack content hash drifted");
  if (value.items.map(({ actionId }) => actionId).join(",") !== exactAtomicItems.map(({ actionId }) => actionId).join(",")) {
    errors.push("atomic review pack action order drifted");
  }
  if (verifyFiles) {
    for (const item of value.items) {
      for (const [pathKey, hashKey] of [["sourceFullWav", "sourceFullWavSha256"], ["excerptWav", "excerptWavSha256"], ["technicalAuditReceipt", "technicalAuditReceiptSha256"]]) {
        const actual = createHash("sha256").update(readFileSync(resolve(root, item[pathKey]))).digest("hex");
        if (actual !== item[hashKey]) errors.push(`atomic review evidence hash drifted: ${item[pathKey]}`);
      }
    }
  }
  return errors;
}

export function validateAtomicCandidateReviewPack(value, { verifyFiles = true } = {}) {
  const errors = schemaErrors(validators.atomicCandidateReviewPack, value);
  if (errors.length) return errors;
  const content = structuredClone(value);
  delete content.packageId;
  delete content.contentSha256;
  const actualContentSha256 = sha256Canonical(content);
  if (actualContentSha256 !== value.contentSha256) errors.push("atomic candidate review pack content hash drifted");
  if (value.packageId !== `system_interaction_atomic_candidate_${value.contentSha256.slice(0, 16)}`) {
    errors.push("atomic candidate review package identity drifted");
  }
  const expectedActions = ["data_register", "checksum_settle", "muted_contact", "latch_commit"];
  if (value.items.map(({ actionId }) => actionId).join(",") !== expectedActions.join(",")) {
    errors.push("atomic candidate action order drifted");
  }
  if (new Set(value.items.map(({ candidateWavSha256 }) => candidateWavSha256)).size !== 4) {
    errors.push("atomic candidate WAV hashes are duplicated; hash uniqueness would still not prove independence");
  }
  if (!verifyFiles) return errors;
  const sourceActual = createHash("sha256")
    .update(readFileSync(resolve(root, "crates/application/src/system_interaction_atomic_action_renderer.rs")))
    .digest("hex");
  if (sourceActual !== value.engineSourceSha256) errors.push("atomic candidate engine source hash drifted");
  for (const item of value.items) {
    const wavActual = createHash("sha256").update(readFileSync(resolve(root, item.candidateWav))).digest("hex");
    if (wavActual !== item.candidateWavSha256) errors.push(`atomic candidate WAV hash drifted: ${item.actionId}`);
    const score = readJson(item.eventScore);
    if (sha256Canonical(score) !== item.eventScoreSha256) errors.push(`atomic candidate score hash drifted: ${item.actionId}`);
    const receipt = readJson(item.machinePreflightReceipt);
    if (sha256Canonical(receipt) !== item.machinePreflightReceiptSha256) errors.push(`atomic candidate receipt hash drifted: ${item.actionId}`);
    if (!receipt.passed || !receipt.review_pack_allowed || !receipt.causal_phase_legibility_passed || !receipt.causal_radiation_passed) {
      errors.push(`atomic candidate machine authority is not closed: ${item.actionId}`);
    }
    if (receipt.candidate_event_id !== item.candidateEventId || receipt.candidate_score_sha256 !== item.eventScoreSha256 || receipt.candidate_wav_sha256 !== item.candidateWavSha256) {
      errors.push(`atomic candidate receipt binding drifted: ${item.actionId}`);
    }
  }
  return errors;
}

export function validateAtomicReviewSubmission(value, pack) {
  const errors = schemaErrors(validators.atomicReviewSubmission, value);
  if (errors.length || !pack) return errors;
  if (value.packageId !== pack.packageId || value.packageContentSha256 !== pack.contentSha256) errors.push("atomic review submission package binding drifted");
  if (value.decisions.map(({ actionId }) => actionId).join(",") !== pack.items.map(({ actionId }) => actionId).join(",")) errors.push("atomic review submission action order drifted");
  return errors;
}

export function validateAtomicTechnicalReceipt(value) {
  const errors = schemaErrors(validators.atomicTechnicalReceipt, value);
  if (errors.length) return errors;
  if (value.outputFrameCount !== value.sliceEndFrame - value.sliceStartFrame) errors.push("atomic receipt frame count does not close to slice bounds");
  return errors;
}

export function sha256Canonical(value) {
  return createHash("sha256").update(canonicalize(value), "utf8").digest("hex");
}

function loadRootAnchorAuthority(bindingId, errors, reviewItemId) {
  const paths = ROOT_ANCHOR_AUTHORITY_PATHS.get(bindingId);
  if (!paths) {
    errors.push(`${reviewItemId} root anchor authority is not registered`);
    return null;
  }
  try {
    return {
      binding: readJson(paths.bindingPath),
      brief: readJson(paths.briefPath),
      score: readJson(paths.scorePath),
    };
  } catch (error) {
    errors.push(`${reviewItemId} root anchor authority could not be read: ${error.message}`);
    return null;
  }
}

function validateRootPackManifestFile(item, rootPackManifestPaths, errors) {
  const manifestPath = rootPackManifestPaths instanceof Map
    ? rootPackManifestPaths.get(item.reviewItemId)
    : rootPackManifestPaths?.[item.reviewItemId];
  if (typeof manifestPath !== "string" || manifestPath.length === 0) {
    errors.push(`${item.reviewItemId} root pack manifest path is required`);
    return;
  }
  try {
    const bytes = readFileSync(resolve(root, manifestPath));
    const actualSha256 = createHash("sha256").update(bytes).digest("hex");
    if (actualSha256 !== item.rootPackManifestSha256) {
      errors.push(`${item.reviewItemId} root pack manifest byte hash drifted`);
    }
    const decoded = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes));
    if (sha256Canonical(decoded) !== sha256Canonical(item.rootPack)) {
      errors.push(`${item.reviewItemId} embedded root pack differs from its manifest file`);
    }
  } catch (error) {
    errors.push(`${item.reviewItemId} root pack manifest could not be verified: ${error.message}`);
  }
}

function validateEdge(edge, parent, child, childNode, errors) {
  const dimensions = ["directionPolarity", "finality", "reversibility", "valence", "playbackLifecycle", "weight", "urgency"];
  const actual = new Set(dimensions.filter((dimension) => parent.attributes[dimension] !== child.attributes[dimension]));
  if (parent.attributes.directionAxis !== child.attributes.directionAxis) actual.add("directionAxis");
  const declared = new Set(edge.semanticOperations.map(({ dimension }) => dimension));
  if (declared.size !== edge.semanticOperations.length || actual.size !== declared.size || [...actual].some((dimension) => !declared.has(dimension))) errors.push(`semantic difference mismatch: ${edge.edgeId}`);
  for (const operation of edge.semanticOperations) {
    if (parent.attributes[operation.dimension] !== operation.fromValue || child.attributes[operation.dimension] !== operation.toValue || operation.fromValue === operation.toValue) errors.push(`semantic operation binding mismatch: ${edge.edgeId}`);
  }
  const cueDimensions = Object.keys(edge.audibleCueBindings);
  if (cueDimensions.length !== declared.size || cueDimensions.some((dimension) => !declared.has(dimension))) errors.push(`audible cue coverage mismatch: ${edge.edgeId}`);
  const kinds = edge.semanticOperations.map((operation) => operationKind(operation, parent, child));
  if (kinds.includes(null)) errors.push(`operation has no legal relation kind: ${edge.edgeId}`);
  if (edge.primaryRelationKind === "compound") {
    if (kinds.length < 2 || kinds.length > 3 || kinds.every((kind) => kind === kinds[0])) errors.push(`compound is reducible or malformed: ${edge.edgeId}`);
  } else if (kinds.length !== 1 || kinds[0] !== edge.primaryRelationKind) {
    errors.push(`relation truth table mismatch: ${edge.edgeId}`);
  }
  if (child.attributes.playbackLifecycle === "loop_with_lifecycle" && childNode.lifecycleContractSha256 === null) errors.push(`loop target lacks lifecycle contract: ${edge.edgeId}`);
}

function operationKind(operation, parent, child) {
  if (operation.dimension === "directionPolarity" && parent.attributes.directionAxis === child.attributes.directionAxis && parent.attributes.directionAxis !== "none" && new Set([operation.fromValue, operation.toValue]).size === 2 && [operation.fromValue, operation.toValue].every((value) => value === "positive" || value === "negative")) return "mirror";
  if (operation.dimension === "weight") return adjacent(["w1_feather", "w2_light", "w3_committed", "w4_heavy"], operation.fromValue, operation.toValue) ? "ordinal_scale" : null;
  if (operation.dimension === "urgency") return adjacent(["u0_ambient", "u1_informative", "u2_attention", "u3_immediate"], operation.fromValue, operation.toValue) ? "ordinal_scale" : null;
  if (["finality", "reversibility", "valence"].includes(operation.dimension)) return "state_transition";
  if (operation.dimension === "playbackLifecycle") return "lifecycle_transition";
  return null;
}

function adjacent(values, from, to) {
  return Math.abs(values.indexOf(from) - values.indexOf(to)) === 1 && values.includes(from) && values.includes(to);
}

function closeOnce(slot, closed, errors) {
  if (closed.has(slot)) errors.push(`slot is closed more than once: ${slot}`);
  closed.add(slot);
}

function schemaErrors(validator, value) {
  return validator(value) ? [] : validator.errors.map((error) => `${error.instancePath || "/"} ${error.message}`);
}

function canonicalize(value) {
  if (value === null || typeof value !== "object") return JSON.stringify(value);
  if (Array.isArray(value)) return `[${value.map(canonicalize).join(",")}]`;
  return `{${Object.keys(value).sort().map((key) => `${JSON.stringify(key)}:${canonicalize(value[key])}`).join(",")}}`;
}

function normalizeText(value) {
  return value.trim().replaceAll(/\s+/gu, " ");
}

function isNearParentPhase(candidate, anchor) {
  const durationTolerance = Math.max(20, Math.ceil(anchor.duration_ms * 0.1));
  return candidate.source_kind === anchor.source_kind
    && candidate.source_role === anchor.source_role
    && candidate.entry_behavior === anchor.entry_behavior
    && candidate.material_motion === anchor.material_motion
    && candidate.state_model_id === anchor.state_model_id
    && Math.abs(candidate.duration_ms - anchor.duration_ms) <= durationTolerance
    && Math.abs(candidate.noise_weight_milli - anchor.noise_weight_milli) <= 50;
}
