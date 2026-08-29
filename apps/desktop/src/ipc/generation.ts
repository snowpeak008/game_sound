import { invoke } from "@tauri-apps/api/core";

export interface CommandErrorDto {
  readonly code: string;
  readonly message: string;
  readonly packId?: string;
  readonly capability?: "music" | "soundEffects";
  readonly guidance?: string;
  readonly profileId?: StyleProfileId;
  readonly route?: string;
  readonly qualityPolicy?: QualityPolicy;
  readonly renderScope?: RenderScope;
}

export type AiProviderType = "open_ai_compatible" | "anthropic";

export interface AiProviderDto {
  readonly id: string;
  readonly name: string;
  readonly providerType: AiProviderType;
  readonly baseUrl: string;
  readonly model: string;
  readonly isDefault: boolean;
  readonly hasApiKey: boolean;
}

export interface AiProviderInputDto {
  readonly id: string;
  readonly name: string;
  readonly providerType: AiProviderType;
  readonly apiKey: string;
  readonly baseUrl: string;
  readonly model: string;
  readonly isDefault: boolean;
}

export type StyleProfileId =
  | "rock-balanced-v1"
  | "rnb-balanced-v1"
  | "folk-balanced-v1"
  | "rap-balanced-v1"
  | "edm-balanced-v1"
  | "mainstream-pop-balanced-v1"
  | "pop-ballad-balanced-v1";

export type ProductMode = "simple" | "advanced" | "expert";
export type QualityPolicy = "arrangement_guarded" | "candidate_only";
export type RenderScope = "full_song" | "section" | "layer";
export type DensityProfileId = "balanced-v1" | "intentional-minimal-v1";
export type ArrangementRole =
  | "rhythm"
  | "bass"
  | "harmony"
  | "motif_countermelody"
  | "texture_space"
  | "transition_fill";
export type VocalPresence = "instrumental" | "lead_vocal" | "lead_duet";
export type VocalDelivery = "restrained" | "intimate" | "breathy" | "clear" | "powerful" | "belting";
export type VocalForegroundPriority = "none" | "low" | "medium" | "high";
export type ArtifactConflictPolicy = "fail" | "replace";

export interface RenderTargetDto {
  readonly sectionId: string;
  readonly role: ArrangementRole | null;
}

export interface VocalPerformanceDto {
  readonly presence: VocalPresence;
  readonly delivery: VocalDelivery | null;
  readonly foregroundPriority: VocalForegroundPriority;
}

export interface KeySignatureDto {
  readonly tonic: "C" | "C#" | "Db" | "D" | "D#" | "Eb" | "E" | "F" | "F#" | "Gb" | "G" | "G#" | "Ab" | "A" | "A#" | "Bb" | "B";
  readonly mode: "major" | "minor";
}

export interface TimeSignatureDto {
  readonly numerator: number;
  readonly denominator: 2 | 4 | 8 | 16;
}

export interface AdvancedControlsDto {
  readonly steps: number;
  readonly guidanceMilli: number;
  readonly bpm: number | null;
  readonly keySignature: KeySignatureDto | null;
  readonly timeSignature: TimeSignatureDto;
  readonly lmThinking: boolean;
}

export interface ReferenceUseDto {
  readonly assetId: string | null;
  readonly scope: "none" | "timbre_only" | "vocal_character" | "groove" | "arrangement" | "full_acoustic";
}

/** Public Batch 2 transport request. It contains user choices only, never a compiled plan,
 * local seed/attempt, legacy parameters, ModelPack, worker, or delivery filesystem path. */
export interface MusicGenerationRequestV2Dto {
  readonly schemaVersion: "2.0.0";
  readonly requestId: string;
  readonly projectId: string;
  readonly productMode: ProductMode;
  readonly styleProfileId: StyleProfileId;
  readonly qualityPolicy: QualityPolicy;
  readonly renderScope: RenderScope;
  readonly renderTarget: RenderTargetDto | null;
  readonly densityProfileId: DensityProfileId;
  readonly intentionalMinimalReason: string | null;
  readonly vocalPerformance: VocalPerformanceDto;
  readonly advancedControls: AdvancedControlsDto | null;
  readonly arrangementContractVersion: "1.0.0";
  readonly durationFrames: number;
  readonly description: string;
  readonly lyrics: string | null;
  readonly referenceUse: ReferenceUseDto;
  readonly parentCandidateSha256: string | null;
}

