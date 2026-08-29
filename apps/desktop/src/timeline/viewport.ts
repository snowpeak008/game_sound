export const TIMELINE_VIEWPORT_ERROR = Object.freeze({
  INVALID_CLIP: "TIMELINE_VIEWPORT_INVALID_CLIP",
  INVALID_VIEWPORT: "TIMELINE_VIEWPORT_INVALID_VIEWPORT",
  INVALID_PEAKS: "TIMELINE_VIEWPORT_INVALID_PEAKS",
});

export type TimelineViewportErrorCode = (typeof TIMELINE_VIEWPORT_ERROR)[keyof typeof TIMELINE_VIEWPORT_ERROR];

export interface TimelineClipModel {
  readonly id: string;
  readonly trackId: string;
  readonly startFrame: number;
  readonly endFrame: number;
  readonly laneIndex: number;
  readonly labelKey?: string;
}

export interface TimelineViewport {
  readonly startFrame: number;
  readonly endFrame: number;
  readonly widthPx: number;
  readonly rowHeightPx: number;
  readonly overscanFrames?: number;
  readonly maxRenderedClips?: number;
}

export interface VisibleTimelineClip extends TimelineClipModel {
  readonly leftPx: number;
  readonly widthPx: number;
  readonly topPx: number;
}

export interface VirtualTimelineIndex {
  readonly totalClips: number;
  readonly durationFrames: number;
  readonly bucketFrames: number;
  readonly buckets: ReadonlyMap<number, readonly number[]>;
  readonly clips: readonly TimelineClipModel[];
}

export interface TimelineViewportPlan {
  readonly visibleClips: readonly VisibleTimelineClip[];
  readonly stats: {
    readonly totalClips: number;
    readonly candidateClipCount: number;
    readonly renderedClipCount: number;
    readonly budgetExceeded: boolean;
  };
}

export interface PeakLevelSummary {
  readonly frames_per_peak: number;
  readonly points_per_channel: number;
}

export interface WaveformViewportPlan {
  readonly levelIndex: number;
  readonly selectedFramesPerPeak: number;
  readonly pointStart: number;
  readonly pointEnd: number;
  readonly pointCount: number;
  readonly framesPerPixel: number;
  readonly degradedResolution: boolean;
}

export interface WaveformViewportOptions {
  readonly levels: readonly PeakLevelSummary[];
  readonly viewportStartFrame: number;
  readonly viewportEndFrame: number;
  readonly viewportWidthPx: number;
  readonly maxPeakPoints?: number;
}

export class TimelineViewportError extends Error {
  readonly code: TimelineViewportErrorCode;
  readonly details: Record<string, unknown>;

  constructor(code: TimelineViewportErrorCode, message: string, details: Record<string, unknown> = {}) {
    super(message);
    this.name = "TimelineViewportError";
    this.code = code;
    this.details = details;
  }
}

export function createVirtualTimelineIndex(
  clips: readonly TimelineClipModel[],
  { bucketFrames = 48_000 * 10 }: { readonly bucketFrames?: number } = {},
): VirtualTimelineIndex {
  assertPositiveInteger(bucketFrames, "bucketFrames", TIMELINE_VIEWPORT_ERROR.INVALID_VIEWPORT);
  const normalized = clips.map((clip, index) => normalizeClip(clip, index));
  const buckets = new Map<number, number[]>();
  let durationFrames = 0;

  for (let index = 0; index < normalized.length; index += 1) {
    const clip = normalized[index];
    if (!clip) continue;
    durationFrames = Math.max(durationFrames, clip.endFrame);
    const firstBucket = Math.floor(clip.startFrame / bucketFrames);
    const lastBucket = Math.floor((clip.endFrame - 1) / bucketFrames);
    for (let bucket = firstBucket; bucket <= lastBucket; bucket += 1) {
      const members = buckets.get(bucket) ?? [];
      members.push(index);
      buckets.set(bucket, members);
    }
  }

  const frozenBuckets = new Map<number, readonly number[]>();
  for (const [bucket, members] of buckets) frozenBuckets.set(bucket, Object.freeze([...members]));
  return {
    totalClips: normalized.length,
    durationFrames,
    bucketFrames,
    buckets: frozenBuckets,
    clips: Object.freeze(normalized),
  };
}

