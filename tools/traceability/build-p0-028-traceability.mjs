import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import { existsSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const outputDir = path.join(root, ".project-evidence", "tests", "P0-028");
const checkedTraceability = path.join(root, "traceability", "phase0-traceability.v1.json");

function toRepoPath(absolutePath) {
  return path.relative(root, absolutePath).replaceAll(path.sep, "/");
}

function assertOutputPath(absolutePath, allowedPrefix) {
  const relative = toRepoPath(absolutePath);
  if (!relative.startsWith(allowedPrefix)) {
    throw new Error(`Refusing to write outside ${allowedPrefix}: ${relative}`);
  }
}

async function readText(relativePath) {
  return readFile(path.join(root, relativePath), "utf8");
}

function parseMustRequirements(markdown) {
  const matches = [...markdown.matchAll(/^\|\s*([A-Z]+-\d{3})\s*\|\s*MUST\s*\|\s*([^|]+?)\s*\|/gm)];
  return matches.map((match) => ({
    requirement_id: match[1],
    priority: "MUST",
    requirement_text: match[2].trim(),
  }));
}

async function parseKnownTaskIds() {
  const devplanDir = path.join(root, "plan", "devplan");
  const files = await readdir(devplanDir);
  const ids = new Set();
  for (const file of files.filter((item) => item.endsWith(".md"))) {
    const text = await readFile(path.join(devplanDir, file), "utf8");
    for (const match of text.matchAll(/\bP[0-9]-[0-9]{3}\b/g)) {
      ids.add(match[0]);
    }
  }
  return ids;
}

function parseKnownGateIds(manualGatesMarkdown) {
  return new Set([...manualGatesMarkdown.matchAll(/\bMG-[0-9]{3}\b/g)].map((match) => match[0]));
}

const defaults = {
  FR: {
    design_refs: ["plan/03_CONTENT_DESIGN.md", "plan/10_APPLICATION_LOGIC.md"],
    task_ids: ["P1-024"],
    test_ids: [],
    gate_ids: [],
    evidence_paths: ["plan/21_TRACEABILITY_MATRIX.md"],
    status: "planned_future_phase",
    gap: {
      reason: "Full product workflow requirement is mapped but not expected to be complete in Phase 0.",
      next_task_ids: ["P1-024"],
    },
  },
  LOC: {
    design_refs: ["plan/03_CONTENT_DESIGN.md", "plan/12_AI_MODEL_AND_WORKERS.md", "plan/14_UNITY_INTEGRATION.md"],
    task_ids: ["P3-001"],
    test_ids: [],
    gate_ids: ["MG-003"],
    evidence_paths: ["plan/21_TRACEABILITY_MATRIX.md"],
    status: "planned_future_phase",
    gap: {
      reason: "Dialogue locale registry and runtime bank behavior are Phase 3/4 work.",
      next_task_ids: ["P3-001", "P4-013"],
    },
  },
  UNI: {
    design_refs: ["plan/14_UNITY_INTEGRATION.md"],
    task_ids: ["P4-001"],
    test_ids: [],
    gate_ids: ["MG-001"],
    evidence_paths: ["licenses/runtime/P0-025_FINDINGS.md"],
    status: "planned_future_phase",
    gap: {
      reason: "Full Unity integration is Phase 4 work; Phase 0 has only local thin-slice evidence.",
      next_task_ids: ["P4-001"],
    },
  },
  NFR: {
    design_refs: ["plan/04_SYSTEM_ARCHITECTURE.md", "plan/17_TEST_AND_QUALITY.md"],
    task_ids: ["P1-025"],
    test_ids: [],
    gate_ids: [],
    evidence_paths: ["plan/21_TRACEABILITY_MATRIX.md"],
    status: "planned_future_phase",
    gap: {
      reason: "Non-functional requirement is mapped; full regression belongs to later phase gates.",
      next_task_ids: ["P1-025", "P5-008"],
    },
  },
  SEC: {
    design_refs: ["plan/15_SECURITY_AND_OFFLINE.md", "plan/17_TEST_AND_QUALITY.md"],
    task_ids: ["P5-007"],
    test_ids: [],
    gate_ids: ["MG-004"],
    evidence_paths: ["licenses/runtime/P0-022_FINDINGS.md"],
    status: "planned_future_phase",
    gap: {
      reason: "Security requirement is mapped; release-grade OS isolation is later work or MG-004.",
      next_task_ids: ["P5-007"],
    },
  },
  COM: {
    design_refs: ["plan/16_COMMERCIAL_LICENSE_COMPLIANCE.md", "plan/18_RELEASE_AND_OPERATIONS.md"],
    task_ids: ["P5-002"],
    test_ids: [],
    gate_ids: ["MG-005"],
    evidence_paths: ["licenses/runtime/P0-027_FINDINGS.md"],
    status: "planned_future_phase",
    gap: {
      reason: "Commercial closure needs final release artifacts and legal approval.",
      next_task_ids: ["P5-002", "P5-020"],
    },
  },
  UX: {
    design_refs: ["plan/08_UI_UX_DESIGN.md"],
    task_ids: ["P1-002"],
    test_ids: ["tests/js/desktop-shell.test.mjs"],
    gate_ids: [],
    evidence_paths: ["plan/21_TRACEABILITY_MATRIX.md"],
    status: "planned_future_phase",
    gap: {
      reason: "Full UX workflows are Phase 1 application work.",
      next_task_ids: ["P1-002", "P1-004"],
    },
  },
};

const overrides = {
  "FR-003": {
    design_refs: ["plan/03_CONTENT_DESIGN.md", "plan/12_AI_MODEL_AND_WORKERS.md"],
    task_ids: ["P0-019", "P2-009"],
    test_ids: ["tests/js/sfx-dsp.test.mjs", "tests/js/provider-decisions-p0-027.test.mjs"],
    evidence_paths: [
      "licenses/runtime/P0-019_FINDINGS.md",
      "licenses/runtime/provider-decisions.p0-027.json",
    ],
    status: "partially_covered_phase0",
    gap: {
      reason: "Internal DSP fallback is Phase 0 approved only; full SFX workflow and human candidate approval remain.",
      next_task_ids: ["P2-009", "P3-018"],
    },
  },
  "FR-004": {
    task_ids: ["P0-020", "P2-019"],
    test_ids: ["tests/js/provider-decisions-p0-027.test.mjs", "tests/js/hardware-p0-026.test.mjs"],
    evidence_paths: [
      "licenses/runtime/P0-020_FINDINGS.md",
      "licenses/runtime/provider-decisions.p0-027.json",
    ],
    status: "blocked_phase0_gate",
    gap: {
      reason: "ACE-Step BGM is blocked by quality, hardware margin, OOM, and cancellation gates.",
      next_task_ids: ["P2-019", "P2-023"],
    },
  },
  "FR-005": {
    task_ids: ["P0-021", "P3-009"],
    test_ids: ["tests/js/tts-blind-pack.test.mjs", "tests/js/provider-decisions-p0-027.test.mjs"],
    gate_ids: ["MG-003"],
    evidence_paths: [
      "licenses/runtime/P0-021_FINDINGS.md",
      "licenses/runtime/provider-decisions.p0-027.json",
    ],
    status: "blocked_phase0_gate",
    gap: {
      reason: "TTS voices and full blind listening pack are incomplete; MG-003 remains blocked.",
      next_task_ids: ["P3-005", "P3-009"],
    },
  },
  "FR-007": {
    design_refs: ["plan/03_CONTENT_DESIGN.md", "plan/12_AI_MODEL_AND_WORKERS.md"],
    task_ids: ["P0-015", "P2-001"],
    test_ids: ["tests/js/planner-brief.test.mjs", "tests/js/provider-decisions-p0-027.test.mjs"],
    evidence_paths: [
      "licenses/runtime/P0-015_FINDINGS.md",
      ".project-evidence/tests/P0-015/planner-evaluation.json",
      "licenses/runtime/provider-decisions.p0-027.json",
    ],
    status: "covered_phase0",
    gap: null,
  },
  "FR-008": {
    task_ids: ["P0-010", "P0-011", "P2-005"],
    test_ids: ["tools/workers/Test-WorkerProtocol.ps1", "tools/workers/Test-JobObject.ps1"],
    evidence_paths: [
      ".project-evidence/tests/P0-010/worker-protocol-audit.json",
      ".project-evidence/tests/P0-011/job-object-audit.json",
      "licenses/runtime/P0-026_FINDINGS.md",
    ],
    status: "partially_covered_phase0",
    gap: {
      reason: "Worker protocol and process-tree cleanup passed, but real model cancellation/recovery remains pending.",
      next_task_ids: ["P2-005", "P3-019"],
    },
  },
  "FR-009": {
    design_refs: ["plan/13_AUDIO_EDITOR_AND_RENDER_PIPELINE.md", "plan/17_TEST_AND_QUALITY.md"],
    task_ids: ["P0-009", "P0-023", "P1-021"],
    test_ids: ["tests/js/phase0-bundle.test.mjs"],
    evidence_paths: [
      ".project-evidence/tests/P0-009/unicode-space/render-audit.json",
      ".project-evidence/tests/P0-023/thin-slice/thin-slice-report.json",
    ],
    status: "partially_covered_phase0",
    gap: {
      reason: "Phase 0 render thin slice exists; full app runner, cancellation and disk-full tests are Phase 1.",
      next_task_ids: ["P1-021"],
    },
  },
  "FR-010": {
    task_ids: ["P0-023", "P0-027", "P1-023"],
    test_ids: ["tests/js/phase0-bundle.test.mjs", "tests/js/provider-decisions-p0-027.test.mjs"],
    evidence_paths: [
      ".project-evidence/tests/P0-023/thin-slice/bundle/bundle.json",
      "licenses/runtime/provider-decisions.p0-027.json",
    ],
    status: "partially_covered_phase0",
    gap: {
      reason: "Phase 0 bundle/provenance exists; full export manifest coverage is Phase 1/4.",
      next_task_ids: ["P1-023", "P4-026"],
    },
  },
  "FR-011": {
    task_ids: ["P0-025", "P4-006"],
    test_ids: ["tests/js/unity-p0-025.test.mjs", "tests/js/provider-decisions-p0-027.test.mjs"],
    evidence_paths: [
      "licenses/runtime/P0-025_FINDINGS.md",
      "licenses/runtime/provider-decisions.p0-027.json",
    ],
    status: "blocked_phase0_gate",
    gap: {
      reason: "One Unity import thin slice passed, but full active sync, rollback and Unity 6.3 patch freeze remain blocked.",
      next_task_ids: ["P4-006", "P4-012"],
    },
  },
  "FR-012": {
    task_ids: ["P0-025", "P4-013"],
    test_ids: ["tests/js/unity-p0-025.test.mjs", "tests/js/provider-decisions-p0-027.test.mjs"],
    evidence_paths: [
      ".project-evidence/tests/P0-025/windows-player-report.json",
      "licenses/runtime/provider-decisions.p0-027.json",
    ],
    status: "blocked_phase0_gate",
    gap: {
      reason: "One SFX Player smoke passed; DialogueBank and BGM runtime APIs are Phase 4 work.",
      next_task_ids: ["P4-013", "P4-018"],
    },
  },
  "FR-013": {
    task_ids: ["P0-012", "P0-027", "P2-004"],
    test_ids: ["tests/js/modelpack-schema.test.mjs", "tests/js/provider-decisions-p0-027.test.mjs"],
    evidence_paths: [
      ".project-evidence/tests/P0-012/modelpack-audit.json",
      "licenses/runtime/phase0-sbom.p0-027.json",
    ],
    status: "partially_covered_phase0",
    gap: {
      reason: "ModelPack schema/isolation and SBOM snapshot exist; full registry/install/uninstall is Phase 2.",
      next_task_ids: ["P2-004"],
    },
  },
  "FR-014": {
    task_ids: ["P0-013", "P0-027", "P3-005"],
    test_ids: ["tests/js/license-matrix.test.mjs", "tests/js/provider-decisions-p0-027.test.mjs"],
    gate_ids: ["MG-003", "MG-005"],
    evidence_paths: [
      "licenses/candidates/license-matrix.v1.json",
      "licenses/runtime/provider-decisions.p0-027.json",
    ],
    status: "partially_covered_phase0",
    gap: {
      reason: "Blocked providers are recorded; runtime/UI enforcement and legal release approval remain future work.",
      next_task_ids: ["P3-005", "P5-020"],
    },
  },
  "LOC-005": {
    task_ids: ["P0-018", "P3-007"],
    test_ids: ["tests/js/kokoro-en.test.mjs", "tests/js/provider-decisions-p0-027.test.mjs"],
    evidence_paths: [
      "licenses/runtime/P0-018_FINDINGS.md",
      "licenses/runtime/provider-decisions.p0-027.json",
    ],
    status: "covered_phase0",
    gap: null,
  },
  "UNI-001": {
    task_ids: ["P0-024", "P4-001"],
    test_ids: ["tests/js/unity-p0-024.test.mjs", "tests/js/provider-decisions-p0-027.test.mjs"],
    evidence_paths: [
      "licenses/runtime/P0-024_FINDINGS.md",
      "licenses/runtime/provider-decisions.p0-027.json",
    ],
    status: "blocked_phase0_gate",
    gap: {
      reason: "Local Unity 2022.3 fixture passed, but the planned Unity 6000.3 production patch is unresolved.",
      next_task_ids: ["P4-001"],
    },
  },
  "UNI-002": {
    task_ids: ["P0-025", "P4-002"],
    test_ids: ["tests/js/unity-p0-025.test.mjs"],
    evidence_paths: [".project-evidence/tests/P0-025/unity-import-play-report.json"],
    status: "partially_covered_phase0",
    gap: {
      reason: "StandaloneWindows64 thin-slice build passed; formal Unity matrix remains Phase 4.",
      next_task_ids: ["P4-002"],
    },
  },
  "UNI-003": {
    task_ids: ["P0-025", "P4-006"],
    test_ids: ["tests/js/unity-p0-025.test.mjs"],
    evidence_paths: ["licenses/runtime/P0-025_FINDINGS.md"],
    status: "partially_covered_phase0",
    gap: {
      reason: "Generated asset path is scoped, but full snapshot/rollback tests are Phase 4.",
      next_task_ids: ["P4-006", "P4-012"],
    },
  },
  "UNI-004": {
    task_ids: ["P0-025", "P4-007"],
    test_ids: ["tests/js/unity-p0-025.test.mjs"],
    evidence_paths: [".project-evidence/tests/P0-025/unity-import-play-report.json"],
    status: "partially_covered_phase0",
    gap: {
      reason: "ForceUpdate and stable GUID passed for one clip; complete settings/fingerprint coverage is Phase 4.",
      next_task_ids: ["P4-007"],
    },
  },
  "NFR-001": {
    task_ids: ["P0-007", "P1-008", "P1-010"],
    test_ids: ["tests/js/project-document.test.mjs"],
    evidence_paths: ["tests/fixtures/project-document/valid-minimal.json"],
    status: "partially_covered_phase0",
    gap: {
      reason: "ProjectDocument schema exists; full SQLite/UI/worker SSOT enforcement is Phase 1.",
      next_task_ids: ["P1-008", "P1-010"],
    },
  },
  "NFR-002": {
    task_ids: ["P0-007", "P0-023"],
    test_ids: ["tests/js/project-document.test.mjs", "tests/js/phase0-bundle.test.mjs"],
    evidence_paths: ["tests/fixtures/project-document/valid-minimal.json"],
    status: "covered_phase0",
    gap: null,
  },
  "NFR-004": {
    task_ids: ["P0-010", "P0-011", "P0-026", "P2-005"],
    test_ids: ["tools/workers/Test-WorkerProtocol.ps1", "tools/workers/Test-JobObject.ps1", "tests/js/hardware-p0-026.test.mjs"],
    evidence_paths: [
      ".project-evidence/tests/P0-010/worker-protocol-audit.json",
      ".project-evidence/tests/P0-011/job-object-audit.json",
      "licenses/runtime/P0-026_FINDINGS.md",
    ],
    status: "blocked_phase0_gate",
    gap: {
      reason: "Fake worker cancellation passed, but model-specific cancellation/recovery is pending.",
      next_task_ids: ["P2-005", "P3-019"],
    },
  },
  "NFR-005": {
    task_ids: ["P0-026", "P2-023"],
    test_ids: ["tests/js/hardware-p0-026.test.mjs"],
    evidence_paths: ["licenses/runtime/P0-026_FINDINGS.md"],
    status: "blocked_phase0_gate",
    gap: {
      reason: "P0-026 minimum tier is yellow, not provider green; repeated OOM matrix is missing.",
      next_task_ids: ["P2-023"],
    },
  },
  "NFR-007": {
    task_ids: ["P0-006", "P0-007", "P0-023"],
    test_ids: ["tests/js/project-document.test.mjs", "tests/js/modelpack-schema.test.mjs", "tests/js/phase0-bundle.test.mjs"],
    evidence_paths: [
      ".project-evidence/tests/P0-006/csharp.json",
      "schemas/project/project-document.v1.schema.json",
      "schemas/unity/unity-bundle.v0.schema.json",
    ],
    status: "partially_covered_phase0",
    gap: {
      reason: "Core schema fail-closed behavior exists; full migration matrix is later phase work.",
      next_task_ids: ["P1-008", "P5-001"],
    },
  },
  "SEC-001": {
    task_ids: ["P0-005", "P0-022", "P5-009"],
    test_ids: ["tests/js/desktop-shell.test.mjs", "tests/js/security-offline.test.mjs"],
    evidence_paths: ["licenses/runtime/P0-022_FINDINGS.md"],
    status: "partially_covered_phase0",
    gap: {
      reason: "App-level no-remote fixtures pass; release binary/package scan is Phase 5.",
      next_task_ids: ["P5-009"],
    },
  },
  "SEC-002": {
    task_ids: ["P0-022", "P5-009"],
    test_ids: ["tests/js/security-offline.test.mjs"],
    gate_ids: ["MG-004"],
    evidence_paths: ["licenses/runtime/P0-022_FINDINGS.md"],
    status: "blocked_phase0_gate",
    gap: {
      reason: "OS-level non-loopback block is pending MG-004.",
      next_task_ids: ["P5-009"],
    },
  },
  "SEC-003": {
    task_ids: ["P0-022", "P5-009"],
    test_ids: ["tests/js/security-offline.test.mjs"],
    evidence_paths: [".project-evidence/tests/P0-022/offline-security-audit.json"],
    status: "covered_phase0",
    gap: null,
  },
  "SEC-004": {
    task_ids: ["P0-007", "P0-012", "P0-023", "P1-013"],
    test_ids: ["tests/js/project-document.test.mjs", "tests/js/modelpack-schema.test.mjs", "tests/js/phase0-bundle.test.mjs"],
    evidence_paths: [
      ".project-evidence/tests/P0-012/modelpack-audit.json",
      "tests/fixtures/project-document/invalid-cases.json",
    ],
    status: "partially_covered_phase0",
    gap: {
      reason: "Schema/path traversal guards exist; full symlink/junction and file adapter tests are Phase 1/5.",
      next_task_ids: ["P1-013", "P5-007"],
    },
  },
  "SEC-005": {
    task_ids: ["P0-015", "P2-001"],
    test_ids: ["tests/js/planner-brief.test.mjs"],
    evidence_paths: [".project-evidence/tests/P0-015/planner-evaluation.json"],
    status: "covered_phase0",
    gap: null,
  },
  "SEC-006": {
    task_ids: ["P0-011", "P5-007"],
    test_ids: ["tools/workers/Test-JobObject.ps1"],
    evidence_paths: [".project-evidence/tests/P0-011/job-object-audit.json"],
    status: "partially_covered_phase0",
    gap: {
      reason: "Job Object process-tree cleanup passed; low-privilege/AppContainer hardening remains later.",
      next_task_ids: ["P5-007"],
    },
  },
  "COM-001": {
    task_ids: ["P0-001", "P0-024"],
    test_ids: ["tests/js/workspace.test.mjs", "tests/js/unity-p0-024.test.mjs"],
    evidence_paths: ["package.json", "unity/com.vendor.game-audio/LICENSE.md"],
    status: "partially_covered_phase0",
    gap: {
      reason: "Repository/package markings exist; final installer metadata is Phase 5.",
      next_task_ids: ["P5-018"],
    },
  },
  "COM-002": {
    task_ids: ["P0-008", "P0-027", "P5-002"],
    test_ids: ["tests/js/provider-decisions-p0-027.test.mjs"],
    evidence_paths: ["licenses/runtime/phase0-sbom.p0-027.json"],
    status: "partially_covered_phase0",
    gap: {
      reason: "Phase 0 SBOM snapshot exists; final release SBOM/notices/source offer are Phase 5.",
      next_task_ids: ["P5-002", "P5-019"],
    },
  },
  "COM-003": {
    task_ids: ["P0-013", "P0-027"],
    test_ids: ["tests/js/license-matrix.test.mjs", "tests/js/provider-decisions-p0-027.test.mjs"],
    evidence_paths: [
      "licenses/candidates/license-matrix.v1.json",
      "licenses/runtime/provider-decisions.p0-027.json",
    ],
    status: "covered_phase0",
    gap: null,
  },
  "COM-004": {
    task_ids: ["P0-021", "P3-005"],
    test_ids: ["tests/js/tts-blind-pack.test.mjs", "tests/js/provider-decisions-p0-027.test.mjs"],
    gate_ids: ["MG-003"],
    evidence_paths: ["licenses/runtime/P0-021_FINDINGS.md"],
    status: "blocked_phase0_gate",
    gap: {
      reason: "No voice preset has MG-003 approval; TTS providers remain blocked.",
      next_task_ids: ["P3-005"],
    },
  },
  "COM-005": {
    task_ids: ["P0-023", "P1-023", "P5-004"],
    test_ids: ["tests/js/phase0-bundle.test.mjs"],
    evidence_paths: [".project-evidence/tests/P0-023/thin-slice/bundle/bundle.json"],
    status: "partially_covered_phase0",
    gap: {
      reason: "P0-023 internal fixture has rights closure; full user asset mix/bake closure is future work.",
      next_task_ids: ["P1-023", "P5-004"],
    },
  },
  "COM-006": {
    task_ids: ["P0-013", "P2-004"],
    test_ids: ["tests/js/license-matrix.test.mjs"],
    gate_ids: ["MG-002"],
    evidence_paths: ["licenses/candidates/license-matrix.v1.json"],
    status: "partially_covered_phase0",
    gap: {
      reason: "Gated candidates are blocked before MG-002; final external user flow is Phase 2/5.",
      next_task_ids: ["P2-004", "P5-012"],
    },
  },
  "UX-001": {
    task_ids: ["P0-005", "P1-003"],
    test_ids: ["tests/js/desktop-shell.test.mjs"],
    evidence_paths: ["tests/js/desktop-shell.test.mjs"],
    status: "partially_covered_phase0",
    gap: {
      reason: "P0 fixture checks semantic dark tokens; full ThemePack schema is Phase 1.",
      next_task_ids: ["P1-003"],
    },
  },
  "UX-004": {
    task_ids: ["P0-027", "P2-009", "P3-012"],
    test_ids: ["tests/js/provider-decisions-p0-027.test.mjs"],
    evidence_paths: ["licenses/runtime/provider-decisions.p0-027.json"],
    status: "partially_covered_phase0",
    gap: {
      reason: "Provider decisions prevent auto-approval; per-candidate human approval UI is later work.",
      next_task_ids: ["P2-009", "P3-012"],
    },
  },
};

function mergeEntry(requirement) {
  const family = requirement.requirement_id.split("-")[0];
  const base = defaults[family];
  const override = overrides[requirement.requirement_id] ?? {};
  const status = override.status ?? base.status;
  return {
    requirement_id: requirement.requirement_id,
    priority: requirement.priority,
    requirement_text: requirement.requirement_text,
    design_refs: override.design_refs ?? base.design_refs,
    task_ids: override.task_ids ?? base.task_ids,
    test_ids: override.test_ids ?? base.test_ids,
    gate_ids: override.gate_ids ?? base.gate_ids,
    evidence_paths: override.evidence_paths ?? base.evidence_paths,
    status,
    waiver: null,
    gap: override.gap === undefined ? base.gap : override.gap,
  };
}

function isPathLike(reference) {
  return /[\\/]/.test(reference) || /\.[a-z0-9]+$/i.test(reference);
}

function validateTraceability(requirements, traceability, knownTaskIds, knownGateIds) {
  const errors = [];
  const requirementIds = new Set(requirements.map((item) => item.requirement_id));
  const seen = new Set();

  for (const entry of traceability.entries) {
    if (!requirementIds.has(entry.requirement_id)) {
      errors.push(`${entry.requirement_id}: not present in requirements`);
    }
    if (seen.has(entry.requirement_id)) {
      errors.push(`${entry.requirement_id}: duplicate entry`);
    }
    seen.add(entry.requirement_id);

    for (const field of ["design_refs", "task_ids", "test_ids", "gate_ids", "evidence_paths"]) {
      if (!Array.isArray(entry[field])) {
        errors.push(`${entry.requirement_id}: ${field} must be an array`);
      }
    }
    if (entry.priority === "MUST" && entry.waiver !== null) {
      errors.push(`${entry.requirement_id}: MUST waiver must be null`);
    }
    if (!entry.design_refs.length || !entry.task_ids.length) {
      errors.push(`${entry.requirement_id}: missing design_refs or task_ids`);
    }
    if (entry.status !== "covered_phase0" && (!entry.gap?.reason || !entry.gap?.next_task_ids?.length)) {
      errors.push(`${entry.requirement_id}: non-covered entry must have a gap reason and next tasks`);
    }
    if (["covered_phase0", "partially_covered_phase0", "blocked_phase0_gate"].includes(entry.status)) {
      if (!entry.test_ids.length || !entry.evidence_paths.length) {
        errors.push(`${entry.requirement_id}: Phase 0 mapped entry needs test_ids and evidence_paths`);
      }
    }
    for (const taskId of entry.task_ids) {
      if (!knownTaskIds.has(taskId)) {
        errors.push(`${entry.requirement_id}: unknown task ${taskId}`);
      }
    }
    for (const taskId of entry.gap?.next_task_ids ?? []) {
      if (!knownTaskIds.has(taskId)) {
        errors.push(`${entry.requirement_id}: unknown next task ${taskId}`);
      }
    }
    for (const gateId of entry.gate_ids) {
      if (!knownGateIds.has(gateId)) {
        errors.push(`${entry.requirement_id}: unknown gate ${gateId}`);
      }
    }
    for (const reference of [...entry.design_refs, ...entry.evidence_paths, ...entry.test_ids]) {
      if (isPathLike(reference) && !existsSync(path.join(root, reference))) {
        errors.push(`${entry.requirement_id}: missing reference ${reference}`);
      }
    }
  }

  for (const requirement of requirements) {
    if (!seen.has(requirement.requirement_id)) {
      errors.push(`${requirement.requirement_id}: missing traceability entry`);
    }
  }

  return {
    ok: errors.length === 0,
    error_count: errors.length,
    errors,
  };
}

function countBy(items, keyFn) {
  const counts = {};
  for (const item of items) {
    const key = keyFn(item);
    counts[key] = (counts[key] ?? 0) + 1;
  }
  return counts;
}

function buildMarkdown(traceability, validation) {
  return `# P0-028 MUST Traceability Initial Report

Date: 2026-07-14

## Status

\`${traceability.status}\`.

P0-028 expands every MUST requirement from
\`plan/02_REQUIREMENTS_AND_ACCEPTANCE.md\` into machine-readable entries. It
does not claim all requirements are implemented; it records Phase 0 coverage and
explicit gaps for later phases and manual gates.

## Summary

- MUST requirements: ${traceability.summary.must_requirement_count}
- Entries: ${traceability.entries.length}
- Validation: ${validation.ok ? "passed" : "failed"}
- Status counts: ${JSON.stringify(traceability.summary.by_status)}

## Outputs

\`\`\`text
traceability/phase0-traceability.v1.json
.project-evidence/tests/P0-028/traceability-check.json
.project-evidence/tests/P0-028/TRACEABILITY_REPORT.md
\`\`\`
`;
}

const requirements = parseMustRequirements(await readText("plan/02_REQUIREMENTS_AND_ACCEPTANCE.md"));
const knownTaskIds = await parseKnownTaskIds();
const knownGateIds = parseKnownGateIds(await readText("plan/devplan/08_MANUAL_GATES.md"));
const entries = requirements.map(mergeEntry).toSorted((a, b) => a.requirement_id.localeCompare(b.requirement_id));

const traceability = {
  schema_version: 1,
  task: "P0-028",
  generated_on: "2026-07-14",
  status: "initial_must_traceability_with_explicit_phase0_gaps",
  source_requirements: "plan/02_REQUIREMENTS_AND_ACCEPTANCE.md",
  rules_source: "plan/21_TRACEABILITY_MATRIX.md",
  entries,
  summary: {
    must_requirement_count: requirements.length,
    by_status: countBy(entries, (item) => item.status),
    blocked_phase0_gate_ids: entries
      .filter((item) => item.status === "blocked_phase0_gate")
      .map((item) => item.requirement_id),
    planned_future_phase_ids: entries
      .filter((item) => item.status === "planned_future_phase")
      .map((item) => item.requirement_id),
  },
};

const validation = validateTraceability(requirements, traceability, knownTaskIds, knownGateIds);
if (!validation.ok) {
  throw new Error(`P0-028 traceability validation failed:\n${validation.errors.join("\n")}`);
}

assertOutputPath(outputDir, ".project-evidence/tests/P0-028");
assertOutputPath(checkedTraceability, "traceability");

await mkdir(outputDir, { recursive: true });
await mkdir(path.dirname(checkedTraceability), { recursive: true });
await writeFile(checkedTraceability, `${JSON.stringify(traceability, null, 2)}\n`, "utf8");
await writeFile(path.join(outputDir, "traceability-check.json"), `${JSON.stringify(validation, null, 2)}\n`, "utf8");
await writeFile(path.join(outputDir, "TRACEABILITY_REPORT.md"), buildMarkdown(traceability, validation), "utf8");

console.log(
  JSON.stringify(
    {
      status: traceability.status,
      entries: traceability.entries.length,
      validation: validation.ok ? "passed" : "failed",
      by_status: traceability.summary.by_status,
      traceability: toRepoPath(checkedTraceability),
      evidence_dir: toRepoPath(outputDir),
    },
    null,
    2,
  ),
);
