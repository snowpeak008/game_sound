import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  PX070_STATUS_READY,
  buildPx070AceStepGenerationRecoveryPack,
  buildRecoveryPolicyCases,
  classifyAceStepCandidate
} from "../../tools/music/acestep-generation-recovery-pack.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const fixedNow = () => new Date("2026-07-19T14:05:00.000Z");

test("PX-070 summarizes actual ACE-Step run inventory and recovery actions without copying logs", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px070-recovery-"));
  try {
    await writeGateAndQueue(tempRoot);
    await writeBatchRuns(tempRoot);
    const manifest = await buildPx070AceStepGenerationRecoveryPack({
      projectRoot: tempRoot,
      outputDir: ".project-evidence/tests/PX-070-acestep-generation-recovery",
      now: fixedNow
    });

    assert.equal(manifest.status, PX070_STATUS_READY);
    assert.equal(manifest.summary.queue_item_count, 2);
    assert.equal(manifest.summary.actual_run_manifest_count, 1);
    assert.equal(manifest.summary.preset_manifest_count, 2);
    assert.equal(manifest.summary.candidate_count, 4);
    assert.equal(manifest.summary.ready_candidate_count, 1);
    assert.equal(manifest.summary.failed_or_incomplete_candidate_count, 3);
    assert.equal(manifest.summary.retry_generation_candidate_count, 1);
    assert.equal(manifest.summary.reprocess_candidate_count, 1);
    assert.equal(manifest.summary.qa_rerun_candidate_count, 1);
    assert.equal(manifest.boundaries.active_model_inference_run_by_this_task, false);
    assert.equal(manifest.boundaries.full_stdout_copied, false);

    const matrixPath = resolve(tempRoot, manifest.recovery_matrix.output_path);
    await stat(matrixPath);
    const matrixText = await readFile(matrixPath, "utf8");
    assert.doesNotMatch(matrixText, /very long stderr/u);
    const matrix = JSON.parse(matrixText);
    assert.equal(matrix.actual_run_inventory.issues.length, 1);
    assert.equal(matrix.actual_run_inventory.issues[0].kind, "batch_manifest_missing");
    assert.ok(matrix.actual_run_inventory.candidates.some((item) => item.failure_code === "music_runtime_timeout"));
    assert.ok(matrix.actual_run_inventory.candidates.some((item) => item.recommended_action === "reprocess_from_raw_audio_after_clean_staging"));
    assert.ok(matrix.actual_run_inventory.candidates.some((item) => item.recommended_action === "rerun_machine_qa_from_normalized_audio"));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-070-acestep-generation-recovery/manifest.json"));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-070-acestep-generation-recovery/README.md"));
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-070 classifies ACE-Step runtime failure modes deterministically", () => {
  assert.deepEqual(classifyAceStepCandidate({ generation: { ok: false, code: 124 } }).failure_code, "music_runtime_timeout");
  assert.deepEqual(
    classifyAceStepCandidate({ generation: { ok: false, stderr: "CUDA out of memory" } }).recommended_action,
    "retry_serial_with_lower_resource_profile"
  );
  assert.deepEqual(
    classifyAceStepCandidate({ generation: { ok: false, message: "cancelled by user" } }).recommended_action,
    "mark_cancelled_no_auto_retry"
  );
  assert.deepEqual(
    classifyAceStepCandidate({ generation: { ok: false, message: "MUSIC_ASSET_MISSING Required ACE-Step files are missing" } }).state,
    "hard_blocked"
  );
  assert.equal(buildRecoveryPolicyCases().length, 10);
});

test("PX-070 source remains matrix-only and does not spawn generation or modify audio", async () => {
  const source = await readFile(resolve(root, "tools/music/acestep-generation-recovery-pack.mjs"), "utf8");
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(source, /\bunlink\b|\brm\b|\brename\b|\bcopyFile\b/u);
  assert.match(source, /recovery_matrix_only: true/u);
  assert.match(source, /active_model_inference_run_by_this_task: false/u);
  assert.match(source, /audio_files_modified: false/u);
  assert.match(source, /final_quality_claim: false/u);
});

async function writeGateAndQueue(tempRoot) {
  await writeJson(resolve(tempRoot, ".project-evidence/tests/PX-069-acestep-source-development-gate/manifest.json"), {
    schema_version: 1,
    task: "PX-069",
    summary: {
      source_development_generation_allowed: true
    }
  });
  await writeJson(resolve(tempRoot, ".project-evidence/tests/PX-069-acestep-source-development-gate/generation-queue.source-stage.json"), {
    schema_version: 1,
    task: "PX-069",
    queue_items: [
      {
        queue_id: "ready-batch",
        output_root: ".project-evidence/tests/PX-044-vocal-optimization-batch/generated"
      },
      {
        queue_id: "missing-batch",
        output_root: ".project-evidence/tests/PX-050-instrumental-quality-batch/generated"
      }
    ]
  });
}

async function writeBatchRuns(tempRoot) {
  const batchRoot = resolve(tempRoot, ".project-evidence/tests/PX-044-vocal-optimization-batch/generated");
  await writeJson(resolve(batchRoot, "manifest.json"), {
    schema_version: 1,
    task: "PX-044",
    status: "partial",
    runs: [
      {
        preset_id: "party",
        manifest_path: resolve(batchRoot, "party/manifest.json")
      },
      {
        preset_id: "love",
        manifest_path: resolve(batchRoot, "love/manifest.json")
      }
    ]
  });
  await writeJson(resolve(batchRoot, "party/manifest.json"), {
    schema_version: 1,
    id: "party",
    status: "generated_selected_for_human_listening",
    selected_seed: 1,
    candidates: [
      readyCandidate(1),
      {
        seed: 2,
        run_root: resolve(batchRoot, "party/seed-2"),
        generation: {
          ok: false,
          code: 124,
          stderr: "very long stderr timeout"
        }
      }
    ]
  });
  await writeJson(resolve(batchRoot, "love/manifest.json"), {
    schema_version: 1,
    id: "love",
    status: "partial",
    selected_seed: null,
    candidates: [
      {
        seed: 3,
        run_root: resolve(batchRoot, "love/seed-3"),
        generation: { ok: true, elapsed_ms: 1000 },
        raw_audio: { path: "raw.wav" },
        normalization: { ok: false, elapsed_ms: 50, stderr: "bad wav" }
      },
      {
        seed: 4,
        run_root: resolve(batchRoot, "love/seed-4"),
        generation: { ok: true, elapsed_ms: 1000 },
        raw_audio: { path: "raw.wav" },
        normalization: { ok: true, elapsed_ms: 50 },
        normalized_audio: { path: "normalized.wav" },
        qa_run: { ok: false, elapsed_ms: 25 }
      }
    ]
  });
}

function readyCandidate(seed) {
  return {
    seed,
    run_root: `seed-${seed}`,
    generation: { ok: true, elapsed_ms: 1000 },
    raw_audio: { path: "raw.wav" },
    normalization: { ok: true, elapsed_ms: 50 },
    normalized_audio: { path: "normalized.wav" },
    qa_run: { ok: true, elapsed_ms: 25 },
    qa: { source: { sample_rate_hz: 48000 } },
    metrics: { rtf: 0.14, max_cuda_reserved_bytes: 7_279_214_592 },
    score: 99
  };
}

async function writeJson(path, value) {
  await mkdir(resolve(path, ".."), { recursive: true });
  await writeFile(path, JSON.stringify(value, null, 2) + "\n", "utf8");
}
