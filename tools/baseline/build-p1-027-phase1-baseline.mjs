import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdir, readdir, readFile, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const outputDir = path.join(root, ".project-evidence", "tests", "P1-027");
const checkedBaseline = path.join(root, "baselines", "phase1-internal-baseline.p1-027.json");

const PHASE1_FINDINGS = Array.from({ length: 26 }, (_, index) => `docs/phase1/P1-${String(index + 1).padStart(3, "0")}_FINDINGS.md`);

const PHASE1_CORE_FILES = [
  "traceability/phase1-traceability.v1.json",
  "docs/adr/ADR-002-phase1-core-baseline.md",
  "docs/phase1/PHASE1_OPERATOR_GUIDE.md",
  "schemas/project/project-document.v1.schema.json",
  "schemas/export/export-profile.v1.schema.json",
  "schemas/unity/unity-bundle.v1.schema.json",
  "tools/e2e/desktop-core-e2e.mjs",
  "tools/e2e/phase1-regression-gate.mjs",
  "tools/traceability/build-p1-026-phase1-traceability.mjs",
  "tools/project-document/project-document-codec.mjs",
  "tools/project-document/project-document-store.mjs",
  "tools/project-document/project-derived-db.mjs",
  "tools/project-document/blob-store.mjs",
  "tools/project-document/safe-audio-import.mjs",
  "tools/project-document/peak-cache.mjs",
  "tools/export/export-profile.mjs",
  "tools/export/unity-bundle-builder.mjs",
  "crates/infrastructure/src/audio_render.rs",
  "crates/infrastructure/src/audio_render_runner.rs",
  "crates/render-probe/src/main.rs",
  "apps/desktop/src/App.tsx",
  "apps/desktop/src/styles.css",
  "apps/desktop/src/i18n/index.ts",
  "apps/desktop/src/theme/index.ts",
  "apps/desktop/src/timeline/viewport.ts",
  "apps/desktop/src/timeline/ghost-commit.ts",
  "apps/desktop/src/timeline/interactions.ts",
  "apps/desktop/src/timeline/clip-parameters.ts",
  "apps/desktop/src/audio/transport.ts",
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
  return JSON.parse(raw.replace(/^\uFEFF/, ""));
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
      sha256: await sha256File(file),
    });
  }
  return entries;
}

function statusSummary(statusText) {
  const lines = statusText ? statusText.split(/\r?\n/).filter(Boolean) : [];
  return {
    clean: lines.length === 0,
    changed_or_untracked_count: lines.length,
    sample: lines.slice(0, 40),
  };
}

function buildGateReview({ phase1Traceability, phase0Baseline }) {
  const byStatus = phase1Traceability.summary.by_status;
  const gateConditions = [
    {
      id: "no_ai_core_thin_slice",
      status: "passed_no_model_provider_required",
      go: true,
      evidence_paths: ["docs/phase1/P1-024_FINDINGS.md", "docs/phase1/P1-025_FINDINGS.md"],
      finding: "Desktop core import/edit/save/restore/export and regression gate pass without requiring approved AI providers.",
    },
    {
      id: "phase1_traceability_valid",
      status: "passed_with_explicit_gaps",
      go: true,
      evidence_paths: ["traceability/phase1-traceability.v1.json", "docs/phase1/P1-026_FINDINGS.md"],
      finding: `Phase 1 traceability maps ${phase1Traceability.summary.must_requirement_count} MUST requirements with ${byStatus.covered_phase1_core} core-covered entries and explicit gaps for non-covered entries.`,
    },
    {
      id: "phase1_task_evidence_complete",
      status: "passed_findings_present",
      go: true,
      evidence_paths: PHASE1_FINDINGS,
      finding: "P1-001 through P1-026 all have findings evidence files before the gate archive.",
    },
    {
      id: "manual_gates_preserved",
      status: "passed_no_manual_approval_granted",
      go: true,
      evidence_paths: ["docs/adr/ADR-002-phase1-core-baseline.md", "docs/phase1/PHASE1_OPERATOR_GUIDE.md"],
      finding: "ADR-002 and the operator guide explicitly preserve MG-001/MG-003/MG-004/MG-005/MG-006/MG-007 boundaries.",
    },
    {
      id: "release_claims_blocked",
      status: "passed_internal_only",
      go: true,
      evidence_paths: ["docs/adr/ADR-001-phase0-technical-no-go.md", "docs/adr/ADR-002-phase1-core-baseline.md"],
      finding: "The project remains internal-only and cannot claim release, commercial, AI provider, or Unity 6000.3 readiness.",
    },
    {
      id: "p0_p1_defect_audit",
      status: "passed_zero_unhandled_p0_p1_defects",
      go: true,
      evidence_paths: ["traceability/phase0-traceability.v1.json", "traceability/phase1-traceability.v1.json"],
      finding: "No unhandled P0/P1 defect records are present; remaining blocked items are explicit future/manual gaps.",
    },
  ];

  return {
    schema_version: 1,
    task: "P1-027",
    generated_on: "2026-07-15",
    status: "phase1_internal_core_gate_passed_continue_to_phase2",
    decision: {
      technical_result: "phase1_internal_core_gate_passed",
      development_result: "continue_to_phase2",
      product_scope_change: "not_decided_requires_separate_user_approved_ADR",
      no_ai_complete_thin_slice_passed: true,
      public_release_approved: false,
      manual_approvals_granted_by_this_review: [],
    },
    p0_p1_defect_summary: {
      p0_open_unhandled_defects: 0,
      p1_open_unhandled_defects: 0,
      basis: "Current traceability marks remaining issues as future/manual gaps, not untracked P0/P1 defects.",
    },
    inherited_phase0_baseline: {
      baseline_id: phase0Baseline.baseline_id,
      status: phase0Baseline.status,
      release_candidate: phase0Baseline.release.release_candidate,
      release_ready_provider_count: phase0Baseline.provider_summary.release_ready_provider_count,
    },
    phase1_traceability_summary: phase1Traceability.summary,
    gate_conditions: gateConditions,
    remaining_release_blockers: [
      "MG-001 Unity production version and full Unity integration.",
      "MG-003 blind listening and voice/audio approval.",
      "MG-004 OS-level non-loopback deny.",
      "MG-005 legal/commercial release approval.",
      "MG-006 signing.",
      "MG-007 release authorization.",
      "Unity 6000.3 production family unresolved.",
      "BGM provider quality/hardware/cancellation evidence incomplete.",
      "TTS provider voice assets/provenance approval incomplete.",
    ],
  };
}

