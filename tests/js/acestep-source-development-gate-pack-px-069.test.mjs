import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  PX069_STATUS_BLOCKED,
  PX069_STATUS_READY,
  buildPx069AceStepSourceDevelopmentGatePack,
  classifySourceDevelopmentScope
} from "../../tools/music/acestep-source-development-gate-pack.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const fixedNow = () => new Date("2026-07-19T13:45:00.000Z");

test("PX-069 admits source-development ACE-Step generation queue without final quality claims", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px069-ready-"));
  try {
    await writeInputs(tempRoot, { accepted: true });
    await writeRuntimeProbeFiles(tempRoot);
    const manifest = await buildPx069AceStepSourceDevelopmentGatePack({
      projectRoot: tempRoot,
      outputDir: ".project-evidence/tests/PX-069-acestep-source-development-gate",
      now: fixedNow
    });

    assert.equal(manifest.status, PX069_STATUS_READY);
    assert.equal(manifest.summary.source_development_generation_allowed, true);
    assert.equal(manifest.summary.local_runtime_ready, true);
    assert.equal(manifest.summary.queue_item_count, 3);
    assert.equal(manifest.summary.executable_queue_item_count, 3);
    assert.equal(manifest.generation_queue.vocal_item_count, 2);
    assert.equal(manifest.generation_queue.instrumental_item_count, 1);
    assert.equal(manifest.gate.active_generation_provider_green, false);
    assert.equal(manifest.gate.final_quality_approved, false);
    assert.equal(manifest.boundaries.active_model_inference_run_by_this_task, false);
    assert.equal(manifest.boundaries.network_required, false);
    assert.equal(manifest.boundaries.provider_green, false);

    const queuePath = resolve(tempRoot, manifest.generation_queue.output_path);
    await stat(queuePath);
    const queue = JSON.parse(await readFile(queuePath, "utf8"));
    assert.equal(queue.queue_items.length, 3);
    assert.ok(queue.queue_items.every((item) => item.allowed_to_queue_for_source_development === true));
    assert.ok(queue.queue_items.every((item) => item.executable_on_this_machine_now === true));
    assert.ok(queue.queue_items.every((item) => item.command.command === "node"));
    assert.ok(queue.queue_items.every((item) => item.final_quality_claim === false));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-069-acestep-source-development-gate/manifest.json"));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-069-acestep-source-development-gate/README.md"));
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-069 blocks when the source review is not accepted or overclaims final quality", async () => {
  const blocked = classifySourceDevelopmentScope({
    sourceReview: {
      accepted_for_next_development: false,
      final_quality_approved: false,
      provider_green: false,
      mg003_passed: false
    },
    providerAdmission: {
      summary: { source_stage_provider_ready: true, provider_green: false, final_quality_claim: false }
    },
    qualityPlan: {
      human_quality_gate: { accepted_for_next_development: true, provider_green: false, final_quality_approved: false }
    }
  });
  assert.equal(blocked.allowed, false);
  assert.ok(blocked.blocked_reasons.includes("source_review_not_accepted_for_next_development"));

  const tempRoot = await mkdtemp(join(tmpdir(), "px069-blocked-"));
  try {
    await writeInputs(tempRoot, { accepted: true, finalQualityApproved: true });
    await writeRuntimeProbeFiles(tempRoot);
    const manifest = await buildPx069AceStepSourceDevelopmentGatePack({
      projectRoot: tempRoot,
      outputDir: ".project-evidence/tests/PX-069-acestep-source-development-gate",
      now: fixedNow
    });

    assert.equal(manifest.status, PX069_STATUS_BLOCKED);
    assert.equal(manifest.summary.source_development_generation_allowed, false);
    assert.equal(manifest.summary.executable_queue_item_count, 0);
    assert.ok(manifest.gate.blocked_reasons.includes("source_review_overclaims_final_quality"));
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-069 source stays a queue-only local gate and does not spawn workers or call network APIs", async () => {
  const source = await readFile(resolve(root, "tools/music/acestep-source-development-gate-pack.mjs"), "utf8");
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(source, /ffprobe|locateOne|normalize\(/iu);
  assert.match(source, /queue_plan_only: true/u);
  assert.match(source, /active_model_inference_run_by_this_task: false/u);
  assert.match(source, /final_quality_claim: false/u);
  assert.match(source, /provider_green: false/u);
});

