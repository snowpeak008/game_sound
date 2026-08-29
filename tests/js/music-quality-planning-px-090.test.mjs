import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  GENERATION_ADMISSION_PREDICATES,
  buildMusicQualityGenerationPlan,
  buildPx090MusicQualityPlanning,
  dryRunMusicSectionAssembly,
  evaluateGenerationAdmission,
  inspectLocalModelCapability
} from "../../tools/music/music-quality-planning.mjs";
import { buildPx088MusicQualityContracts } from "../../tools/music/music-quality-contracts.mjs";
import { sha256Canonical } from "../../tools/jobs/generation-job-ledger.mjs";

const root = resolve(import.meta.dirname, "..", "..");

test("PX-090 reports independent turbo, LM and base capability blockers and writes only an assembly dry-run", async () => {
  const output = await mkdtemp(join(tmpdir(), "px090-planning-"));
  try {
    const result = await buildPx090MusicQualityPlanning({ projectRoot: root, outputDir: output });
    assert.equal(result.manifest.status, "px090_music_quality_planning_blocked_pending_human_lyric_selection_and_generation_admission");
    assert.ok(result.capabilityEntries.some((item) => item.model_pack === "lm_0_6b" && item.status === "blocked_missing_local_modelpack"));
    assert.ok(result.capabilityEntries.some((item) => item.model_pack === "base" && item.status === "blocked_missing_local_modelpack"));
    assert.ok(result.plans.every((plan) => plan.status === "blocked_lyric_not_human_selected"));
    assert.equal(result.assembly.output.audio_written, false);
    assert.equal(result.assembly.boundaries.dsp_composition_forbidden, true);
    assert.equal(result.assembly.boundaries.raw_audio_overwritten, false);
    const source = await readFile(resolve(root, "tools/music/music-quality-planning.mjs"), "utf8");
    assert.doesNotMatch(source, /https?:|fetch\s*\(|node:child_process|run_acestep_spike/iu);
  } finally {
    await rm(output, { recursive: true, force: true });
  }
});

test("PX-090 generation_admission rejects every predicate independently before any model invocation", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px090-admission-"));
  try {
    await mkdir(resolve(tempRoot, "offline-cache/models/ACE-Step1.5/19671f406d603126926c1b7e2adc169acbcade22/acestep-v15-base"), { recursive: true });
    const complete = completeEvidence("base");
    const ready = await evaluateGenerationAdmission({ projectRoot: tempRoot, modelPack: "base", route: "base_extract", evidence: complete });
    assert.equal(ready.status, "admitted_source_development_only");
    assert.equal(ready.model_invocation_authorized, true);
    const mutations = [
      (value) => ({ ...value, offline: false }),
      (value) => ({ ...value, source_stage_authorization: { authorized: false } }),
      (value) => ({ ...value, modelpack_manifest: { ...value.modelpack_manifest, sha256: "bad" } }),
      (value) => ({ ...value, license_receipt: { reviewer: { kind: "human" }, accepted: false } }),
      (value) => ({ ...value, sbom: { sha256: "bad" } }),
      (value) => ({ ...value, dependency_lock: { sha256: "bad" } }),
      (value) => ({ ...value, runtime: { version: "" } }),
      (value) => ({ ...value, runner: { version: "" } }),
      (value) => ({ ...value, capacity: { available_bytes: 1, required_bytes: 2 } }),
      (value) => value
    ];
    for (const [[predicate, expectedStatus], mutate] of GENERATION_ADMISSION_PREDICATES.slice(0, 2).concat(GENERATION_ADMISSION_PREDICATES.slice(3)).map((entry, index) => [entry, mutations[index]])) {
      const options = { projectRoot: tempRoot, modelPack: "base", route: "base_extract", evidence: mutate(complete) };
      if (predicate === "argv_model_paths") options.argvModelPaths = ["offline-cache/models/ACE-Step1.5/19671f406d603126926c1b7e2adc169acbcade22/acestep-v15-turbo"];
      const result = await evaluateGenerationAdmission(options);
      assert.equal(result.status, expectedStatus, predicate);
      assert.equal(result.model_invocation_authorized, false);
    }
    const absentRoot = await mkdtemp(join(tmpdir(), "px090-admission-missing-"));
    try {
      const missing = await evaluateGenerationAdmission({ projectRoot: absentRoot, modelPack: "base", route: "base_extract", evidence: complete });
      assert.equal(missing.status, "blocked_missing_local_modelpack");
    } finally { await rm(absentRoot, { recursive: true, force: true }); }
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-090 plans only with human-selected lyrics and keeps repaint/sectioned/base routes independent", async () => {
  const phaseA = await buildPx088MusicQualityContracts({ projectRoot: root });
  const entry = phaseA.contracts.themes[0];
  const plan = await buildMusicQualityGenerationPlan({ projectRoot: root, themeEntry: entry, lyricSelection: { generation_eligible: true, selected_candidate_id: "lyric-party-reunion-60s-zh-r1" } });
  assert.equal(plan.candidate_grade, "turbo_limited");
  assert.equal(plan.routes.find((route) => route.route === "lm_thinking").status, "blocked_missing_local_modelpack");
  assert.equal(plan.routes.find((route) => route.route === "base_extract").status, "blocked_missing_local_modelpack");
  const blockedAdmission = await evaluateGenerationAdmission({ projectRoot: root, modelPack: "turbo", route: "turbo_text2music" });
  const output = await mkdtemp(join(tmpdir(), "px090-assembly-"));
  try {
    const assembly = await dryRunMusicSectionAssembly({ projectRoot: root, plan, admission: blockedAdmission, outputDir: output });
    assert.equal(assembly.assembly.status, "blocked_generation_admission");
    assert.equal(assembly.assembly.output.sha256, null);
  } finally { await rm(output, { recursive: true, force: true }); }
});

function completeEvidence(modelPack) {
  const manifest = { revision: "local-test-revision", bytes: 123, sha256: "a".repeat(64) };
  return {
    offline: true,
    source_stage_authorization: { authorized: true },
    modelpack_manifest: manifest,
    license_receipt: { reviewer: { kind: "human", id: "reviewer" }, accepted: true },
    sbom: { sha256: "b".repeat(64) },
    dependency_lock: { sha256: "c".repeat(64) },
    runtime: { version: "1" },
    runner: { version: "1" },
    capacity: { available_bytes: 2, required_bytes: 1 }
  };
}
