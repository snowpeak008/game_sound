import assert from "node:assert/strict";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  buildMusicPlanQualityReport,
  loadMusicPlanQualityReportSchema,
  validateMusicPlanQualityReport
} from "../../tools/music/music-plan-quality-report.mjs";
import { buildWarTensionSorrowDesignPlan } from "../../tools/music/music-design-plan.mjs";

test("PX-086 builds plan-only quality report before generation", async () => {
  const plan = scaledPlan(12);
  const schema = await loadMusicPlanQualityReportSchema();
  const report = await buildMusicPlanQualityReport({
    designPlan: plan,
    now: () => new Date("2026-07-20T00:00:00.000Z")
  });
  const validation = validateMusicPlanQualityReport(schema, report);

  assert.equal(validation.valid, true, validation.errors.join("; "));
  assert.equal(report.source.analysis_mode, "plan_only");
  assert.equal(report.classification, "plan_ready_for_generation");
  assert.equal(report.plan_checks.passed, true);
  assert.equal(report.audio_checks.available, false);
  assert.equal(report.quality_gate.can_claim_final_quality, false);
  assert.equal(report.boundaries.sfx_scope_deferred, true);
  assert.equal(report.boundaries.ui_scope_deferred, true);
});

test("PX-086 passes machine gate for audio that follows the planned intensity curve", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px086-quality-pass-"));
  try {
    const plan = scaledPlan(12);
    const audioPath = resolve(tempRoot, "candidate.wav");
    await writeFile(audioPath, wavForPlan(plan, { silent: false }));

    const schema = await loadMusicPlanQualityReportSchema();
    const report = await buildMusicPlanQualityReport({
      projectRoot: tempRoot,
      designPlan: plan,
      audioPath,
      now: () => new Date("2026-07-20T00:00:00.000Z")
    });
    const validation = validateMusicPlanQualityReport(schema, report);

    assert.equal(validation.valid, true, validation.errors.join("; "));
    assert.equal(report.source.analysis_mode, "assembled_audio");
    assert.equal(report.classification, "audio_candidate_machine_pass_needs_listening");
    assert.equal(report.audio_checks.available, true);
    assert.equal(report.audio_checks.sample_rate_hz, 48000);
    assert.equal(report.audio_checks.channels, 2);
    assert.equal(report.audio_checks.max_near_silence_span_seconds, 0);
    assert.ok(report.audio_checks.section_rms_range_db >= 2);
    assert.ok(report.audio_checks.planned_intensity_audio_correlation >= 0.9);
    assert.equal(report.quality_gate.machine_passed, true);
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-086 rejects audio with long near-silence spans", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px086-quality-reject-"));
  try {
    const plan = scaledPlan(12);
    const audioPath = resolve(tempRoot, "silent.wav");
    await writeFile(audioPath, wavForPlan(plan, { silent: true }));

    const report = await buildMusicPlanQualityReport({
      projectRoot: tempRoot,
      designPlan: plan,
      audioPath,
      now: () => new Date("2026-07-20T00:00:00.000Z")
    });

    assert.equal(report.classification, "audio_candidate_needs_regeneration");
    assert.equal(report.audio_checks.passed, false);
    assert.ok(report.audio_checks.max_near_silence_span_seconds > 3);
    assert.ok(report.repair_recommendations.some((item) => item.reason.includes("near-silence")));
    assert.equal(report.quality_gate.machine_passed, false);
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

function scaledPlan(totalSeconds) {
  const plan = buildWarTensionSorrowDesignPlan({ roughDurationSeconds: totalSeconds });
  const originalTotal = plan.musical_form.natural_duration_seconds;
  const scale = totalSeconds / originalTotal;
  plan.source.rough_duration_seconds = totalSeconds;
  plan.musical_form.natural_duration_seconds = totalSeconds;
  for (const section of plan.sections) {
    section.start_seconds = round(section.start_seconds * scale, 3);
    section.end_seconds = round(section.end_seconds * scale, 3);
  }
  plan.sections[0].start_seconds = 0;
  plan.sections.at(-1).end_seconds = totalSeconds;
  return plan;
}

function wavForPlan(plan, { silent }) {
  const sampleRate = 48000;
  const channels = 2;
  const frameCount = Math.round(plan.musical_form.natural_duration_seconds * sampleRate);
  const dataBytes = frameCount * channels * 2;
  const buffer = Buffer.alloc(44 + dataBytes);
  buffer.write("RIFF", 0, "ascii");
  buffer.writeUInt32LE(36 + dataBytes, 4);
  buffer.write("WAVE", 8, "ascii");
  buffer.write("fmt ", 12, "ascii");
  buffer.writeUInt32LE(16, 16);
  buffer.writeUInt16LE(1, 20);
  buffer.writeUInt16LE(channels, 22);
  buffer.writeUInt32LE(sampleRate, 24);
  buffer.writeUInt32LE(sampleRate * channels * 2, 28);
  buffer.writeUInt16LE(channels * 2, 32);
  buffer.writeUInt16LE(16, 34);
  buffer.write("data", 36, "ascii");
  buffer.writeUInt32LE(dataBytes, 40);

  for (let frame = 0; frame < frameCount; frame += 1) {
    const second = frame / sampleRate;
    const section = plan.sections.find((item) => second >= item.start_seconds && second < item.end_seconds) ?? plan.sections.at(-1);
    const amplitude = silent ? 0 : 0.025 + section.intensity * 0.22;
    const value = Math.round(Math.sin((2 * Math.PI * 220 * frame) / sampleRate) * amplitude * 32767);
    const offset = 44 + frame * channels * 2;
    buffer.writeInt16LE(value, offset);
    buffer.writeInt16LE(value, offset + 2);
  }
  return buffer;
}

function round(value, digits = 3) {
  return Number(Number(value).toFixed(digits));
}
