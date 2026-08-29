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

async function loadProgressModules() {
  if (modulePromise) return modulePromise;
  const sources = new Map([
    ["apps/desktop/src/audio/preview-progress.ts", await read("apps/desktop/src/audio/preview-progress.ts")],
    ["apps/desktop/src/audio/preview-session.ts", await read("apps/desktop/src/audio/preview-session.ts")],
    ["apps/desktop/src/audio/transport.ts", await read("apps/desktop/src/audio/transport.ts")],
  ]);
  const transformed = new Map();
  for (const [path, source] of sources) {
    const result = await transformWithOxc(source, path, {
      lang: "ts",
      sourcemap: false,
      target: "ES2023",
    });
    assert.deepEqual(
      (result.errors ?? []).map((error) => error.message),
      [],
    );
    transformed.set(path, result.code);
  }

  const transportUrl = dataUrl(transformed.get("apps/desktop/src/audio/transport.ts"));
  const sessionCode = transformed
    .get("apps/desktop/src/audio/preview-session.ts")
    .replace(/from "\.\/transport";/u, `from "${transportUrl}";`);
  const sessionUrl = dataUrl(sessionCode);
  const progressCode = transformed
    .get("apps/desktop/src/audio/preview-progress.ts")
    .replace(/from "\.\/transport";/u, `from "${transportUrl}";`)
    .replace(/from "\.\/preview-session";/u, `from "${sessionUrl}";`);
  modulePromise = Promise.all([import(dataUrl(progressCode)), import(sessionUrl)]).then(([progress, session]) => ({
    progress,
    session,
  }));
  return modulePromise;
}

test("PX-005 progress projection advances non-loop playback and stops at the end frame", async () => {
  const { progress, session } = await loadProgressModules();
  const target = targets().sfx;
  let state = session.createAudioPreviewSessionState({ targets: [target] });
  state = session.seekAudioPreviewFrames(state, 24_000);
  state = session.playAudioPreview(state);

  const anchor = progress.createAudioPreviewProgressAnchor(state, target, 10);
  assert.equal(anchor.startFrame, 24_000);
  assert.equal(anchor.durationFrames, 96_000);

  const midProjection = progress.projectAudioPreviewProgress(anchor, 10.25);
  assert.equal(midProjection.status, "playing");
  assert.equal(midProjection.currentFrame, 36_000);
  assert.equal(midProjection.elapsedFrames, 12_000);

  const midState = progress.applyAudioPreviewProgress(state, midProjection);
  assert.equal(midState.currentFrame, 36_000);
  assert.equal(midState.status, "playing");

  const endProjection = progress.projectAudioPreviewProgress(anchor, 12);
  assert.equal(endProjection.status, "stopped");
  assert.equal(endProjection.currentFrame, 96_000);
  assert.equal(endProjection.reachedEnd, true);

  const endedState = progress.applyAudioPreviewProgress(state, endProjection);
  assert.equal(endedState.currentFrame, 96_000);
  assert.equal(endedState.status, "stopped");
});

test("PX-005 progress projection wraps inside the active loop range", async () => {
  const { progress, session } = await loadProgressModules();
  const target = targets().looping;
  let state = session.createAudioPreviewSessionState({ targets: [target] });
  state = session.seekAudioPreviewFrames(state, 50);
  state = session.toggleAudioPreviewLoop(state);
  state = session.playAudioPreview(state);

  const anchor = progress.createAudioPreviewProgressAnchor(state, target, 2);
  assert.equal(anchor.loopEnabled, true);
  assert.deepEqual(anchor.loop, { startFrame: 20, endFrame: 60 });

  assert.equal(progress.projectAudioPreviewProgress(anchor, 2.5).currentFrame, 55);
  assert.equal(progress.projectAudioPreviewProgress(anchor, 4).currentFrame, 30);
  assert.equal(progress.projectAudioPreviewProgress(anchor, 8).currentFrame, 30);
});

test("PX-005 progress rejects blocked targets and ignores stale projections", async () => {
  const { progress, session } = await loadProgressModules();
  const blocked = targets().blocked;
  let blockedState = session.createAudioPreviewSessionState({ targets: [blocked] });
  blockedState = session.playAudioPreview(blockedState);
  assert.throws(
    () => progress.createAudioPreviewProgressAnchor(blockedState, blocked, 0),
    (error) => error instanceof session.AudioPreviewError && error.code === session.AUDIO_PREVIEW_ERROR.TARGET_BLOCKED,
  );

  const target = targets().sfx;
  let state = session.createAudioPreviewSessionState({ targets: [target] });
  state = session.playAudioPreview(state);
  const paused = session.pauseAudioPreview(state);
  const projection = {
    targetId: "candidate:other",
    currentFrame: 48_000,
    status: "playing",
    elapsedFrames: 48_000,
    reachedEnd: false,
  };
  assert.equal(progress.applyAudioPreviewProgress(paused, projection), paused);
});

test("PX-005 progress remains local state only", async () => {
  const progressSource = await read("apps/desktop/src/audio/preview-progress.ts");

  assert.doesNotMatch(
    progressSource,
    /ProjectDocument|project-document|localStorage|sessionStorage|writeFile|readFile|@tauri-apps\/api|invoke|\bfetch\s*\(|ffmpeg|child_process|spawn|execFile|XMLHttpRequest|WebSocket/u,
  );
});

function targets() {
  return {
    sfx: {
      targetId: "candidate:sfx-candidate-a",
      sourceKind: "candidate",
      labelKey: "candidate.demo.sfx.a",
      durationFrames: 96_000,
      sampleRateHz: 48_000,
      playable: true,
    },
    blocked: {
      targetId: "candidate:sfx-candidate-b",
      sourceKind: "candidate",
      labelKey: "candidate.demo.sfx.b",
      durationFrames: 96_000,
      sampleRateHz: 48_000,
      playable: false,
      blockedReasonCode: "AUDIO_PREVIEW_RENDER_REQUIRED",
    },
    looping: {
      targetId: "candidate:looping",
      sourceKind: "candidate",
      labelKey: "candidate.demo.music.a",
      durationFrames: 100,
      sampleRateHz: 10,
      playable: true,
      loop: { startFrame: 20, endFrame: 60 },
    },
  };
}

function dataUrl(source) {
  return `data:text/javascript;base64,${Buffer.from(source, "utf8").toString("base64")}`;
}
