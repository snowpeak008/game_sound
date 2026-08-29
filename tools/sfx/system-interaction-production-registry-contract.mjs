import { createHash } from "node:crypto";

export function validateSystemInteractionProductionRegistry(validateSchema, registry) {
  const errors = [];
  if (!validateSchema(registry)) {
    errors.push(...(validateSchema.errors ?? []).map((error) => `${error.instancePath || "/"} ${error.message}`));
    return { valid: false, errors };
  }
  const identities = new Set();
  let legacyCount = 0;
  let scoreCount = 0;
  for (const cell of registry.cells) {
    const identity = `${cell.event_id}\u0000${cell.style_id}`;
    if (identities.has(identity)) errors.push(`duplicate production cell ${cell.event_id}:${cell.style_id}`);
    identities.add(identity);
    if (cell.binding_kind === "legacy_exact_human_audio") {
      legacyCount += 1;
      continue;
    }
    scoreCount += 1;
    const lineage = cell.reviewed_lineage;
    if (!lineage) continue;
    errors.push(...validateReviewedLineage(lineage).map((error) => `${cell.event_id}:${cell.style_id} ${error}`));
    if (lineage.productionTarget.eventId !== cell.event_id || lineage.productionTarget.styleId !== cell.style_id) errors.push(`event-score target mismatch ${cell.event_id}:${cell.style_id}`);
    if (lineage.mediaSha256 !== cell.production_wav_sha256) errors.push(`event-score WAV mismatch ${cell.event_id}:${cell.style_id}`);
    if (lineage.candidateScoreSha256 !== cell.event_score_sha256) errors.push(`event-score identity mismatch ${cell.event_id}:${cell.style_id}`);
    if (lineage.humanReviewSha256 !== cell.human_evidence_sha256) errors.push(`human evidence mismatch ${cell.event_id}:${cell.style_id}`);
  }
  if (legacyCount !== registry.legacy_exact_cell_count) errors.push("legacy_exact_cell_count is untruthful");
  if (scoreCount !== registry.event_score_cell_count) errors.push("event_score_cell_count is untruthful");
  if (legacyCount + scoreCount !== registry.cells.length) errors.push("production binding counts do not close");
  return { valid: errors.length === 0, errors };
}

export function validateSystemInteractionProductionRevisionProposal(validateSchema, proposal, registry) {
  const errors = [];
  if (!validateSchema(proposal)) {
    errors.push(...(validateSchema.errors ?? []).map((error) => `${error.instancePath || "/"} ${error.message}`));
    return { valid: false, errors };
  }
  const current = registry.cells.find(({ event_id, style_id }) => event_id === proposal.target.eventId && style_id === proposal.target.styleId);
  if (!current) errors.push("proposal target is absent from current registry");
  if (current && (
    proposal.currentCell.eventId !== current.event_id
    || proposal.currentCell.styleId !== current.style_id
    || proposal.currentCell.rendererFamilyId !== current.renderer_family_id
    || proposal.currentCell.productionWavSha256 !== current.production_wav_sha256
    || proposal.currentCell.humanEvidenceSha256 !== current.human_evidence_sha256
    || proposal.currentCell.bindingKind !== current.binding_kind
    || proposal.currentCell.eventScoreSha256 !== current.event_score_sha256
  )) errors.push("proposal current cell is stale");
  if (proposal.reviewedAssetId !== proposal.reviewedLineage.assetId) errors.push("proposal asset identity mismatch");
  errors.push(...validateReviewedLineage(proposal.reviewedLineage).map((error) => `proposal ${error}`));
  if (proposal.reviewedLineage.productionTarget.eventId !== proposal.target.eventId || proposal.reviewedLineage.productionTarget.styleId !== proposal.target.styleId) errors.push("proposal reviewed target mismatch");
  const content = {
    contract: proposal.contract,
    baseRegistrySha256: proposal.baseRegistrySha256,
    operation: proposal.operation,
    target: proposal.target,
    currentCell: proposal.currentCell,
    reviewedAssetId: proposal.reviewedAssetId,
    reviewedLineage: proposal.reviewedLineage,
    automaticApplyAllowed: proposal.automaticApplyAllowed,
    sourceControlCheckInRequired: proposal.sourceControlCheckInRequired,
    themeQualificationGranted: proposal.themeQualificationGranted,
  };
  const expectedSha256 = sha256Canonical(content);
  if (proposal.proposalSha256 !== expectedSha256) errors.push("proposal SHA-256 drifted");
  if (proposal.proposalId !== `system_registry_revision_${expectedSha256.slice(0, 16)}`) errors.push("proposal ID drifted");
  return { valid: errors.length === 0, errors };
}