export interface MusicDeliveryV1Dto {
  readonly rootId: string;
  readonly relativePath: string;
  readonly conflictPolicy: ArtifactConflictPolicy;
}

/** Optional as a whole. When present both nullable fields are explicit; there is no transport
 * default that can be re-created from React state after a restart. */
export interface MusicOrchestrationContextV1Dto {
  readonly workflowId: string | null;
  readonly delivery: MusicDeliveryV1Dto | null;
}

export interface MusicSubmissionV2Dto {
  readonly request: MusicGenerationRequestV2Dto;
  readonly context?: MusicOrchestrationContextV1Dto | null;
}

export interface ExpertMusicSubmissionV2Dto extends MusicSubmissionV2Dto {
  readonly providerId?: string | null;
}

export interface MusicGenerationSubmissionV2Dto {
  readonly requestId: string;
  readonly candidateId: string;
  readonly jobReference: string;
  readonly qualityStatus: "planned";
  readonly idempotentReplay: boolean;
}

export interface RoleContractDto {
  readonly presence: string;
  readonly activity: string;
  readonly register: string;
  readonly foregroundRole: string;
  readonly entryMethod: string;
  readonly exitMethod: string;
}

export interface SectionRolesDto {
  readonly rhythm: RoleContractDto;
  readonly bass: RoleContractDto;
  readonly harmony: RoleContractDto;
  readonly motifCountermelody: RoleContractDto;
  readonly textureSpace: RoleContractDto;
  readonly transitionFill: RoleContractDto;
}

export interface MusicArrangementPreviewSectionV2Dto {
  readonly sectionId: string;
  readonly sectionFunction: string;
  readonly startFrame: number;
  readonly endFrame: number;
  readonly roles: SectionRolesDto;
}

/** A pure compiler projection. It does not demonstrate an executable route, a queued job, or
 * an accepted candidate. */
export interface MusicArrangementPreviewV2Dto {
  readonly compilerVersion: string;
  readonly arrangementPlanSha256: string;
  readonly profileId: StyleProfileId;
  readonly renderScope: RenderScope;
  readonly sections: readonly MusicArrangementPreviewSectionV2Dto[];
}

export interface MusicArrangementCandidateProjectionV2Dto {
  readonly requestId: string;
  readonly candidateId: string;
  readonly productMode: ProductMode;
  readonly styleProfileId: StyleProfileId;
  readonly qualityPolicy: QualityPolicy;
  readonly renderScope: RenderScope;
  readonly densityProfileId: DensityProfileId;
  readonly qualityStatus: string;
  readonly dispatchStatus: "pending" | "accepted";
  readonly jobReference: string | null;
  readonly arrangementPlanSha256: string;
}

const STYLE_PROFILES: readonly StyleProfileId[] = [
  "rock-balanced-v1",
  "rnb-balanced-v1",
  "folk-balanced-v1",
  "rap-balanced-v1",
  "edm-balanced-v1",
  "mainstream-pop-balanced-v1",
  "pop-ballad-balanced-v1",
];
const QUALITY_POLICIES: readonly QualityPolicy[] = ["arrangement_guarded", "candidate_only"];
const RENDER_SCOPES: readonly RenderScope[] = ["full_song", "section", "layer"];
const CANDIDATE_DISPATCH_STATUSES = ["pending", "accepted"] as const;
const COMMAND_ERROR_FIELDS = new Set([
  "code",
  "message",
  "packId",
  "capability",
  "guidance",
  "profileId",
  "route",
  "qualityPolicy",
  "renderScope",
]);
const MAX_COMMAND_ERROR_CODE_CHARS = 128;
const MAX_COMMAND_ERROR_MESSAGE_CHARS = 2_000;
const MAX_COMMAND_ERROR_PACK_ID_CHARS = 128;
const MAX_COMMAND_ERROR_GUIDANCE_CHARS = 2_000;
const MAX_COMMAND_ERROR_ROUTE_CHARS = 128;
const MAX_GENERIC_IPC_ERROR_MESSAGE_CHARS = 512;

/** Creates an opaque user-attempt identity. A retry must retain its already-created id; callers
 * should call this only for an explicit Generate/Re-generate action, never for preview. */
