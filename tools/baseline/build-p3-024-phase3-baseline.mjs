import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdir, readdir, readFile, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const outputDir = path.join(root, ".project-evidence", "tests", "P3-024");
const checkedBaseline = path.join(root, "baselines", "phase3-internal-baseline.p3-024.json");

const PHASE3_FINDINGS = Array.from({ length: 23 }, (_, index) => `docs/phase3/P3-${String(index + 1).padStart(3, "0")}_FINDINGS.md`);

const PHASE3_CORE_FILES = [
  "traceability/phase3-traceability.v1.json",
  "docs/phase3/PHASE3_OPERATOR_GUIDE.md",
  "tools/traceability/build-p3-023-phase3-traceability.mjs",
  "tools/reviews/build-p3-020-dialogue-listening-review-pack.mjs",
  "tools/reports/build-p3-022-dialogue-security-license-review.mjs",
  "tools/dialogue/dialogue-log-redaction.mjs",
  "tools/dialogue/dialogue-corpus.mjs",
  "tools/dialogue/character-voice-assignment.mjs",
  "tools/dialogue/dialogue-import-preview.mjs",
  "tools/dialogue/dialogue-read-model.mjs",
  "tools/dialogue/voice-preset-registry.mjs",
  "tools/dialogue/zh-text-normalizer.mjs",
  "tools/dialogue/en-g2p-oov-checker.mjs",
  "tools/dialogue/pronunciation-overrides.mjs",
  "tools/dialogue/tts-provider.mjs",
  "tools/dialogue/dialogue-take-generation.mjs",
  "tools/dialogue/dialogue-batch-generation.mjs",
  "tools/dialogue/dialogue-take-review.mjs",
  "tools/dialogue/dialogue-postprocess-batch.mjs",
  "tools/dialogue/dialogue-consistency-check.mjs",
  "tools/dialogue/dialogue-bank-builder.mjs",
  "tools/dialogue/dialogue-bank-indexer.mjs",
  "tools/dialogue/voice-preset-review-application.mjs",
  "tools/e2e/phase3-dialogue-bank-e2e.mjs",
  "tools/e2e/phase3-dialogue-failure-injection.mjs",
  "apps/desktop/src/dialogue/workbench.ts",
  "schemas/provider/tts-provider-result.v1.schema.json",
  "schemas/dialogue/dialogue-corpus.v1.schema.json",
  "schemas/dialogue/dialogue-import-preview.v1.schema.json",
  "schemas/dialogue/voice-preset-registry.v1.schema.json",
  "schemas/dialogue/zh-text-normalization.v1.schema.json",
  "schemas/dialogue/en-g2p-oov-check.v1.schema.json",
  "schemas/dialogue/pronunciation-overrides.v1.schema.json",
  "schemas/dialogue/dialogue-take-generation.v1.schema.json",
  "schemas/dialogue/dialogue-batch-generation.v1.schema.json",
  "schemas/dialogue/dialogue-take-review.v1.schema.json",
  "schemas/dialogue/dialogue-postprocess-batch.v1.schema.json",
  "schemas/dialogue/dialogue-consistency-report.v1.schema.json",
  "schemas/dialogue/dialogue-bank.v1.schema.json",
  "schemas/dialogue/dialogue-bank-index.v1.schema.json",
  "schemas/dialogue/dialogue-bank-e2e-report.v1.schema.json",
  "schemas/dialogue/dialogue-batch-failure-report.v1.schema.json"
];

const PHASE3_EVIDENCE_REPORTS = [
  ".project-evidence/tests/P3-022/dialogue-security-license-review.json",
  ".project-evidence/tests/P3-023/phase3-traceability-check.json",
  ".project-evidence/tests/P3-023/PHASE3_TRACEABILITY_REPORT.md"
];

function toRepoPath(absolutePath) {
  return path.relative(root, absolutePath).replaceAll(path.sep, "/");
}

function assertOutputPath(absolutePath, allowedPrefix) {
  const relative = toRepoPath(absolutePath);
  if (!relative.startsWith(allowedPrefix)) {
    throw new Error(`Refusing to write outside ${allowedPrefix}: ${relative}`);
  }
}

function gitOutput(args) {
  try {
    return execFileSync("git", args, { cwd: root, encoding: "utf8", timeout: 10000 }).trim();
  } catch {
    return null;
  }
}

async function sha256File(relativePath) {
  const bytes = await readFile(path.join(root, relativePath));
  return createHash("sha256").update(bytes).digest("hex");
}

async function readJson(relativePath) {
  const raw = await readFile(path.join(root, relativePath), "utf8");
  return JSON.parse(raw.replace(/^\uFEFF/u, ""));
}

async function collectFiles(directory, predicate) {
  const absolute = path.join(root, directory);
  const results = [];
  for (const name of await readdir(absolute)) {
    const child = path.join(absolute, name);
    const info = await stat(child);
    const relative = toRepoPath(child);
    if (info.isDirectory()) {
      results.push(...(await collectFiles(relative, predicate)));
    } else if (predicate(relative)) {
      results.push(relative);
    }
  }
  return results.toSorted();
}

