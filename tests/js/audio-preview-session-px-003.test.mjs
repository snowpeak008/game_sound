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

async function loadPreviewSessionModule() {
  if (modulePromise) return modulePromise;
  const sources = new Map([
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
  const transportUrl = `data:text/javascript;base64,${Buffer.from(transformed.get("apps/desktop/src/audio/transport.ts"), "utf8").toString("base64")}`;
  const previewCode = transformed
    .get("apps/desktop/src/audio/preview-session.ts")
    .replace(/from "\.\/transport";/u, `from "${transportUrl}";`);
  const encoded = Buffer.from(previewCode, "utf8").toString("base64");
  modulePromise = import(`data:text/javascript;base64,${encoded}`);
  return modulePromise;
}

test("PX-003 audio preview session controls target selection, play, pause, stop and seek", async () => {
  const preview = await loadPreviewSessionModule();
  let state = preview.createAudioPreviewSessionState({ targets: targets() });

  assert.equal(state.activeTargetId, "candidate:sfx-a");
  state = preview.playAudioPreview(state);
  assert.equal(state.status, "playing");
  assert.equal(state.events.at(-1).eventType, "preview_play_started");

  state = preview.seekAudioPreviewFrames(state, 24_000);
  assert.equal(state.currentFrame, 24_000);
  assert.equal(preview.audioPreviewTimecode(state), "00:00:00.500");

  state = preview.pauseAudioPreview(state);
  assert.equal(state.status, "paused");

  state = preview.selectAudioPreviewTarget(state, "candidate:music-a");
  assert.equal(state.currentFrame, 0);
  assert.equal(state.status, "stopped");

  state = preview.stopAudioPreview(preview.playAudioPreview(state));
  assert.equal(state.status, "stopped");
  assert.equal(state.currentFrame, 0);
});

test("PX-003 audio preview session toggles target loop ranges and blocks missing loops", async () => {
  const preview = await loadPreviewSessionModule();
  let state = preview.createAudioPreviewSessionState({ targets: targets(), activeTargetId: "candidate:music-a" });

  state = preview.toggleAudioPreviewLoop(state);
  assert.equal(state.loopEnabled, true);
  assert.deepEqual(state.loop, { startFrame: 48_000 * 2, endFrame: 48_000 * 14 });

  state = preview.toggleAudioPreviewLoop(state);
  assert.equal(state.loopEnabled, false);
  assert.equal(state.loop, null);

  state = preview.selectAudioPreviewTarget(state, "dialogue:dlg.ui.001.en");
  state = preview.toggleAudioPreviewLoop(state);
  assert.equal(state.loopEnabled, false);
  assert.equal(state.lastErrorCode, preview.AUDIO_PREVIEW_ERROR.LOOP_UNAVAILABLE);
  assert.equal(state.events.at(-1).eventType, "preview_blocked");
});

test("PX-003 audio preview session keeps blocked targets explicit", async () => {
  const preview = await loadPreviewSessionModule();
  let state = preview.createAudioPreviewSessionState({ targets: targets(), activeTargetId: "candidate:sfx-b" });

  state = preview.playAudioPreview(state);
  assert.equal(state.status, "stopped");
  assert.equal(state.lastErrorCode, "AUDIO_PREVIEW_RENDER_REQUIRED");
  assert.equal(state.events.at(-1).eventType, "preview_blocked");
});

test("PX-003 audio preview session rejects raw model, path or audio payload objects", async () => {
  const preview = await loadPreviewSessionModule();

  assert.throws(
    () =>
      preview.createAudioPreviewSessionState({
        targets: [
          {
            ...targets()[0],
            path: "C:/unsafe/audio.wav",
          },
        ],
      }),
    (error) => error instanceof preview.AudioPreviewError && error.code === preview.AUDIO_PREVIEW_ERROR.MODEL_OBJECT_REJECTED,
  );
  assert.throws(
    () =>
      preview.createAudioPreviewSessionState({
        targets: [{ ...targets()[0], targetId: "candidate:sfx-a" }, { ...targets()[0], targetId: "candidate:sfx-a" }],
      }),
    (error) => error instanceof preview.AudioPreviewError && error.code === preview.AUDIO_PREVIEW_ERROR.TARGET_DUPLICATE,
  );
});

test("PX-003 audio preview session source stays local state only", async () => {
  const source = await read("apps/desktop/src/audio/preview-session.ts");

  assert.doesNotMatch(source, /ProjectDocument|project-document|localStorage|sessionStorage|writeFile|@tauri-apps\/api|invoke|\bfetch\s*\(|ffmpeg|child_process|spawn|execFile/u);
});

function targets() {
  return [
    {
      targetId: "candidate:sfx-a",
      sourceKind: "candidate",
      labelKey: "candidate.demo.sfx.a",
      durationFrames: 48_000 * 2,
      playable: true,
    },
    {
      targetId: "candidate:sfx-b",
      sourceKind: "candidate",
      labelKey: "candidate.demo.sfx.b",
      durationFrames: 48_000 * 2,
      playable: false,
      blockedReasonCode: "AUDIO_PREVIEW_RENDER_REQUIRED",
    },
    {
      targetId: "candidate:music-a",
      sourceKind: "candidate",
      labelKey: "candidate.demo.music.a",
      durationFrames: 48_000 * 16,
      playable: true,
      loop: { startFrame: 48_000 * 2, endFrame: 48_000 * 14 },
    },
    {
      targetId: "dialogue:dlg.ui.001.en",
      sourceKind: "dialogue",
      labelKey: "dialogue.demo.en.001",
      durationFrames: 48_000 * 2,
      playable: true,
    },
  ];
}
