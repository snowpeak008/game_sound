export type SystemInteractionTemplateMode = "standard" | "custom";
export type SystemInteractionEventId =
  | "confirm"
  | "error"
  | "warning"
  | "notification"
  | "toggle_on"
  | "toggle_off"
  | "panel_open"
  | "hover"
  | "select"
  | "progress_increment"
  | "workflow_step_advanced"
  | "delete_commit"
  | "panel_close"
  | "denied"
  | "achievement";
export type SystemInteractionLocale = "zh-cn" | "en-us";
export type SystemInteractionStyleId =
  | "neutral_clear--balanced"
  | "soft_round--balanced"
  | "crystal_tech--balanced"
  | "mechanical_tactile--balanced"
  | "retro_pixel--balanced"
  | "playful_bubble--balanced"
  | "dark_cinematic--balanced"
  | "luxury_glass--balanced"
  | "warm_analog--balanced"
  | "minimal_zen--balanced"
  | "arcade_punch--balanced"
  | "holographic_air--balanced"
  | "industrial_rugged--balanced"
  | "fantasy_rune--balanced"
  | "bio_organic--balanced"
  | "cyber_glitch--balanced";

export const SYSTEM_INTERACTION_EVENTS: readonly {
  readonly id: SystemInteractionEventId;
  readonly label: string;
  readonly description: string;
}[] = [
  { id: "confirm", label: "确认成功", description: "上行双音，表达操作已成功完成" },
  { id: "error", label: "操作错误", description: "下行双音，表达操作失败或不可执行" },
  { id: "warning", label: "系统警告", description: "三组高低交替的不协和双音，表达需要立即注意" },
  { id: "notification", label: "普通通知", description: "一次短促清晰提示，表达新消息或状态变化" },
  { id: "toggle_on", label: "开关开启", description: "两段轻量触点与上行状态落位" },
  { id: "toggle_off", label: "开关关闭", description: "两段轻量触点与下行状态落位" },
  { id: "panel_open", label: "面板打开", description: "起始触点、连续展开运动与柔和落位" },
  { id: "hover", label: "悬停提示", description: "一次极轻、短促、低打扰的指针反馈" },
  { id: "select", label: "按下选择", description: "一次轻量、圆润的聚焦动作，表示条目已被选择" },
  { id: "progress_increment", label: "进度增加一格", description: "短移动后落位，不表示流程完成" },
  { id: "workflow_step_advanced", label: "流程进入下一步", description: "一次移动、短间隔与最终落位" },
  { id: "delete_commit", label: "删除已执行", description: "短促消解并在低位明确终止" },
  { id: "panel_close", label: "面板关闭", description: "三段下行收拢并干净落位" },
  { id: "denied", label: "操作被拒", description: "两次低位阻挡反馈，表示动作未执行" },
  { id: "achievement", label: "成就解锁", description: "四段逐步上行并在高位结束" },
];

export const SYSTEM_INTERACTION_STYLES: readonly {
  readonly id: SystemInteractionStyleId;
  readonly label: string;
}[] = [
  { id: "neutral_clear--balanced", label: "中性清晰" },
  { id: "soft_round--balanced", label: "柔和圆润" },
  { id: "crystal_tech--balanced", label: "科技晶亮" },
  { id: "mechanical_tactile--balanced", label: "机械触感" },
  { id: "retro_pixel--balanced", label: "复古像素" },
  { id: "playful_bubble--balanced", label: "活泼气泡" },
  { id: "dark_cinematic--balanced", label: "暗黑电影" },
  { id: "luxury_glass--balanced", label: "精致玻璃" },
  { id: "warm_analog--balanced", label: "温暖模拟" },
  { id: "minimal_zen--balanced", label: "极简禅意" },
  { id: "arcade_punch--balanced", label: "街机冲击" },
  { id: "holographic_air--balanced", label: "全息空气" },
  { id: "industrial_rugged--balanced", label: "工业硬朗" },
  { id: "fantasy_rune--balanced", label: "幻想符文" },
  { id: "bio_organic--balanced", label: "生物有机" },
  { id: "cyber_glitch--balanced", label: "赛博故障" },
];

