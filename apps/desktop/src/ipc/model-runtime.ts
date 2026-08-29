import { invoke } from "@tauri-apps/api/core";

import type { CommandErrorDto } from "./generation";

export const GET_MODEL_RUNTIME_OVERVIEW_COMMAND = "get_model_runtime_overview" as const;

export type ModelRuntimeMode = "sourceDevelopment" | "portable";
export type ModelRuntimeCapability = "music" | "soundEffects";
export type ModelPackRuntimeStatus = "installed" | "missing" | "invalid" | "incompatible";

export interface ModelPackRuntimeState {
  readonly packId: string;
  readonly displayName: string;
  readonly capability: ModelRuntimeCapability;
  readonly status: ModelPackRuntimeStatus;
  readonly version: string | null;
  readonly expectedDirectory: string;
  readonly detail: string | null;
}

export interface ModelRuntimeOverview {
  readonly mode: ModelRuntimeMode;
  readonly modelPackDirectory: string;
  readonly musicReady: boolean;
  readonly soundEffectsReady: boolean;
  readonly packs: readonly ModelPackRuntimeState[];
}

export type ModelRuntimeOverviewState =
  | { readonly status: "loading" }
  | { readonly status: "ready"; readonly overview: ModelRuntimeOverview }
  | { readonly status: "refreshing"; readonly previousOverview: ModelRuntimeOverview | null }
  | { readonly status: "error"; readonly error: CommandErrorDto; readonly previousOverview: ModelRuntimeOverview | null };

export interface ModelRuntimeCapabilityGate {
  readonly capability: ModelRuntimeCapability;
  readonly ready: boolean;
  readonly pack: ModelPackRuntimeState | null;
  readonly error: CommandErrorDto | null;
}

const MUSIC_PACK_ID = "acestep-1.5-music";
const SOUND_EFFECTS_PACK_ID = "stable-audio-3-small-sfx";
const OVERVIEW_KEYS = ["mode", "modelPackDirectory", "musicReady", "soundEffectsReady", "packs"] as const;
const PACK_KEYS = ["packId", "displayName", "capability", "status", "version", "expectedDirectory", "detail"] as const;

export class ModelRuntimeOverviewDtoError extends Error {
  readonly code = "MODEL_RUNTIME_OVERVIEW_INVALID";

  constructor(message: string) {
    super(message);
    this.name = "ModelRuntimeOverviewDtoError";
  }
}

export class ModelRuntimeCapabilityGateError extends Error {
  readonly code: string;
  readonly packId?: string;
  readonly capability?: ModelRuntimeCapability;
  readonly guidance?: string;

  constructor(error: CommandErrorDto) {
    super(error.message);
    this.name = "ModelRuntimeCapabilityGateError";
    this.code = error.code;
    this.packId = error.packId;
    this.capability = error.capability;
    this.guidance = error.guidance;
  }
}

/**
 * Reads the backend-owned local ModelPack inventory. This is a read-only IPC
 * projection; it never inspects directories or starts a generation job.
 */
export async function getModelRuntimeOverview(): Promise<ModelRuntimeOverview> {
  const response = await invoke<unknown>(GET_MODEL_RUNTIME_OVERVIEW_COMMAND);
  return parseModelRuntimeOverview(response);
}

/**
 * Rejects every DTO shape other than the frozen camelCase IPC contract. In
 * particular, unknown enum values can never become an implicitly ready pack.
 */
export function parseModelRuntimeOverview(value: unknown): ModelRuntimeOverview {
  if (!isExactRecord(value, OVERVIEW_KEYS)) {
    throw invalidOverview("模型运行状态响应字段不符合冻结合同。");
  }
  if (!isMode(value.mode) || !isNonEmptyString(value.modelPackDirectory)
    || typeof value.musicReady !== "boolean" || typeof value.soundEffectsReady !== "boolean"
    || !Array.isArray(value.packs)) {
    throw invalidOverview("模型运行状态响应包含无效字段。");
  }

  const packs = value.packs.map(parseModelPackRuntimeState);
  const music = onlyCapabilityPack(packs, "music");
  const soundEffects = onlyCapabilityPack(packs, "soundEffects");
  if (!music || !soundEffects || packs.length !== 2) {
    throw invalidOverview("模型运行状态必须精确报告音乐与音效两个 ModelPack。");
  }
  if (music.packId !== MUSIC_PACK_ID || soundEffects.packId !== SOUND_EFFECTS_PACK_ID) {
    throw invalidOverview("模型运行状态返回了未知的产品 ModelPack 标识。");
  }
  if (value.musicReady !== (music.status === "installed")
    || value.soundEffectsReady !== (soundEffects.status === "installed")) {
    throw invalidOverview("模型运行状态的就绪标记与 ModelPack 状态不一致。");
  }

  return {
    mode: value.mode,
    modelPackDirectory: value.modelPackDirectory,
    musicReady: value.musicReady,
    soundEffectsReady: value.soundEffectsReady,
    packs,
  };
}

export function modelRuntimeOverviewSnapshot(state: ModelRuntimeOverviewState): ModelRuntimeOverview | null {
  switch (state.status) {
    case "ready":
      return state.overview;
    case "refreshing":
    case "error":
      return state.previousOverview;
    case "loading":
      return null;
  }
}

