import { createHash } from "node:crypto";
import { existsSync } from "node:fs";
import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import { dirname, join, relative, resolve, sep } from "node:path";
import { pathToFileURL } from "node:url";

const REPO_ROOT = resolve(import.meta.dirname, "../..");
const GENERATED_AT = "2026-07-15T12:00:00.000Z";

export const P3_023_STATUS = Object.freeze({
  TRACEABILITY_COMPLETE_RELEASE_BLOCKED: "phase3_traceability_complete_release_blocked_manual_gates"
});

const LOC_FR_TTS_MUST_IDS = ["FR-005", "LOC-001", "LOC-002", "LOC-003", "LOC-004", "LOC-005"];

const PHASE3_TASKS = [
  task("P3-001", "passed", ["docs/phase3/P3-001_FINDINGS.md", "tests/js/dialogue-corpus-p3-001.test.mjs", "tools/dialogue/dialogue-corpus.mjs", "schemas/dialogue/dialogue-corpus.v1.schema.json"]),
  task("P3-002", "passed", ["docs/phase3/P3-002_FINDINGS.md", "tests/js/character-voice-assignment-p3-002.test.mjs", "tools/dialogue/character-voice-assignment.mjs"]),
  task("P3-003", "passed", ["docs/phase3/P3-003_FINDINGS.md", "tests/js/dialogue-import-preview-p3-003.test.mjs", "tools/dialogue/dialogue-import-preview.mjs", "schemas/dialogue/dialogue-import-preview.v1.schema.json"]),
  task("P3-004", "passed", ["docs/phase3/P3-004_FINDINGS.md", "tests/js/dialogue-read-model-p3-004.test.mjs", "tools/dialogue/dialogue-read-model.mjs"]),
  task("P3-005", "passed_gate_visible_mg003_pending", ["docs/phase3/P3-005_FINDINGS.md", "tests/js/voice-preset-registry-p3-005.test.mjs", "tools/dialogue/voice-preset-registry.mjs", "schemas/dialogue/voice-preset-registry.v1.schema.json"]),
  task("P3-006", "passed", ["docs/phase3/P3-006_FINDINGS.md", "tests/js/zh-text-normalizer-p3-006.test.mjs", "tools/dialogue/zh-text-normalizer.mjs", "schemas/dialogue/zh-text-normalization.v1.schema.json"]),
  task("P3-007", "passed", ["docs/phase3/P3-007_FINDINGS.md", "tests/js/en-g2p-oov-p3-007.test.mjs", "tools/dialogue/en-g2p-oov-checker.mjs", "schemas/dialogue/en-g2p-oov-check.v1.schema.json"]),
  task("P3-008", "passed", ["docs/phase3/P3-008_FINDINGS.md", "tests/js/pronunciation-overrides-p3-008.test.mjs", "tools/dialogue/pronunciation-overrides.mjs", "schemas/dialogue/pronunciation-overrides.v1.schema.json"]),
  task("P3-009", "passed_adapter_contract_mg003_pending", ["docs/phase3/P3-009_FINDINGS.md", "tests/js/tts-provider-p3-009.test.mjs", "tools/dialogue/tts-provider.mjs", "schemas/provider/tts-provider-result.v1.schema.json"]),
  task("P3-010", "passed", ["docs/phase3/P3-010_FINDINGS.md", "tests/js/dialogue-take-generation-p3-010.test.mjs", "tools/dialogue/dialogue-take-generation.mjs", "schemas/dialogue/dialogue-take-generation.v1.schema.json"]),
  task("P3-011", "passed", ["docs/phase3/P3-011_FINDINGS.md", "tests/js/dialogue-batch-generation-p3-011.test.mjs", "tools/dialogue/dialogue-batch-generation.mjs", "schemas/dialogue/dialogue-batch-generation.v1.schema.json"]),
  task("P3-012", "passed_review_state_mg003_pending", ["docs/phase3/P3-012_FINDINGS.md", "tests/js/dialogue-take-review-p3-012.test.mjs", "tools/dialogue/dialogue-take-review.mjs", "schemas/dialogue/dialogue-take-review.v1.schema.json"]),
  task("P3-013", "passed", ["docs/phase3/P3-013_FINDINGS.md", "tests/js/dialogue-postprocess-batch-p3-013.test.mjs", "tools/dialogue/dialogue-postprocess-batch.mjs", "schemas/dialogue/dialogue-postprocess-batch.v1.schema.json"]),
  task("P3-014", "passed", ["docs/phase3/P3-014_FINDINGS.md", "tests/js/dialogue-consistency-check-p3-014.test.mjs", "tools/dialogue/dialogue-consistency-check.mjs", "schemas/dialogue/dialogue-consistency-report.v1.schema.json"]),
  task("P3-015", "passed", ["docs/phase3/P3-015_FINDINGS.md", "tests/js/dialogue-bank-builder-p3-015.test.mjs", "tools/dialogue/dialogue-bank-builder.mjs", "schemas/dialogue/dialogue-bank.v1.schema.json"]),
  task("P3-016", "passed", ["docs/phase3/P3-016_FINDINGS.md", "tests/js/dialogue-bank-index-p3-016.test.mjs", "tools/dialogue/dialogue-bank-indexer.mjs", "schemas/dialogue/dialogue-bank-index.v1.schema.json"]),
  task("P3-017", "passed_ui_engineering", ["docs/phase3/P3-017_FINDINGS.md", "tests/js/dialogue-workbench-p3-017.test.mjs", "apps/desktop/src/dialogue/workbench.ts"]),
  task("P3-018", "passed_fixture_e2e_real_voice_mg003_pending", ["docs/phase3/P3-018_FINDINGS.md", "tests/js/phase3-dialogue-bank-e2e-p3-018.test.mjs", "tools/e2e/phase3-dialogue-bank-e2e.mjs", "schemas/dialogue/dialogue-bank-e2e-report.v1.schema.json"]),
  task("P3-019", "passed_failure_injection", ["docs/phase3/P3-019_FINDINGS.md", "tests/js/phase3-dialogue-failure-injection-p3-019.test.mjs", "tools/e2e/phase3-dialogue-failure-injection.mjs", "schemas/dialogue/dialogue-batch-failure-report.v1.schema.json"]),
  task("P3-020", "blocked_pending_mg003_review_pack_ready", ["docs/phase3/P3-020_FINDINGS.md", "tests/js/dialogue-listening-review-pack-p3-020.test.mjs", "tools/reviews/build-p3-020-dialogue-listening-review-pack.mjs"]),
  task("P3-021", "passed_registry_application_requires_human_pack", ["docs/phase3/P3-021_FINDINGS.md", "tests/js/voice-preset-review-application-p3-021.test.mjs", "tools/dialogue/voice-preset-review-application.mjs"]),
  task("P3-022", "passed_security_license_review", ["docs/phase3/P3-022_FINDINGS.md", "tests/js/dialogue-security-license-review-p3-022.test.mjs", "tools/dialogue/dialogue-log-redaction.mjs", "tools/reports/build-p3-022-dialogue-security-license-review.mjs", ".project-evidence/tests/P3-022/dialogue-security-license-review.json"])
];

