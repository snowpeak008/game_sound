import assert from "node:assert/strict";
import { mkdtemp, readFile, rm, stat, writeFile, mkdir } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import { buildPx050InstrumentalQualityBatch } from "../../tools/music/build-instrumental-quality-batch.mjs";

const root = resolve(import.meta.dirname, "..", "..");

test("PX-050 builds an executable instrumental quality batch manifest", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px-050-batch-"));
  try {
    await copyPresetFixture(tempRoot);
    const manifest = await buildPx050InstrumentalQualityBatch({
      projectRoot: tempRoot,
      presetDir: "tools/music/instrumental_quality_presets",
      outputDir: ".project-evidence/tests/PX-050-instrumental-quality-batch",
      now: () => new Date("2026-07-19T13:45:00.000+08:00")
    });

    assert.equal(manifest.task, "PX-050");
    assert.equal(manifest.status, "px050_instrumental_batch_ready");
    assert.equal(manifest.batch_policy.preset_count, 2);
    assert.equal(manifest.batch_policy.total_generation_attempts, 16);
    assert.equal(manifest.batch_policy.mode, "instrumental");
    assert.equal(manifest.boundaries.model_generation_not_run_by_this_tool, true);
    assert.equal(manifest.boundaries.final_quality_claim, false);
    assert.equal(manifest.runner.args[0], "tools/music/run-vocal-quality-pack.mjs");
    assert.ok(manifest.runner.args.includes("--preset-manifest"));
    assert.ok(manifest.runner.args.includes(".project-evidence/tests/PX-050-instrumental-quality-batch/manifest.json"));

    for (const preset of manifest.presets) {
      assert.equal(preset.track_id, preset.preset_id);
      assert.equal(preset.focus, "instrumental_bgm");
      assert.equal(preset.instrumental, true);
      assert.equal(preset.seed_count, 8);
      const written = await readJson(resolve(tempRoot, preset.preset_path));
      assert.equal(written.instrumental, true);
      assert.equal(written.vocal_language, "instrumental");
      assert.equal(written.lyrics, "[Instrumental]");
      assert.equal(written.instrumental_batch_metadata.task, "PX-050");
      assert.equal(written.instrumental_batch_metadata.final_quality_claim, false);
    }

    await stat(resolve(tempRoot, ".project-evidence/tests/PX-050-instrumental-quality-batch/manifest.json"));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-050-instrumental-quality-batch/README.md"));
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-050 runner can inherit task identity from preset manifest", async () => {
  const source = await readFile(resolve(root, "tools/music/run-vocal-quality-pack.mjs"), "utf8");
  assert.match(source, /sourcePresetManifestTask/u);
  assert.match(source, /generated_instrumental_batch_for_screening/u);
  assert.doesNotMatch(source, /task: args\.presetManifest \? "PX-044" : "PX-042"/u);
});

test("PX-050 rejects vocal wording in instrumental preset captions", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px-050-invalid-"));
  try {
    const presetRoot = resolve(tempRoot, "tools/music/instrumental_quality_presets");
    await mkdir(presetRoot, { recursive: true });
    const bad = {
      schema_version: 1,
      id: "bad-instrumental",
      title: "Bad",
      duration_seconds: 60,
      instrumental: true,
      seed_candidates: [1],
      bpm: 100,
      keyscale: "C major",
      timesignature: "4",
      vocal_language: "instrumental",
      caption: "No vocals but also a lead vocal should sing the hook.",
      lyrics: "[Instrumental]"
    };
    await writeFile(resolve(presetRoot, "bad.json"), JSON.stringify(bad, null, 2), "utf8");
    await assert.rejects(
      () =>
        buildPx050InstrumentalQualityBatch({
          projectRoot: tempRoot,
          presetDir: "tools/music/instrumental_quality_presets",
          outputDir: ".project-evidence/tests/PX-050-instrumental-quality-batch"
        }),
      /caption contains vocal wording/u
    );
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

async function copyPresetFixture(tempRoot) {
  const presetRoot = resolve(tempRoot, "tools/music/instrumental_quality_presets");
  await mkdir(presetRoot, { recursive: true });
  for (const file of ["game-town-warm-loop-60s.zh.json", "sad-rain-memory-loop-60s.zh.json"]) {
    const text = await readFile(resolve(root, "tools/music/instrumental_quality_presets", file), "utf8");
    await writeFile(resolve(presetRoot, file), text, "utf8");
  }
}

async function readJson(path) {
  return JSON.parse(await readFile(path, "utf8"));
}