async function hashEntries(files, category) {
  const entries = [];
  for (const file of [...new Set(files)].toSorted()) {
    entries.push({
      category,
      path: file,
      sha256: await sha256File(file)
    });
  }
  return entries;
}

function statusSummary(statusText) {
  const lines = statusText ? statusText.split(/\r?\n/u).filter(Boolean) : [];
  return {
    clean: lines.length === 0,
    changed_or_untracked_count: lines.length,
    sample: lines.slice(0, 50)
  };
}

function buildGateReview({ phase1Baseline, phase2Traceability, phase3Traceability }) {
  const gateConditions = [
    {
      id: "p0_p1_unhandled_defects",
      status: "passed_zero_unhandled_p0_p1_defects",
      internal_go: true,
      release_go: false,
      evidence_paths: ["baselines/phase1-internal-baseline.p1-027.json"],
      finding: "Inherited Phase 1 baseline records P0=0 and P1=0 unhandled defects."
    },
    {
      id: "phase3_traceability_valid",
      status: "passed_all_must_mapped",
      internal_go: true,
      release_go: false,
      evidence_paths: ["traceability/phase3-traceability.v1.json", "docs/phase3/P3-023_FINDINGS.md"],
      finding: `Phase 3 traceability maps ${phase3Traceability.summary.must_requirement_count} MUST requirements exactly once.`
    },
    {
      id: "loc_fr_tts_engineering_coverage",
      status: "passed_engineering_with_explicit_gaps",
      internal_go: true,
      release_go: false,
      evidence_paths: ["traceability/phase3-traceability.v1.json", "docs/phase3/PHASE3_OPERATOR_GUIDE.md"],
      finding: `${phase3Traceability.summary.loc_fr_tts.requirement_ids.join(", ")} have real P3 evidence; MG-003 and Unity runtime gaps remain explicit.`
    },
    {
      id: "phase3_task_evidence_complete",
      status: "passed_findings_present",
      internal_go: true,
      release_go: false,
      evidence_paths: PHASE3_FINDINGS,
      finding: "P3-001 through P3-023 have findings evidence before this gate archive."
    },
    {
      id: "dialogue_failure_security_license",
      status: "passed_local_reports",
      internal_go: true,
      release_go: false,
      evidence_paths: ["docs/phase3/P3-019_FINDINGS.md", "docs/phase3/P3-022_FINDINGS.md", ".project-evidence/tests/P3-022/dialogue-security-license-review.json"],
      finding: "Dialogue failure injection and security/license review pass without network, fallback, orphan staging or raw text logging."
    },
    {
      id: "mg003_dialogue_listening_pending",
      status: "blocked_for_release_pending_mg003",
      internal_go: true,
      release_go: false,
      evidence_paths: ["docs/phase3/P3-020_FINDINGS.md", "docs/phase3/P3-021_FINDINGS.md"],
      finding: "P3-020 can prepare/apply human decisions, but AI has not and cannot perform representative listening approval."
    },
    {
      id: "unity_runtime_deferred",
      status: "blocked_for_release_until_phase4_mg001",
      internal_go: true,
      release_go: false,
      evidence_paths: ["docs/phase3/P3-016_FINDINGS.md", "docs/phase3/P3-018_FINDINGS.md", "plan/devplan/06_PHASE4_TASKS.md"],
      finding: "DialogueBank metadata and partitioning are ready for Phase 4; Unity runtime playback/load lifecycle is not implemented in Phase 3."
    },
    {
      id: "manual_release_gates_pending",
      status: "blocked_for_release_manual_gates",
      internal_go: true,
      release_go: false,
      evidence_paths: ["plan/devplan/08_MANUAL_GATES.md", "docs/phase3/PHASE3_OPERATOR_GUIDE.md"],
      finding: "MG-001/MG-003/MG-004/MG-005/MG-006/MG-007 remain open."
    }
  ];

  return {
    schema_version: 1,
    task: "P3-024",
    generated_on: "2026-07-15",
    status: "phase3_internal_dialogue_gate_passed_continue_to_phase4",
    decision: {
      technical_result: "phase3_internal_dialogue_gate_passed",
      development_result: "continue_to_phase4_contract_work",
      dialogue_engineering_ready: true,
      zh_cn_en_us_engineering_traceability_passed: true,
      public_release_approved: false,
      manual_approvals_granted_by_this_review: []
    },
    p0_p1_defect_summary: {
      p0_open_unhandled_defects: phase1Baseline.phase1_gate.p0_p1_defect_summary.p0_open_unhandled_defects,
      p1_open_unhandled_defects: phase1Baseline.phase1_gate.p0_p1_defect_summary.p1_open_unhandled_defects,
      status: "passed_zero_unhandled_p0_p1_defects"
    },
    inherited_phase2_traceability: {
      status: phase2Traceability.status,
      blocked_manual_task_ids: phase2Traceability.phase2_task_summary.blocked_manual_task_ids,
      release_candidate: phase2Traceability.release.release_candidate
    },
    phase3_traceability_summary: phase3Traceability.summary,
    gate_conditions: gateConditions,
    release_blocking_condition_ids: gateConditions.filter((condition) => !condition.release_go).map((condition) => condition.id),
    remaining_release_blockers: [
      "MG-001 production Unity family and full runtime playback gate.",
      "MG-003 human listening approval for dialogue voices/takes and SFX/BGM representative packs.",
      "MG-004 OS-level non-loopback deny and release security gate.",
      "MG-005 legal/commercial release approval.",
      "MG-006 signing.",
      "MG-007 final release authorization.",
      "Unity 6000.3 production family unresolved; local 2022.3.62f3c1 remains development evidence only.",
      "Phase 4 Unity DialogueBank runtime load/unload/refcount and locale error semantics are not implemented yet."
    ]
  };
}