const OVERRIDES = {
  "FR-003": phase2(
    ["P2-009", "P2-010", "P2-011", "P2-012", "P2-024"],
    ["docs/phase2/P2-009_FINDINGS.md", "docs/phase2/P2-010_FINDINGS.md", "docs/phase2/P2-011_FINDINGS.md", "docs/phase2/P2-012_FINDINGS.md", "docs/phase2/P2-024_FINDINGS.md"],
    "SFX candidate/composition/postprocess/variant engineering is covered, but representative listening remains MG-003."
  ),
  "FR-004": phase2(
    ["P2-013", "P2-014", "P2-015", "P2-016", "P2-017", "P2-018", "P2-019", "P2-024"],
    ["docs/phase2/P2-013_FINDINGS.md", "docs/phase2/P2-014_FINDINGS.md", "docs/phase2/P2-015_FINDINGS.md", "docs/phase2/P2-016_FINDINGS.md", "docs/phase2/P2-017_FINDINGS.md", "docs/phase2/P2-018_FINDINGS.md", "docs/phase2/P2-019_FINDINGS.md", "docs/phase2/P2-024_FINDINGS.md"],
    "BGM cue, marker, loop/stem and MusicGraph engineering is covered, but musical quality remains MG-003."
  ),
  "FR-005": {
    design_refs: ["plan/03_CONTENT_DESIGN.md", "plan/08_UI_UX_DESIGN.md", "plan/10_APPLICATION_LOGIC.md", "plan/12_AI_MODEL_AND_WORKERS.md"],
    task_ids: ["P3-001", "P3-003", "P3-008", "P3-009", "P3-010", "P3-011", "P3-012", "P3-013", "P3-014", "P3-018", "P3-019", "P3-020"],
    test_ids: ["tests/js/dialogue-corpus-p3-001.test.mjs", "tests/js/dialogue-import-preview-p3-003.test.mjs", "tests/js/dialogue-batch-generation-p3-011.test.mjs", "tests/js/dialogue-take-review-p3-012.test.mjs", "tests/js/phase3-dialogue-failure-injection-p3-019.test.mjs", "tests/js/dialogue-listening-review-pack-p3-020.test.mjs"],
    gate_ids: ["MG-003"],
    evidence_paths: ["docs/phase3/P3-001_FINDINGS.md", "docs/phase3/P3-003_FINDINGS.md", "docs/phase3/P3-008_FINDINGS.md", "docs/phase3/P3-009_FINDINGS.md", "docs/phase3/P3-010_FINDINGS.md", "docs/phase3/P3-011_FINDINGS.md", "docs/phase3/P3-012_FINDINGS.md", "docs/phase3/P3-013_FINDINGS.md", "docs/phase3/P3-014_FINDINGS.md", "docs/phase3/P3-018_FINDINGS.md", "docs/phase3/P3-019_FINDINGS.md", "docs/phase3/P3-020_FINDINGS.md"],
    status: "covered_phase3_engineering_release_blocked_manual_gate",
    gap: {
      reason: "Import, pronunciation, generation, review state, postprocess, consistency and failure recovery are covered; real representative voice approval still requires human MG-003.",
      next_task_ids: ["P3-020", "P3-024"]
    }
  },
  "FR-007": coveredPhase2(["P2-001", "P2-002", "P2-003"], ["docs/phase2/P2-001_FINDINGS.md", "docs/phase2/P2-002_FINDINGS.md", "docs/phase2/P2-003_FINDINGS.md"]),
  "FR-008": coveredPhase2(["P2-005", "P2-006", "P3-011", "P3-019"], ["docs/phase2/P2-005_FINDINGS.md", "docs/phase2/P2-006_FINDINGS.md", "docs/phase3/P3-011_FINDINGS.md", "docs/phase3/P3-019_FINDINGS.md"]),
  "FR-013": {
    status: "partially_covered_phase3_with_manual_release_gap",
    task_ids: ["P2-004", "P3-005", "P3-009"],
    test_ids: ["tests/js/modelpack-registry-p2-004.test.mjs", "tests/js/voice-preset-registry-p3-005.test.mjs", "tests/js/tts-provider-p3-009.test.mjs"],
    gate_ids: ["MG-002", "MG-003"],
    evidence_paths: ["docs/phase2/P2-004_FINDINGS.md", "docs/phase3/P3-005_FINDINGS.md", "docs/phase3/P3-009_FINDINGS.md"],
    gap: {
      reason: "ModelPack registry and TTS adapter gates are implemented, but real release ModelPacks and voice presets still require manual approvals.",
      next_task_ids: ["P3-020", "P5-002"]
    }
  },
  "FR-014": {
    status: "partially_covered_phase3_with_manual_release_gap",
    task_ids: ["P0-027", "P2-025", "P3-005", "P3-020", "P3-021", "P3-022"],
    test_ids: ["tests/js/provider-decisions-p0-027.test.mjs", "tests/js/phase2-gate-p2-025.test.mjs", "tests/js/voice-preset-registry-p3-005.test.mjs", "tests/js/dialogue-security-license-review-p3-022.test.mjs"],
    gate_ids: ["MG-003", "MG-005"],
    evidence_paths: ["licenses/runtime/provider-decisions.p0-027.json", "licenses/runtime/provider-decisions.p2-025.json", "docs/phase3/P3-005_FINDINGS.md", "docs/phase3/P3-020_FINDINGS.md", "docs/phase3/P3-021_FINDINGS.md", "docs/phase3/P3-022_FINDINGS.md"],
    gap: {
      reason: "Voice preset visibility, listening-pack application and dialogue security/license audit are implemented; final legal release closure remains MG-005 and real listening remains MG-003.",
      next_task_ids: ["P3-024", "P5-004", "P5-020"]
    }
  },
  "LOC-001": {
    status: "covered_phase3_engineering",
    task_ids: ["P3-001", "P3-004", "P3-017", "P3-018"],
    test_ids: ["tests/js/dialogue-corpus-p3-001.test.mjs", "tests/js/dialogue-read-model-p3-004.test.mjs", "tests/js/dialogue-workbench-p3-017.test.mjs", "tests/js/phase3-dialogue-bank-e2e-p3-018.test.mjs"],
    evidence_paths: ["docs/phase3/P3-001_FINDINGS.md", "docs/phase3/P3-004_FINDINGS.md", "docs/phase3/P3-017_FINDINGS.md", "docs/phase3/P3-018_FINDINGS.md"],
    gap: null
  },
  "LOC-002": {
    status: "covered_phase3_engineering",
    task_ids: ["P3-001", "P3-015", "P3-018"],
    test_ids: ["tests/js/dialogue-corpus-p3-001.test.mjs", "tests/js/dialogue-bank-builder-p3-015.test.mjs", "tests/js/phase3-dialogue-bank-e2e-p3-018.test.mjs"],
    evidence_paths: ["docs/phase3/P3-001_FINDINGS.md", "docs/phase3/P3-015_FINDINGS.md", "docs/phase3/P3-018_FINDINGS.md"],
    gap: null
  },
  "LOC-003": {
    status: "covered_phase3_engineering",
    task_ids: ["P3-002", "P3-005", "P3-014", "P3-018", "P3-021"],
    test_ids: ["tests/js/character-voice-assignment-p3-002.test.mjs", "tests/js/voice-preset-registry-p3-005.test.mjs", "tests/js/dialogue-consistency-check-p3-014.test.mjs", "tests/js/voice-preset-review-application-p3-021.test.mjs"],
    evidence_paths: ["docs/phase3/P3-002_FINDINGS.md", "docs/phase3/P3-005_FINDINGS.md", "docs/phase3/P3-014_FINDINGS.md", "docs/phase3/P3-018_FINDINGS.md", "docs/phase3/P3-021_FINDINGS.md"],
    gap: null
  },
  "LOC-004": {
    status: "partially_covered_phase3_future_unity_runtime",
    task_ids: ["P3-014", "P3-015", "P3-016", "P3-018", "P4-010", "P4-017"],
    test_ids: ["tests/js/dialogue-consistency-check-p3-014.test.mjs", "tests/js/dialogue-bank-index-p3-016.test.mjs", "tests/js/phase3-dialogue-bank-e2e-p3-018.test.mjs"],
    gate_ids: ["MG-001"],
    evidence_paths: ["docs/phase3/P3-014_FINDINGS.md", "docs/phase3/P3-015_FINDINGS.md", "docs/phase3/P3-016_FINDINGS.md", "docs/phase3/P3-018_FINDINGS.md"],
    gap: {
      reason: "Phase 3 proves no dialogue generation/export fallback and bank metadata; runtime LocaleUnavailable/BankNotLoaded behavior is Phase 4 Unity work.",
      next_task_ids: ["P4-010", "P4-017", "P4-022"]
    }
  },
  "LOC-005": {
    status: "covered_phase3_security_license",
    task_ids: ["P0-018", "P3-007", "P3-022"],
    test_ids: ["tests/js/kokoro-en.test.mjs", "tests/js/en-g2p-oov-p3-007.test.mjs", "tests/js/dialogue-security-license-review-p3-022.test.mjs"],
    evidence_paths: ["licenses/runtime/P0-018_FINDINGS.md", "docs/phase3/P3-007_FINDINGS.md", "docs/phase3/P3-022_FINDINGS.md", ".project-evidence/tests/P3-022/dialogue-security-license-review.json"],
    gap: null
  },
  "NFR-003": {
    status: "covered_phase3_engineering",
    task_ids: ["P1-012", "P1-021", "P2-022", "P3-013", "P3-015", "P3-019"],
    test_ids: ["tests/js/dialogue-postprocess-batch-p3-013.test.mjs", "tests/js/dialogue-bank-builder-p3-015.test.mjs", "tests/js/phase3-dialogue-failure-injection-p3-019.test.mjs"],
    evidence_paths: ["docs/phase1/P1-012_FINDINGS.md", "docs/phase1/P1-021_FINDINGS.md", "docs/phase2/P2-022_FINDINGS.md", "docs/phase3/P3-013_FINDINGS.md", "docs/phase3/P3-015_FINDINGS.md", "docs/phase3/P3-019_FINDINGS.md"],
    gap: null
  },
  "NFR-004": {
    status: "covered_phase3_engineering",
    task_ids: ["P2-005", "P2-006", "P3-011", "P3-019"],
    test_ids: ["tests/js/dialogue-batch-generation-p3-011.test.mjs", "tests/js/phase3-dialogue-failure-injection-p3-019.test.mjs"],
    evidence_paths: ["docs/phase2/P2-005_FINDINGS.md", "docs/phase2/P2-006_FINDINGS.md", "docs/phase3/P3-011_FINDINGS.md", "docs/phase3/P3-019_FINDINGS.md"],
    gap: null
  },
  "NFR-008": {
    status: "partially_covered_phase3_with_manual_release_gap",
    task_ids: ["P1-024", "P1-025", "P3-022", "P5-006", "P5-009"],
    test_ids: ["tests/js/dialogue-security-license-review-p3-022.test.mjs"],
    gate_ids: ["MG-004"],
    evidence_paths: ["docs/phase1/P1-024_FINDINGS.md", "docs/phase1/P1-025_FINDINGS.md", "docs/phase3/P3-022_FINDINGS.md", ".project-evidence/tests/P3-022/dialogue-security-license-review.json"],
    gap: {
      reason: "Dialogue text logging is redacted and diagnostics stay local; full release diagnostic export/secret scan remains Phase 5 and MG-004.",
      next_task_ids: ["P5-006", "P5-009"]
    }
  },
  "COM-004": {
    status: "covered_phase3_engineering_release_blocked_manual_gate",
    task_ids: ["P3-005", "P3-020", "P3-021", "P3-022"],
    test_ids: ["tests/js/voice-preset-registry-p3-005.test.mjs", "tests/js/dialogue-listening-review-pack-p3-020.test.mjs", "tests/js/voice-preset-review-application-p3-021.test.mjs", "tests/js/dialogue-security-license-review-p3-022.test.mjs"],
    gate_ids: ["MG-003", "MG-005"],
    evidence_paths: ["docs/phase3/P3-005_FINDINGS.md", "docs/phase3/P3-020_FINDINGS.md", "docs/phase3/P3-021_FINDINGS.md", "docs/phase3/P3-022_FINDINGS.md"],
    gap: {
      reason: "Preset provenance visibility and review application are implemented; real preset approval requires human MG-003 and final release legal closure.",
      next_task_ids: ["P3-020", "P3-024", "P5-004"]
    }
  },
  "COM-005": {
    status: "partially_covered_phase3_with_manual_release_gap",
    task_ids: ["P1-023", "P2-010", "P3-014", "P3-018", "P3-022"],
    test_ids: ["tests/js/dialogue-consistency-check-p3-014.test.mjs", "tests/js/phase3-dialogue-bank-e2e-p3-018.test.mjs", "tests/js/dialogue-security-license-review-p3-022.test.mjs"],
    evidence_paths: ["docs/phase1/P1-023_FINDINGS.md", "docs/phase2/P2-010_FINDINGS.md", "docs/phase3/P3-014_FINDINGS.md", "docs/phase3/P3-018_FINDINGS.md", "docs/phase3/P3-022_FINDINGS.md"],
    gap: {
      reason: "Dialogue rights closure is checked before bank export; final mixed release/package rights closure remains Phase 5.",
      next_task_ids: ["P3-024", "P5-004", "P5-020"]
    }
  },
  "UX-004": {
    status: "covered_phase3_engineering_release_blocked_manual_gate",
    task_ids: ["P2-009", "P2-020", "P3-012", "P3-017", "P3-020"],
    test_ids: ["tests/js/candidate-review-p2-020.test.mjs", "tests/js/dialogue-take-review-p3-012.test.mjs", "tests/js/dialogue-workbench-p3-017.test.mjs", "tests/js/dialogue-listening-review-pack-p3-020.test.mjs"],
    gate_ids: ["MG-003"],
    evidence_paths: ["docs/phase2/P2-009_FINDINGS.md", "docs/phase2/P2-020_FINDINGS.md", "docs/phase3/P3-012_FINDINGS.md", "docs/phase3/P3-017_FINDINGS.md", "docs/phase3/P3-020_FINDINGS.md"],
    gap: {
      reason: "Candidate approval state and review UI are implemented, but representative quality approval remains human MG-003.",
      next_task_ids: ["P3-020", "P3-024"]
    }
  }
};