export function createMusicRequestId(): string {
  const random = globalThis.crypto?.getRandomValues;
  if (!random) throw new Error("CLIENT_CRYPTO_UNAVAILABLE: secure request identity is unavailable");
  const bytes = new Uint8Array(8);
  random.call(globalThis.crypto, bytes);
  return `music-request-v2-${Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("")}`;
}

export function previewMusicArrangementV2(request: MusicGenerationRequestV2Dto): Promise<MusicArrangementPreviewV2Dto> {
  return invoke<unknown>("preview_music_arrangement_v2", { request }).then(parseMusicArrangementPreview);
}

export function submitMusicV2(submission: MusicSubmissionV2Dto): Promise<MusicGenerationSubmissionV2Dto> {
  return invoke<unknown>("submit_music_v2", { submission }).then(parseMusicGenerationSubmission);
}

export function submitExpertMusicV2(submission: ExpertMusicSubmissionV2Dto): Promise<MusicGenerationSubmissionV2Dto> {
  return invoke<unknown>("submit_expert_music_v2", { submission }).then(parseMusicGenerationSubmission);
}

export function listMusicCandidatesV2(): Promise<readonly MusicArrangementCandidateProjectionV2Dto[]> {
  return invoke<unknown>("list_music_candidates_v2").then(parseMusicCandidates);
}

export function listAiProviders(): Promise<AiProviderDto[]> {
  return invoke<AiProviderDto[]>("list_ai_providers");
}

export function addAiProvider(provider: AiProviderInputDto): Promise<AiProviderDto> {
  return invoke<AiProviderDto>("add_ai_provider", { provider });
}

export function updateAiProvider(provider: AiProviderInputDto): Promise<AiProviderDto> {
  return invoke<AiProviderDto>("update_ai_provider", { provider });
}

export function removeAiProvider(id: string): Promise<void> {
  return invoke<void>("remove_ai_provider", { id });
}

export function setDefaultAiProvider(id: string): Promise<AiProviderDto> {
  return invoke<AiProviderDto>("set_default_ai_provider", { id });
}

export function testPromptProvider(id: string): Promise<void> {
  return invoke<void>("test_prompt_provider", { id });
}

export type SfxMasteringProfile =
  | "general_transparent"
  | "ui_tonal_soft"
  | "magic_energy"
  | "projectile_whoosh"
  | "impact_heavy"
  | "material_bright"
  | "ambience_natural"
  | "foley_natural"
  | "low_frequency_cinematic";

export interface SfxMasteringMetricsDto {
  readonly peakDbfs: number;
  readonly rmsDbfs: number;
  readonly clipSampleCount: number;
  readonly subBassRatio: number;
  readonly bodyRatio: number;
  readonly presenceRatio: number;
  readonly harshBandRatio: number;
  readonly harshCenterHz: number;
  readonly dominantFrequencyHz: number;
}

export interface SfxMasteringReportDto {
  readonly policyVersion: string;
  readonly profile: SfxMasteringProfile;
  readonly profileFingerprint: string;
  readonly rawWavPath: string;
  readonly rawSha256: string;
  readonly masteredSha256: string;
  readonly auditJsonPath: string;
  readonly auditSha256: string;
  readonly rawMetrics: SfxMasteringMetricsDto;
  readonly finalMetrics: SfxMasteringMetricsDto;
  readonly actionCount: number;
  readonly passed: boolean;
}

export type GenerationKind = "music" | "sfx";
export type JobStatus = "queued" | "running" | "succeeded" | "failed" | "cancelled";

export interface JobErrorDto {
  readonly code: string;
  readonly message: string;
}

export interface ArtifactDeliveryRequestDto {
  readonly rootId: string;
  readonly relativePath: string;
  readonly conflictPolicy: ArtifactConflictPolicy;
}

export interface DeliveredArtifactDto {
  readonly rootId: string;
  readonly relativePath: string;
  readonly path: string;
  readonly bytes: number;
  readonly sha256: string;
}

export interface JobContextDto {
  readonly requestId: string;
  readonly payloadFingerprint?: string | null;
  readonly workflowId?: string | null;
  readonly delivery?: ArtifactDeliveryRequestDto | null;
}

