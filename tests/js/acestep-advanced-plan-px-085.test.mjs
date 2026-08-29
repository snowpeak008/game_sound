import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  buildAceStepAdvancedGenerationPlan,
  loadAceStepGenerationPlanSchema,
  validateAceStepGenerationPlan
} from "../../tools/music/acestep-advanced-plan.mjs";
import { buildWarTensionSorrowDesignPlan } from "../../tools/music/music-design-plan.mjs";

const root = resolve(import.meta.dirname, "..", "..");

test("PX-085 builds ACE-Step section generation and repaint route while blocking missing LM", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px085-acestep-plan-"));
  try {
    await writeCoreAceFiles(tempRoot);
    const designPlan = buildWarTensionSorrowDesignPlan();
    const plan = await buildAceStepAdvancedGenerationPlan({
      projectRoot: tempRoot,
      designPlan,
      aceSourcePath: "offline-cache/ACE-Step-1.5-v0.1.8",
      checkpointsPath: "offline-cache/models/ACE-Step1.5/revision",
      outputRoot: ".project-evidence/runs/acestep-advanced"
    });
    const schema = await loadAceStepGenerationPlanSchema();
    const validation = validateAceStepGenerationPlan(schema, plan);

    assert.equal(validation.valid, true, validation.errors.join("; "));
    assert.equal(plan.route, "segmented_text2music_then_repaint");
    assert.equal(plan.readiness.ready_to_run, false);
    assert.equal(plan.readiness.lm_present, false);
    assert.ok(plan.readiness.blocking_reasons.some((reason) => reason.includes("acestep-5Hz-lm-0.6B")));
    assert.equal(plan.boundaries.active_model_inference_run, false);
    assert.equal(plan.boundaries.network_required, false);
    assert.equal(plan.boundaries.sfx_scope_deferred, true);
    assert.equal(plan.boundaries.ui_scope_deferred, true);

    const sectionJobs = plan.jobs.filter((job) => job.phase === "section_generation");
    const repairJobs = plan.jobs.filter((job) => job.phase === "repair_repaint");
    assert.equal(sectionJobs.length, designPlan.sections.length);
    assert.equal(repairJobs.length, designPlan.sections.length - 1);
    assert.equal(sectionJobs[0].task_type, "text2music");
    assert.equal(sectionJobs[0].src_audio, null);
    assert.ok(sectionJobs[0].command.includes("--task-type"));
    assert.ok(sectionJobs[0].command.includes("text2music"));
    assert.ok(sectionJobs[0].command.includes("--no-thinking"));
    assert.equal(repairJobs[0].task_type, "repaint");
    assert.ok(repairJobs[0].src_audio.endsWith("assembled-draft.wav"));
    assert.ok(repairJobs[0].command.includes("--repainting-start"));
    assert.deepEqual(plan.assembly.section_order, designPlan.sections.map((section) => section.section_id));
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-085 marks route ready when the 0.6B LM files are present", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px085-acestep-ready-"));
  try {
    await writeCoreAceFiles(tempRoot);
    await writeLmFiles(tempRoot);
    const designPlan = buildWarTensionSorrowDesignPlan();
    const plan = await buildAceStepAdvancedGenerationPlan({
      projectRoot: tempRoot,
      designPlan,
      aceSourcePath: "offline-cache/ACE-Step-1.5-v0.1.8",
      checkpointsPath: "offline-cache/models/ACE-Step1.5/revision"
    });

    assert.equal(plan.readiness.ready_to_run, true);
    assert.equal(plan.readiness.lm_present, true);
    assert.equal(plan.readiness.blocking_reasons.length, 0);
    assert.ok(plan.jobs.filter((job) => job.phase === "section_generation").every((job) => job.thinking === true));
    assert.ok(plan.jobs[0].command.includes("--thinking"));
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-085 runner source exposes advanced ACE-Step task parameters", async () => {
  const source = await readFile(resolve(root, "tools/music/run_acestep_spike.py"), "utf8");
  const plannerSource = await readFile(resolve(root, "tools/music/acestep-advanced-plan.mjs"), "utf8");

  assert.match(source, /--task-type/u);
  assert.match(source, /--src-audio/u);
  assert.match(source, /--repainting-start/u);
  assert.match(source, /--lm-model-path/u);
  assert.match(source, /LLMHandler/u);
  assert.match(plannerSource, /network_required: false/u);
  assert.doesNotMatch(plannerSource, /\bfetch\s*\(/u);
  assert.doesNotMatch(plannerSource, /node:child_process/u);
});

async function writeCoreAceFiles(tempRoot) {
  const base = resolve(tempRoot, "offline-cache/models/ACE-Step1.5/revision");
  for (const [dirName, files] of Object.entries({
    "acestep-v15-turbo": ["config.json", "model.safetensors", "silence_latent.pt"],
    "Qwen3-Embedding-0.6B": ["config.json", "model.safetensors", "tokenizer.json"],
    vae: ["config.json", "diffusion_pytorch_model.safetensors"]
  })) {
    await mkdir(resolve(base, dirName), { recursive: true });
    for (const file of files) await writeFile(resolve(base, dirName, file), "x", "utf8");
  }
}

async function writeLmFiles(tempRoot) {
  const lm = resolve(tempRoot, "offline-cache/models/ACE-Step1.5/revision/acestep-5Hz-lm-0.6B");
  await mkdir(lm, { recursive: true });
  for (const file of ["config.json", "model.safetensors", "tokenizer.json"]) {
    await writeFile(resolve(lm, file), "x", "utf8");
  }
}