export async function buildP3023Phase3Traceability({
  repoRoot = REPO_ROOT,
  outputRoot = repoRoot,
  writeArtifacts = true
} = {}) {
  const root = resolve(repoRoot);
  const out = resolve(outputRoot);
  const [requirementsMarkdown, phase1Traceability, phase2Traceability, manualGatesMarkdown] = await Promise.all([
    readFile(join(root, "plan", "02_REQUIREMENTS_AND_ACCEPTANCE.md"), "utf8"),
    readJson(root, "traceability/phase1-traceability.v1.json"),
    readJson(root, "traceability/phase2-traceability.v1.json"),
    readFile(join(root, "plan", "devplan", "08_MANUAL_GATES.md"), "utf8")
  ]);
  const requirements = parseMustRequirements(requirementsMarkdown);
  const knownTaskIds = await parseKnownTaskIds(root);
  const knownGateIds = parseKnownGateIds(manualGatesMarkdown);
  const baselineById = new Map(phase1Traceability.entries.map((entry) => [entry.requirement_id, entry]));
  const entries = requirements.map((requirement) => mergeEntry(requirement, baselineById)).toSorted((a, b) => a.requirement_id.localeCompare(b.requirement_id));
  const evidencePaths = unique([
    ...PHASE3_TASKS.flatMap((item) => item.evidence_paths),
    ...entries.flatMap((entry) => entry.evidence_paths),
    "traceability/phase1-traceability.v1.json",
    "traceability/phase2-traceability.v1.json",
    "plan/02_REQUIREMENTS_AND_ACCEPTANCE.md",
    "plan/21_TRACEABILITY_MATRIX.md"
  ]);
  const evidence = await hashEvidence(root, evidencePaths);
  const traceability = buildTraceability({ requirements, entries, evidence, phase1Traceability, phase2Traceability });
  const validation = validateTraceability(requirements, traceability, knownTaskIds, knownGateIds, root);
  if (!validation.ok) {
    throw new Error(`P3-023 traceability validation failed:\n${validation.errors.join("\n")}`);
  }

  const paths = {
    traceability: join(out, "traceability", "phase3-traceability.v1.json"),
    validation: join(out, ".project-evidence", "tests", "P3-023", "phase3-traceability-check.json"),
    report: join(out, ".project-evidence", "tests", "P3-023", "PHASE3_TRACEABILITY_REPORT.md")
  };

  if (writeArtifacts) {
    assertOutputPath(out, paths.traceability, "traceability");
    assertOutputPath(out, paths.validation, ".project-evidence/tests/P3-023");
    assertOutputPath(out, paths.report, ".project-evidence/tests/P3-023");
    await writeJson(paths.traceability, traceability);
    await writeJson(paths.validation, validation);
    await writeText(paths.report, buildMarkdown(traceability, validation));
  }

  return {
    status: traceability.status,
    paths,
    traceability,
    validation
  };
}

