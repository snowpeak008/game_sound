export type SfxCategory = "ui" | "action" | "skill" | "weapon" | "impact" | "foley" | "ambience";
export type SfxUseCase = "one_shot" | "sequence" | "loop" | "isolated_layer";
export type SfxLayerRole = "transient" | "body" | "detail" | "tail" | "bed" | "motion" | "mechanism" | "debris";
export type SfxMasteringProfile = "general_transparent" | "ui_tonal_soft" | "magic_energy" | "projectile_whoosh" | "impact_heavy" | "material_bright" | "ambience_natural" | "foley_natural" | "low_frequency_cinematic";

export interface SfxProductionRequestV1 {
  readonly schemaVersion: "1.0.0";
  readonly requestId: string;
  readonly workflowId: string | null;
  readonly candidateCount: number;
  readonly intent: {
    readonly schemaVersion: "1.0.0";
    readonly intentId: string;
    readonly eventKey: string;
    readonly locale: "zh-CN" | "en-US";
    readonly category: SfxCategory;
    readonly useCase: SfxUseCase;
    readonly design: {
      readonly source: string;
      readonly action: string;
      readonly object: string;
      readonly materials: readonly string[];
      readonly energyCharacter: string | null;
      readonly temporal: { readonly onset: string; readonly body: string; readonly tail: string; readonly targetMs: number; readonly loop: boolean };
      readonly perspective: string;
      readonly space: string;
      readonly desiredTimbre: readonly string[];
      readonly recognitionCues: readonly string[];
    };
    readonly constraints: {
      readonly forbiddenArtifacts: readonly string[];
      readonly speech: "forbidden" | "nonverbal_only" | "allowed";
      readonly music: "forbidden" | "allowed";
    };
    readonly layerRoles: readonly SfxLayerRole[];
    readonly masteringProfile: SfxMasteringProfile;
    readonly humanReviewRequired: true;
  };
}

export interface SfxProductionBatchReceiptV1 {
  readonly schemaVersion: "1.0.0";
  readonly requestId: string;
  readonly requestFingerprintSha256: string;
  readonly candidateCount: number;
  readonly candidates: readonly { readonly candidateIndex: number; readonly jobId: string }[];
  readonly idempotentReplay: boolean;
  readonly humanReviewRequired: true;
  readonly qualificationGranted: false;
}

export interface SfxProductionRouteOverviewV1 {
  readonly schemaVersion: "1.0.0";
  readonly availability: "unavailable" | "available_unapproved" | "available";
  readonly blockerCode: string | null;
  readonly categories: readonly {
    readonly category: SfxCategory;
    readonly status: "unqualified" | "diagnostic_only" | "source_development_qualified";
    readonly qualificationReportId: string | null;
    readonly qualificationReportSha256: string | null;
    readonly qualificationGranted: false;
  }[];
  readonly humanReviewRequired: true;
  readonly qualificationGranted: false;
}

export interface SfxStageAPreparationV1 {
  readonly schemaVersion: "1.0.0";
  readonly suiteId: "sfx-stage-a-core-v1";
  readonly suiteSha256: "ab70800fd7dbaffc57599f80e742c0d8fe6ce6d2f12001ded2cbb16babbdd321";
  readonly planId: "sfx-stage-a-core-plan-v1";
  readonly planSha256: "8bf337debed8548dff8915755713274cea8193c2ac3c95c291b4b51c80024efb";
  readonly categories: readonly [
    { readonly category: "ui"; readonly scenarioIds: readonly ["ui-confirm-rising-pair", "ui-error-soft-double"]; readonly scenarioCount: 2; readonly trialCount: 12 },
    { readonly category: "impact"; readonly scenarioIds: readonly ["impact-wooden-crate-drop", "impact-stone-block-hit"]; readonly scenarioCount: 2; readonly trialCount: 12 },
    { readonly category: "foley"; readonly scenarioIds: readonly ["foley-leather-boot-step", "foley-cloth-jacket-turn"]; readonly scenarioCount: 2; readonly trialCount: 12 },
    { readonly category: "ambience"; readonly scenarioIds: readonly ["ambience-forest-light-wind", "ambience-machine-room-steady"]; readonly scenarioCount: 2; readonly trialCount: 12 }
  ];
  readonly strategyCount: 2;
  readonly seedCount: 3;
  readonly expectedTrialCount: 48;
  readonly blockerCodes: readonly ["SFX_STAGE_A_REAL_RUN_NOT_AUTHORIZED", "SFX_STAGE_A_HUMAN_REVIEW_PENDING"];
  readonly realRunAuthorized: false;
  readonly qualificationGranted: false;
}