export function queryTimelineViewport(index: VirtualTimelineIndex, viewport: TimelineViewport): TimelineViewportPlan {
  const normalized = normalizeViewport(viewport);
  const queryStart = Math.max(0, normalized.startFrame - normalized.overscanFrames);
  const queryEnd = normalized.endFrame + normalized.overscanFrames;
  const firstBucket = Math.floor(queryStart / index.bucketFrames);
  const lastBucket = Math.floor(Math.max(queryStart, queryEnd - 1) / index.bucketFrames);
  const candidateIds = new Set<number>();

  for (let bucket = firstBucket; bucket <= lastBucket; bucket += 1) {
    for (const clipIndex of index.buckets.get(bucket) ?? []) candidateIds.add(clipIndex);
  }

  const framesPerPixel = (normalized.endFrame - normalized.startFrame) / normalized.widthPx;
  const visible = [...candidateIds]
    .map((clipIndex) => index.clips[clipIndex])
    .filter((clip): clip is TimelineClipModel => {
      if (!clip) return false;
      return clip.endFrame > queryStart && clip.startFrame < queryEnd;
    })
    .sort((left, right) => left.laneIndex - right.laneIndex || left.startFrame - right.startFrame || left.id.localeCompare(right.id));

  const budgetExceeded = visible.length > normalized.maxRenderedClips;
  const rendered = visible.slice(0, normalized.maxRenderedClips).map((clip) => ({
    ...clip,
    leftPx: Math.round((clip.startFrame - normalized.startFrame) / framesPerPixel),
    widthPx: Math.max(1, Math.round((clip.endFrame - clip.startFrame) / framesPerPixel)),
    topPx: clip.laneIndex * normalized.rowHeightPx,
  }));

  return {
    visibleClips: rendered,
    stats: {
      totalClips: index.totalClips,
      candidateClipCount: candidateIds.size,
      renderedClipCount: rendered.length,
      budgetExceeded,
    },
  };
}

export function planWaveformViewport(options: WaveformViewportOptions): WaveformViewportPlan {
  const maxPeakPoints = options.maxPeakPoints ?? 4096;
  assertPositiveInteger(maxPeakPoints, "maxPeakPoints", TIMELINE_VIEWPORT_ERROR.INVALID_VIEWPORT);
  assertPositiveInteger(options.viewportWidthPx, "viewportWidthPx", TIMELINE_VIEWPORT_ERROR.INVALID_VIEWPORT);
  assertFrameRange(options.viewportStartFrame, options.viewportEndFrame, TIMELINE_VIEWPORT_ERROR.INVALID_VIEWPORT);
  if (!Array.isArray(options.levels) || options.levels.length === 0) {
    throw new TimelineViewportError(TIMELINE_VIEWPORT_ERROR.INVALID_PEAKS, "waveform levels must be a non-empty array");
  }

  const levels = options.levels.map(normalizePeakLevel).sort((left, right) => left.frames_per_peak - right.frames_per_peak);
  const rangeFrames = options.viewportEndFrame - options.viewportStartFrame;
  const selectedIndex = levels.findIndex((level) => Math.ceil(rangeFrames / level.frames_per_peak) <= maxPeakPoints);
  const levelIndex = selectedIndex >= 0 ? selectedIndex : levels.length - 1;
  const level = levels[levelIndex];
  if (!level) throw new TimelineViewportError(TIMELINE_VIEWPORT_ERROR.INVALID_PEAKS, "no usable waveform level");

  const pointStart = Math.max(0, Math.floor(options.viewportStartFrame / level.frames_per_peak));
  const pointEnd = Math.min(level.points_per_channel, Math.ceil(options.viewportEndFrame / level.frames_per_peak));
  const pointCount = Math.max(0, pointEnd - pointStart);
  const framesPerPixel = rangeFrames / options.viewportWidthPx;

  return {
    levelIndex,
    selectedFramesPerPeak: level.frames_per_peak,
    pointStart,
    pointEnd,
    pointCount,
    framesPerPixel,
    degradedResolution: pointCount > maxPeakPoints || level.frames_per_peak > framesPerPixel,
  };
}

