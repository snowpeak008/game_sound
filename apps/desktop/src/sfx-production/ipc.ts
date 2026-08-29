import { invoke } from "@tauri-apps/api/core";
import type { SfxProductionBatchReceiptV1, SfxProductionRequestV1, SfxProductionRouteOverviewV1, SfxStageAPreparationV1 } from "./contracts";
import type { SystemInteractionCandidateDevelopmentOverviewV1, SystemInteractionCandidateHumanReviewV1, SystemInteractionCandidateReviewPackManifestV1, SystemInteractionProductionCellTargetV1, SystemInteractionProductionRegistryRevisionProposalV1, SystemInteractionReviewedCandidateAssetReceiptV1, SystemInteractionTemplateAssetReceiptV1, SystemInteractionTemplateRequestV1, SystemInteractionTemplateResolutionV1 } from "./system-interaction-templates";

export function submitSfxProduction(request: SfxProductionRequestV1): Promise<SfxProductionBatchReceiptV1> {
  return invoke<SfxProductionBatchReceiptV1>("submit_sfx_production", { request });
}

export function getSfxProductionRouteOverview(): Promise<SfxProductionRouteOverviewV1> {
  return invoke<SfxProductionRouteOverviewV1>("get_sfx_production_route_overview");
}

export function getSfxStageAPreparation(): Promise<SfxStageAPreparationV1> {
  return invoke<SfxStageAPreparationV1>("get_sfx_stage_a_preparation");
}

export function resolveSystemInteractionTemplate(request: SystemInteractionTemplateRequestV1): Promise<SystemInteractionTemplateResolutionV1> {
  return invoke<SystemInteractionTemplateResolutionV1>("resolve_system_interaction_template", { request });
}

export function renderSystemInteractionTemplateAudio(request: SystemInteractionTemplateRequestV1): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>("render_system_interaction_template_audio", { request });
}

export function saveSystemInteractionTemplateAsset(request: SystemInteractionTemplateRequestV1): Promise<SystemInteractionTemplateAssetReceiptV1> {
  return invoke<SystemInteractionTemplateAssetReceiptV1>("save_system_interaction_template_asset", { request });
}

export function getSystemInteractionCandidateDevelopmentOverview(): Promise<SystemInteractionCandidateDevelopmentOverviewV1> {
  return invoke<SystemInteractionCandidateDevelopmentOverviewV1>("get_system_interaction_candidate_development_overview");
}

export function prepareSystemInteractionCandidateReview(anchorScoreJson: string, candidateScoreJson: string, productionTarget: SystemInteractionProductionCellTargetV1): Promise<SystemInteractionCandidateReviewPackManifestV1> {
  return invoke<SystemInteractionCandidateReviewPackManifestV1>("prepare_system_interaction_candidate_review", { request: { anchorScoreJson, candidateScoreJson, productionTarget } });
}

export function getSystemInteractionCandidateReviewAudio(packageSha256: string, slotId: string): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>("get_system_interaction_candidate_review_audio", { packageSha256, slotId });
}

export function submitSystemInteractionCandidateHumanReview(submission: SystemInteractionCandidateHumanReviewV1): Promise<SystemInteractionReviewedCandidateAssetReceiptV1> {
  return invoke<SystemInteractionReviewedCandidateAssetReceiptV1>("submit_system_interaction_candidate_human_review", { submission });
}

export function buildSystemInteractionProductionRegistryRevisionProposal(reviewedAssetId: string, productionTarget: SystemInteractionProductionCellTargetV1, expectedBaseRegistrySha256: string): Promise<SystemInteractionProductionRegistryRevisionProposalV1> {
  return invoke<SystemInteractionProductionRegistryRevisionProposalV1>("build_system_interaction_production_registry_revision_proposal", {
    request: { reviewedAssetId, productionTarget, expectedBaseRegistrySha256 },
  });
}