export interface JobResultDto {
  readonly wavPath: string;
  readonly deliveredArtifact?: DeliveredArtifactDto | null;
  readonly sampleRateHz: number;
  readonly channels: number;
  readonly sampleWidthBits: number;
  readonly frames: number;
  readonly bytes: number;
  readonly sha256: string;
  readonly engine: string;
  readonly elapsedSeconds: number;
  readonly generationSeconds: number;
  readonly gpuPeakAllocatedBytes: number;
  readonly gpuPeakReservedBytes: number;
  readonly gpuName: string;
  readonly runtimeRevision: string;
  readonly modelRevision: string;
  readonly mastering?: SfxMasteringReportDto | null;
}

interface JobStateBaseDto {
  readonly jobId: string;
  readonly status: JobStatus;
  readonly progress: number;
  readonly stage: string;
}

export interface MusicJobStateDto extends JobStateBaseDto {
  readonly context?: JobContextDto | null;
  readonly kind: "music";
  readonly result: JobResultDto | null;
  readonly error: JobErrorDto | null;
}

export interface SfxCandidateJobStateDto extends JobStateBaseDto {
  readonly context: null;
  readonly kind: "sfx";
  readonly result: { readonly candidateArtifactAvailable: true; readonly humanReviewRequired: true; readonly qualificationGranted: false } | null;
  readonly error: { readonly code: string } | null;
}

export type JobStateDto = MusicJobStateDto | SfxCandidateJobStateDto;

export interface ProjectOverviewDto {
  readonly projectId: string;
  readonly displayName: string;
  readonly revision: number;
  readonly generatedAssets: readonly { readonly assetId: string }[];
  readonly recentJob: JobStateDto | null;
}

export function getJob(jobId: string): Promise<JobStateDto> {
  return invoke<JobStateDto>("get_job", { jobId });
}

export function getProjectOverview(): Promise<ProjectOverviewDto> {
  return invoke<ProjectOverviewDto>("get_project_overview");
}

export function cancelJob(jobId: string): Promise<JobStateDto> {
  return invoke<JobStateDto>("cancel_job", { jobId });
}

export function getWaveformPeaks(jobId: string, buckets: number): Promise<number[]> {
  return invoke<number[]>("get_waveform_peaks", { jobId, buckets });
}

export function normalizeCommandError(error: unknown): CommandErrorDto {
  const structured = readCommandError(error);
  if (structured) return structured;
  return {
    code: "IPC_ERROR",
    message: boundedGenericIpcErrorMessage(error),
  };
}

function readCommandError(error: unknown): CommandErrorDto | null {
  if (!isPlainRecord(error) || !Object.hasOwn(error, "code") || !Object.hasOwn(error, "message")
    || Object.keys(error).some((key) => !COMMAND_ERROR_FIELDS.has(key))) return null;
  if (!isStableCommandErrorCode(error.code) || !isBoundedCommandErrorText(error.message, MAX_COMMAND_ERROR_MESSAGE_CHARS)) return null;
  if (Object.hasOwn(error, "packId") && !isBoundedIdentifier(error.packId, MAX_COMMAND_ERROR_PACK_ID_CHARS)) return null;
  if (Object.hasOwn(error, "guidance") && !isBoundedCommandErrorText(error.guidance, MAX_COMMAND_ERROR_GUIDANCE_CHARS)) return null;
  if (Object.hasOwn(error, "route") && !isBoundedIdentifier(error.route, MAX_COMMAND_ERROR_ROUTE_CHARS)) return null;
  if (Object.hasOwn(error, "capability") && error.capability !== "music" && error.capability !== "soundEffects") return null;
  if (Object.hasOwn(error, "profileId") && !isStyleProfileId(error.profileId)) return null;
  if (Object.hasOwn(error, "qualityPolicy") && !isOneOf(error.qualityPolicy, QUALITY_POLICIES)) return null;
  if (Object.hasOwn(error, "renderScope") && !isOneOf(error.renderScope, RENDER_SCOPES)) return null;
  return {
    code: error.code,
    message: error.message,
    ...(isBoundedIdentifier(error.packId, MAX_COMMAND_ERROR_PACK_ID_CHARS) ? { packId: error.packId } : {}),
    ...(error.capability === "music" || error.capability === "soundEffects" ? { capability: error.capability } : {}),
    ...(isBoundedCommandErrorText(error.guidance, MAX_COMMAND_ERROR_GUIDANCE_CHARS) ? { guidance: error.guidance } : {}),
    ...(isStyleProfileId(error.profileId) ? { profileId: error.profileId } : {}),
    ...(isBoundedIdentifier(error.route, MAX_COMMAND_ERROR_ROUTE_CHARS) ? { route: error.route } : {}),
    ...(isOneOf(error.qualityPolicy, QUALITY_POLICIES) ? { qualityPolicy: error.qualityPolicy } : {}),
    ...(isOneOf(error.renderScope, RENDER_SCOPES) ? { renderScope: error.renderScope } : {}),
  };
}

