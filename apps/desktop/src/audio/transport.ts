export const TRANSPORT_SAMPLE_RATE_HZ = 48_000;

export const TRANSPORT_ERROR = Object.freeze({
  INVALID_ARGUMENT: "TRANSPORT_INVALID_ARGUMENT",
  INVALID_FRAME: "TRANSPORT_INVALID_FRAME",
  INVALID_LOOP: "TRANSPORT_INVALID_LOOP",
  INVALID_RATE: "TRANSPORT_INVALID_RATE",
});

export type TransportStatus = "stopped" | "paused" | "playing";
export type TransportErrorCode = (typeof TRANSPORT_ERROR)[keyof typeof TRANSPORT_ERROR];

export interface TransportLoop {
  readonly startFrame: number;
  readonly endFrame: number;
}

export interface TransportSnapshot {
  readonly status: TransportStatus;
  readonly currentFrame: number;
  readonly currentSeconds: number;
  readonly sampleRateHz: number;
  readonly durationFrames: number;
  readonly playbackRate: number;
  readonly loop: TransportLoop | null;
}

export interface FrameTransportClockOptions {
  readonly sampleRateHz?: number;
  readonly durationFrames: number;
  readonly clockSeconds: () => number;
}

export interface WebAudioLikeContext {
  readonly currentTime: number;
  readonly sampleRate: number;
  readonly state?: string;
  readonly audioWorklet?: {
    addModule(moduleUrl: string): Promise<void>;
  };
  resume?(): Promise<void>;
}

export type MeterWorkletStatus =
  | { readonly mode: "pending" }
  | { readonly mode: "worklet" }
  | {
      readonly mode: "fallback";
      readonly errorCode: "AUDIO_WORKLET_UNAVAILABLE" | "AUDIO_WORKLET_FAILED";
      readonly message?: string;
    };

export interface WebAudioTransportOptions {
  readonly audioContext: WebAudioLikeContext;
  readonly durationFrames: number;
  readonly sampleRateHz?: number;
  readonly meterWorkletModuleUrl?: string;
}

export class TransportError extends Error {
  readonly code: TransportErrorCode;
  readonly details: Record<string, unknown>;

  constructor(code: TransportErrorCode, message: string, details: Record<string, unknown> = {}) {
    super(message);
    this.name = "TransportError";
    this.code = code;
    this.details = details;
  }
}

export class FrameTransportClock {
  readonly sampleRateHz: number;
  readonly durationFrames: number;

  private readonly clockSeconds: () => number;
  private status: TransportStatus = "stopped";
  private anchorFrame = 0;
  private anchorClockSeconds = 0;
  private playbackRate = 1;
  private loopRange: TransportLoop | null = null;

  constructor(options: FrameTransportClockOptions) {
    this.sampleRateHz = options.sampleRateHz ?? TRANSPORT_SAMPLE_RATE_HZ;
    this.durationFrames = options.durationFrames;
    this.clockSeconds = options.clockSeconds;
    assertPositiveInteger(this.sampleRateHz, "sampleRateHz");
    assertNonNegativeInteger(this.durationFrames, "durationFrames");
    if (typeof this.clockSeconds !== "function") {
      throw new TransportError(TRANSPORT_ERROR.INVALID_ARGUMENT, "transport clockSeconds must be a function");
    }
    this.anchorClockSeconds = this.safeClockSeconds();
  }

  snapshot(): TransportSnapshot {
    const currentFrame = this.currentFrame();
    return {
      status: this.status,
      currentFrame,
      currentSeconds: framesToSeconds(currentFrame, this.sampleRateHz),
      sampleRateHz: this.sampleRateHz,
      durationFrames: this.durationFrames,
      playbackRate: this.playbackRate,
      loop: this.loopRange ? { ...this.loopRange } : null,
    };
  }