export interface SfxProductionFormState {
  readonly requestId: string; readonly workflowId: string; readonly intentId: string; readonly eventKey: string;
  readonly locale: "zh-CN" | "en-US"; readonly category: SfxCategory; readonly useCase: SfxUseCase;
  readonly candidateCount: string; readonly source: string; readonly action: string; readonly object: string;
  readonly materials: string; readonly energyCharacter: string; readonly onset: string; readonly body: string; readonly tail: string;
  readonly targetMs: string; readonly perspective: string; readonly space: string; readonly desiredTimbre: string;
  readonly recognitionCues: string; readonly forbiddenArtifacts: string; readonly speech: "forbidden" | "nonverbal_only" | "allowed";
  readonly music: "forbidden" | "allowed"; readonly layerRoles: readonly SfxLayerRole[]; readonly masteringProfile: SfxMasteringProfile;
}

const SAFE_ID = /^[a-z0-9][a-z0-9._-]{0,127}$/u;

function text(value: string, field: string): string {
  const trimmed = value.trim();
  const lower = value.toLowerCase();
  const unsafePath = trimmed.startsWith("/") || trimmed.startsWith("\\\\") || /^[A-Za-z]:[/\\\\]/u.test(trimmed);
  const unsafeText = /\p{Cc}|[;&|`$<>]/u.test(value) || lower.includes("http://") || lower.includes("https://") || lower.includes("../") || lower.includes("..\\");
  if (trimmed.length === 0 || [...value].length > 240 || unsafePath || unsafeText) throw new Error(`${field} 无效`);
  return trimmed;
}

function list(value: string, field: string, maximum: number): string[] {
  const values = value.split(/[,，]/u).map((item) => item.trim()).filter(Boolean);
  if (values.length === 0 || values.length > maximum || new Set(values).size !== values.length) throw new Error(`${field} 必须是 1–${maximum} 个唯一条目`);
  return values.map((item) => text(item, field));
}

export function buildSfxProductionRequest(form: SfxProductionFormState): SfxProductionRequestV1 {
  for (const [field, value] of [["requestId", form.requestId], ["intentId", form.intentId], ["eventKey", form.eventKey]] as const) {
    if (!SAFE_ID.test(value)) throw new Error(`${field} 必须是安全的小写标识符`);
  }
  if (form.workflowId && !SAFE_ID.test(form.workflowId)) throw new Error("workflowId 必须为空或安全的小写标识符");
  const candidateCount = Number(form.candidateCount);
  const targetMs = Number(form.targetMs);
  if (!Number.isInteger(candidateCount) || candidateCount < 2 || candidateCount > 8) throw new Error("候选预算必须为 2–8");
  if (!Number.isInteger(targetMs) || targetMs < 50 || targetMs > 120_000) throw new Error("目标时长必须为 50–120000 毫秒");
  const loop = form.useCase === "loop";
  if (form.layerRoles.length === 0 || new Set(form.layerRoles).size !== form.layerRoles.length) throw new Error("至少选择一个唯一分层角色");
  if (form.useCase === "isolated_layer" && form.layerRoles.length !== 1) throw new Error("isolated_layer 必须恰好选择一个分层角色");
  if (form.category === "ambience" && form.useCase !== "loop" && form.useCase !== "one_shot") throw new Error("ambience 仅支持 loop 或 one_shot");
  return {
    schemaVersion: "1.0.0", requestId: form.requestId, workflowId: form.workflowId || null, candidateCount,
    intent: {
      schemaVersion: "1.0.0", intentId: form.intentId, eventKey: form.eventKey, locale: form.locale,
      category: form.category, useCase: form.useCase,
      design: {
        source: text(form.source, "声音来源"), action: text(form.action, "动作"), object: text(form.object, "对象"),
        materials: list(form.materials, "材料", 8), energyCharacter: form.energyCharacter.trim() ? text(form.energyCharacter, "能量特征") : null,
        temporal: { onset: text(form.onset, "起音"), body: text(form.body, "主体"), tail: text(form.tail, "尾音"), targetMs, loop },
        perspective: text(form.perspective, "听音视角"), space: text(form.space, "空间"),
        desiredTimbre: list(form.desiredTimbre, "音色", 12), recognitionCues: list(form.recognitionCues, "识别线索", 8),
      },
      constraints: { forbiddenArtifacts: list(form.forbiddenArtifacts, "禁止伪影", 16), speech: form.speech, music: form.music },
      layerRoles: form.layerRoles, masteringProfile: form.masteringProfile, humanReviewRequired: true,
    },
  };
}
