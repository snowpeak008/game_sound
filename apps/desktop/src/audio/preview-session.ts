import {
  TRANSPORT_SAMPLE_RATE_HZ,
  formatFrameTimecode,
  type TransportLoop,
  type TransportStatus,
} from "./transport";

export type AudioPreviewSourceKind = "candidate" | "dialogue" | "timeline";
export type AudioPreviewErrorCode = (typeof AUDIO_PREVIEW_ERROR)[keyof typeof AUDIO_PREVIEW_ERROR];

export interface AudioPreviewTarget {
  readonly targetId: string;
  readonly sourceKind: AudioPreviewSourceKind;
  readonly labelKey: string;
  readonly previewProfileId?: string | null;
  readonly sampleRateHz?: number;
  readonly durationFrames: number;
  readonly playable: boolean;
  readonly loop?: TransportLoop | null;
  readonly blockedReasonCode?: string | null;
}

export interface AudioPreviewSessionEvent {
  readonly eventType:
    | "preview_target_selected"
    | "preview_play_started"
    | "preview_paused"
    | "preview_stopped"
    | "preview_seeked"
    | "preview_loop_enabled"
    | "preview_loop_disabled"
    | "preview_blocked";
  readonly targetId?: string;
  readonly frame?: number;
  readonly errorCode?: string;
}

export interface AudioPreviewSessionState {
  readonly targets: readonly AudioPreviewTarget[];
  readonly activeTargetId: string | null;
  readonly status: TransportStatus;
  readonly currentFrame: number;
  readonly loopEnabled: boolean;
  readonly loop: TransportLoop | null;
  readonly lastErrorCode: string | null;
  readonly events: readonly AudioPreviewSessionEvent[];
}

export const AUDIO_PREVIEW_ERROR = Object.freeze({
  TARGET_INVALID: "AUDIO_PREVIEW_TARGET_INVALID",
  TARGET_DUPLICATE: "AUDIO_PREVIEW_TARGET_DUPLICATE",
  TARGET_NOT_FOUND: "AUDIO_PREVIEW_TARGET_NOT_FOUND",
  TARGET_BLOCKED: "AUDIO_PREVIEW_TARGET_BLOCKED",
  LOOP_UNAVAILABLE: "AUDIO_PREVIEW_LOOP_UNAVAILABLE",
  FRAME_INVALID: "AUDIO_PREVIEW_FRAME_INVALID",
  MODEL_OBJECT_REJECTED: "AUDIO_PREVIEW_MODEL_OBJECT_REJECTED",
});

const FORBIDDEN_MODEL_OBJECT_KEYS = new Set([
  "absolute_path",
  "audio_bytes",
  "blob",
  "descriptor_sha256",
  "modelpack_ref",
  "path",
  "provider_result",
  "provider_result_sha256",
  "provenance",
  "render_plan",
  "waveform",
]);

export class AudioPreviewError extends Error {
  readonly code: AudioPreviewErrorCode;
  readonly details: Readonly<Record<string, unknown>>;

  constructor(code: AudioPreviewErrorCode, message: string, details: Readonly<Record<string, unknown>> = {}) {
    super(message);
    this.name = "AudioPreviewError";
    this.code = code;
    this.details = details;
  }
}

export function createAudioPreviewSessionState({
  targets,
  activeTargetId = null,
}: {
  readonly targets: readonly AudioPreviewTarget[];
  readonly activeTargetId?: string | null;
}): AudioPreviewSessionState {
  const normalizedTargets = normalizeTargets(targets);
  const active = activeTargetId ?? normalizedTargets.find((target) => target.playable)?.targetId ?? normalizedTargets[0]?.targetId ?? null;
  if (active !== null) assertTargetExists(normalizedTargets, active);
  return {
    targets: normalizedTargets,
    activeTargetId: active,
    status: "stopped",
    currentFrame: 0,
    loopEnabled: false,
    loop: null,
    lastErrorCode: null,
    events: [],
  };
}

