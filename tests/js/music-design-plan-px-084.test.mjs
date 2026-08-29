import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import {
  buildWarTensionSorrowDesignPlan,
  loadMusicDesignPlanSchema,
  validateMusicDesignPlan
} from "../../tools/music/music-design-plan.mjs";

const root = resolve(import.meta.dirname, "..", "..");

test("PX-084 validates a section-led MusicDesignPlan for the war tension request", async () => {
  const schema = await loadMusicDesignPlanSchema();
  const plan = buildWarTensionSorrowDesignPlan();
  const validation = validateMusicDesignPlan(plan, { schema });

  assert.equal(validation.valid, true, validation.errors.join("; "));
  assert.equal(plan.schema_version, "1.0.0");
  assert.equal(plan.source.instrumental, true);
  assert.equal(plan.source.strict_duration, false);
  assert.equal(plan.generation_strategy.primary_route, "segmented_text2music_then_repaint");
  assert.equal(plan.generation_strategy.lm_required, true);
  assert.equal(plan.generation_strategy.lm_model, "acestep-5Hz-lm-0.6B");
  assert.ok(plan.sections.length >= 6);
  assert.ok(plan.tracks.length >= 7);
  assert.ok(plan.sections.some((section) => section.role === "release"));
  assert.ok(plan.sections.some((section) => section.role === "climax"));
  assert.equal(plan.sections.at(-1).end_seconds, plan.musical_form.natural_duration_seconds);
  assert.ok(plan.sections.every((section) => section.required_layers.length >= 3));
  assert.ok(plan.sections.every((section) => section.ace_caption.includes("no vocals")));
});

test("PX-084 rejects flat plans that would repeat one sound without progression", async () => {
  const schema = await loadMusicDesignPlanSchema();
  const plan = buildWarTensionSorrowDesignPlan();
  for (const section of plan.sections) {
    section.intensity = 0.4;
    section.tension = 0.4;
    section.required_layers = ["single drone", "single drum"];
  }
  const validation = validateMusicDesignPlan(plan, { schema });

  assert.equal(validation.valid, false);
  assert.ok(validation.errors.some((error) => error.includes("intensity arc is too flat")));
  assert.ok(validation.errors.some((error) => error.includes("tension arc is too flat")));
  assert.ok(validation.errors.some((error) => error.includes("required_layers")));
});

test("PX-084 prompt source stays local and schema-driven", async () => {
  const prompt = await readFile(resolve(root, "tools/music/prompts/music-design-director-system.v1.txt"), "utf8");
  const source = await readFile(resolve(root, "tools/music/music-design-plan.mjs"), "utf8");

  assert.match(prompt, /MusicDesignPlan v1/u);
  assert.match(prompt, /Do not claim final audio quality/u);
  assert.match(source, /validateMusicDesignPlan/u);
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
});
