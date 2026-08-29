import assert from "node:assert/strict";
import { mkdir, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import { buildPx044VocalOptimizationPresets } from "../../tools/music/build-vocal-optimization-presets.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const fixedNow = () => new Date("2026-07-19T12:40:00.000+08:00");

test("PX-044 expands the PX-043 plan into executable optimization presets", async () => {
  const tempRoot = await mkdtempRoot("px-044-presets-");
  try {
    await writeFixture(tempRoot);
    const manifest = await buildPx044VocalOptimizationPresets({
      projectRoot: tempRoot,
      planPath: ".project-evidence/tests/PX-043-quality-iteration/quality-iteration-plan.json",
      presetDir: "tools/music/vocal_quality_presets",
      outputDir: ".project-evidence/tests/PX-044-vocal-optimization-batch",
      now: fixedNow
    });

    assert.equal(manifest.task, "PX-044");
    assert.equal(manifest.status, "px044_vocal_optimization_presets_ready");
    assert.equal(manifest.batch_policy.total_presets, 6);
    assert.equal(manifest.batch_policy.total_generation_attempts, 48);
    assert.equal(manifest.batch_policy.inference_steps, 8);
    assert.equal(manifest.boundaries.model_generation_not_run_by_this_tool, true);
    assert.equal(manifest.boundaries.final_quality_claim, false);
    assert.equal(manifest.boundaries.provider_green, false);
    assert.equal(manifest.runner.args[0], "tools/music/run-vocal-quality-pack.mjs");
    assert.ok(manifest.runner.args.includes("--preset-manifest"));

    const focuses = new Set(manifest.presets.map((preset) => preset.focus));
    assert.deepEqual([...focuses].sort(), [
      "clean_ballad_mix",
      "emotional_vocal",
      "hook_and_groove",
      "melody_and_structure",
      "premium_arrangement",
      "vocal_clarity"
    ]);

    for (const preset of manifest.presets) {
      assert.equal(preset.seed_count, 8);
      assert.match(preset.preset_path, /^\.project-evidence\/tests\/PX-044-vocal-optimization-batch\/presets\//u);
      const written = JSON.parse(await readFile(resolve(tempRoot, preset.preset_path), "utf8"));
      assert.equal(written.seed_candidates.length, 8);
      assert.equal(new Set(written.seed_candidates).size, 8);
      assert.match(written.caption, /source-development PX-044 optimization candidate/u);
      assert.equal(written.optimization_metadata.final_quality_claim, false);
      assert.equal(written.optimization_metadata.can_replace_mg003, false);
    }

    await stat(resolve(tempRoot, ".project-evidence/tests/PX-044-vocal-optimization-batch/manifest.json"));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-044-vocal-optimization-batch/README.md"));
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-044 runner supports preset manifests without enabling network or generation in the builder", async () => {
  const [builderSource, runnerSource] = await Promise.all([
    readFile(resolve(root, "tools/music/build-vocal-optimization-presets.mjs"), "utf8"),
    readFile(resolve(root, "tools/music/run-vocal-quality-pack.mjs"), "utf8")
  ]);
  assert.match(runnerSource, /--preset-manifest/u);
  assert.match(runnerSource, /--no-default-presets/u);
  assert.match(runnerSource, /expandPresetManifest/u);
  assert.match(runnerSource, /sourcePresetManifestTask/u);
  assert.match(runnerSource, /args\.sourcePresetManifestTask \?\? "PX-044"/u);
  assert.match(runnerSource, /generated_vocal_optimization_batch_for_screening/u);
  assert.doesNotMatch(builderSource, /\bfetch\s*\(/u);
  assert.doesNotMatch(builderSource, /node:child_process/u);
  assert.doesNotMatch(builderSource, /\bspawn\s*\(/u);
  assert.doesNotMatch(builderSource, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(builderSource, /run_acestep_spike\.py/u);
});

async function writeFixture(tempRoot) {
  const planRoot = resolve(tempRoot, ".project-evidence/tests/PX-043-quality-iteration");
  const presetRoot = resolve(tempRoot, "tools/music/vocal_quality_presets");
  await mkdir(planRoot, { recursive: true });
  await mkdir(presetRoot, { recursive: true });
  await writeFile(
    join(planRoot, "quality-iteration-plan.json"),
    JSON.stringify(
      {
        schema_version: 1,
        task: "PX-043",
        source: { review_sha256: "c".repeat(64) },
        next_batch_policy: {
          seeds_per_track: 8,
          prompt_variants_per_track: 3,
          keep_best_per_track: 2,
          inference_steps: 8
        },
        track_plans: [
          trackPlan("party-reunion-60s-zh", 2026071903, 124, "G major", [
            ["party-reunion-60s-zh-opt-1", "hook_and_groove"],
            ["party-reunion-60s-zh-opt-2", "vocal_clarity"],
            ["party-reunion-60s-zh-opt-3", "premium_arrangement"]
          ]),
          trackPlan("love-after-separation-60s-zh", 2026071912, 76, "A minor", [
            ["love-after-separation-60s-zh-opt-1", "emotional_vocal"],
            ["love-after-separation-60s-zh-opt-2", "melody_and_structure"],
            ["love-after-separation-60s-zh-opt-3", "clean_ballad_mix"]
          ])
        ]
      },
      null,
      2
    ),
    "utf8"
  );
  await writePreset(presetRoot, {
    id: "party-reunion-60s-zh",
    title: "今晚把灯点亮",
    duration_seconds: 60,
    seed_candidates: [1, 2, 3],
    bpm: 124,
    keyscale: "G major",
    timesignature: "4",
    vocal_language: "zh",
    caption: "party base caption",
    lyrics: "party lyrics"
  });
  await writePreset(presetRoot, {
    id: "love-after-separation-60s-zh",
    title: "你走以后雨没有停",
    duration_seconds: 60,
    seed_candidates: [4, 5, 6],
    bpm: 76,
    keyscale: "A minor",
    timesignature: "4",
    vocal_language: "zh",
    caption: "sad base caption",
    lyrics: "sad lyrics"
  });
}

function trackPlan(id, selectedSeed, bpm, keyscale, variants) {
  return {
    preset_id: id,
    current_selected_seed: selectedSeed,
    human_status: "accepted_for_iteration_needs_optimization",
    optimization_targets: ["better vocal", "better arrangement"],
    next_generation: {
      recommended_seed_count: 8,
      bpm,
      keyscale,
      vocal_language: "zh",
      prompt_variants: variants.map(([variantId, focus]) => ({
        variant_id: variantId,
        focus,
        caption_addendum: `${focus} addendum`
      }))
    }
  };
}

async function writePreset(rootDir, preset) {
  await writeFile(join(rootDir, `${preset.id}.json`), JSON.stringify(preset, null, 2), "utf8");
}

async function mkdtempRoot(prefix) {
  const { mkdtemp } = await import("node:fs/promises");
  return mkdtemp(join(tmpdir(), prefix));
}
