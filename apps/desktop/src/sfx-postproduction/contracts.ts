import type { SfxMasteringProfile } from "../ipc/generation";
import type { SfxReviewAudioPayloadV1 } from "../sfx-review/contracts";

export type SfxReviewedArtifactKind = "raw" | "mastered";
export type SfxLayerRole = "transient" | "body" | "detail" | "tail" | "bed" | "motion" | "mechanism" | "debris";

export interface SfxProductionIntentV1 {
  readonly schema_version: "1.0.0";
  readonly intent_id: string;
  readonly event_key: string;
  readonly locale: "zh-CN" | "en-US";
  readonly category: "ui" | "action" | "skill" | "weapon" | "impact" | "foley" | "ambience";
  readonly use_case: "one_shot" | "sequence" | "loop" | "isolated_layer";
  readonly design: {
    readonly source: string;
    readonly action: string;
    readonly object: string;
    readonly materials: readonly string[];
    readonly energy_character: string | null;
    readonly temporal: { readonly onset: string; readonly body: string; readonly tail: string; readonly target_ms: number; readonly loop: boolean };
    readonly perspective: string;
    readonly space: string;
    readonly desired_timbre: readonly string[];
    readonly recognition_cues: readonly string[];
  };
  readonly constraints: { readonly forbidden_artifacts: readonly string[]; readonly speech: "forbidden" | "nonverbal_only" | "allowed"; readonly music: "forbidden" | "allowed" };
  readonly layer_roles: readonly SfxLayerRole[];
  readonly mastering_profile: SfxMasteringProfile;
  readonly human_review_required: true;
}

export interface SfxProductionRequestV1 {
  readonly schema_version: "1.0.0";
  readonly request_id: string;
  readonly workflow_id: string | null;
  readonly candidate_count: number;
  readonly intent: SfxProductionIntentV1;
}

export interface SfxPostproductionSourceBindingV1 {
  readonly requestId: string;
  readonly requestFingerprintSha256: string;
  readonly intentSha256: string;
  readonly candidateFingerprintSha256: string;
  readonly technicalAssessmentSha256: string;
  readonly humanReviewSha256: string;
  readonly purpose: "layer" | "finished_effect";
  readonly artifactKind: SfxReviewedArtifactKind;
  readonly artifactSha256: string;
}

export interface SfxLayerRequestCommandV1 {
  readonly schemaVersion: "1.0.0";
  readonly operationId: string;
  readonly parentRequestId: string;
  readonly candidateFingerprintSha256: string;
  readonly sourceArtifactKind: SfxReviewedArtifactKind;
  readonly layerRole: SfxLayerRole;
  readonly candidateCount: number;
}

export interface SfxLayerRequestPlanV1 {
  readonly schemaVersion: "1.0.0";
  readonly operationId: string;
  readonly commandSha256: string;
  readonly source: SfxPostproductionSourceBindingV1;
  readonly request: SfxProductionRequestV1;
  readonly createdAt: string;
  readonly planSha256: string;
  readonly qualificationGranted: false;
}

export interface SfxManagedArtifactRefV1 {
  readonly relativePath: string;
  readonly sha256: string;
}

export interface SfxMasteredArtifactRefV1 extends SfxManagedArtifactRefV1 {
  readonly bytes: number;
  readonly frames: number;
  readonly sampleRateHz: 48_000;
  readonly channels: 1 | 2;
  readonly sampleWidthBits: 24;
}

export type SfxRenderedArtifactV1 = SfxMasteredArtifactRefV1;

export interface SfxMasteringMetricsFixedV1 {
  readonly peakDbfsMilli: number;
  readonly rmsDbfsMilli: number;
  readonly subBassRatioPpm: number;
  readonly bodyRatioPpm: number;
  readonly presenceRatioPpm: number;
  readonly harshBandRatioPpm: number;
  readonly harshCenterHzMilli: number;
  readonly dominantFrequencyHzMilli: number;
}

export interface SfxReviewArtifactClosureV1 {
  readonly raw: SfxManagedArtifactRefV1;
  readonly mastered: SfxMasteredArtifactRefV1;
  readonly audit: SfxManagedArtifactRefV1;
  readonly masteringPolicyVersion: "timbre-sfx-mastering-v1";
  readonly masteringProfile: SfxMasteringProfile;
  readonly masteringProfileFingerprintSha256: string;
  readonly rawMetrics: SfxMasteringMetricsFixedV1;
  readonly finalMetrics: SfxMasteringMetricsFixedV1;
  readonly actionCount: number;
  readonly passed: true;
}

export type SfxMasteringVariantSourceV1 =
  | {
      readonly kind: "reviewed";
      readonly binding: SfxPostproductionSourceBindingV1 & { readonly purpose: "finished_effect" };
      readonly artifact: SfxManagedArtifactRefV1;
    }
  | {
      readonly kind: "composition";
      readonly composition_id: string;
      readonly revision: number;
      readonly composition_sha256: string;
      readonly lineage_sha256: string;
      readonly artifact: SfxMasteredArtifactRefV1;
    };