function buildTraceability({ requirements, entries, evidence, phase1Traceability, phase2Traceability }) {
  const targetEntries = entries.filter((entry) => LOC_FR_TTS_MUST_IDS.includes(entry.requirement_id));
  const phase3TaskEvidence = PHASE3_TASKS.map((item) => ({
    task_id: item.task_id,
    status: item.status,
    evidence_paths: item.evidence_paths,
    evidence_sha256: Object.fromEntries(item.evidence_paths.map((path) => [path, evidence[path]?.sha256 ?? null])),
    release_blocking: item.task_id === "P3-020",
    manual_gate: item.task_id === "P3-020" ? "MG-003" : null
  }));
  return {
    schema_version: 1,
    task: "P3-023",
    generated_at: GENERATED_AT,
    status: P3_023_STATUS.TRACEABILITY_COMPLETE_RELEASE_BLOCKED,
    source_requirements: "plan/02_REQUIREMENTS_AND_ACCEPTANCE.md",
    rules_source: "plan/21_TRACEABILITY_MATRIX.md",
    inherited_traceability: {
      phase1_status: phase1Traceability.status,
      phase2_status: phase2Traceability.status,
      phase2_manual_blockers: phase2Traceability.phase2_task_summary.blocked_manual_task_ids
    },
    entries,
    phase3_task_evidence: phase3TaskEvidence,
    evidence,
    summary: {
      must_requirement_count: requirements.length,
      entry_count: entries.length,
      by_status: countBy(entries, (item) => item.status),
      phase3_task_count: phase3TaskEvidence.length,
      phase3_release_blocking_task_ids: phase3TaskEvidence.filter((item) => item.release_blocking).map((item) => item.task_id),
      loc_fr_tts: {
        requirement_ids: LOC_FR_TTS_MUST_IDS,
        entry_count: targetEntries.length,
        coverage_status: "complete_engineering_traceability_with_explicit_manual_or_unity_gaps",
        manual_gate_ids: unique(targetEntries.flatMap((entry) => entry.gate_ids)),
        future_unity_ids: targetEntries.filter((entry) => entry.status === "partially_covered_phase3_future_unity_runtime").map((entry) => entry.requirement_id)
      }
    },
    manual_gates: {
      "MG-003": {
        status: "pending",
        blocking_tasks: ["P3-020", "P3-023", "P3-024"],
        reason: "Representative dialogue voices and takes require human listening review. AI must not self-approve."
      },
      inherited: ["MG-001", "MG-004", "MG-005", "MG-006", "MG-007"]
    },
    release: {
      phase3_green: false,
      release_candidate: false,
      can_continue_non_release_development: true,
      next_task_ids: ["P3-024", "P4-001"],
      reason: "Phase 3 dialogue engineering traceability is complete, but MG-003 and later release/Unity/legal gates remain open."
    }
  };
}