async function writeInputs(tempRoot, { accepted, finalQualityApproved = false }) {
  await writeJson(resolve(tempRoot, ".project-evidence/tests/PX-043-quality-iteration/quality-iteration-plan.json"), {
    schema_version: 1,
    task: "PX-043",
    human_quality_gate: {
      accepted_for_next_development: accepted,
      final_quality_approved: false,
      provider_green: false
    }
  });
  await writeJson(resolve(tempRoot, "tools/music/vocal_quality_reviews/px-048-user-source-review.zh.json"), {
    schema_version: 1,
    task: "PX-048",
    source: {
      not_item_level_score_sheet: true
    },
    decision: accepted ? "source_development_pass_needs_optimization" : "source_development_blocked",
    accepted_for_next_development: accepted,
    quality_confidence: "acceptable_for_source_development_but_not_high_quality",
    final_quality_approved: finalQualityApproved,
    mg003_passed: false,
    provider_green: false
  });
  await writeJson(resolve(tempRoot, ".project-evidence/tests/PX-068-acestep-provider-admission/manifest.json"), {
    schema_version: 1,
    task: "PX-068",
    summary: {
      source_stage_provider_ready: accepted,
      provider_green: false,
      final_quality_claim: false
    }
  });
  await writeJson(resolve(tempRoot, ".project-evidence/tests/PX-044-vocal-optimization-batch/manifest.json"), {
    schema_version: 1,
    task: "PX-044",
    batch_policy: { seeds_per_preset: 8, inference_steps: 8 },
    runner: {
      command: "node",
      args: [
        "tools/music/run-vocal-quality-pack.mjs",
        "--output-root",
        ".project-evidence/tests/PX-044-vocal-optimization-batch/generated",
        "--max-seeds",
        "8",
        "--inference-steps",
        "8"
      ]
    },
    presets: [
      {
        track_id: "party-reunion-60s-zh",
        preset_id: "party-reunion-60s-zh-hook-px044",
        preset_path: ".project-evidence/tests/PX-044-vocal-optimization-batch/presets/party.json",
        focus: "hook",
        seed_count: 8
      },
      {
        track_id: "love-after-separation-60s-zh",
        preset_id: "love-after-separation-60s-zh-emotion-px044",
        preset_path: ".project-evidence/tests/PX-044-vocal-optimization-batch/presets/love.json",
        focus: "emotion",
        seed_count: 8
      }
    ]
  });
  await writeJson(resolve(tempRoot, ".project-evidence/tests/PX-050-instrumental-quality-batch/manifest.json"), {
    schema_version: 1,
    task: "PX-050",
    batch_policy: { seeds_per_preset: 8, inference_steps: 8 },
    runner: {
      command: "node",
      args: [
        "tools/music/run-vocal-quality-pack.mjs",
        "--output-root",
        ".project-evidence/tests/PX-050-instrumental-quality-batch/generated",
        "--max-seeds",
        "8",
        "--inference-steps",
        "8"
      ]
    },
    presets: [
      {
        track_id: "instrumental-town-loop-60s-zh",
        preset_id: "instrumental-town-loop-60s-zh",
        preset_path: ".project-evidence/tests/PX-050-instrumental-quality-batch/presets/town.json",
        focus: "instrumental_bgm",
        seed_count: 8,
        instrumental: true
      }
    ]
  });
  await writeFile(resolve(tempRoot, "tools/music/run-vocal-quality-pack.mjs"), "console.log('runner fixture');\n", "utf8");
}

async function writeRuntimeProbeFiles(tempRoot) {
  await mkdir(resolve(tempRoot, "offline-cache/ACE-Step-1.5-v0.1.8/.venv/Scripts"), { recursive: true });
  await writeFile(resolve(tempRoot, "offline-cache/ACE-Step-1.5-v0.1.8/.venv/Scripts/python.exe"), "python fixture\n", "utf8");
  await mkdir(resolve(tempRoot, "offline-cache/models/ACE-Step1.5/19671f406d603126926c1b7e2adc169acbcade22"), {
    recursive: true
  });
}

async function writeJson(path, value) {
  await mkdir(resolve(path, ".."), { recursive: true });
  await writeFile(path, JSON.stringify(value, null, 2) + "\n", "utf8");
}