export interface SfxMasteringVariantV1 {
  readonly schemaVersion: "1.0.0";
  readonly variantId: string;
  readonly operationId: string;
  readonly commandSha256: string;
  readonly source: SfxMasteringVariantSourceV1;
  readonly profile: SfxMasteringProfile;
  readonly artifactClosure: SfxReviewArtifactClosureV1;
  readonly lineageSha256: string;
  readonly createdAt: string;
  readonly variantSha256: string;
  readonly awaitingHumanPromotion: true;
  readonly qualificationGranted: false;
}

export interface SfxCompositionLayerCommandV1 {
  readonly layerId: string;
  readonly requestId: string;
  readonly candidateFingerprintSha256: string;
  readonly artifactKind: SfxReviewedArtifactKind;
  readonly role: SfxLayerRole;
  readonly gainDbMilli: number;
  readonly offsetFrames: number;
  readonly trimStartFrames: number;
  readonly trimEndFrames: number;
}

export interface SfxCompositionCommandV1 {
  readonly schemaVersion: "1.0.0";
  readonly operationId: string;
  readonly compositionId: string;
  readonly revision: number;
  readonly supersedesCompositionSha256: string | null;
  readonly layers: readonly SfxCompositionLayerCommandV1[];
}

export interface SfxResolvedCompositionLayerV1 {
  readonly layerId: string;
  readonly role: SfxLayerRole;
  readonly source: SfxPostproductionSourceBindingV1 & { readonly purpose: "layer" };
  readonly sourceArtifact: SfxManagedArtifactRefV1;
  readonly gainDbMilli: number;
  readonly offsetFrames: number;
  readonly trimStartFrames: number;
  readonly trimEndFrames: number;
}

export interface SfxCompositionRevisionV1 {
  readonly schemaVersion: "1.0.0";
  readonly operationId: string;
  readonly commandSha256: string;
  readonly compositionId: string;
  readonly revision: number;
  readonly supersedesCompositionSha256: string | null;
  readonly lineageSha256: string;
  readonly layers: readonly SfxResolvedCompositionLayerV1[];
  readonly renderedArtifact: SfxRenderedArtifactV1;
  readonly compositionSha256: string;
  readonly createdAt: string;
  readonly qualificationGranted: false;
}

export type SfxMasteringVariantSourceCommandV1 =
  | { readonly kind: "reviewed"; readonly request_id: string; readonly candidate_fingerprint_sha256: string; readonly artifact_kind: SfxReviewedArtifactKind }
  | { readonly kind: "composition"; readonly composition_id: string; readonly revision: number; readonly composition_sha256: string };

export interface SfxMasteringVariantCommandV1 {
  readonly schemaVersion: "1.0.0";
  readonly operationId: string;
  readonly source: SfxMasteringVariantSourceCommandV1;
  readonly profile: SfxMasteringProfile;
}

export interface SfxHumanPromotionRevisionV1 {
  readonly submission: SfxHumanPromotionSubmissionV1;
  readonly submissionSha256: string;
  readonly lineageSha256: string;
  readonly createdAt: string;
  readonly promotionSha256: string;
  readonly disposition: "source_development_selection";
  readonly qualificationGranted: false;
}

export interface SfxPostproductionProjectionV1 {
  readonly schemaVersion: "1.0.0";
  readonly layerRequests: readonly SfxLayerRequestPlanV1[];
  readonly compositions: readonly SfxCompositionRevisionV1[];
  readonly masteringVariants: readonly SfxMasteringVariantV1[];
  readonly promotions: readonly SfxHumanPromotionRevisionV1[];
  readonly qualificationGranted: false;
}

export interface SfxMasteringComparisonSetV1 {
  readonly schemaVersion: "1.0.0";
  readonly variantIds: readonly string[];
  readonly lineageSha256: string;
  readonly comparisonSetSha256: string;
  readonly humanPromotionRequired: true;
  readonly qualificationGranted: false;
}

export interface SfxHumanPromotionSubmissionV1 {
  readonly schemaVersion: "1.0.0";
  readonly promotionId: string;
  readonly revision: number;
  readonly reviewerKind: "human";
  readonly reviewerId: string;
  readonly comparisonVariantIds: readonly string[];
  readonly comparisonSetSha256: string;
  readonly selectedVariantId: string;
  readonly notes: string;
  readonly supersedesPromotionSha256: string | null;
}

export function uniqueVariantIds(variantIds: readonly string[]): readonly string[] {
  return [...new Set(variantIds)];
}

export function hasSafePromotionNotes(notes: string): boolean {
  return [...notes].length <= 1_000 && !/\p{Cc}/u.test(notes);
}

export function isPostproductionId(value: string): boolean {
  return /^[a-z0-9][a-z0-9._-]{0,127}$/.test(value);
}

export function canSubmitHumanPromotion(input: {
  readonly comparison: SfxMasteringComparisonSetV1 | null;
  readonly selectedVariantId: string;
  readonly reviewerId: string;
  readonly notes: string;
}): boolean {
  return input.comparison !== null
    && input.comparison.variantIds.length >= 2
    && input.comparison.variantIds.includes(input.selectedVariantId)
    && isPostproductionId(input.reviewerId.trim())
    && hasSafePromotionNotes(input.notes);
}

export type SfxPostproductionAudioPayloadV1 = SfxReviewAudioPayloadV1;