function normalizeClip(clip: TimelineClipModel, index: number): TimelineClipModel {
  if (!clip || typeof clip.id !== "string" || typeof clip.trackId !== "string") {
    throw new TimelineViewportError(TIMELINE_VIEWPORT_ERROR.INVALID_CLIP, "timeline clip requires id and trackId", { index });
  }
  assertFrameRange(clip.startFrame, clip.endFrame, TIMELINE_VIEWPORT_ERROR.INVALID_CLIP);
  assertNonNegativeInteger(clip.laneIndex, "laneIndex", TIMELINE_VIEWPORT_ERROR.INVALID_CLIP);
  return { ...clip };
}

function normalizeViewport(viewport: TimelineViewport) {
  assertFrameRange(viewport.startFrame, viewport.endFrame, TIMELINE_VIEWPORT_ERROR.INVALID_VIEWPORT);
  assertPositiveInteger(viewport.widthPx, "widthPx", TIMELINE_VIEWPORT_ERROR.INVALID_VIEWPORT);
  assertPositiveInteger(viewport.rowHeightPx, "rowHeightPx", TIMELINE_VIEWPORT_ERROR.INVALID_VIEWPORT);
  const overscanFrames = viewport.overscanFrames ?? 0;
  const maxRenderedClips = viewport.maxRenderedClips ?? 512;
  assertNonNegativeInteger(overscanFrames, "overscanFrames", TIMELINE_VIEWPORT_ERROR.INVALID_VIEWPORT);
  assertPositiveInteger(maxRenderedClips, "maxRenderedClips", TIMELINE_VIEWPORT_ERROR.INVALID_VIEWPORT);
  return {
    ...viewport,
    overscanFrames,
    maxRenderedClips,
  };
}

function normalizePeakLevel(level: PeakLevelSummary): PeakLevelSummary {
  if (!level) throw new TimelineViewportError(TIMELINE_VIEWPORT_ERROR.INVALID_PEAKS, "waveform level is missing");
  assertPositiveInteger(level.frames_per_peak, "frames_per_peak", TIMELINE_VIEWPORT_ERROR.INVALID_PEAKS);
  assertNonNegativeInteger(level.points_per_channel, "points_per_channel", TIMELINE_VIEWPORT_ERROR.INVALID_PEAKS);
  return {
    frames_per_peak: level.frames_per_peak,
    points_per_channel: level.points_per_channel,
  };
}

function assertFrameRange(startFrame: number, endFrame: number, code: TimelineViewportErrorCode): void {
  assertNonNegativeInteger(startFrame, "startFrame", code);
  assertNonNegativeInteger(endFrame, "endFrame", code);
  if (startFrame >= endFrame) {
    throw new TimelineViewportError(code, "timeline frame range must be half-open and non-empty", { startFrame, endFrame });
  }
}

function assertPositiveInteger(value: number, name: string, code: TimelineViewportErrorCode): void {
  if (!Number.isInteger(value) || value <= 0) {
    throw new TimelineViewportError(code, `${name} must be a positive integer`, { [name]: value });
  }
}

function assertNonNegativeInteger(value: number, name: string, code: TimelineViewportErrorCode): void {
  if (!Number.isInteger(value) || value < 0) {
    throw new TimelineViewportError(code, `${name} must be a non-negative integer`, { [name]: value });
  }
}
