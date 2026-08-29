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

async function loadTransportModule() {
  if (modulePromise) return modulePromise;
  const source = await read("apps/desktop/src/audio/transport.ts");
  const result = await transformWithOxc(source, "apps/desktop/src/audio/transport.ts", {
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

test("P1-015 transport seeks and loops on integer sample frames", async () => {
  const transport = await loadTransportModule();
  let audioTime = 0;
  const clock = transport.createFrameTransportClock({
    sampleRateHz: 48_000,
    durationFrames: 48_000 * 60,
    clockSeconds: () => audioTime,
  });

  clock.seekFrames(48_000 * 5);
  clock.setLoop({ startFrame: 48_000 * 6, endFrame: 48_000 * 8 });
  clock.play();

  audioTime = 1;
  assert.equal(clock.snapshot().currentFrame, 48_000 * 6);
  audioTime = 3.5;
  assert.equal(clock.snapshot().currentFrame, 48_000 * 6.5);

  clock.pause();
  const paused = clock.snapshot();
  audioTime = 10;
  assert.equal(clock.snapshot().currentFrame, paused.currentFrame);
  assert.equal(clock.snapshot().status, "paused");
});

test("P1-015 transport stays within one frame over a ten minute clock run", async () => {
  const transport = await loadTransportModule();
  let audioTime = 0;
  const clock = transport.createFrameTransportClock({
    sampleRateHz: 48_000,
    durationFrames: 48_000 * 60 * 20,
    clockSeconds: () => audioTime,
  });
  clock.play();

  for (let tick = 0; tick <= 600 * 60; tick += 1) {
    audioTime = tick / 60;
    const expectedFrame = Math.round(audioTime * 48_000);
    const actualFrame = clock.snapshot().currentFrame;
    assert.equal(Math.abs(actualFrame - expectedFrame) <= 1, true);
  }

  audioTime = 600;
  assert.equal(clock.snapshot().currentFrame, 48_000 * 60 * 10);
  assert.equal(transport.formatFrameTimecode(clock.snapshot().currentFrame), "00:10:00.000");
});

test("P1-015 Web Audio adapter falls back when the meter worklet fails", async () => {
  const transport = await loadTransportModule();
  let resumed = false;
  const adapter = transport.createWebAudioTransport({
    audioContext: {
      currentTime: 12,
      sampleRate: 48_000,
      state: "suspended",
      async resume() {
        resumed = true;
      },
      audioWorklet: {
        async addModule() {
          throw new Error("worklet disabled in fixture");
        },
      },
    },
    durationFrames: 48_000 * 30,
    meterWorkletModuleUrl: "/meter-worklet.js",
  });

  const meterStatus = await adapter.initializeMeterWorklet();
  assert.equal(meterStatus.mode, "fallback");
  assert.equal(meterStatus.errorCode, "AUDIO_WORKLET_FAILED");

  const playSnapshot = await adapter.play();
  assert.equal(resumed, true);
  assert.equal(playSnapshot.status, "playing");
  assert.equal(adapter.getMeterStatus().mode, "fallback");
});

test("P1-015 transport validates ranges and avoids persistent writes or React timers", async () => {
  const transport = await loadTransportModule();
  const source = await read("apps/desktop/src/audio/transport.ts");
  const clock = transport.createFrameTransportClock({
    durationFrames: 48_000,
    clockSeconds: () => 0,
  });

  assert.throws(
    () => clock.seekFrames(48_001),
    (error) => error.name === "TransportError" && error.code === transport.TRANSPORT_ERROR.INVALID_FRAME,
  );
  assert.throws(
    () => clock.setLoop({ startFrame: 20, endFrame: 20 }),
    (error) => error.name === "TransportError" && error.code === transport.TRANSPORT_ERROR.INVALID_LOOP,
  );
  assert.doesNotMatch(source, /ProjectDocument|project-document|localStorage|sessionStorage|writeFile|@tauri-apps\/api|invoke/u);
  assert.doesNotMatch(source, /setInterval|setTimeout|React timer|useEffect/u);
});
