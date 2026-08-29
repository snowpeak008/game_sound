export type SfxReviewCandidateState =
  | "planned"
  | "runtime_failed"
  | "runtime_cancelled"
  | "generated_pending_technical"
  | "technical_rejected"
  | "awaiting_human_review"
  | "human_reviewed";

export type SfxTechnicalFailureCode =
  | "runtime_failed" | "runtime_cancelled" | "artifact_missing" | "artifact_path_invalid"
  | "artifact_hash_mismatch" | "mastering_audit_mismatch" | "format_invalid"
  | "sample_rate_invalid" | "sample_width_invalid" | "channel_invalid"
  | "duration_out_of_tolerance" | "silent_or_near_silent" | "clipping_detected"
  | "peak_out_of_range" | "loudness_out_of_range" | "non_finite_metric"
  | "duplicate_audio" | "tail_discontinuity" | "loop_boundary_discontinuity"
  | "loop_energy_drift";

export type SfxHumanRejectionCode =
  | "noise_without_event" | "piercing_or_harsh" | "wrong_event" | "wrong_temporal_shape"
  | "wrong_material_or_scale" | "unwanted_impact" | "unwanted_music_or_rhythm"
  | "repetition_or_loop_artifact" | "muddy_or_indistinct" | "mastering_degraded_source"
  | "other_described";

export function unicodeScalarLength(value: string): number {
  return [...value].length;
}

export function isSafeHumanNotes(value: string): boolean {
  return unicodeScalarLength(value) <= 1_000 && !/\p{Cc}/u.test(value);
}

export function hasMinimumTrimmedScalars(value: string, minimum: number): boolean {
  return Number.isInteger(minimum) && minimum >= 0 && unicodeScalarLength(value.trim()) >= minimum;
}

export interface SfxReviewBatchSummaryV1 {
  readonly expectedCandidateCount: number;
  readonly observedCandidateCount: number;
  readonly runtimeFailureCount: number;
  readonly runtimeCancelledCount: number;
  readonly generatedCount: number;
  readonly technicalPassCount: number;
  readonly technicalRejectionCount: number;
  readonly humanReviewedCount: number;
  readonly humanPassCount: number;
  readonly humanFailCount: number;
  readonly severeFailureCount: number;
  readonly machineFalseReassuranceCount: number;
  readonly duplicateCount: number;
  readonly awaitingHumanReviewCount: number;
  readonly status: "incomplete" | "awaiting_human_review" | "review_complete_with_failures" | "review_complete";
  readonly qualificationGranted: false;
  readonly summarySha256: string;
}

export interface SfxBlindVariantV1 {
  readonly label: "A" | "B";
  readonly artifactSha256: string;
  readonly artifactToken: string;
}

export interface SfxBlindReviewSlotV1 {
  readonly slotId: string;
  readonly loopExpected: boolean;
  readonly variantA: SfxBlindVariantV1;
  readonly variantB: SfxBlindVariantV1;
  readonly candidateFingerprintSha256: string;
  readonly technicalAssessmentSha256: string;
}

export interface SfxBlindReviewPackageV1 {
  readonly schemaVersion: "1.0.0";
  readonly packageId: string;
  readonly packageSha256: string;
  readonly policyId: string;
  readonly policySha256: string;
  readonly requestId: string;
  readonly requestFingerprintSha256: string;
  readonly slots: readonly SfxBlindReviewSlotV1[];
  readonly humanReviewRequired: true;
  readonly qualificationGranted: false;
}

export interface SfxReviewCandidateProjectionV1 {
  readonly blindSlotId: string | null;
  readonly state: SfxReviewCandidateState;
  readonly terminalErrorCode: string | null;
  readonly technicalFailureCodes: readonly SfxTechnicalFailureCode[];
  readonly technicalAssessmentSha256: string | null;
  readonly humanReviewSha256: string | null;
  readonly humanReviewRevisionCount: number;
  readonly sourceDevelopmentDisposition: string;
  readonly qualificationGranted: false;
}

export interface SfxReviewBatchProjectionV1 {
  readonly schemaVersion: "1.0.0";
  readonly requestId: string;
  readonly category: "ui" | "action" | "skill" | "weapon" | "impact" | "foley" | "ambience";
  readonly summary: SfxReviewBatchSummaryV1;
  readonly candidates: readonly SfxReviewCandidateProjectionV1[];
  readonly package: SfxBlindReviewPackageV1 | null;
  readonly qualificationGranted: false;
}

export interface SfxReviewAudioPayloadV1 {
  readonly token: string;
  readonly mimeType: "audio/wav";
  readonly sha256: string;
  readonly bytes: readonly number[];
}

export interface SfxHumanReviewSubmissionV1 {
  readonly schemaVersion: "1.0.0";
  readonly reviewId: string;
  readonly revision: number;
  readonly reviewerKind: "human";
  readonly reviewerId: string;
  readonly packageId: string;
  readonly packageSha256: string;
  readonly slotId: string;
  readonly candidateFingerprintSha256: string;
  readonly variantASha256: string;
  readonly variantBSha256: string;
  readonly recognizableEvent: boolean;
  readonly matchesDesignSpec: boolean;
  readonly pleasantAndSafe: boolean;
  readonly usableAsLayer: boolean;
  readonly usableAsFinishedEffect: boolean;
  readonly commercialReadiness: "not_ready" | "source_development_usable" | "commercial_candidate";
  readonly preferredVariant: "a" | "b" | "no_preference" | "both_unusable";
  readonly rejectionCodes: readonly SfxHumanRejectionCode[];
  readonly notes: string;
  readonly supersedesReviewSha256: string | null;
}