  play(): TransportSnapshot {
    if (this.status !== "playing") {
      this.anchorFrame = this.currentFrame();
      this.anchorClockSeconds = this.safeClockSeconds();
      this.status = "playing";
    }
    return this.snapshot();
  }

  pause(): TransportSnapshot {
    this.anchorFrame = this.currentFrame();
    this.anchorClockSeconds = this.safeClockSeconds();
    this.status = "paused";
    return this.snapshot();
  }

  stop(): TransportSnapshot {
    this.anchorFrame = 0;
    this.anchorClockSeconds = this.safeClockSeconds();
    this.status = "stopped";
    return this.snapshot();
  }

  seekFrames(frame: number): TransportSnapshot {
    assertFrameInDuration(frame, this.durationFrames);
    this.anchorFrame = frame;
    this.anchorClockSeconds = this.safeClockSeconds();
    return this.snapshot();
  }

  setLoop(loop: TransportLoop): TransportSnapshot {
    assertLoop(loop, this.durationFrames);
    this.loopRange = { startFrame: loop.startFrame, endFrame: loop.endFrame };
    return this.snapshot();
  }

  clearLoop(): TransportSnapshot {
    this.loopRange = null;
    return this.snapshot();
  }

  setPlaybackRate(rate: number): TransportSnapshot {
    if (!Number.isFinite(rate) || rate <= 0 || rate > 4) {
      throw new TransportError(TRANSPORT_ERROR.INVALID_RATE, "transport playback rate must be finite and in (0, 4]", { rate });
    }
    this.anchorFrame = this.currentFrame();
    this.anchorClockSeconds = this.safeClockSeconds();
    this.playbackRate = rate;
    return this.snapshot();
  }

  private currentFrame(): number {
    if (this.status !== "playing") return this.anchorFrame;

    const elapsedSeconds = Math.max(0, this.safeClockSeconds() - this.anchorClockSeconds);
    const elapsedFrames = secondsToFrames(elapsedSeconds * this.playbackRate, this.sampleRateHz);
    const rawFrame = this.anchorFrame + elapsedFrames;
    if (this.loopRange && rawFrame >= this.loopRange.endFrame) {
      const loopLength = this.loopRange.endFrame - this.loopRange.startFrame;
      return this.loopRange.startFrame + positiveModulo(rawFrame - this.loopRange.startFrame, loopLength);
    }
    return Math.min(rawFrame, this.durationFrames);
  }

  private safeClockSeconds(): number {
    const value = this.clockSeconds();
    if (!Number.isFinite(value) || value < 0) {
      throw new TransportError(TRANSPORT_ERROR.INVALID_ARGUMENT, "transport clock must return finite non-negative seconds", {
        value,
      });
    }
    return value;
  }
}

export function createFrameTransportClock(options: FrameTransportClockOptions): FrameTransportClock {
  return new FrameTransportClock(options);
}

export function createWebAudioTransport(options: WebAudioTransportOptions) {
  if (!options.audioContext) {
    throw new TransportError(TRANSPORT_ERROR.INVALID_ARGUMENT, "audioContext is required");
  }
  const clock = new FrameTransportClock({
    sampleRateHz: options.sampleRateHz ?? TRANSPORT_SAMPLE_RATE_HZ,
    durationFrames: options.durationFrames,
    clockSeconds: () => options.audioContext.currentTime,
  });
  let meterStatus: MeterWorkletStatus = { mode: "pending" };

  return {
    clock,
    getMeterStatus(): MeterWorkletStatus {
      return meterStatus;
    },
    async initializeMeterWorklet(): Promise<MeterWorkletStatus> {
      if (!options.meterWorkletModuleUrl || !options.audioContext.audioWorklet?.addModule) {
        meterStatus = {
          mode: "fallback",
          errorCode: "AUDIO_WORKLET_UNAVAILABLE",
        };
        return meterStatus;
      }

      try {
        await options.audioContext.audioWorklet.addModule(options.meterWorkletModuleUrl);
        meterStatus = { mode: "worklet" };
      } catch (error) {
        meterStatus = {
          mode: "fallback",
          errorCode: "AUDIO_WORKLET_FAILED",
          message: error instanceof Error ? error.message : String(error),
        };
      }
      return meterStatus;
    },
    async play(): Promise<TransportSnapshot> {
      if (options.audioContext.state === "suspended" && options.audioContext.resume) {
        await options.audioContext.resume();
      }
      return clock.play();
    },
    pause(): TransportSnapshot {
      return clock.pause();
    },
    stop(): TransportSnapshot {
      return clock.stop();
    },
    seekFrames(frame: number): TransportSnapshot {
      return clock.seekFrames(frame);
    },
    setLoop(loop: TransportLoop): TransportSnapshot {
      return clock.setLoop(loop);
    },
    clearLoop(): TransportSnapshot {
      return clock.clearLoop();
    },
  };
}