function mergeEntry(requirement, baselineById) {
  const baseline = baselineById.get(requirement.requirement_id);
  if (!baseline) throw new Error(`Missing baseline traceability entry for ${requirement.requirement_id}`);
  const override = OVERRIDES[requirement.requirement_id] ?? {};
  return {
    requirement_id: requirement.requirement_id,
    priority: requirement.priority,
    requirement_text: requirement.requirement_text,
    design_refs: override.design_refs ?? baseline.design_refs,
    task_ids: override.task_ids ?? baseline.task_ids,
    test_ids: override.test_ids ?? baseline.test_ids,
    gate_ids: override.gate_ids ?? baseline.gate_ids,
    evidence_paths: override.evidence_paths ?? baseline.evidence_paths,
    status: override.status ?? baseline.status,
    waiver: null,
    gap: override.gap === undefined ? baseline.gap : override.gap
  };
}

function validateTraceability(requirements, traceability, knownTaskIds, knownGateIds, root) {
  const errors = [];
  const requirementIds = new Set(requirements.map((item) => item.requirement_id));
  const seen = new Set();
  const knownStatuses = new Set([
    "covered_phase1_core",
    "covered_pre_phase1",
    "partially_covered_phase1",
    "blocked_manual_or_future_phase",
    "planned_future_phase",
    "covered_phase2_engineering",
    "covered_phase2_engineering_release_blocked_manual_gate",
    "covered_phase3_engineering",
    "covered_phase3_engineering_release_blocked_manual_gate",
    "covered_phase3_security_license",
    "partially_covered_phase3_future_unity_runtime",
    "partially_covered_phase3_with_manual_release_gap"
  ]);

  if (traceability.summary.must_requirement_count !== requirements.length) {
    errors.push(`summary: expected ${requirements.length} MUST requirements`);
  }
  if (traceability.summary.loc_fr_tts.entry_count !== LOC_FR_TTS_MUST_IDS.length) {
    errors.push("summary: LOC/FR-TTS target coverage count mismatch");
  }
  if (traceability.phase3_task_evidence.length !== PHASE3_TASKS.length) {
    errors.push(`phase3_task_evidence: expected ${PHASE3_TASKS.length} tasks`);
  }

  const expectedPhase3TaskIds = new Set(PHASE3_TASKS.map((item) => item.task_id));
  for (const evidence of traceability.phase3_task_evidence) {
    if (!expectedPhase3TaskIds.has(evidence.task_id)) errors.push(`phase3_task_evidence: unexpected task ${evidence.task_id}`);
    if (!knownTaskIds.has(evidence.task_id)) errors.push(`phase3_task_evidence: unknown task ${evidence.task_id}`);
    for (const evidencePath of evidence.evidence_paths) {
      if (!existsSync(join(root, evidencePath))) errors.push(`phase3_task_evidence: missing ${evidencePath}`);
      if (!evidence.evidence_sha256[evidencePath]) errors.push(`phase3_task_evidence: missing hash for ${evidencePath}`);
    }
  }

  for (const entry of traceability.entries) {
    if (!requirementIds.has(entry.requirement_id)) errors.push(`${entry.requirement_id}: not present in requirements`);
    if (seen.has(entry.requirement_id)) errors.push(`${entry.requirement_id}: duplicate entry`);
    seen.add(entry.requirement_id);
    if (!knownStatuses.has(entry.status)) errors.push(`${entry.requirement_id}: unknown status ${entry.status}`);
    if (entry.priority === "MUST" && entry.waiver !== null) errors.push(`${entry.requirement_id}: MUST waiver must be null`);
    for (const field of ["design_refs", "task_ids", "test_ids", "gate_ids", "evidence_paths"]) {
      if (!Array.isArray(entry[field])) errors.push(`${entry.requirement_id}: ${field} must be an array`);
    }
    if (!entry.design_refs.length || !entry.task_ids.length || !entry.evidence_paths.length) {
      errors.push(`${entry.requirement_id}: missing design_refs, task_ids or evidence_paths`);
    }
    if (!entry.status.startsWith("covered_") && (!entry.gap?.reason || !entry.gap?.next_task_ids?.length)) {
      errors.push(`${entry.requirement_id}: non-covered entry must have gap reason and next tasks`);
    }
    for (const taskId of entry.task_ids) {
      if (!knownTaskIds.has(taskId)) errors.push(`${entry.requirement_id}: unknown task ${taskId}`);
    }
    for (const taskId of entry.gap?.next_task_ids ?? []) {
      if (!knownTaskIds.has(taskId)) errors.push(`${entry.requirement_id}: unknown next task ${taskId}`);
    }
    for (const gateId of entry.gate_ids) {
      if (!knownGateIds.has(gateId)) errors.push(`${entry.requirement_id}: unknown gate ${gateId}`);
    }
    for (const reference of [...entry.design_refs, ...entry.evidence_paths, ...entry.test_ids]) {
      if (isPathLike(reference) && !existsSync(join(root, reference))) {
        errors.push(`${entry.requirement_id}: missing reference ${reference}`);
      }
    }
    if (LOC_FR_TTS_MUST_IDS.includes(entry.requirement_id)) {
      if (!entry.task_ids.some((taskId) => taskId.startsWith("P3-"))) {
        errors.push(`${entry.requirement_id}: LOC/FR-TTS entry must include Phase 3 task evidence`);
      }
      if (!entry.evidence_paths.some((evidencePath) => evidencePath.startsWith("docs/phase3/"))) {
        errors.push(`${entry.requirement_id}: LOC/FR-TTS entry must include Phase 3 findings evidence`);
      }
      if (entry.status === "planned_future_phase" || entry.status === "blocked_manual_or_future_phase") {
        errors.push(`${entry.requirement_id}: LOC/FR-TTS entry cannot remain unexpanded after P3-023`);
      }
    }
  }

  for (const requirement of requirements) {
    if (!seen.has(requirement.requirement_id)) errors.push(`${requirement.requirement_id}: missing traceability entry`);
  }

  return {
    ok: errors.length === 0,
    error_count: errors.length,
    errors,
    checked_requirement_count: requirements.length,
    checked_phase3_task_count: PHASE3_TASKS.length,
    loc_fr_tts_requirement_ids: LOC_FR_TTS_MUST_IDS
  };
}

