import assert from "node:assert/strict";
import { mkdir, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import { buildPx047VocalBatchScreening } from "../../tools/music/vocal-batch-screening.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const fixedNow = () => new Date("2026-07-19T14:00:00.000+08:00");

test("PX-047 screens generated PX-044 candidates and keeps best per track", async () => {
  const tempRoot = await mkdtempRoot("px-047-screening-");
  try {
    await writeBatchFixture(tempRoot);
    await writeGeneratedManifest(tempRoot, "party-hook", [
      candidate(101, 88.2, "a".repeat(64)),
      { seed: 102, generation: { ok: false } }
    ]);
    await writeGeneratedManifest(tempRoot, "party-vocal", [candidate(201, 95.5, "b".repeat(64))]);
    await writeGeneratedManifest(tempRoot, "sad-emotional", [
      candidate(301, 91.4, "c".repeat(64)),
      candidate(302, 80.1, "d".repeat(64))
    ]);

    const report = await buildPx047VocalBatchScreening({
      projectRoot: tempRoot,
      batchManifestPath: ".project-evidence/tests/PX-044-vocal-optimization-batch/manifest.json",
      generatedRoot: ".project-evidence/tests/PX-044-vocal-optimization-batch/generated",
      outputDir: ".project-evidence/tests/PX-047-vocal-batch-screening",
      now: fixedNow
    });

    assert.equal(report.task, "PX-047");
    assert.equal(report.status, "px047_batch_screened");
    assert.equal(report.coverage.expected_presets, 3);
    assert.equal(report.coverage.generated_presets, 3);
    assert.equal(report.coverage.pending_presets, 0);
    assert.equal(report.coverage.observed_candidates, 5);
    assert.equal(report.coverage.machine_pass_candidates, 4);
    assert.equal(report.boundaries.model_generation_not_run_by_this_tool, true);
    assert.equal(report.boundaries.final_quality_claim, false);
    assert.equal(report.boundaries.can_replace_mg003, false);

    const party = report.tracks.find((track) => track.track_id === "party");
    const sad = report.tracks.find((track) => track.track_id === "sad");
    assert.deepEqual(
      party.selected_candidates.map((item) => [item.focus, item.seed, item.score]),
      [
        ["vocal_clarity", 201, 95.5],
        ["hook_and_groove", 101, 88.2]
      ]
    );
    assert.equal(sad.selected_candidates.length, 2);
    assert.equal(sad.selected_candidates[0].human_review_required, true);
    assert.equal(sad.selected_candidates[0].final_quality_claim, false);

    await stat(resolve(tempRoot, ".project-evidence/tests/PX-047-vocal-batch-screening/screening-report.json"));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-047-vocal-batch-screening/README.md"));
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-047 reports pending status before the batch is generated", async () => {
  const tempRoot = await mkdtempRoot("px-047-pending-");
  try {
    await writeBatchFixture(tempRoot);
    const report = await buildPx047VocalBatchScreening({
      projectRoot: tempRoot,
      batchManifestPath: ".project-evidence/tests/PX-044-vocal-optimization-batch/manifest.json",
      generatedRoot: ".project-evidence/tests/PX-044-vocal-optimization-batch/generated",
      outputDir: ".project-evidence/tests/PX-047-vocal-batch-screening",
      now: fixedNow
    });
    assert.equal(report.status, "px047_waiting_for_generation_outputs");
    assert.equal(report.coverage.generated_presets, 0);
    assert.equal(report.coverage.pending_presets, 3);
    assert.equal(report.tracks.every((track) => track.selected_candidates.length === 0), true);
    assert.equal(report.next_actions[0].action, "run_px044_generation_batch");
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-047 screening helper can emit a distinct task id for reused music batches", async () => {
  const tempRoot = await mkdtempRoot("px-051-screening-");
  try {
    await writeBatchFixture(tempRoot, "PX-050");
    await writeGeneratedManifest(tempRoot, "party-hook", [candidate(101, 88.2, "a".repeat(64))]);
    await writeGeneratedManifest(tempRoot, "party-vocal", [candidate(201, 95.5, "b".repeat(64))]);
    await writeGeneratedManifest(tempRoot, "sad-emotional", [candidate(301, 91.4, "c".repeat(64))]);

    const report = await buildPx047VocalBatchScreening({
      projectRoot: tempRoot,
      batchManifestPath: ".project-evidence/tests/PX-044-vocal-optimization-batch/manifest.json",
      generatedRoot: ".project-evidence/tests/PX-044-vocal-optimization-batch/generated",
      outputDir: ".project-evidence/tests/PX-051-instrumental-batch-screening",
      taskId: "PX-051",
      now: fixedNow
    });

    assert.equal(report.task, "PX-051");
    assert.equal(report.status, "px051_batch_screened");
    assert.equal(report.source.source_task, "PX-050");
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-047 source is local-only and does not run model generation", async () => {
  const source = await readFile(resolve(root, "tools/music/vocal-batch-screening.mjs"), "utf8");
  assert.match(source, /model_generation_not_run_by_this_tool: true/u);
  assert.match(source, /can_replace_mg003: false/u);
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(source, /run_acestep_spike\.py/u);
});

async function writeBatchFixture(tempRoot, task = "PX-044") {
  const rootDir = resolve(tempRoot, ".project-evidence/tests/PX-044-vocal-optimization-batch");
  await mkdir(rootDir, { recursive: true });
  await writeFile(
    join(rootDir, "manifest.json"),
    JSON.stringify(
      {
        schema_version: 1,
        task,
        batch_policy: { total_presets: 3, total_generation_attempts: 5, keep_best_per_track: 2 },
        presets: [
          preset("party", "Party Song", "party-hook", "hook_and_groove", 2),
          preset("party", "Party Song", "party-vocal", "vocal_clarity", 1),
          preset("sad", "Sad Song", "sad-emotional", "emotional_vocal", 2)
        ]
      },
      null,
      2
    ),
    "utf8"
  );
}

function preset(trackId, title, presetId, focus, seedCount) {
  return {
    track_id: trackId,
    title,
    variant_id: `${presetId}-variant`,
    focus,
    preset_id: presetId,
    preset_path: `presets/${presetId}.json`,
    seed_count: seedCount
  };
}

async function writeGeneratedManifest(tempRoot, presetId, candidates) {
  const dir = resolve(tempRoot, ".project-evidence/tests/PX-044-vocal-optimization-batch/generated", presetId);
  await mkdir(dir, { recursive: true });
  await writeFile(
    join(dir, "manifest.json"),
    JSON.stringify({ status: "generated_selected_for_human_listening", candidates }, null, 2),
    "utf8"
  );
}

function candidate(seed, score, sha256) {
  return {
    seed,
    generation: { ok: true },
    normalization: { ok: true },
    qa_run: { ok: true },
    normalized_audio: { path: `seed-${seed}/normalized-24bit.wav`, bytes: 17280102, sha256 },
    score,
    qa: {
      source: {
        duration_seconds: 60,
        sample_rate_hz: 48000,
        channels: 2,
        peak_dbfs: -3.1,
        rms_dbfs: -16.5
      }
    }
  };
}

async function mkdtempRoot(prefix) {
  const { mkdtemp } = await import("node:fs/promises");
  return mkdtemp(join(tmpdir(), prefix));
}
