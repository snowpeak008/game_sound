import { invoke } from "@tauri-apps/api/core";

import type {
  SfxBlindReviewPackageV1,
  SfxHumanReviewSubmissionV1,
  SfxReviewAudioPayloadV1,
  SfxReviewBatchProjectionV1,
} from "./contracts";

export function listSfxReviewBatches(): Promise<readonly SfxReviewBatchProjectionV1[]> {
  return invoke("list_sfx_review_batches");
}

export function getSfxReviewBatch(requestId: string): Promise<SfxReviewBatchProjectionV1> {
  return invoke("get_sfx_review_batch", { requestId });
}

export function syncSfxReviewBatch(requestId: string): Promise<SfxReviewBatchProjectionV1> {
  return invoke("sync_sfx_review_batch", { requestId });
}

export function getSfxBlindReviewPackage(requestId: string): Promise<SfxBlindReviewPackageV1> {
  return invoke("get_sfx_blind_review_package", { requestId });
}

export function getSfxReviewAudio(packageSha256: string, token: string): Promise<SfxReviewAudioPayloadV1> {
  return invoke("get_sfx_review_audio", { packageSha256, token });
}

export function submitSfxHumanReview(submission: SfxHumanReviewSubmissionV1): Promise<SfxReviewBatchProjectionV1> {
  return invoke("submit_sfx_human_review", { submission });
}