function phase2(taskIds, evidencePaths, reason) {
  return {
    status: "covered_phase2_engineering_release_blocked_manual_gate",
    task_ids: taskIds,
    test_ids: [],
    gate_ids: ["MG-003"],
    evidence_paths: evidencePaths,
    gap: {
      reason,
      next_task_ids: ["P2-024", "P2-025"]
    }
  };
}

function coveredPhase2(taskIds, evidencePaths) {
  return {
    status: "covered_phase2_engineering",
    task_ids: taskIds,
    evidence_paths: evidencePaths,
    gap: null
  };
}

function task(taskId, status, evidencePaths) {
  return { task_id: taskId, status, evidence_paths: evidencePaths };
}

async function hashEvidence(root, paths) {
  const entries = {};
  for (const path of paths) {
    const bytes = await readFile(join(root, path));
    entries[path] = {
      sha256: createHash("sha256").update(bytes).digest("hex"),
      bytes: bytes.byteLength
    };
  }
  return entries;
}

function parseMustRequirements(markdown) {
  const matches = [...markdown.matchAll(/^\|\s*([A-Z]+-\d{3})\s*\|\s*MUST\s*\|\s*([^|]+?)\s*\|/gmu)];
  return matches.map((match) => ({
    requirement_id: match[1],
    priority: "MUST",
    requirement_text: match[2].trim()
  }));
}