export interface SystemInteractionTemplateRequestV1 {
  readonly schemaVersion: "1.0.0";
  readonly requestId: string;
  readonly mode: SystemInteractionTemplateMode;
  readonly standard: {
    readonly eventId: SystemInteractionEventId;
    readonly styleId: SystemInteractionStyleId;
  } | null;
  readonly custom: {
    readonly description: string;
    readonly locale: SystemInteractionLocale;
  } | null;
}

export interface SystemInteractionTemplateResolutionV1 {
  readonly schemaVersion: "1.0.0";
  readonly requestId: string;
  readonly mode: SystemInteractionTemplateMode;
  readonly eventId: SystemInteractionEventId;
  readonly styleId: SystemInteractionStyleId;
  readonly resolutionEngine: "standard_selection" | "deterministic_text_v1" | "ai_structured_v1";
  readonly registryPayloadSha256: string;
  readonly qualificationPayloadSha256: string;
  readonly eventQualificationPayloadSha256: string;
  readonly eventStyleOverridePayloadSha256: string;
  readonly eventStyleExpansionPayloadSha256: string;
  readonly reviewedAnchorExpansionPayloadSha256: string;
  readonly crossStyleSemanticScopePayloadSha256: string;
  readonly soundExpressionAuthorityPayloadSha256: string;
  readonly sonicFamilyAuthorityPayloadSha256: string;
  readonly productionReady: true;
  readonly suiteStyleStandardGranted: false;
  readonly rawDspControlsExposed: false;
}

export interface SystemInteractionTemplateAssetReceiptV1 {
  readonly schemaVersion: "1.0.0";
  readonly requestId: string;
  readonly eventId: SystemInteractionEventId;
  readonly styleId: SystemInteractionStyleId;
  readonly assetId: string;
  readonly mediaSha256: string;
  readonly bytes: number;
  readonly frameCount: number;
  readonly sampleRateHz: 48000;
  readonly channels: 2;
  readonly sampleWidthBits: 24;
  readonly productionCellRegistrySha256: string;
  readonly productionBindingKind: "legacy_exact_human_audio" | "event_score_v1";
  readonly eventScoreSha256: string | null;
  readonly projectRevision: number;
  readonly idempotentReplay: boolean;
}

export interface SystemInteractionCandidateDevelopmentOverviewV1 {
  readonly available: true;
  readonly rendererSourceSha256: string;
  readonly supportedRenderFunctions: readonly string[];
  readonly machinePreflightRequired: true;
  readonly humanReviewRequired: true;
  readonly automaticProductionQualification: false;
}

export interface SystemInteractionCandidateReviewPackItemV1 {
  readonly slotId: string;
  readonly candidateEventId: string;
  readonly candidateScoreSha256: string;
  readonly candidateWavSha256: string;
  readonly preflightReceiptSha256: string;
}

export interface SystemInteractionProductionCellTargetV1 {
  readonly eventId: SystemInteractionEventId;
  readonly styleId: "crystal_tech--balanced" | "mechanical_tactile--balanced";
}

export interface SystemInteractionCandidateReviewPackManifestV1 {
  readonly contract: "timbre_system_interaction_candidate_review_pack_v1";
  readonly packageId: string;
  readonly packageSha256: string;
  readonly themeId: string;
  readonly anchorEventId: string;
  readonly productionTarget: SystemInteractionProductionCellTargetV1;
  readonly productionReachable: false;
  readonly items: readonly SystemInteractionCandidateReviewPackItemV1[];
}

export interface SystemInteractionCandidateHumanReviewV1 {
  readonly contract: "timbre_system_interaction_candidate_human_review_v1";
  readonly reviewId: string;
  readonly reviewerId: string;
  readonly packageId: string;
  readonly packageSha256: string;
  readonly slotId: string;
  readonly candidateScoreSha256: string;
  readonly candidateWavSha256: string;
  readonly preflightReceiptSha256: string;
  readonly productionTarget: SystemInteractionProductionCellTargetV1;
  readonly eventClarity: true;
  readonly causalCoherence: true;
  readonly comfort: true;
  readonly repetitionSuitable: true;
  readonly productionUsable: true;
  readonly themeCohesive: true;
  readonly qualityTier: "solid" | "exceptional";
  readonly decisionConfidence: "high";
  readonly notes: string;
}

