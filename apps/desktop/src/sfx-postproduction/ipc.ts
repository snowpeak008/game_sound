import { invoke } from "@tauri-apps/api/core";

import type {
  SfxCompositionCommandV1,
  SfxCompositionRevisionV1,
  SfxHumanPromotionRevisionV1,
  SfxHumanPromotionSubmissionV1,
  SfxLayerRequestCommandV1,
  SfxLayerRequestPlanV1,
  SfxMasteringComparisonSetV1,
  SfxMasteringVariantCommandV1,
  SfxMasteringVariantV1,
  SfxPostproductionAudioPayloadV1,
  SfxPostproductionProjectionV1,
} from "./contracts";

export function getSfxPostproduction(): Promise<SfxPostproductionProjectionV1> {
  return invoke("get_sfx_postproduction");
}

export function deriveSfxLayerRequest(command: SfxLayerRequestCommandV1): Promise<SfxLayerRequestPlanV1> {
  return invoke("derive_sfx_layer_request", { command });
}

export function createSfxComposition(command: SfxCompositionCommandV1): Promise<SfxCompositionRevisionV1> {
  return invoke("create_sfx_composition", { command });
}

export function createSfxMasteringVariant(command: SfxMasteringVariantCommandV1): Promise<SfxMasteringVariantV1> {
  return invoke("create_sfx_mastering_variant", { command });
}

export function getSfxMasteringVariantAudio(variantId: string): Promise<SfxPostproductionAudioPayloadV1> {
  return invoke("get_sfx_mastering_variant_audio", { variantId });
}

export function buildSfxMasteringComparisonSet(
  variantIds: readonly string[],
): Promise<SfxMasteringComparisonSetV1> {
  return invoke("build_sfx_mastering_comparison_set", { variantIds: [...variantIds] });
}

export function submitSfxHumanPromotion(
  submission: SfxHumanPromotionSubmissionV1,
): Promise<SfxHumanPromotionRevisionV1> {
  return invoke("submit_sfx_human_promotion", { submission });
}