export function secondsToFrames(seconds: number, sampleRateHz = TRANSPORT_SAMPLE_RATE_HZ): number {
  if (!Number.isFinite(seconds) || seconds < 0) {
    throw new TransportError(TRANSPORT_ERROR.INVALID_ARGUMENT, "seconds must be finite and non-negative", { seconds });
  }
  assertPositiveInteger(sampleRateHz, "sampleRateHz");
  return Math.round(seconds * sampleRateHz);
}

export function framesToSeconds(frames: number, sampleRateHz = TRANSPORT_SAMPLE_RATE_HZ): number {
  assertNonNegativeInteger(frames, "frames");
  assertPositiveInteger(sampleRateHz, "sampleRateHz");
  return frames / sampleRateHz;
}

export function formatFrameTimecode(frames: number, sampleRateHz = TRANSPORT_SAMPLE_RATE_HZ): string {
  const totalMilliseconds = Math.round(framesToSeconds(frames, sampleRateHz) * 1000);
  const milliseconds = totalMilliseconds % 1000;
  const totalSeconds = Math.floor(totalMilliseconds / 1000);
  const seconds = totalSeconds % 60;
  const totalMinutes = Math.floor(totalSeconds / 60);
  const minutes = totalMinutes % 60;
  const hours = Math.floor(totalMinutes / 60);
  return `${pad(hours, 2)}:${pad(minutes, 2)}:${pad(seconds, 2)}.${pad(milliseconds, 3)}`;
}

function assertLoop(loop: TransportLoop, durationFrames: number): void {
  if (
    !loop ||
    !Number.isInteger(loop.startFrame) ||
    !Number.isInteger(loop.endFrame) ||
    loop.startFrame < 0 ||
    loop.endFrame > durationFrames ||
    loop.startFrame >= loop.endFrame
  ) {
    throw new TransportError(TRANSPORT_ERROR.INVALID_LOOP, "loop must be a non-empty half-open frame range inside the asset", {
      loop,
      durationFrames,
    });
  }
}

function assertFrameInDuration(frame: number, durationFrames: number): void {
  if (!Number.isInteger(frame) || frame < 0 || frame > durationFrames) {
    throw new TransportError(TRANSPORT_ERROR.INVALID_FRAME, "frame must be inside the asset duration", {
      frame,
      durationFrames,
    });
  }
}

function assertPositiveInteger(value: number, name: string): void {
  if (!Number.isInteger(value) || value <= 0) {
    throw new TransportError(TRANSPORT_ERROR.INVALID_ARGUMENT, `${name} must be a positive integer`, { [name]: value });
  }
}

function assertNonNegativeInteger(value: number, name: string): void {
  if (!Number.isInteger(value) || value < 0) {
    throw new TransportError(TRANSPORT_ERROR.INVALID_ARGUMENT, `${name} must be a non-negative integer`, { [name]: value });
  }
}

function positiveModulo(value: number, modulo: number): number {
  return ((value % modulo) + modulo) % modulo;
}

function pad(value: number, width: number): string {
  return String(value).padStart(width, "0");
}