async function parseKnownTaskIds(root) {
  const devplanDir = join(root, "plan", "devplan");
  const files = await readdir(devplanDir);
  const ids = new Set();
  for (const file of files.filter((item) => item.endsWith(".md"))) {
    const text = await readFile(join(devplanDir, file), "utf8");
    for (const match of text.matchAll(/\bP[0-9]-[0-9]{3}\b/gu)) ids.add(match[0]);
  }
  return ids;
}

function parseKnownGateIds(markdown) {
  return new Set([...markdown.matchAll(/\bMG-[0-9]{3}\b/gu)].map((match) => match[0]));
}

function isPathLike(reference) {
  return /[\\/]/u.test(reference) || /\.[a-z0-9]+$/iu.test(reference);
}

function countBy(items, keyFn) {
  const counts = {};
  for (const item of items) {
    const key = keyFn(item);
    counts[key] = (counts[key] ?? 0) + 1;
  }
  return counts;
}

function unique(items) {
  return [...new Set(items)];
}

async function readJson(root, relativePath) {
  return JSON.parse(await readFile(join(root, relativePath), "utf8"));
}

async function writeJson(path, value) {
  await mkdir(dirname(path), { recursive: true });
  await writeFile(path, `${JSON.stringify(value, null, 2)}\n`, "utf8");
}