function buildMarkdownReport(baseline) {
  return `# P3-024 Phase 3 Gate Review And Internal Baseline

Date: 2026-07-15

Status: \`${baseline.status}\`.

Baseline ID: \`${baseline.baseline_id}\`.

Release candidate: \`${baseline.release.release_candidate}\`.

Git tag created: \`${baseline.tag.git_tag_created}\`.

Hashed files: ${baseline.hashes.length}.

Gate conditions:

${baseline.phase3_gate.gate_conditions.map((item) => `- ${item.id}: ${item.status}`).join("\n")}

Remaining release blockers:

${baseline.phase3_gate.remaining_release_blockers.map((item) => `- ${item}`).join("\n")}
`;
}

const phase1Baseline = await readJson("baselines/phase1-internal-baseline.p1-027.json");
const phase2Traceability = await readJson("traceability/phase2-traceability.v1.json");
const phase3Traceability = await readJson("traceability/phase3-traceability.v1.json");
const phase3TestFiles = await collectFiles("tests/js", (file) => /p3-\d{3}|phase3/u.test(file));
const gitStatus = statusSummary(gitOutput(["status", "--short"]) ?? "");
const phase3Gate = buildGateReview({ phase1Baseline, phase2Traceability, phase3Traceability });

const manifest = {
  schema_version: 1,
  task: "P3-024",
  generated_on: "2026-07-15",
  status: "phase3_internal_baseline_no_release",
  baseline_id: "phase3-internal-baseline-2026-07-15",
  source_revision: {
    git_head: gitOutput(["rev-parse", "HEAD"]),
    git_head_short: gitOutput(["rev-parse", "--short", "HEAD"]),
    worktree: gitStatus
  },
  tag: {
    recommended_name: "phase3-internal-baseline-2026-07-15",
    git_tag_created: false,
    reason: "Internal Phase 3 baseline is file-based; creating a git tag from a dirty worktree would misrepresent the archived state."
  },
  release: {
    release_candidate: false,
    publishable: false,
    reason: "Phase 3 is an internal dialogue engineering baseline only; manual, Unity runtime, security, legal, signing and release gates remain open."
  },
  phase3_gate: phase3Gate,
  phase4_inputs: {
    allowed: [
      "Dialogue corpus, locale and assignment schemas.",
      "VoicePreset registry visibility gates and review-application metadata.",
      "Pronunciation normalization/OOV preflight contracts.",
      "Dialogue take generation/review/postprocess contracts.",
      "DialogueBank builder, partition index and same-character zh/en E2E fixture.",
      "Failure injection and security/license review evidence.",
      "Phase 3 traceability for FR-TTS/LOC requirements."
    ],
    blocked_until_later_gate: phase3Gate.remaining_release_blockers
  },
  hashes: [
    ...(await hashEntries(PHASE3_FINDINGS, "phase3_finding")),
    ...(await hashEntries(PHASE3_CORE_FILES, "phase3_core_file")),
    ...(await hashEntries(phase3TestFiles, "phase3_test")),
    ...(await hashEntries(PHASE3_EVIDENCE_REPORTS, "phase3_evidence_report"))
  ]
};

assertOutputPath(outputDir, ".project-evidence/tests/P3-024");
assertOutputPath(checkedBaseline, "baselines");

await mkdir(outputDir, { recursive: true });
await mkdir(path.dirname(checkedBaseline), { recursive: true });
await writeFile(checkedBaseline, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
await writeFile(path.join(outputDir, "phase3-gate-review.json"), `${JSON.stringify(phase3Gate, null, 2)}\n`, "utf8");
await writeFile(path.join(outputDir, "phase3-baseline-report.json"), `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
await writeFile(path.join(outputDir, "PHASE3_BASELINE_REPORT.md"), buildMarkdownReport(manifest), "utf8");

console.log(JSON.stringify({
  status: manifest.status,
  baseline: toRepoPath(checkedBaseline),
  evidence_dir: toRepoPath(outputDir),
  hashed_files: manifest.hashes.length,
  git_tag_created: manifest.tag.git_tag_created,
  release_candidate: manifest.release.release_candidate,
  technical_result: phase3Gate.decision.technical_result,
  dialogue_engineering_ready: phase3Gate.decision.dialogue_engineering_ready
}, null, 2));