function validateReviewedLineage(lineage) {
  const errors = [];
  if (lineage.anchorScore.theme_id !== lineage.themeId
    || lineage.anchorScore.event_id !== lineage.anchorEventId) errors.push("anchor score identity drifted");
  if (sha256Canonical(lineage.anchorScore) !== lineage.anchorScoreSha256) errors.push("anchor score SHA-256 drifted");
  if (lineage.candidateScore.theme_id !== lineage.themeId
    || lineage.candidateScore.event_id !== lineage.candidateEventId
    || lineage.candidateScore.anchor_event_id !== lineage.anchorEventId
    || lineage.candidateScore.engine_source_sha256 !== lineage.engineSourceSha256) errors.push("candidate score identity drifted");
  if (sha256Canonical(lineage.candidateScore) !== lineage.candidateScoreSha256) errors.push("candidate score SHA-256 drifted");
  const preflight = lineage.preflightReceipt;
  if (!preflight.passed || !preflight.review_pack_allowed || preflight.error_codes.length !== 0
    || preflight.theme_id !== lineage.themeId
    || preflight.anchor_event_id !== lineage.anchorEventId
    || preflight.candidate_event_id !== lineage.candidateEventId
    || preflight.anchor_score_sha256 !== lineage.anchorScoreSha256
    || preflight.candidate_score_sha256 !== lineage.candidateScoreSha256
    || preflight.engine_source_sha256 !== lineage.engineSourceSha256
    || preflight.candidate_wav_sha256 !== lineage.mediaSha256) errors.push("preflight binding drifted");
  if (sha256Canonical(preflight) !== lineage.preflightReceiptSha256) errors.push("preflight SHA-256 drifted");
  const manifest = lineage.reviewPackManifest;
  const manifestContent = {
    contract: manifest.contract,
    themeId: manifest.themeId,
    anchorEventId: manifest.anchorEventId,
    productionTarget: manifest.productionTarget,
    productionReachable: manifest.productionReachable,
    items: manifest.items,
  };
  const manifestSha256 = sha256Canonical(manifestContent);
  if (manifest.themeId !== lineage.themeId || manifest.anchorEventId !== lineage.anchorEventId
    || manifest.productionReachable
    || manifest.productionTarget.eventId !== lineage.productionTarget.eventId
    || manifest.productionTarget.styleId !== lineage.productionTarget.styleId
    || manifest.packageSha256 !== manifestSha256
    || manifest.packageId !== `system_review_${manifestSha256.slice(0, 16)}`
    || lineage.reviewPackSha256 !== manifestSha256) errors.push("review pack identity drifted");
  const review = lineage.humanReview;
  const item = manifest.items.find(({ slotId }) => slotId === review.slotId);
  if (!item || review.packageId !== manifest.packageId || review.packageSha256 !== manifest.packageSha256
    || review.productionTarget.eventId !== lineage.productionTarget.eventId
    || review.productionTarget.styleId !== lineage.productionTarget.styleId
    || review.candidateScoreSha256 !== lineage.candidateScoreSha256
    || review.candidateWavSha256 !== lineage.mediaSha256
    || review.preflightReceiptSha256 !== lineage.preflightReceiptSha256
    || item.candidateEventId !== lineage.candidateEventId
    || item.candidateScoreSha256 !== lineage.candidateScoreSha256
    || item.candidateWavSha256 !== lineage.mediaSha256
    || item.preflightReceiptSha256 !== lineage.preflightReceiptSha256) errors.push("human review binding drifted");
  if (sha256Canonical(review) !== lineage.humanReviewSha256) errors.push("human review SHA-256 drifted");
  return errors;
}

export function sha256Canonical(value) {
  return createHash("sha256").update(canonicalize(value), "utf8").digest("hex");
}

function canonicalize(value) {
  if (value === null || typeof value !== "object") return JSON.stringify(value);
  if (Array.isArray(value)) return `[${value.map(canonicalize).join(",")}]`;
  return `{${Object.keys(value).sort().map((key) => `${JSON.stringify(key)}:${canonicalize(value[key])}`).join(",")}}`;
}
