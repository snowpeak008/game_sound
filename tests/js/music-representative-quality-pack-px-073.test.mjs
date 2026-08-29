import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, readFile, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";

import { buildPx073MusicRepresentativeQualityPack } from "../../tools/music/music-representative-quality-pack.mjs";

test("PX-073 builds a blinded 3 vocal + 3 instrumental music quality pack while SFX remains blocked", async () => {
  const root = await mkdtemp(join(tmpdir(), "px073-pack-"));
  await writeFixtureSet(root);

  const result = await buildPx073MusicRepresentativeQualityPack({
    projectRoot: root,
    now: () => new Date("2026-07-19T08:00:00.000Z")
  });

  assert.equal(result.status, "px073_music_representative_quality_pack_ready_sfx_blocked");
  assert.equal(result.manifest.summary.selected_vocal_count, 3);
  assert.equal(result.manifest.summary.selected_instrumental_count, 3);
  assert.equal(result.manifest.summary.selected_music_count, 6);
  assert.equal(result.manifest.summary.sfx_generated_audio_count, 0);
  assert.equal(result.manifest.summary.full_three_category_representative_pack_ready, false);
  assert.equal(result.manifest.boundaries.audio_files_copied, false);
  assert.equal(result.manifest.boundaries.audio_files_modified, false);
  assert.equal(result.manifest.boundaries.final_quality_claim, false);
  assert.equal(result.manifest.boundaries.provider_green, false);

  assert.equal(result.manifest.blind_items.length, 6);
  assert.ok(result.manifest.blind_items.every((item) => /^MUSIC-\d\d$/u.test(item.blind_label)));
  assert.ok(result.manifest.blind_items.every((item) => item.audio_exists === true));
  assert.ok(result.manifest.blind_items.every((item) => item.sha256_match === true));
  assert.ok(result.manifest.blind_items.every((item) => !("track_id" in item)));
  assert.equal(result.answerKey.items.length, 6);
  assert.ok(result.answerKey.items.some((item) => item.category === "vocal_music" && item.track_id === "party"));
  assert.ok(result.answerKey.items.some((item) => item.category === "instrumental_music" && item.track_id === "town"));

  const csv = await readFile(join(result.outputRoot, "blind-listening-index.csv"), "utf8");
  assert.match(csv, /blind_label,category,audio_path,sha256/u);
  assert.match(csv, /MUSIC-01/u);
});

test("PX-073 fails closed when a selected audio file is missing", async () => {
  const root = await mkdtemp(join(tmpdir(), "px073-missing-"));
  const fixture = await writeFixtureSet(root, { omitAudioPath: "audio/i3.wav" });

  fixture.repair.items[2].listening_audio_path = "audio/i3.wav";
  await writeJson(resolve(root, ".project-evidence/tests/PX-059-instrumental-loop-repair/manifest.json"), fixture.repair);

  const result = await buildPx073MusicRepresentativeQualityPack({ projectRoot: root });

  assert.equal(result.status, "px073_music_representative_pack_blocked_missing_selected_audio");
  assert.equal(result.manifest.summary.missing_or_mismatched_selected_audio_count, 1);
  assert.equal(result.manifest.summary.music_representative_pack_ready, false);
  assert.equal(result.manifest.boundaries.final_quality_claim, false);
});