export interface SystemInteractionReviewedCandidateAssetReceiptV1 {
  readonly schemaVersion: "1.0.0";
  readonly themeId: string;
  readonly anchorEventId: string;
  readonly candidateEventId: string;
  readonly assetId: string;
  readonly mediaSha256: string;
  readonly anchorScoreSha256: string;
  readonly candidateScoreSha256: string;
  readonly engineSourceSha256: string;
  readonly preflightReceiptSha256: string;
  readonly reviewPackSha256: string;
  readonly humanReviewSha256: string;
  readonly projectRevision: number;
  readonly idempotentReplay: boolean;
  readonly productionReady: false;
  readonly productionRegistryUpdateRequired: true;
}

export type SystemInteractionPhaseTopology = "single_continuous_action" | "separated_mark_then_settle" | "contact_then_latch" | "continuous_state_transition" | "request_then_acknowledgement";
export type SystemInteractionScoreSourceKind = "fm_operator_graph" | "modal_resonator" | "mass_spring_state" | "filtered_noise_body" | "impulse_excitation" | "band_limited_harmonic";
export type SystemInteractionScoreSourceRole = "primary_causal_body" | "subordinate_texture" | "closure";
export type SystemInteractionPhaseEntryBehavior = "onset" | "continuous_transfer" | "subordinate_texture";
export type SystemInteractionEnergyRelation = "continuous_transfer" | "independent_reexcitation" | "settled_then_new_action";
export type SystemInteractionTopologyChangeDimension = "phase_count" | "phase_topology" | "source_mechanism" | "energy_transfer" | "material_motion";

export interface SystemInteractionEventScoreV1 {
  readonly contract: "timbre_system_sound_event_score_v1";
  readonly theme_id: "clean_digital" | "dry_tactile";
  readonly event_id: string;
  readonly anchor_event_id: string;
  readonly engine_render_function: string;
  readonly engine_source_sha256: string;
  readonly phase_topology: SystemInteractionPhaseTopology;
  readonly phases: readonly {
    readonly phase_id: string;
    readonly causal_role: string;
    readonly source_kind: SystemInteractionScoreSourceKind;
    readonly source_role: SystemInteractionScoreSourceRole;
    readonly entry_behavior: SystemInteractionPhaseEntryBehavior;
    readonly material_motion: string;
    readonly state_model_id: string | null;
    readonly start_ms: number;
    readonly duration_ms: number;
    readonly noise_weight_milli: number;
    readonly render_functions: readonly string[];
  }[];
  readonly transitions: readonly {
    readonly from: string;
    readonly to: string;
    readonly energy_relation: SystemInteractionEnergyRelation;
  }[];
  readonly declared_topology_change_dimensions: readonly SystemInteractionTopologyChangeDimension[];
  readonly frozen_noise_seed: number | null;
}

export interface SystemInteractionCandidatePreflightReceiptV1 {
  readonly contract: "timbre_system_interaction_candidate_preflight_v1";
  readonly theme_id: "clean_digital" | "dry_tactile";
  readonly anchor_event_id: string;
  readonly candidate_event_id: string;
  readonly anchor_score_sha256: string;
  readonly candidate_score_sha256: string;
  readonly engine_source_sha256: string | null;
  readonly candidate_wav_sha256: string | null;
  readonly causal_audibility_registry_sha256: string | null;
  readonly causal_phase_legibility_passed: boolean;
  readonly causal_radiation_passed: boolean;
  readonly detected_onset_times_ms: readonly number[];
  readonly passed: boolean;
  readonly review_pack_allowed: boolean;
  readonly error_codes: readonly string[];
}

export interface SystemInteractionReviewedCandidateAssetLineageV1 {
  readonly schemaVersion: "1.0.0";
  readonly assetId: string;
  readonly mediaSha256: string;
  readonly themeId: "clean_digital" | "dry_tactile";
  readonly anchorEventId: string;
  readonly candidateEventId: string;
  readonly anchorScoreSha256: string;
  readonly candidateScoreSha256: string;
  readonly engineSourceSha256: string;
  readonly preflightReceiptSha256: string;
  readonly reviewPackSha256: string;
  readonly humanReviewSha256: string;
  readonly productionTarget: SystemInteractionProductionCellTargetV1;
  readonly anchorScore: SystemInteractionEventScoreV1;
  readonly candidateScore: SystemInteractionEventScoreV1;
  readonly preflightReceipt: SystemInteractionCandidatePreflightReceiptV1;
  readonly reviewPackManifest: SystemInteractionCandidateReviewPackManifestV1;
  readonly humanReview: SystemInteractionCandidateHumanReviewV1;
  readonly productionReady: false;
}