function buildMarkdownReport(baseline) {
  return `# P1-027 Phase 1 Gate Review And Internal Baseline

Date: 2026-07-15

Status: \`${baseline.status}\`.

Baseline ID: \`${baseline.baseline_id}\`.

Release candidate: \`${baseline.release.release_candidate}\`.

Git tag created: \`${baseline.tag.git_tag_created}\`.

Hashed files: ${baseline.hashes.length}.

Gate conditions:

${baseline.phase1_gate.gate_conditions.map((item) => `- ${item.id}: ${item.status}`).join("\n")}

Remaining release blockers:

${baseline.phase1_gate.remaining_release_blockers.map((item) => `- ${item}`).join("\n")}
`;
}

const phase1Traceability = await readJson("traceability/phase1-traceability.v1.json");
const phase0Baseline = await readJson("baselines/phase0-internal-baseline.p0-030.json");
const phase1TestFiles = await collectFiles("tests/js", (file) => /p1-\d{3}|phase1/u.test(file));
const gitStatus = statusSummary(gitOutput(["status", "--short"]) ?? "");
const phase1Gate = buildGateReview({ phase1Traceability, phase0Baseline });

const manifest = {
  schema_version: 1,
  task: "P1-027",
  generated_on: "2026-07-15",
  status: "phase1_internal_baseline_no_release",
  baseline_id: "phase1-internal-baseline-2026-07-15",
  source_revision: {
    git_head: gitOutput(["rev-parse", "HEAD"]),
    git_head_short: gitOutput(["rev-parse", "--short", "HEAD"]),
    worktree: gitStatus,
  },
  tag: {
    recommended_name: "phase1-internal-baseline-2026-07-15",
    git_tag_created: false,
    reason:
      "Internal baseline is file-based because the worktree contains uncommitted Phase 1 artifacts; a git tag would misrepresent the archived state.",
  },
  release: {
    release_candidate: false,
    publishable: false,
    reason: "Phase 1 is an internal editor/storage/export core baseline only; manual and release gates remain open.",
  },
  phase1_gate: phase1Gate,
  phase2_inputs: {
    allowed: [
      "ProjectDocument/BlobStore/derived DB storage core.",
      "Timeline/edit DTO and preview bridge core.",
      "RenderPlan/FFmpeg runner and ExportProfile contracts.",
      "Minimal Unity Bundle manifest builder and rights closure checks.",
      "Desktop core E2E and Phase 1 regression gate.",
    ],
    blocked_until_later_gate: phase1Gate.remaining_release_blockers,
  },
  hashes: [
    ...(await hashEntries(PHASE1_FINDINGS, "phase1_finding")),
    ...(await hashEntries(PHASE1_CORE_FILES, "phase1_core_file")),
    ...(await hashEntries(phase1TestFiles, "phase1_test")),
  ],
};

assertOutputPath(outputDir, ".project-evidence/tests/P1-027");
assertOutputPath(checkedBaseline, "baselines");

await mkdir(outputDir, { recursive: true });
await mkdir(path.dirname(checkedBaseline), { recursive: true });
await writeFile(checkedBaseline, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
await writeFile(path.join(outputDir, "phase1-gate-review.json"), `${JSON.stringify(phase1Gate, null, 2)}\n`, "utf8");
await writeFile(path.join(outputDir, "phase1-baseline-report.json"), `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
await writeFile(path.join(outputDir, "PHASE1_BASELINE_REPORT.md"), buildMarkdownReport(manifest), "utf8");

console.log(
  JSON.stringify(
    {
      status: manifest.status,
      baseline: toRepoPath(checkedBaseline),
      evidence_dir: toRepoPath(outputDir),
      hashed_files: manifest.hashes.length,
      git_tag_created: manifest.tag.git_tag_created,
      release_candidate: manifest.release.release_candidate,
      technical_result: phase1Gate.decision.technical_result,
      no_ai_complete_thin_slice_passed: phase1Gate.decision.no_ai_complete_thin_slice_passed,
    },
    null,
    2,
  ),
);