test("PX-073 source remains report-only and does not spawn generation, FFmpeg, network or audio copying", async () => {
  const source = await readFile(resolve("tools/music/music-representative-quality-pack.mjs"), "utf8");

  assert.doesNotMatch(source, /\bspawn\b|\bexecFile\b|\bexec\b/iu);
  assert.doesNotMatch(source, /\b(ffmpeg|ffprobe)\.exe\b|["']ffmpeg["']|["']ffprobe["']/iu);
  assert.doesNotMatch(source, /https?:|fetch\s*\(|XMLHttpRequest/iu);
  assert.doesNotMatch(source, /\bcopyFile\b/iu);
});

async function writeFixtureSet(root, { omitAudioPath = null } = {}) {
  const audio = {};
  for (const name of ["v1.wav", "v2.wav", "v3.wav", "v4.wav", "i1.wav", "i2.wav", "i3.wav"]) {
    const rel = `audio/${name}`;
    const bytes = Buffer.from(`fixture-${name}`);
    audio[rel] = { bytes: bytes.byteLength, sha256: sha256(bytes) };
    if (rel !== omitAudioPath) {
      await mkdir(resolve(root, "audio"), { recursive: true });
      await writeFile(resolve(root, rel), bytes);
    }
  }

  const vocal = {
    schema_version: 1,
    task: "PX-047",
    presets: [
      {
        track_id: "party",
        title: "Party",
        focus: "hook",
        preset_id: "party-hook",
        generated_manifest_path: "generated/party-hook/manifest.json",
        candidates: [
          vocalCandidate("party", "Party", "party-hook", "hook", 1, 99.9, "audio/v1.wav", audio),
          vocalCandidate("party", "Party", "party-hook", "hook", 2, 98.1, "audio/v2.wav", audio)
        ]
      },
      {
        track_id: "love",
        title: "Love",
        focus: "emotion",
        preset_id: "love-emotion",
        generated_manifest_path: "generated/love/manifest.json",
        candidates: [vocalCandidate("love", "Love", "love-emotion", "emotion", 3, 99.5, "audio/v3.wav", audio)]
      },
      {
        track_id: "party",
        title: "Party",
        focus: "clarity",
        preset_id: "party-clarity",
        generated_manifest_path: "generated/party-clarity/manifest.json",
        candidates: [vocalCandidate("party", "Party", "party-clarity", "clarity", 4, 99.4, "audio/v4.wav", audio)]
      }
    ]
  };

  const instrumental = {
    schema_version: 1,
    task: "PX-051",
    presets: [
      {
        track_id: "town",
        title: "Town",
        focus: "instrumental_bgm",
        preset_id: "town",
        candidates: [instrumentalCandidate("town", "Town", 11, 99.2), instrumentalCandidate("town", "Town", 12, 98.9)]
      },
      {
        track_id: "rain",
        title: "Rain",
        focus: "instrumental_bgm",
        preset_id: "rain",
        candidates: [instrumentalCandidate("rain", "Rain", 21, 98.7)]
      }
    ]
  };

  const repair = {
    schema_version: 1,
    task: "PX-059",
    status: "px059_instrumental_loop_repair_pack_ready_needs_listening",
    items: [
      repairItem("town", "Town", 1, 11, "audio/i1.wav", audio, 0.001),
      repairItem("rain", "Rain", 1, 21, "audio/i2.wav", audio, 0.002),
      repairItem("town", "Town", 2, 12, "audio/i3.wav", audio, 0.003)
    ]
  };

  const sfx = {
    schema_version: 1,
    task: "PX-056",
    summary: { generated_audio_count: 0 },
    provider_slot: { probe: { ready: false, code: "SFX_MODELPACK_NOT_READY", reason: "no local pack" } }
  };

  const encoding = {
    schema_version: 1,
    task: "PX-071",
    summary: {
      input_integrity_pass_count: 64,
      input_integrity_failure_count: 0,
      legacy_log_encoding_warning_count: 48
    }
  };

  await writeJson(resolve(root, ".project-evidence/tests/PX-047-vocal-batch-screening/screening-report.json"), vocal);
  await writeJson(resolve(root, ".project-evidence/tests/PX-051-instrumental-batch-screening/screening-report.json"), instrumental);
  await writeJson(resolve(root, ".project-evidence/tests/PX-059-instrumental-loop-repair/manifest.json"), repair);
  await writeJson(resolve(root, ".project-evidence/tests/PX-056-sfx-modelpack-batch/manifest.json"), sfx);
  await writeJson(resolve(root, ".project-evidence/tests/PX-071-acestep-lyrics-encoding/lyrics-encoding-report.json"), encoding);

  return { vocal, instrumental, repair, sfx, encoding };
}

function vocalCandidate(trackId, title, presetId, focus, seed, score, relPath, audio) {
  return {
    track_id: trackId,
    title,
    preset_id: presetId,
    focus,
    seed,
    candidate_index: seed,
    machine_pass: true,
    score,
    normalized_audio: { path: relPath, ...audio[relPath] },
    qa: { duration_seconds: 60, sample_rate_hz: 48000, channels: 2, peak_dbfs: -3, rms_dbfs: -18 },
    issues: []
  };
}

function instrumentalCandidate(trackId, title, seed, score) {
  return {
    track_id: trackId,
    title,
    preset_id: trackId,
    focus: "instrumental_bgm",
    seed,
    candidate_index: seed,
    machine_pass: true,
    score,
    normalized_audio: { path: `audio/${trackId}-${seed}.wav`, sha256: "not-used", bytes: 1 },
    qa: { duration_seconds: 60, sample_rate_hz: 48000, channels: 2, peak_dbfs: -3, rms_dbfs: -18 },
    issues: []
  };
}

function repairItem(trackId, title, rank, seed, relPath, audio, boundary) {
  return {
    item_id: `${trackId}-${rank}`,
    track_id: trackId,
    title,
    rank,
    preset_id: trackId,
    focus: "instrumental_bgm",
    seed,
    listening_audio_path: relPath,
    listening_sha256: audio[relPath].sha256,
    listening_bytes: audio[relPath].bytes,
    listening_audio: { duration_seconds: 38, sample_rate_hz: 48000, channels: 2 },
    wrapped_crossfade_metrics: {
      boundary_frame_peak_delta: boundary,
      crossfade_exit_peak_delta: boundary,
      output_peak_dbfs: -3,
      output_rms_dbfs: -17
    },
    repaired_loop_metrics: { classification: "machine_loop_proxy_ok_needs_listening" },
    source_loop_metrics: { classification: "machine_loop_proxy_risky_needs_edit" },
    quality_gate: {
      machine_loop_proxy_repaired: true,
      wrapped_crossfade_boundary_ready: true,
      final_quality_claim: false,
      provider_green: false
    }
  };
}

async function writeJson(path, value) {
  await mkdir(resolve(path, ".."), { recursive: true });
  await writeFile(path, JSON.stringify(value, null, 2) + "\n", "utf8");
}

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}