function boundedGenericIpcErrorMessage(error: unknown): string {
  const message = typeof error === "string"
    ? error
    : error instanceof Error
      ? error.message
      : "Timbre IPC returned an invalid error payload.";
  const normalized = message.trim();
  if (!normalized) return "Timbre IPC request failed.";
  return normalized.slice(0, MAX_GENERIC_IPC_ERROR_MESSAGE_CHARS);
}

function isStableCommandErrorCode(value: unknown): value is string {
  return typeof value === "string"
    && value.length > 0
    && value.length <= MAX_COMMAND_ERROR_CODE_CHARS
    && /^[A-Z][A-Z0-9_]*$/u.test(value);
}

function isBoundedCommandErrorText(value: unknown, maximumLength: number): value is string {
  return typeof value === "string"
    && value.trim().length > 0
    && value.length <= maximumLength
    && !/[\u0000-\u001f\u007f]/u.test(value);
}

function isBoundedIdentifier(value: unknown, maximumLength: number): value is string {
  return typeof value === "string"
    && value.length > 0
    && value.length <= maximumLength
    && /^[A-Za-z0-9._-]+$/u.test(value);
}

function isPlainRecord(value: unknown): value is Record<string, unknown> {
  if (!isRecord(value)) return false;
  const prototype = Object.getPrototypeOf(value);
  return prototype === Object.prototype || prototype === null;
}

function parseMusicGenerationSubmission(value: unknown): MusicGenerationSubmissionV2Dto {
  const record = exactRecord(value, ["requestId", "candidateId", "jobReference", "qualityStatus", "idempotentReplay"], "MUSIC_SUBMISSION_RESPONSE_INVALID");
  if (!isString(record.requestId) || !isString(record.candidateId) || !isString(record.jobReference)
    || record.qualityStatus !== "planned" || typeof record.idempotentReplay !== "boolean") {
    throw protocolError("MUSIC_SUBMISSION_RESPONSE_INVALID", "music submission response does not match the v2 candidate contract");
  }
  return {
    requestId: record.requestId,
    candidateId: record.candidateId,
    jobReference: record.jobReference,
    qualityStatus: record.qualityStatus,
    idempotentReplay: record.idempotentReplay,
  };
}

function parseMusicArrangementPreview(value: unknown): MusicArrangementPreviewV2Dto {
  const record = exactRecord(value, ["compilerVersion", "arrangementPlanSha256", "profileId", "renderScope", "sections"], "MUSIC_PREVIEW_RESPONSE_INVALID");
  if (!isString(record.compilerVersion) || !isString(record.arrangementPlanSha256)
    || !isStyleProfileId(record.profileId) || !isOneOf(record.renderScope, RENDER_SCOPES)
    || !Array.isArray(record.sections)) {
    throw protocolError("MUSIC_PREVIEW_RESPONSE_INVALID", "music preview response does not match the v2 projection contract");
  }
  const sections = record.sections.map(parsePreviewSection);
  return {
    compilerVersion: record.compilerVersion,
    arrangementPlanSha256: record.arrangementPlanSha256,
    profileId: record.profileId,
    renderScope: record.renderScope,
    sections,
  };
}

function parsePreviewSection(value: unknown): MusicArrangementPreviewSectionV2Dto {
  const record = exactRecord(value, ["sectionId", "sectionFunction", "startFrame", "endFrame", "roles"], "MUSIC_PREVIEW_RESPONSE_INVALID");
  if (!isString(record.sectionId) || !isString(record.sectionFunction)
    || !isSafeNonNegativeInteger(record.startFrame) || !isSafeNonNegativeInteger(record.endFrame)
    || record.endFrame <= record.startFrame) {
    throw protocolError("MUSIC_PREVIEW_RESPONSE_INVALID", "preview section is malformed");
  }
  return {
    sectionId: record.sectionId,
    sectionFunction: record.sectionFunction,
    startFrame: record.startFrame,
    endFrame: record.endFrame,
    roles: parseSectionRoles(record.roles),
  };
}