export function selectAudioPreviewTarget(state: AudioPreviewSessionState, targetId: string): AudioPreviewSessionState {
  const target = findTargetOrThrow(state.targets, targetId);
  return appendEvent(
    {
      ...state,
      activeTargetId: target.targetId,
      status: "stopped",
      currentFrame: 0,
      loopEnabled: false,
      loop: null,
      lastErrorCode: null,
    },
    { eventType: "preview_target_selected", targetId: target.targetId },
  );
}

export function playAudioPreview(state: AudioPreviewSessionState): AudioPreviewSessionState {
  const target = activeTarget(state);
  if (!target || !target.playable) {
    const errorCode = target?.blockedReasonCode ?? AUDIO_PREVIEW_ERROR.TARGET_BLOCKED;
    return appendEvent(
      { ...state, status: "stopped", lastErrorCode: errorCode },
      { eventType: "preview_blocked", targetId: target?.targetId, errorCode },
    );
  }
  return appendEvent(
    { ...state, status: "playing", lastErrorCode: null },
    { eventType: "preview_play_started", targetId: target.targetId },
  );
}

export function pauseAudioPreview(state: AudioPreviewSessionState): AudioPreviewSessionState {
  const target = activeTarget(state);
  return appendEvent(
    { ...state, status: "paused", lastErrorCode: null },
    { eventType: "preview_paused", targetId: target?.targetId },
  );
}

export function stopAudioPreview(state: AudioPreviewSessionState): AudioPreviewSessionState {
  const target = activeTarget(state);
  return appendEvent(
    { ...state, status: "stopped", currentFrame: 0, lastErrorCode: null },
    { eventType: "preview_stopped", targetId: target?.targetId },
  );
}

export function seekAudioPreviewFrames(state: AudioPreviewSessionState, frame: number): AudioPreviewSessionState {
  const target = activeTargetOrThrow(state);
  assertFrame(frame, target.durationFrames);
  return appendEvent(
    { ...state, currentFrame: frame, lastErrorCode: null },
    { eventType: "preview_seeked", targetId: target.targetId, frame },
  );
}

export function toggleAudioPreviewLoop(state: AudioPreviewSessionState): AudioPreviewSessionState {
  const target = activeTarget(state);
  if (!target?.loop) {
    return appendEvent(
      { ...state, loopEnabled: false, loop: null, lastErrorCode: AUDIO_PREVIEW_ERROR.LOOP_UNAVAILABLE },
      { eventType: "preview_blocked", targetId: target?.targetId, errorCode: AUDIO_PREVIEW_ERROR.LOOP_UNAVAILABLE },
    );
  }
  if (state.loopEnabled) {
    return appendEvent(
      { ...state, loopEnabled: false, loop: null, lastErrorCode: null },
      { eventType: "preview_loop_disabled", targetId: target.targetId },
    );
  }
  return appendEvent(
    { ...state, loopEnabled: true, loop: { ...target.loop }, lastErrorCode: null },
    { eventType: "preview_loop_enabled", targetId: target.targetId },
  );
}

export function activeAudioPreviewTarget(state: AudioPreviewSessionState): AudioPreviewTarget | null {
  return activeTarget(state);
}

export function audioPreviewTimecode(state: AudioPreviewSessionState): string {
  const target = activeTarget(state);
  return formatFrameTimecode(state.currentFrame, target?.sampleRateHz ?? TRANSPORT_SAMPLE_RATE_HZ);
}

function normalizeTargets(targets: readonly AudioPreviewTarget[]): readonly AudioPreviewTarget[] {
  const seen = new Set<string>();
  return targets.map((target) => {
    const normalized = normalizeTarget(target);
    if (seen.has(normalized.targetId)) {
      throw new AudioPreviewError(AUDIO_PREVIEW_ERROR.TARGET_DUPLICATE, "audio preview target id must be unique", {
        targetId: normalized.targetId,
      });
    }
    seen.add(normalized.targetId);
    return normalized;
  });
}

