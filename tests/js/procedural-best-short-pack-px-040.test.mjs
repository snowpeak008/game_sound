import assert from "node:assert/strict";
import { readFile, rm, stat } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  PX040_STYLE_REQUESTS,
  buildPx040BestShortPack,
} from "../../tools/music/build-px-040-best-short-pack.mjs";
import { PROCEDURAL_BGM_STYLE_PROFILES } from "../../tools/music/procedural-bgm-renderer.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const fixedNow = () => new Date("2026-07-17T21:30:00.000Z");

test("PX-040 builds three short best-effort local music WAV styles", async () => {
  const tempRoot = await mkdtempRoot("px-040-pack-");
  try {
    const manifest = await buildPx040BestShortPack({ projectRoot: tempRoot, now: fixedNow });

    assert.equal(manifest.pack_id, "px-040-best-effort-short-music-pack");
    assert.equal(manifest.quality_intent, "best_effort_current_local_procedural_renderer_short_music");
    assert.equal(manifest.duration_seconds, 24);
    assert.equal(manifest.audio_contract.sample_rate_hz, 48000);
    assert.equal(manifest.audio_contract.format, "wav_pcm24");
    assert.equal(manifest.audio_contract.network_required, false);
    assert.equal(manifest.audio_contract.modelpack_required, false);
    assert.deepEqual(
      manifest.structure.segments.map((segment) => [segment.role, segment.start_seconds, segment.end_seconds]),
      [
        ["intro", 0, 4],
        ["loop", 4, 20],
        ["outro", 20, 24],
      ],
    );
    assert.deepEqual(
      manifest.items.map((item) => item.style_profile),
      PX040_STYLE_REQUESTS.map((request) => request.style_profile),
    );
    assert.equal(new Set(manifest.items.map((item) => item.sha256)).size, 3);
    assert.equal(new Set(manifest.items.map((item) => item.render_fingerprint)).size, 3);

    for (const item of manifest.items) {
      assert.match(item.output_relative_path, /^\.project-evidence\/tests\/PX-040\/best-short-pack\/0[1-3]-/u);
      assert.equal(item.audio.frame_count, 1_152_000);
      assert.equal(item.audio.codec, "pcm_s24le");
      assert.equal(item.audio.bit_depth, 24);
      assert.equal(item.quality_proxy.mg003_required, true);
      assert.equal(item.quality_proxy.human_approved, false);
      assert.equal(item.quality_proxy.can_replace_listening_review, false);
      assert.ok(item.stats.peak_dbfs > -16, `${item.slot} peak too low for listening: ${item.stats.peak_dbfs}`);
      assert.ok(item.stats.peak_dbfs < -13, `${item.slot} peak too hot: ${item.stats.peak_dbfs}`);
      assert.ok(item.stats.rms_dbfs > -36, `${item.slot} too sparse for best-effort short sample: ${item.stats.rms_dbfs}`);
      assert.ok(item.stats.rms_dbfs < -28, `${item.slot} too dense: ${item.stats.rms_dbfs}`);
      assert.ok(item.stats.masking_proxy_db < -5.2, `${item.slot} low-mid masking too high: ${item.stats.masking_proxy_db}`);
      assert.ok(item.stats.roughness_proxy_db < -15.5, `${item.slot} roughness too high: ${item.stats.roughness_proxy_db}`);
      assert.ok(item.stats.presence_proxy_db > -16.2, `${item.slot} presence too dark: ${item.stats.presence_proxy_db}`);
      assert.ok(item.stats.stereo_balance_delta < 0.35, `${item.slot} stereo imbalance: ${item.stats.stereo_balance_delta}`);
      assert.equal(item.arrangement.long_structure.length, 3);

      const wav = await readFile(resolve(tempRoot, item.output_relative_path));
      assert.equal(wav.toString("ascii", 0, 4), "RIFF");
      assert.equal(wav.toString("ascii", 8, 12), "WAVE");
      assert.equal(wav.readUInt16LE(22), 2);
      assert.equal(wav.readUInt32LE(24), 48000);
      assert.equal(wav.readUInt16LE(34), 24);
    }

    await stat(resolve(tempRoot, ".project-evidence/tests/PX-040/best-short-pack/manifest.json"));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-040/best-short-pack/README.md"));
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-040 profiles are explicit and keep the local-only source boundary", async () => {
  assert.equal(PROCEDURAL_BGM_STYLE_PROFILES.BEST_FELT_PIANO_NOCTURNE, "px040_best_felt_piano_nocturne_short");
  assert.equal(PROCEDURAL_BGM_STYLE_PROFILES.BEST_CRYSTAL_PLUCK_ARP, "px040_best_crystal_pluck_arp_short");
  assert.equal(PROCEDURAL_BGM_STYLE_PROFILES.BEST_WARM_ANALOG_PULSE, "px040_best_warm_analog_pulse_short");

  const [rendererSource, packSource] = await Promise.all([
    readText("tools/music/procedural-bgm-renderer.mjs"),
    readText("tools/music/build-px-040-best-short-pack.mjs"),
  ]);
  const combined = `${rendererSource}\n${packSource}`;
  assert.match(combined, /premium_short/u);
  assert.match(combined, /soft_felt_piano/u);
  assert.match(combined, /crystal_pluck/u);
  assert.match(combined, /sub_bass_round/u);
  assert.match(combined, /best_effort_current_local_procedural_renderer_short_music/u);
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