export function beginModelRuntimeOverviewRequest(
  current: ModelRuntimeOverviewState,
  preservePreviousOverview: boolean,
): ModelRuntimeOverviewState {
  if (!preservePreviousOverview) return { status: "loading" };
  return {
    status: "refreshing",
    previousOverview: modelRuntimeOverviewSnapshot(current),
  };
}

/** Old refresh responses must never replace a newer request or an unmounted view. */
export function acceptsModelRuntimeOverviewResponse(
  mounted: boolean,
  latestRequestId: number,
  responseRequestId: number,
): boolean {
  return mounted && latestRequestId === responseRequestId;
}

/**
 * UI-only early gate. The backend admission check remains authoritative at
 * submission time; this only prevents knowingly unavailable controls from
 * making an IPC request.
 */
export function getModelRuntimeCapabilityGate(
  state: ModelRuntimeOverviewState,
  capability: ModelRuntimeCapability,
): ModelRuntimeCapabilityGate {
  const snapshot = modelRuntimeOverviewSnapshot(state);
  const pack = snapshot?.packs.find((candidate) => candidate.capability === capability) ?? null;

  if (state.status === "loading") {
    return blockedCapability(capability, pack, {
      code: "MODEL_RUNTIME_STATUS_LOADING",
      message: "正在读取本地模型运行状态；为避免误提交，暂时不能生成。",
      capability,
    });
  }
  if (state.status === "refreshing") {
    return blockedCapability(capability, pack, {
      code: "MODEL_RUNTIME_STATUS_REFRESHING",
      message: "模型状态正在刷新；为避免使用过期状态，暂时不能生成。",
      capability,
    });
  }
  if (state.status === "error") {
    return blockedCapability(capability, pack, state.error);
  }

  const ready = capability === "music" ? state.overview.musicReady : state.overview.soundEffectsReady;
  if (ready && pack?.status === "installed") {
    return { capability, ready: true, pack, error: null };
  }
  if (!pack) {
    return blockedCapability(capability, null, {
      code: "MODEL_RUNTIME_OVERVIEW_INVALID",
      message: "本地后端没有报告所需的 ModelPack。",
      capability,
    });
  }
  return blockedCapability(capability, pack, modelPackStatusError(pack));
}

export function requireModelRuntimeCapability(
  state: ModelRuntimeOverviewState,
  capability: ModelRuntimeCapability,
): void {
  const gate = getModelRuntimeCapabilityGate(state, capability);
  if (!gate.ready && gate.error) throw new ModelRuntimeCapabilityGateError(gate.error);
}

export function commandErrorMessage(error: CommandErrorDto): string {
  return error.guidance ?? error.message;
}

function parseModelPackRuntimeState(value: unknown): ModelPackRuntimeState {
  if (!isExactRecord(value, PACK_KEYS)) {
    throw invalidOverview("ModelPack 状态响应字段不符合冻结合同。");
  }
  if (!isNonEmptyString(value.packId) || !isNonEmptyString(value.displayName)
    || !isCapability(value.capability) || !isPackStatus(value.status)
    || !isNullableString(value.version) || !isNonEmptyString(value.expectedDirectory)
    || !isNullableString(value.detail)) {
    throw invalidOverview("ModelPack 状态响应包含无效字段。");
  }
  return {
    packId: value.packId,
    displayName: value.displayName,
    capability: value.capability,
    status: value.status,
    version: value.version,
    expectedDirectory: value.expectedDirectory,
    detail: value.detail,
  };
}

function onlyCapabilityPack(
  packs: readonly ModelPackRuntimeState[],
  capability: ModelRuntimeCapability,
): ModelPackRuntimeState | null {
  const matches = packs.filter((pack) => pack.capability === capability);
  return matches.length === 1 ? matches[0]! : null;
}

function blockedCapability(
  capability: ModelRuntimeCapability,
  pack: ModelPackRuntimeState | null,
  error: CommandErrorDto,
): ModelRuntimeCapabilityGate {
  return { capability, ready: false, pack, error };
}

function modelPackStatusError(pack: ModelPackRuntimeState): CommandErrorDto {
  const code = pack.status === "missing"
    ? "MODELPACK_NOT_INSTALLED"
    : pack.status === "invalid"
      ? "MODELPACK_INVALID"
      : "MODELPACK_INCOMPATIBLE";
  return {
    code,
    message: pack.detail ?? "本地后端报告该 ModelPack 当前不可用于提交。",
    packId: pack.packId,
    capability: pack.capability,
    ...(pack.detail ? { guidance: pack.detail } : {}),
  };
}

function invalidOverview(message: string): ModelRuntimeOverviewDtoError {
  return new ModelRuntimeOverviewDtoError(message);
}

function isExactRecord(value: unknown, keys: readonly string[]): value is Record<string, unknown> {
  if (!isRecord(value)) return false;
  const actualKeys = Object.keys(value);
  return actualKeys.length === keys.length && keys.every((key) => Object.hasOwn(value, key));
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isNonEmptyString(value: unknown): value is string {
  return typeof value === "string" && value.trim().length > 0;
}

function isNullableString(value: unknown): value is string | null {
  return value === null || typeof value === "string";
}

function isMode(value: unknown): value is ModelRuntimeMode {
  return value === "sourceDevelopment" || value === "portable";
}

function isCapability(value: unknown): value is ModelRuntimeCapability {
  return value === "music" || value === "soundEffects";
}

function isPackStatus(value: unknown): value is ModelPackRuntimeStatus {
  return value === "installed" || value === "missing" || value === "invalid" || value === "incompatible";
}
