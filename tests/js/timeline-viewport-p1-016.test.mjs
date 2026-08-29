import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import { transformWithOxc } from "vite";

const root = resolve(import.meta.dirname, "..", "..");
let modulePromise;

async function read(relativePath) {
  return readFile(resolve(root, relativePath), "utf8");
}

async function loadViewportModule() {
  if (modulePromise) return modulePromise;
  const source = await read("apps/desktop/src/timeline/viewport.ts");
  const result = await transformWithOxc(source, "apps/desktop/src/timeline/viewport.ts", {
    lang: "ts",
    sourcemap: false,
    target: "ES2023",
  });
  assert.deepEqual(
    (result.errors ?? []).map((error) => error.message),
    [],
  );
  const encoded = Buffer.from(result.code, "utf8").toString("base64");
  modulePromise = import(`data:text/javascript;base64,${encoded}`);
  return modulePromise;
}

test("P1-016 virtual timeline queries a narrow viewport out of ten thousand clips", async () => {
  const viewport = await loadViewportModule();
  const clips = Array.from({ length: 10_000 }, (_, index) => ({
    id: `clip-${index}`,
    trackId: `track-${index % 16}`,
    startFrame: index * 48_000,
    endFrame: index * 48_000 + 24_000,
    laneIndex: index % 16,
    labelKey: "timeline.placeholder.clip",
  }));
  const index = viewport.createVirtualTimelineIndex(clips, { bucketFrames: 48_000 * 10 });
  const plan = viewport.queryTimelineViewport(index, {
    startFrame: 4_000 * 48_000,
    endFrame: 4_010 * 48_000,
    widthPx: 1200,
    rowHeightPx: 44,
    overscanFrames: 48_000,
    maxRenderedClips: 128,
  });

  assert.equal(plan.stats.totalClips, 10_000);
  assert.equal(plan.stats.budgetExceeded, false);
  assert.equal(plan.visibleClips.length <= 14, true);
  assert.equal(plan.stats.candidateClipCount <= 32, true);
  assert.ok(plan.visibleClips.every((clip) => clip.endFrame > 3_999 * 48_000 && clip.startFrame < 4_011 * 48_000));
});

test("P1-016 waveform viewport selects a coarser peak level without copying long BGM data", async () => {
  const viewport = await loadViewportModule();
  const frameCount = 48_000 * 60 * 30;
  const levels = Object.freeze([
    Object.freeze({ frames_per_peak: 512, points_per_channel: Math.ceil(frameCount / 512) }),
    Object.freeze({ frames_per_peak: 2048, points_per_channel: Math.ceil(frameCount / 2048) }),
    Object.freeze({ frames_per_peak: 8192, points_per_channel: Math.ceil(frameCount / 8192) }),
    Object.freeze({ frames_per_peak: 32768, points_per_channel: Math.ceil(frameCount / 32768) }),
    Object.freeze({ frames_per_peak: 131072, points_per_channel: Math.ceil(frameCount / 131072) }),
  ]);

  const plan = viewport.planWaveformViewport({
    levels,
    viewportStartFrame: 0,
    viewportEndFrame: frameCount,
    viewportWidthPx: 1200,
    maxPeakPoints: 2400,
  });

  assert.equal(plan.selectedFramesPerPeak, 131072);
  assert.equal(plan.pointCount <= 2400, true);
  assert.equal(plan.degradedResolution, true);
  assert.equal(levels[0].frames_per_peak, 512);
});

test("P1-016 clip rendering degrades by count without mutating canonical clip data", async () => {
  const viewport = await loadViewportModule();
  const clips = Object.freeze(
    Array.from({ length: 500 }, (_, index) =>
      Object.freeze({
        id: `dense-${index}`,
        trackId: "track-dense",
        startFrame: 48_000,
        endFrame: 48_000 * 3,
        laneIndex: index,
      }),
    ),
  );
  const before = JSON.stringify(clips);
  const index = viewport.createVirtualTimelineIndex(clips, { bucketFrames: 48_000 });
  const plan = viewport.queryTimelineViewport(index, {
    startFrame: 0,
    endFrame: 48_000 * 4,
    widthPx: 800,
    rowHeightPx: 36,
    maxRenderedClips: 64,
  });

  assert.equal(plan.stats.budgetExceeded, true);
  assert.equal(plan.visibleClips.length, 64);
  assert.equal(JSON.stringify(clips), before);
});

test("P1-016 viewport planning avoids persistent writes and audio decoding", async () => {
  const viewportSource = await read("apps/desktop/src/timeline/viewport.ts");

  assert.doesNotMatch(viewportSource, /ProjectDocument|project-document|localStorage|sessionStorage|writeFile|@tauri-apps\/api|invoke/u);
  assert.doesNotMatch(viewportSource, /AudioBuffer|decodeAudioData|readFile/u);
});
