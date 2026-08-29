import assert from "node:assert/strict";
import { readFile, rm, stat } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  PX041_STYLE_REQUESTS,
  buildPx041MelodicGroovePack,
} from "../../tools/music/build-px-041-melodic-groove-pack.mjs";
import { PROCEDURAL_BGM_STYLE_PROFILES } from "../../tools/music/procedural-bgm-renderer.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const fixedNow = () => new Date("2026-07-17T22:00:00.000Z");

test("PX-041 builds three melodic groove local music WAV styles", async () => {
  const tempRoot = await mkdtempRoot("px-041-pack-");
  try {
    const manifest = await buildPx041MelodicGroovePack({ projectRoot: tempRoot, now: fixedNow });

    assert.equal(manifest.pack_id, "px-041-melodic-groove-music-pack");
    assert.equal(manifest.quality_intent, "melody_and_groove_repair_current_local_procedural_renderer");
    assert.equal(manifest.duration_seconds, 32);
    assert.equal(manifest.audio_contract.sample_rate_hz, 48000);
    assert.equal(manifest.audio_contract.format, "wav_pcm24");
    assert.equal(manifest.audio_contract.network_required, false);
    assert.equal(manifest.audio_contract.modelpack_required, false);
    assert.deepEqual(manifest.music_features, {
      rhythm_grid: "16th_note",
      has_backbeat: true,
      has_syncopated_bass: true,
      has_melody_motif: true,
      has_phrase_variation: true,
      bar_count: 16,
    });
    assert.deepEqual(
      manifest.structure.segments.map((segment) => [segment.role, segment.start_seconds, segment.end_seconds]),
      [
        ["intro", 0, 4],
        ["loop", 4, 28],
        ["outro", 28, 32],
      ],
    );
    assert.deepEqual(
      manifest.items.map((item) => item.style_profile),
      PX041_STYLE_REQUESTS.map((request) => request.style_profile),
    );
    assert.equal(new Set(manifest.items.map((item) => item.sha256)).size, 3);
    assert.equal(new Set(manifest.items.map((item) => item.render_fingerprint)).size, 3);

    for (const item of manifest.items) {
      assert.match(item.output_relative_path, /^\.project-evidence\/tests\/PX-041\/melodic-groove-pack\/0[1-3]-/u);
      assert.equal(item.audio.frame_count, 1_536_000);
      assert.equal(item.audio.codec, "pcm_s24le");
      assert.equal(item.audio.bit_depth, 24);
      assert.equal(item.arrangement.pattern_period_beats, 16);
      assert.equal(item.music_features.rhythm_grid, "16th_note");
      assert.equal(item.music_features.has_backbeat, true);
      assert.equal(item.music_features.has_syncopated_bass, true);
      assert.equal(item.music_features.has_melody_motif, true);
      assert.equal(item.music_features.motif_period_bars, 4);
      assert.equal(item.quality_proxy.mg003_required, true);
      assert.equal(item.quality_proxy.human_approved, false);
      assert.equal(item.quality_proxy.can_replace_listening_review, false);
      assert.ok(item.stats.peak_dbfs > -14.8, `${item.slot} peak too low for listening: ${item.stats.peak_dbfs}`);
      assert.ok(item.stats.peak_dbfs < -13.0, `${item.slot} peak too hot: ${item.stats.peak_dbfs}`);
      assert.ok(item.stats.rms_dbfs > -35.5, `${item.slot} too sparse for melodic groove: ${item.stats.rms_dbfs}`);
      assert.ok(item.stats.rms_dbfs < -28, `${item.slot} too dense: ${item.stats.rms_dbfs}`);
      assert.ok(item.stats.masking_proxy_db < -5.0, `${item.slot} low-mid masking too high: ${item.stats.masking_proxy_db}`);
      assert.ok(item.stats.roughness_proxy_db < -8.0, `${item.slot} groove transients too rough: ${item.stats.roughness_proxy_db}`);
      assert.ok(item.stats.presence_proxy_db > -20.5, `${item.slot} presence too dark: ${item.stats.presence_proxy_db}`);
      assert.ok(item.stats.transient_focus_proxy_db > 7.5, `${item.slot} groove transients too flat: ${item.stats.transient_focus_proxy_db}`);
      assert.ok(item.stats.stereo_balance_delta < 0.3, `${item.slot} stereo imbalance: ${item.stats.stereo_balance_delta}`);
      assert.equal(item.arrangement.long_structure.length, 3);

      const wav = await readFile(resolve(tempRoot, item.output_relative_path));
      assert.equal(wav.toString("ascii", 0, 4), "RIFF");
      assert.equal(wav.toString("ascii", 8, 12), "WAVE");
      assert.equal(wav.readUInt16LE(22), 2);
      assert.equal(wav.readUInt32LE(24), 48000);
      assert.equal(wav.readUInt16LE(34), 24);
    }

    await stat(resolve(tempRoot, ".project-evidence/tests/PX-041/melodic-groove-pack/manifest.json"));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-041/melodic-groove-pack/README.md"));
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-041 profiles encode melody and groove and keep the local-only source boundary", async () => {
  assert.equal(PROCEDURAL_BGM_STYLE_PROFILES.MELODIC_PIANO_GROOVE, "px041_melodic_piano_groove_songform");
  assert.equal(PROCEDURAL_BGM_STYLE_PROFILES.CRYSTAL_HOOK_GROOVE, "px041_crystal_hook_groove_songform");
  assert.equal(PROCEDURAL_BGM_STYLE_PROFILES.WARM_SYNTH_BASS_GROOVE, "px041_warm_synth_bass_groove_songform");

  const [rendererSource, packSource] = await Promise.all([
    readText("tools/music/procedural-bgm-renderer.mjs"),
    readText("tools/music/build-px-041-melodic-groove-pack.mjs"),
  ]);
  const combined = `${rendererSource}\n${packSource}`;
  assert.match(combined, /synthesizeMelodicGrooveBgm/u);
  assert.match(combined, /PX041_GRID_STEPS_PER_BAR/u);
  assert.match(combined, /PX041_MELODIC_PIANO_MOTIFS/u);
  assert.match(combined, /PX041_CRYSTAL_HOOK_MOTIFS/u);
  assert.match(combined, /PX041_WARM_SYNTH_MOTIFS/u);
  assert.match(combined, /has_melody_motif/u);
  assert.match(combined, /has_backbeat/u);
  assert.match(combined, /has_syncopated_bass/u);
  assert.match(combined, /backbeat_drums/u);
  assert.match(combined, /syncopated/u);
  assert.match(combined, /melody_and_groove_repair_current_local_procedural_renderer/u);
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
