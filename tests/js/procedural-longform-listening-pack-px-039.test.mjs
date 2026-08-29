import assert from "node:assert/strict";
import { readFile, rm, stat } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  PX039_STYLE_REQUESTS,
  buildPx039ListeningPack,
} from "../../tools/music/build-px-039-listening-pack.mjs";
import { PROCEDURAL_BGM_STYLE_PROFILES } from "../../tools/music/procedural-bgm-renderer.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const fixedNow = () => new Date("2026-07-17T20:45:00.000Z");

test("PX-039 builds three offline longform WAV styles for real listening", async () => {
  const tempRoot = await mkdtempRoot("px-039-pack-");
  try {
    const manifest = await buildPx039ListeningPack({ projectRoot: tempRoot, now: fixedNow });

    assert.equal(manifest.pack_id, "px-039-local-longform-listening-pack");
    assert.equal(manifest.duration_seconds, 60);
    assert.equal(manifest.audio_contract.sample_rate_hz, 48000);
    assert.equal(manifest.audio_contract.format, "wav_pcm24");
    assert.equal(manifest.audio_contract.network_required, false);
    assert.equal(manifest.audio_contract.modelpack_required, false);
    assert.deepEqual(
      manifest.structure.segments.map((segment) => segment.role),
      ["intro", "loop", "outro"],
    );
    assert.deepEqual(
      manifest.items.map((item) => item.style_profile),
      PX039_STYLE_REQUESTS.map((request) => request.style_profile),
    );
    assert.equal(new Set(manifest.items.map((item) => item.sha256)).size, 3);
    assert.equal(new Set(manifest.items.map((item) => item.render_fingerprint)).size, 3);

    for (const item of manifest.items) {
      assert.match(item.output_relative_path, /^\.project-evidence\/tests\/PX-039\/listening-pack\/0[1-3]-/u);
      assert.equal(item.audio.frame_count, 2_880_000);
      assert.equal(item.audio.codec, "pcm_s24le");
      assert.equal(item.audio.bit_depth, 24);
      assert.equal(item.quality_proxy.mg003_required, true);
      assert.equal(item.quality_proxy.human_approved, false);
      assert.equal(item.quality_proxy.can_replace_listening_review, false);
      assert.ok(item.stats.peak_dbfs > -24.5, `${item.slot} peak too low: ${item.stats.peak_dbfs}`);
      assert.ok(item.stats.peak_dbfs < -18, `${item.slot} peak too hot: ${item.stats.peak_dbfs}`);
      assert.ok(item.stats.rms_dbfs < -40, `${item.slot} should stay low-density: ${item.stats.rms_dbfs}`);
      assert.ok(item.stats.masking_proxy_db < -4.7, `${item.slot} masking too high: ${item.stats.masking_proxy_db}`);
      assert.ok(item.stats.stereo_balance_delta < 0.5, `${item.slot} stereo imbalance: ${item.stats.stereo_balance_delta}`);
      assert.equal(item.arrangement.long_structure.length, 3);

      const wav = await readFile(resolve(tempRoot, item.output_relative_path));
      assert.equal(wav.toString("ascii", 0, 4), "RIFF");
      assert.equal(wav.toString("ascii", 8, 12), "WAVE");
      assert.equal(wav.readUInt16LE(22), 2);
      assert.equal(wav.readUInt32LE(24), 48000);
      assert.equal(wav.readUInt16LE(34), 24);
    }

    await stat(resolve(tempRoot, ".project-evidence/tests/PX-039/listening-pack/manifest.json"));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-039/listening-pack/README.md"));
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-039 style profiles are distinct and keep the local-only boundary", async () => {
  assert.equal(PROCEDURAL_BGM_STYLE_PROFILES.OPEN_CONSONANT_FELT_PIANO, "px039_open_consonant_felt_piano_longform");
  assert.equal(PROCEDURAL_BGM_STYLE_PROFILES.BRIGHT_PIZZICATO_CLOCKWORK, "px039_bright_pizzicato_clockwork_longform");
  assert.equal(PROCEDURAL_BGM_STYLE_PROFILES.DEEP_FELT_BASS_PULSE, "px039_deep_felt_bass_pulse_longform");

  const [rendererSource, packSource] = await Promise.all([
    readText("tools/music/procedural-bgm-renderer.mjs"),
    readText("tools/music/build-px-039-listening-pack.mjs"),
  ]);
  const combined = `${rendererSource}\n${packSource}`;
  assert.match(combined, /px039_open_consonant_felt_piano_longform/u);
  assert.match(combined, /px039_bright_pizzicato_clockwork_longform/u);
  assert.match(combined, /px039_deep_felt_bass_pulse_longform/u);
  assert.match(combined, /long_structure/u);
  assert.doesNotMatch(combined, /\bfetch\s*\(/u);
  assert.doesNotMatch(combined, /node:child_process/u);
  assert.doesNotMatch(combined, /\bspawn\s*\(/u);
  assert.doesNotMatch(combined, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(combined, /@tauri-apps\/api|localStorage|sessionStorage|saveProjectDocument/u);
});

async function readText(relativePath) {
  return readFile(resolve(root, relativePath), "utf8");
}

async function mkdtempRoot(prefix) {
  const { mkdtemp } = await import("node:fs/promises");
  return mkdtemp(join(tmpdir(), prefix));
}