export interface SystemInteractionProductionRegistryRevisionProposalV1 {
  readonly contract: "timbre_system_interaction_production_registry_revision_v1";
  readonly proposalId: string;
  readonly proposalSha256: string;
  readonly baseRegistrySha256: string;
  readonly operation: "replace_exact_cell";
  readonly target: SystemInteractionProductionCellTargetV1;
  readonly currentCell: {
    readonly eventId: SystemInteractionEventId;
    readonly styleId: string;
    readonly rendererFamilyId: string;
    readonly productionWavSha256: string;
    readonly humanEvidenceSha256: string;
    readonly bindingKind: "legacy_exact_human_audio" | "event_score_v1";
    readonly eventScoreSha256: string | null;
  };
  readonly reviewedAssetId: string;
  readonly reviewedLineage: SystemInteractionReviewedCandidateAssetLineageV1;
  readonly automaticApplyAllowed: false;
  readonly sourceControlCheckInRequired: true;
  readonly themeQualificationGranted: false;
}

const SAFE_ID = /^[a-z0-9][a-z0-9._-]{0,127}$/u;
const NEUTRAL_ONLY_EVENTS: ReadonlySet<SystemInteractionEventId> = new Set([
  "error", "warning", "notification", "toggle_on", "toggle_off", "panel_open", "hover", "select", "progress_increment",
  "workflow_step_advanced", "delete_commit", "panel_close", "denied", "achievement",
]);

function requestIdentity(value: string): string {
  const normalized = value.trim();
  if (!SAFE_ID.test(normalized)) throw new Error("模板 Request ID 必须是安全的小写标识符");
  return normalized;
}

export function buildStandardSystemInteractionTemplate(
  requestId: string,
  eventId: SystemInteractionEventId,
  styleId: SystemInteractionStyleId,
): SystemInteractionTemplateRequestV1 {
  if (!SYSTEM_INTERACTION_EVENTS.some((event) => event.id === eventId)) throw new Error("标准模板内容无效");
  if (!SYSTEM_INTERACTION_STYLES.some((style) => style.id === styleId)) throw new Error("标准模板风格尚未取得资格");
  if (NEUTRAL_ONLY_EVENTS.has(eventId) && styleId !== "neutral_clear--balanced") throw new Error("该系统事件当前只批准中性清晰风格");
  return {
    schemaVersion: "1.0.0",
    requestId: requestIdentity(requestId),
    mode: "standard",
    standard: { eventId, styleId },
    custom: null,
  };
}

export function systemInteractionStylesForEvent(eventId: SystemInteractionEventId) {
  return NEUTRAL_ONLY_EVENTS.has(eventId)
    ? SYSTEM_INTERACTION_STYLES.filter((style) => style.id === "neutral_clear--balanced")
    : SYSTEM_INTERACTION_STYLES;
}

export function buildCustomSystemInteractionTemplate(
  requestId: string,
  description: string,
  locale: SystemInteractionLocale,
): SystemInteractionTemplateRequestV1 {
  const normalized = description.trim();
  const unsafePath = normalized.startsWith("/") || normalized.startsWith("\\\\") || /^[A-Za-z]:[/\\]/u.test(normalized);
  const unsafeText = /\p{Cc}|[;&|`$<>]/u.test(description) || /https?:\/\/|\.\.[/\\]/iu.test(description);
  if (normalized.length === 0 || [...description].length > 1_000 || unsafePath || unsafeText) throw new Error("自定义描述为空、过长或包含不安全内容");
  return {
    schemaVersion: "1.0.0",
    requestId: requestIdentity(requestId),
    mode: "custom",
    standard: null,
    custom: { description: normalized, locale },
  };
}
