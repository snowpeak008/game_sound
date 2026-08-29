import { TRANSPORT_SAMPLE_RATE_HZ, secondsToFrames, type TransportLoop } from "./transport";
import {
  AUDIO_PREVIEW_ERROR,
  AudioPreviewError,
  type AudioPreviewSessionState,
  type AudioPreviewTarget,
} from "./preview-session";

export interface AudioPreviewProgressAnchor {
  readonly targetId: string;
  readonly startedAtSeconds: number;
  readonly startFrame: number;
  readonly sampleRateHz: number;
  readonly durationFrames: number;
  readonly loopEnabled: boolean;
  readonly loop: TransportLoop | null;
}

export interface AudioPreviewProgressProjection {
  readonly targetId: string;
  readonly currentFrame: number;
  readonly status: "playing" | "stopped";
  readonly elapsedFrames: number;
  readonly reachedEnd: boolean;
}

export function createAudioPreviewProgressAnchor(
  state: AudioPreviewSessionState,
  target: AudioPreviewTarget,
  clockSeconds: number,
): AudioPreviewProgressAnchor {
  assertClockSeconds(clockSeconds);
  if (!state.targets.some((item) => item.targetId === target.targetId)) {
    throw new AudioPreviewError(AUDIO_PREVIEW_ERROR.TARGET_NOT_FOUND, "audio preview progress target is not in session", {
      targetId: target.targetId,
    });
  }
  if (!target.playable) {
    throw new AudioPreviewError(AUDIO_PREVIEW_ERROR.TARGET_BLOCKED, "audio preview progress target is blocked", {
      targetId: target.targetId,
      blockedReasonCode: target.blockedReasonCode ?? null,
    });
  }
  if (state.status !== "playing" || state.activeTargetId !== target.targetId) {
    throw new AudioPreviewError(AUDIO_PREVIEW_ERROR.TARGET_INVALID, "audio preview progress requires the active playing target", {
      activeTargetId: state.activeTargetId,
      targetId: target.targetId,
      status: state.status,
    });
  }

  const sampleRateHz = target.sampleRateHz ?? TRANSPORT_SAMPLE_RATE_HZ;
  assertPositiveInteger(sampleRateHz, "sampleRateHz");
  assertPositiveInteger(target.durationFrames, "durationFrames");
  if (state.loop) assertLoop(state.loop, target.durationFrames);

  return {
    targetId: target.targetId,
    startedAtSeconds: clockSeconds,
    startFrame: clampFrame(state.currentFrame, target.durationFrames),
    sampleRateHz,
    durationFrames: target.durationFrames,
    loopEnabled: Boolean(state.loopEnabled && state.loop),
    loop: state.loopEnabled && state.loop ? { ...state.loop } : null,
  };
}

export function projectAudioPreviewProgress(
  anchor: AudioPreviewProgressAnchor,
  clockSeconds: number,
): AudioPreviewProgressProjection {
  assertAnchor(anchor);
  assertClockSeconds(clockSeconds);

  const elapsedSeconds = Math.max(0, clockSeconds - anchor.startedAtSeconds);
  const elapsedFrames = secondsToFrames(elapsedSeconds, anchor.sampleRateHz);
  const rawFrame = anchor.startFrame + elapsedFrames;

  if (anchor.loopEnabled && anchor.loop) {
    return {
      targetId: anchor.targetId,
      currentFrame: projectLoopFrame(rawFrame, anchor.loop),
      status: "playing",
      elapsedFrames,
      reachedEnd: false,
    };
  }

  const currentFrame = Math.min(rawFrame, anchor.durationFrames);
  const reachedEnd = currentFrame >= anchor.durationFrames;
  return {
    targetId: anchor.targetId,
    currentFrame,
    status: reachedEnd ? "stopped" : "playing",
    elapsedFrames,
    reachedEnd,
  };
}

export function applyAudioPreviewProgress(
  state: AudioPreviewSessionState,
  projection: AudioPreviewProgressProjection,
): AudioPreviewSessionState {
  if (state.status !== "playing" || state.activeTargetId !== projection.targetId) {
    return state;
  }
  return {
    ...state,
    status: projection.status,
    currentFrame: projection.currentFrame,
    lastErrorCode: null,
  };
}

function assertAnchor(anchor: AudioPreviewProgressAnchor): void {
  if (
    !anchor ||
    !anchor.targetId ||
    !Number.isInteger(anchor.startFrame) ||
    !Number.isInteger(anchor.sampleRateHz) ||
    !Number.isInteger(anchor.durationFrames) ||
    anchor.sampleRateHz <= 0 ||
    anchor.durationFrames <= 0 ||
    anchor.startFrame < 0 ||
    anchor.startFrame > anchor.durationFrames
  ) {
    throw new AudioPreviewError(AUDIO_PREVIEW_ERROR.TARGET_INVALID, "audio preview progress anchor is invalid", {
      anchor,
    });
  }
  assertClockSeconds(anchor.startedAtSeconds);
  if (anchor.loop) assertLoop(anchor.loop, anchor.durationFrames);
  if (anchor.loopEnabled && !anchor.loop) {
    throw new AudioPreviewError(AUDIO_PREVIEW_ERROR.LOOP_UNAVAILABLE, "audio preview progress loop is missing");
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
    throw new AudioPreviewError(AUDIO_PREVIEW_ERROR.TARGET_INVALID, "audio preview progress loop is invalid", {
      loop,
      durationFrames,
    });
  }
}

function assertClockSeconds(value: number): void {
  if (!Number.isFinite(value) || value < 0) {
    throw new AudioPreviewError(AUDIO_PREVIEW_ERROR.FRAME_INVALID, "audio preview progress clock must be finite seconds", {
      value,
    });
  }
}

function assertPositiveInteger(value: number, name: string): void {
  if (!Number.isInteger(value) || value <= 0) {
    throw new AudioPreviewError(AUDIO_PREVIEW_ERROR.TARGET_INVALID, `${name} must be a positive integer`, {
      [name]: value,
    });
  }
}

function clampFrame(frame: number, durationFrames: number): number {
  if (!Number.isInteger(frame)) {
    throw new AudioPreviewError(AUDIO_PREVIEW_ERROR.FRAME_INVALID, "audio preview progress frame must be an integer", {
      frame,
      durationFrames,
    });
  }
  return Math.max(0, Math.min(frame, durationFrames));
}

function projectLoopFrame(rawFrame: number, loop: TransportLoop): number {
  if (rawFrame < loop.endFrame) return rawFrame;
  const loopLength = loop.endFrame - loop.startFrame;
  return loop.startFrame + positiveModulo(rawFrame - loop.startFrame, loopLength);
}

function positiveModulo(value: number, modulo: number): number {
  return ((value % modulo) + modulo) % modulo;
}