function normalizeTarget(target: AudioPreviewTarget): AudioPreviewTarget {
  rejectModelObject(target);
  const sampleRateHz = target.sampleRateHz ?? TRANSPORT_SAMPLE_RATE_HZ;
  const previewProfileId = target.previewProfileId ?? null;
  if (
    !/^[a-zA-Z0-9._:-]{1,160}$/u.test(target.targetId) ||
    !["candidate", "dialogue", "timeline"].includes(target.sourceKind) ||
    !target.labelKey ||
    (previewProfileId !== null && !/^[a-z0-9._:-]{1,96}$/u.test(previewProfileId)) ||
    !Number.isInteger(sampleRateHz) ||
    sampleRateHz <= 0 ||
    !Number.isInteger(target.durationFrames) ||
    target.durationFrames <= 0 ||
    typeof target.playable !== "boolean"
  ) {
    throw new AudioPreviewError(AUDIO_PREVIEW_ERROR.TARGET_INVALID, "audio preview target is invalid", {
      targetId: target.targetId,
    });
  }
  const loop = target.loop ?? null;
  if (loop) assertLoop(loop, target.durationFrames);
  return {
    targetId: target.targetId,
    sourceKind: target.sourceKind,
    labelKey: target.labelKey,
    previewProfileId,
    sampleRateHz,
    durationFrames: target.durationFrames,
    playable: target.playable,
    loop: loop ? { ...loop } : null,
    blockedReasonCode: target.blockedReasonCode ?? null,
  };
}

function rejectModelObject(value: object): void {
  for (const key of Object.keys(value)) {
    if (FORBIDDEN_MODEL_OBJECT_KEYS.has(key)) {
      throw new AudioPreviewError(AUDIO_PREVIEW_ERROR.MODEL_OBJECT_REJECTED, "audio preview targets accept summary refs only", {
        key,
      });
    }
  }
}

function assertLoop(loop: TransportLoop, durationFrames: number): void {
  if (
    !Number.isInteger(loop.startFrame) ||
    !Number.isInteger(loop.endFrame) ||
    loop.startFrame < 0 ||
    loop.endFrame > durationFrames ||
    loop.startFrame >= loop.endFrame
  ) {
    throw new AudioPreviewError(AUDIO_PREVIEW_ERROR.TARGET_INVALID, "audio preview loop is invalid", { loop, durationFrames });
  }
}

function assertFrame(frame: number, durationFrames: number): void {
  if (!Number.isInteger(frame) || frame < 0 || frame > durationFrames) {
    throw new AudioPreviewError(AUDIO_PREVIEW_ERROR.FRAME_INVALID, "audio preview frame is outside target duration", {
      frame,
      durationFrames,
    });
  }
}

function assertTargetExists(targets: readonly AudioPreviewTarget[], targetId: string): void {
  findTargetOrThrow(targets, targetId);
}

function activeTargetOrThrow(state: AudioPreviewSessionState): AudioPreviewTarget {
  const target = activeTarget(state);
  if (!target) {
    throw new AudioPreviewError(AUDIO_PREVIEW_ERROR.TARGET_NOT_FOUND, "audio preview active target is missing", {
      targetId: state.activeTargetId,
    });
  }
  return target;
}

function activeTarget(state: AudioPreviewSessionState): AudioPreviewTarget | null {
  if (!state.activeTargetId) return null;
  return state.targets.find((target) => target.targetId === state.activeTargetId) ?? null;
}

function findTargetOrThrow(targets: readonly AudioPreviewTarget[], targetId: string): AudioPreviewTarget {
  const target = targets.find((item) => item.targetId === targetId);
  if (!target) {
    throw new AudioPreviewError(AUDIO_PREVIEW_ERROR.TARGET_NOT_FOUND, "audio preview target was not found", { targetId });
  }
  return target;
}

function appendEvent(state: AudioPreviewSessionState, event: AudioPreviewSessionEvent): AudioPreviewSessionState {
  return {
    ...state,
    events: [...state.events, event],
  };
}