async function writeText(path, text) {
  await mkdir(dirname(path), { recursive: true });
  await writeFile(path, text, "utf8");
}

function buildMarkdown(traceability, validation) {
  return `# P3-023 Phase 3 Traceability Report

Date: 2026-07-15

## Status

\`${traceability.status}\`.

This report maps every MUST requirement to current evidence and expands the
FR-TTS/LOC dialogue family to real Phase 3 artifacts. It does not close
MG-003, MG-001, MG-004, MG-005, MG-006 or MG-007.

## Summary

- MUST requirements: ${traceability.summary.must_requirement_count}
- Entries: ${traceability.summary.entry_count}
- Phase 3 task evidence files: ${traceability.summary.phase3_task_count}
- LOC/FR-TTS coverage: ${traceability.summary.loc_fr_tts.coverage_status}
- Validation: ${validation.ok ? "passed" : "failed"}
- Status counts: ${JSON.stringify(traceability.summary.by_status)}

## Outputs

\`\`\`text
traceability/phase3-traceability.v1.json
.project-evidence/tests/P3-023/phase3-traceability-check.json
.project-evidence/tests/P3-023/PHASE3_TRACEABILITY_REPORT.md
\`\`\`
`;
}

function repoRelative(root, path) {
  return relative(root, path).replaceAll(sep, "/");
}

function assertOutputPath(root, absolutePath, allowedPrefix) {
  const relativePath = repoRelative(root, absolutePath);
  if (relativePath.startsWith("..") || relativePath === "" || !relativePath.startsWith(allowedPrefix)) {
    throw new Error(`Refusing to write outside ${allowedPrefix}: ${relativePath}`);
  }
}

function isMainModule() {
  return process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url;
}

if (isMainModule()) {
  const result = await buildP3023Phase3Traceability();
  console.log(JSON.stringify({
    status: result.status,
    validation: result.validation.ok ? "passed" : "failed",
    traceability: repoRelative(REPO_ROOT, result.paths.traceability),
    evidence_report: repoRelative(REPO_ROOT, result.paths.report),
    loc_fr_tts_requirement_ids: result.traceability.summary.loc_fr_tts.requirement_ids
  }, null, 2));
}