function parseSectionRoles(value: unknown): SectionRolesDto {
  const record = exactRecord(value, ["rhythm", "bass", "harmony", "motifCountermelody", "textureSpace", "transitionFill"], "MUSIC_PREVIEW_RESPONSE_INVALID");
  return {
    rhythm: parseRoleContract(record.rhythm),
    bass: parseRoleContract(record.bass),
    harmony: parseRoleContract(record.harmony),
    motifCountermelody: parseRoleContract(record.motifCountermelody),
    textureSpace: parseRoleContract(record.textureSpace),
    transitionFill: parseRoleContract(record.transitionFill),
  };
}

function parseRoleContract(value: unknown): RoleContractDto {
  const record = exactRecord(value, ["presence", "activity", "register", "foregroundRole", "entryMethod", "exitMethod"], "MUSIC_PREVIEW_RESPONSE_INVALID");
  if (!isString(record.presence) || !isString(record.activity) || !isString(record.register)
    || !isString(record.foregroundRole) || !isString(record.entryMethod) || !isString(record.exitMethod)) {
    throw protocolError("MUSIC_PREVIEW_RESPONSE_INVALID", "preview role contract is malformed");
  }
  return {
    presence: record.presence,
    activity: record.activity,
    register: record.register,
    foregroundRole: record.foregroundRole,
    entryMethod: record.entryMethod,
    exitMethod: record.exitMethod,
  };
}

function parseMusicCandidates(value: unknown): readonly MusicArrangementCandidateProjectionV2Dto[] {
  if (!Array.isArray(value)) throw protocolError("MUSIC_CANDIDATES_RESPONSE_INVALID", "candidate list must be an array");
  return value.map((entry) => {
    const record = exactRecord(entry, ["requestId", "candidateId", "productMode", "styleProfileId", "qualityPolicy", "renderScope", "densityProfileId", "qualityStatus", "dispatchStatus", "jobReference", "arrangementPlanSha256"], "MUSIC_CANDIDATES_RESPONSE_INVALID");
    if (!isString(record.requestId) || !isString(record.candidateId) || !isOneOf(record.productMode, ["simple", "advanced", "expert"] as const)
      || !isStyleProfileId(record.styleProfileId) || !isOneOf(record.qualityPolicy, QUALITY_POLICIES)
      || !isOneOf(record.renderScope, RENDER_SCOPES) || !isOneOf(record.densityProfileId, ["balanced-v1", "intentional-minimal-v1"] as const)
      || !isString(record.qualityStatus) || !isOneOf(record.dispatchStatus, CANDIDATE_DISPATCH_STATUSES)
      || !(record.jobReference === null || isString(record.jobReference)) || !isString(record.arrangementPlanSha256)) {
      throw protocolError("MUSIC_CANDIDATES_RESPONSE_INVALID", "candidate projection is malformed");
    }
    return {
      requestId: record.requestId,
      candidateId: record.candidateId,
      productMode: record.productMode,
      styleProfileId: record.styleProfileId,
      qualityPolicy: record.qualityPolicy,
      renderScope: record.renderScope,
      densityProfileId: record.densityProfileId,
      qualityStatus: record.qualityStatus,
      dispatchStatus: record.dispatchStatus,
      jobReference: record.jobReference,
      arrangementPlanSha256: record.arrangementPlanSha256,
    };
  });
}

function exactRecord(value: unknown, keys: readonly string[], code: string): Record<string, unknown> {
  if (!isRecord(value) || Object.keys(value).length !== keys.length || keys.some((key) => !(key in value))) {
    throw protocolError(code, "backend returned an unexpected music v2 response shape");
  }
  return value;
}

function protocolError(code: string, message: string): CommandErrorDto {
  return { code, message };
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isString(value: unknown): value is string {
  return typeof value === "string";
}

function isSafeNonNegativeInteger(value: unknown): value is number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0;
}

function isOneOf<const T extends readonly string[]>(value: unknown, values: T): value is T[number] {
  return typeof value === "string" && values.includes(value as T[number]);
}

function isStyleProfileId(value: unknown): value is StyleProfileId {
  return isOneOf(value, STYLE_PROFILES);
}
