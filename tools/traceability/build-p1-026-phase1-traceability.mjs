import { existsSync } from "node:fs";
import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const outputDir = path.join(root, ".project-evidence", "tests", "P1-026");
const checkedTraceability = path.join(root, "traceability", "phase1-traceability.v1.json");

const PHASE1_TASK_IDS = Array.from({ length: 25 }, (_, index) => `P1-${String(index + 1).padStart(3, "0")}`);

const phase1TaskEvidence = PHASE1_TASK_IDS.map((taskId) => ({
  task_id: taskId,
  evidence_path: `docs/phase1/${taskId}_FINDINGS.md`,
}));

const defaults = {
  FR: {
    design_refs: ["plan/03_CONTENT_DESIGN.md", "plan/10_APPLICATION_LOGIC.md"],
    task_ids: ["P2-001"],
    test_ids: [],
    gate_ids: [],
    evidence_paths: ["plan/21_TRACEABILITY_MATRIX.md"],
    status: "planned_future_phase",
    gap: {
      reason: "This product workflow requirement is outside the Phase 1 core editor/storage/export scope.",
      next_task_ids: ["P2-001"],
    },
  },
  LOC: {
    design_refs: ["plan/03_CONTENT_DESIGN.md", "plan/12_AI_MODEL_AND_WORKERS.md", "plan/14_UNITY_INTEGRATION.md"],
    task_ids: ["P3-001"],
    test_ids: [],
    gate_ids: ["MG-003"],
    evidence_paths: ["licenses/runtime/P0-021_FINDINGS.md"],
    status: "blocked_manual_or_future_phase",
    gap: {
      reason: "Dialogue locale, bank, take and voice approval workflows are Phase 3 work; MG-003 remains manual.",
      next_task_ids: ["P3-001", "P3-020"],
    },
  },
  UNI: {
    design_refs: ["plan/14_UNITY_INTEGRATION.md"],
    task_ids: ["P4-001"],
    test_ids: ["tests/js/unity-p0-024.test.mjs", "tests/js/unity-p0-025.test.mjs"],
    gate_ids: ["MG-001"],
    evidence_paths: ["licenses/runtime/P0-024_FINDINGS.md", "licenses/runtime/P0-025_FINDINGS.md"],
    status: "blocked_manual_or_future_phase",
    gap: {
      reason: "Phase 1 exports a minimal bundle manifest only; full Unity sync/runtime is Phase 4 and Unity 6000.3 remains unresolved.",
      next_task_ids: ["P4-001"],
    },
  },
  NFR: {
    design_refs: ["plan/04_SYSTEM_ARCHITECTURE.md", "plan/17_TEST_AND_QUALITY.md"],
    task_ids: ["P1-025"],
    test_ids: ["tests/js/phase1-regression-gate-p1-025.test.mjs"],
    gate_ids: [],
    evidence_paths: ["docs/phase1/P1-025_FINDINGS.md"],
    status: "partially_covered_phase1",
    gap: {
      reason: "Phase 1 has core editor/storage regression coverage; release hardware and full worker/Unity matrices remain later gates.",
      next_task_ids: ["P5-008", "P5-010"],
    },
  },
  SEC: {
    design_refs: ["plan/15_SECURITY_AND_OFFLINE.md", "plan/17_TEST_AND_QUALITY.md"],
    task_ids: ["P5-007"],
    test_ids: ["tests/js/security-offline.test.mjs"],
    gate_ids: ["MG-004"],
    evidence_paths: ["licenses/runtime/P0-022_FINDINGS.md"],
    status: "blocked_manual_or_future_phase",
    gap: {
      reason: "App-level offline fixtures exist; OS-level non-loopback deny and hardening remain MG-004/Phase 5.",
      next_task_ids: ["P5-007", "P5-009"],
    },
  },
  COM: {
    design_refs: ["plan/16_COMMERCIAL_LICENSE_COMPLIANCE.md", "plan/18_RELEASE_AND_OPERATIONS.md"],
    task_ids: ["P5-002"],
    test_ids: ["tests/js/provider-decisions-p0-027.test.mjs"],
    gate_ids: ["MG-005"],
    evidence_paths: ["licenses/runtime/provider-decisions.p0-027.json"],
    status: "blocked_manual_or_future_phase",
    gap: {
      reason: "Phase 1 preserves rights/provenance data but final SBOM, notices, legal approval and release rights closure are Phase 5/MG-005.",
      next_task_ids: ["P5-002", "P5-020"],
    },
  },
  UX: {
    design_refs: ["plan/08_UI_UX_DESIGN.md"],
    task_ids: ["P1-004"],
    test_ids: ["tests/js/workbench-shell-p1-004.test.mjs"],
    gate_ids: [],
    evidence_paths: ["docs/phase1/P1-004_FINDINGS.md"],
    status: "partially_covered_phase1",
    gap: {
      reason: "Phase 1 includes core shell/theme/i18n workflows; full candidate approval and danger-preflight UX continue in later phases.",
      next_task_ids: ["P2-020", "P3-017"],
    },
  },
};

const overrides = {
  "FR-001": {
    design_refs: ["plan/10_APPLICATION_LOGIC.md", "plan/11_STORAGE_AND_DATA.md"],
    task_ids: ["P1-008", "P1-009", "P1-024"],
    test_ids: [
      "tests/js/project-document-codec-p1-008.test.mjs",
      "tests/js/project-document-store-p1-009.test.mjs",
      "tests/js/desktop-core-e2e-p1-024.test.mjs",
    ],
    evidence_paths: ["docs/phase1/P1-008_FINDINGS.md", "docs/phase1/P1-009_FINDINGS.md", "docs/phase1/P1-024_FINDINGS.md"],
    status: "partially_covered_phase1",
    gap: {
      reason: "Create/save/reopen core path is covered; project migration policy remains a later compatibility task.",
      next_task_ids: ["P5-001"],
    },
  },
  "FR-002": {
    design_refs: ["plan/11_STORAGE_AND_DATA.md", "plan/13_AUDIO_EDITOR_AND_RENDER_PIPELINE.md"],
    task_ids: ["P1-012", "P1-013", "P1-014"],
    test_ids: ["tests/js/blob-store-p1-012.test.mjs", "tests/js/safe-audio-import-p1-013.test.mjs", "tests/js/peak-cache-p1-014.test.mjs"],
    evidence_paths: ["docs/phase1/P1-012_FINDINGS.md", "docs/phase1/P1-013_FINDINGS.md", "docs/phase1/P1-014_FINDINGS.md"],
    status: "partially_covered_phase1",
    gap: {
      reason: "Safe WAV import and BlobStore are covered; FLAC/AIFF/OGG/MP3 decode/transcode adapters remain future work.",
      next_task_ids: ["P2-012"],
    },
  },
  "FR-003": {
    task_ids: ["P0-019", "P1-023", "P2-009"],
    test_ids: ["tests/js/sfx-dsp.test.mjs", "tests/js/unity-bundle-builder-p1-023.test.mjs"],
    evidence_paths: ["licenses/runtime/P0-019_FINDINGS.md", "docs/phase1/P1-023_FINDINGS.md"],
    status: "partially_covered_phase1",
    gap: {
      reason: "Internal SFX fixture and bundle manifest checks exist; full multi-candidate SFX generation/approval is Phase 2.",
      next_task_ids: ["P2-009"],
    },
  },
  "FR-004": {
    task_ids: ["P0-020", "P2-019"],
    test_ids: ["tests/js/provider-decisions-p0-027.test.mjs", "tests/js/hardware-p0-026.test.mjs"],
    gate_ids: ["MG-002", "MG-003"],
    evidence_paths: ["licenses/runtime/P0-020_FINDINGS.md", "licenses/runtime/provider-decisions.p0-027.json"],
    status: "blocked_manual_or_future_phase",
    gap: {
      reason: "BGM remains blocked by quality/hardware/provider evidence; Phase 1 intentionally did not optimize musical output.",
      next_task_ids: ["P2-019", "P2-024"],
    },
  },
  "FR-005": {
    task_ids: ["P0-021", "P3-009"],
    test_ids: ["tests/js/tts-blind-pack.test.mjs", "tests/js/provider-decisions-p0-027.test.mjs"],
    gate_ids: ["MG-003"],
    evidence_paths: ["licenses/runtime/P0-021_FINDINGS.md", "licenses/runtime/provider-decisions.p0-027.json"],
    status: "blocked_manual_or_future_phase",
    gap: {
      reason: "TTS generation and take approval are blocked until voice assets/provenance and MG-003 are complete.",
      next_task_ids: ["P3-009", "P3-020"],
    },
  },
  "FR-006": {
    design_refs: ["plan/09_FRONTEND_AUDIO_RENDERING.md", "plan/10_APPLICATION_LOGIC.md"],
    task_ids: ["P1-005", "P1-006", "P1-017", "P1-018", "P1-019"],
    test_ids: [
      "tests/js/preview-ghost-p1-017.test.mjs",
      "tests/js/timeline-interactions-p1-018.test.mjs",
      "tests/js/clip-parameters-p1-019.test.mjs",
    ],
    evidence_paths: [
      "docs/phase1/P1-005_FINDINGS.md",
      "docs/phase1/P1-006_FINDINGS.md",
      "docs/phase1/P1-017_FINDINGS.md",
      "docs/phase1/P1-018_FINDINGS.md",
      "docs/phase1/P1-019_FINDINGS.md",
    ],
    status: "partially_covered_phase1",
    gap: {
      reason: "Core add/move/trim/split/gain/fade/undo are covered; pan/mute/solo/loop/crossfade remain preview-only.",
      next_task_ids: ["P2-016", "P3-013"],
    },
  },
  "FR-007": {
    task_ids: ["P0-015", "P2-001"],
    test_ids: ["tests/js/planner-brief.test.mjs"],
    evidence_paths: ["licenses/runtime/P0-015_FINDINGS.md", ".project-evidence/tests/P0-015/planner-evaluation.json"],
    status: "covered_pre_phase1",
    gap: null,
  },
  "FR-008": {
    task_ids: ["P0-010", "P0-011", "P2-005"],
    test_ids: ["tools/workers/Test-WorkerProtocol.ps1", "tools/workers/Test-JobObject.ps1"],
    evidence_paths: [".project-evidence/tests/P0-010/worker-protocol-audit.json", ".project-evidence/tests/P0-011/job-object-audit.json"],
    status: "partially_covered_phase1",
    gap: {
      reason: "Worker protocol/process cleanup were spiked, but model queue lifecycle and recovery are Phase 2.",
      next_task_ids: ["P2-005", "P2-006"],
    },
  },
  "FR-009": {
    design_refs: ["plan/13_AUDIO_EDITOR_AND_RENDER_PIPELINE.md", "plan/17_TEST_AND_QUALITY.md"],
    task_ids: ["P1-020", "P1-021"],
    test_ids: [],
    evidence_paths: ["docs/phase1/P1-020_FINDINGS.md", "docs/phase1/P1-021_FINDINGS.md"],
    status: "covered_phase1_core",
    gap: null,
  },
  "FR-010": {
    task_ids: ["P1-022", "P1-023", "P1-024"],
    test_ids: ["tests/js/export-profile-p1-022.test.mjs", "tests/js/unity-bundle-builder-p1-023.test.mjs", "tests/js/desktop-core-e2e-p1-024.test.mjs"],
    evidence_paths: ["docs/phase1/P1-022_FINDINGS.md", "docs/phase1/P1-023_FINDINGS.md", "docs/phase1/P1-024_FINDINGS.md"],
    status: "covered_phase1_core",
    gap: null,
  },
  "FR-011": {
    task_ids: ["P0-025", "P4-020"],
    test_ids: ["tests/js/unity-p0-025.test.mjs"],
    gate_ids: ["MG-001"],
    evidence_paths: ["licenses/runtime/P0-025_FINDINGS.md"],
    status: "blocked_manual_or_future_phase",
    gap: {
      reason: "Unity thin slice exists on 2022.3; active Sync, rollback and production Unity family are Phase 4/MG-001.",
      next_task_ids: ["P4-020", "P4-021"],
    },
  },
  "FR-012": {
    task_ids: ["P0-025", "P4-013"],
    test_ids: ["tests/js/unity-p0-025.test.mjs"],
    gate_ids: ["MG-001"],
    evidence_paths: ["licenses/runtime/P0-025_FINDINGS.md"],
    status: "blocked_manual_or_future_phase",
    gap: {
      reason: "Only one SFX player smoke exists; DialogueBank and BGM runtime APIs are Phase 4.",
      next_task_ids: ["P4-013", "P4-017"],
    },
  },
  "FR-013": {
    task_ids: ["P0-012", "P2-004"],
    test_ids: ["tests/js/modelpack-schema.test.mjs"],
    evidence_paths: [".project-evidence/tests/P0-012/modelpack-audit.json"],
    status: "partially_covered_phase1",
    gap: {
      reason: "ModelPack schema/audit exists; registry install/uninstall and approved pack flow are Phase 2.",
      next_task_ids: ["P2-004"],
    },
  },
  "FR-014": {
    task_ids: ["P0-027", "P3-005", "P5-004"],
    test_ids: ["tests/js/provider-decisions-p0-027.test.mjs"],
    gate_ids: ["MG-003", "MG-005"],
    evidence_paths: ["licenses/runtime/provider-decisions.p0-027.json"],
    status: "blocked_manual_or_future_phase",
    gap: {
      reason: "Provider/license decisions block unsafe use; runtime approval UI and final legal closure remain future/manual.",
      next_task_ids: ["P3-005", "P5-004"],
    },
  },
  "LOC-005": {
    task_ids: ["P0-018", "P3-007"],
    test_ids: ["tests/js/kokoro-en.test.mjs"],
    evidence_paths: ["licenses/runtime/P0-018_FINDINGS.md"],
    status: "covered_pre_phase1",
    gap: null,
  },
  "NFR-001": {
    task_ids: ["P1-008", "P1-010", "P1-011"],
    test_ids: ["tests/js/project-document-codec-p1-008.test.mjs", "tests/js/project-derived-db-p1-010.test.mjs", "tests/js/project-derived-index-p1-011.test.mjs"],
    evidence_paths: ["docs/phase1/P1-008_FINDINGS.md", "docs/phase1/P1-010_FINDINGS.md", "docs/phase1/P1-011_FINDINGS.md"],
    status: "covered_phase1_core",
    gap: null,
  },
  "NFR-002": {
    task_ids: ["P1-005", "P1-015", "P1-020"],
    test_ids: ["tests/js/audio-transport-p1-015.test.mjs"],
    evidence_paths: ["docs/phase1/P1-005_FINDINGS.md", "docs/phase1/P1-015_FINDINGS.md", "docs/phase1/P1-020_FINDINGS.md"],
    status: "covered_phase1_core",
    gap: null,
  },
  "NFR-003": {
    task_ids: ["P1-012", "P1-013", "P1-021", "P1-024"],
    test_ids: ["tests/js/blob-store-p1-012.test.mjs", "tests/js/safe-audio-import-p1-013.test.mjs", "tests/js/desktop-core-e2e-p1-024.test.mjs"],
    evidence_paths: ["docs/phase1/P1-012_FINDINGS.md", "docs/phase1/P1-013_FINDINGS.md", "docs/phase1/P1-021_FINDINGS.md", "docs/phase1/P1-024_FINDINGS.md"],
    status: "partially_covered_phase1",
    gap: {
      reason: "Source workcopy/render staging paths do not overwrite originals; model output rollback remains Phase 2/3.",
      next_task_ids: ["P2-022", "P3-019"],
    },
  },
  "NFR-004": {
    task_ids: ["P1-021", "P1-025", "P2-005"],
    test_ids: ["tests/js/phase1-regression-gate-p1-025.test.mjs"],
    evidence_paths: ["docs/phase1/P1-021_FINDINGS.md", "docs/phase1/P1-025_FINDINGS.md"],
    status: "partially_covered_phase1",
    gap: {
      reason: "FFmpeg cancellation and storage recovery are covered; model worker lifecycle remains Phase 2/3.",
      next_task_ids: ["P2-005", "P3-019"],
    },
  },
  "NFR-005": {
    task_ids: ["P0-026", "P2-023", "P5-010"],
    test_ids: ["tests/js/hardware-p0-026.test.mjs"],
    evidence_paths: ["licenses/runtime/P0-026_FINDINGS.md"],
    status: "blocked_manual_or_future_phase",
    gap: {
      reason: "Resource baseline is yellow and not provider green; release hardware budget remains future work.",
      next_task_ids: ["P2-023", "P5-010"],
    },
  },
  "NFR-006": {
    task_ids: ["P1-013", "P1-014", "P1-021"],
    test_ids: ["tests/js/safe-audio-import-p1-013.test.mjs", "tests/js/peak-cache-p1-014.test.mjs"],
    evidence_paths: ["docs/phase1/P1-013_FINDINGS.md", "docs/phase1/P1-014_FINDINGS.md", "docs/phase1/P1-021_FINDINGS.md"],
    status: "covered_phase1_core",
    gap: null,
  },
  "NFR-007": {
    task_ids: ["P1-008", "P1-022", "P1-023"],
    test_ids: ["tests/js/project-document-codec-p1-008.test.mjs", "tests/js/export-profile-p1-022.test.mjs", "tests/js/unity-bundle-builder-p1-023.test.mjs"],
    evidence_paths: ["docs/phase1/P1-008_FINDINGS.md", "docs/phase1/P1-022_FINDINGS.md", "docs/phase1/P1-023_FINDINGS.md"],
    status: "covered_phase1_core",
    gap: null,
  },
  "NFR-008": {
    task_ids: ["P1-024", "P1-025"],
    test_ids: ["tests/js/desktop-core-e2e-p1-024.test.mjs", "tests/js/phase1-regression-gate-p1-025.test.mjs"],
    evidence_paths: ["docs/phase1/P1-024_FINDINGS.md", "docs/phase1/P1-025_FINDINGS.md"],
    status: "partially_covered_phase1",
    gap: {
      reason: "Phase 1 diagnostics are local and bounded; release log redaction and secret scans remain Phase 5.",
      next_task_ids: ["P5-006", "P5-009"],
    },
  },
  "SEC-001": {
    task_ids: ["P0-022", "P5-009"],
    test_ids: ["tests/js/security-offline.test.mjs", "tests/js/desktop-shell.test.mjs"],
    evidence_paths: ["licenses/runtime/P0-022_FINDINGS.md"],
    status: "partially_covered_phase1",
    gap: {
      reason: "App-level release config has no remote endpoint; final binary/package scan is Phase 5.",
      next_task_ids: ["P5-009"],
    },
  },
  "SEC-004": {
    task_ids: ["P1-013", "P1-014", "P5-005"],
    test_ids: ["tests/js/safe-audio-import-p1-013.test.mjs", "tests/js/peak-cache-p1-014.test.mjs"],
    evidence_paths: ["docs/phase1/P1-013_FINDINGS.md", "docs/phase1/P1-014_FINDINGS.md"],
    status: "partially_covered_phase1",
    gap: {
      reason: "Safe import/peak paths reject escapes; full symlink/junction/archive fuzzing remains Phase 5.",
      next_task_ids: ["P5-005"],
    },
  },
  "SEC-005": {
    task_ids: ["P0-015", "P2-001"],
    test_ids: ["tests/js/planner-brief.test.mjs"],
    evidence_paths: ["licenses/runtime/P0-015_FINDINGS.md"],
    status: "covered_pre_phase1",
    gap: null,
  },
  "SEC-006": {
    task_ids: ["P0-011", "P5-007"],
    test_ids: ["tools/workers/Test-JobObject.ps1"],
    evidence_paths: [".project-evidence/tests/P0-011/job-object-audit.json"],
    status: "partially_covered_phase1",
    gap: {
      reason: "Job Object cleanup was proven for fake worker; release hardening remains Phase 5.",
      next_task_ids: ["P5-007"],
    },
  },
  "COM-001": {
    task_ids: ["P0-001", "P0-024", "P5-018"],
    test_ids: ["tests/js/workspace.test.mjs", "tests/js/unity-p0-024.test.mjs"],
    evidence_paths: ["package.json", "unity/com.vendor.game-audio/LICENSE.md"],
    status: "partially_covered_phase1",
    gap: {
      reason: "Repository/package markings exist; final installer metadata is Phase 5.",
      next_task_ids: ["P5-018"],
    },
  },
  "COM-003": {
    task_ids: ["P0-027", "P5-002"],
    test_ids: ["tests/js/provider-decisions-p0-027.test.mjs"],
    evidence_paths: ["licenses/runtime/provider-decisions.p0-027.json"],
    status: "covered_pre_phase1",
    gap: null,
  },
  "COM-005": {
    task_ids: ["P1-023", "P5-004"],
    test_ids: ["tests/js/unity-bundle-builder-p1-023.test.mjs"],
    evidence_paths: ["docs/phase1/P1-023_FINDINGS.md"],
    status: "partially_covered_phase1",
    gap: {
      reason: "Minimal Unity bundle rights closure is covered; final mix/model/user asset closure is Phase 5.",
      next_task_ids: ["P5-004"],
    },
  },
  "UX-001": {
    task_ids: ["P1-003"],
    test_ids: ["tests/js/theme-pack-p1-003.test.mjs"],
    evidence_paths: ["docs/phase1/P1-003_FINDINGS.md"],
    status: "covered_phase1_core",
    gap: null,
  },
  "UX-002": {
    task_ids: ["P1-004", "P1-016", "P1-024"],
    test_ids: ["tests/js/workbench-shell-p1-004.test.mjs", "tests/js/timeline-viewport-p1-016.test.mjs", "tests/js/desktop-core-e2e-p1-024.test.mjs"],
    evidence_paths: ["docs/phase1/P1-004_FINDINGS.md", "docs/phase1/P1-016_FINDINGS.md", "docs/phase1/P1-024_FINDINGS.md"],
    status: "covered_phase1_core",
    gap: null,
  },
  "UX-003": {
    task_ids: ["P1-023", "P1-024"],
    test_ids: ["tests/js/unity-bundle-builder-p1-023.test.mjs", "tests/js/desktop-core-e2e-p1-024.test.mjs"],
    evidence_paths: ["docs/phase1/P1-023_FINDINGS.md", "docs/phase1/P1-024_FINDINGS.md"],
    status: "partially_covered_phase1",
    gap: {
      reason: "Export rights block and failed E2E diagnostics are covered; full destructive action UX is later work.",
      next_task_ids: ["P2-020", "P4-020"],
    },
  },
  "UX-004": {
    task_ids: ["P0-027", "P2-009", "P3-012"],
    test_ids: ["tests/js/provider-decisions-p0-027.test.mjs"],
    evidence_paths: ["licenses/runtime/provider-decisions.p0-027.json"],
    status: "blocked_manual_or_future_phase",
    gap: {
      reason: "Provider decisions prevent auto-approval; candidate approval UI is Phase 2/3 and relies on manual gates.",
      next_task_ids: ["P2-009", "P3-012"],
    },
  },
};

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
    for (const match of text.matchAll(/\bP[0-9]-[0-9]{3}\b/g)) ids.add(match[0]);
  }
  return ids;
}

function parseKnownGateIds(manualGatesMarkdown) {
  return new Set([...manualGatesMarkdown.matchAll(/\bMG-[0-9]{3}\b/g)].map((match) => match[0]));
}

function mergeEntry(requirement) {
  const family = requirement.requirement_id.split("-")[0];
  const base = defaults[family];
  const override = overrides[requirement.requirement_id] ?? {};
  return {
    requirement_id: requirement.requirement_id,
    priority: requirement.priority,
    requirement_text: requirement.requirement_text,
    design_refs: override.design_refs ?? base.design_refs,
    task_ids: override.task_ids ?? base.task_ids,
    test_ids: override.test_ids ?? base.test_ids,
    gate_ids: override.gate_ids ?? base.gate_ids,
    evidence_paths: override.evidence_paths ?? base.evidence_paths,
    status: override.status ?? base.status,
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
  const knownStatuses = new Set([
    "covered_phase1_core",
    "covered_pre_phase1",
    "partially_covered_phase1",
    "blocked_manual_or_future_phase",
    "planned_future_phase",
  ]);

  for (const evidence of traceability.phase1_task_evidence) {
    if (!knownTaskIds.has(evidence.task_id)) errors.push(`phase1_task_evidence: unknown task ${evidence.task_id}`);
    if (!existsSync(path.join(root, evidence.evidence_path))) errors.push(`phase1_task_evidence: missing ${evidence.evidence_path}`);
  }
  const taskEvidenceIds = new Set(traceability.phase1_task_evidence.map((item) => item.task_id));
  for (const taskId of PHASE1_TASK_IDS) {
    if (!taskEvidenceIds.has(taskId)) errors.push(`phase1_task_evidence: missing ${taskId}`);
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
      if (isPathLike(reference) && !existsSync(path.join(root, reference))) {
        errors.push(`${entry.requirement_id}: missing reference ${reference}`);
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
  return `# P1-026 Phase 1 Traceability Report

Date: 2026-07-15

## Status

\`${traceability.status}\`.

This report maps every MUST requirement to Phase 1 evidence or an explicit
future/manual gap. It does not replace release traceability and does not close
manual gates.

## Summary

- MUST requirements: ${traceability.summary.must_requirement_count}
- Entries: ${traceability.entries.length}
- Validation: ${validation.ok ? "passed" : "failed"}
- Status counts: ${JSON.stringify(traceability.summary.by_status)}
- Phase 1 task evidence files: ${traceability.phase1_task_evidence.length}

## Outputs

\`\`\`text
traceability/phase1-traceability.v1.json
.project-evidence/tests/P1-026/phase1-traceability-check.json
.project-evidence/tests/P1-026/PHASE1_TRACEABILITY_REPORT.md
\`\`\`
`;
}

const requirements = parseMustRequirements(await readText("plan/02_REQUIREMENTS_AND_ACCEPTANCE.md"));
const knownTaskIds = await parseKnownTaskIds();
const knownGateIds = parseKnownGateIds(await readText("plan/devplan/08_MANUAL_GATES.md"));
const entries = requirements.map(mergeEntry).toSorted((a, b) => a.requirement_id.localeCompare(b.requirement_id));

const traceability = {
  schema_version: 1,
  task: "P1-026",
  generated_on: "2026-07-15",
  status: "phase1_core_traceability_with_explicit_gaps",
  source_requirements: "plan/02_REQUIREMENTS_AND_ACCEPTANCE.md",
  rules_source: "plan/21_TRACEABILITY_MATRIX.md",
  phase1_task_evidence: phase1TaskEvidence,
  entries,
  summary: {
    must_requirement_count: requirements.length,
    by_status: countBy(entries, (item) => item.status),
    covered_phase1_core_ids: entries.filter((item) => item.status === "covered_phase1_core").map((item) => item.requirement_id),
    blocked_or_future_ids: entries
      .filter((item) => item.status === "blocked_manual_or_future_phase" || item.status === "planned_future_phase")
      .map((item) => item.requirement_id),
  },
};

const validation = validateTraceability(requirements, traceability, knownTaskIds, knownGateIds);
if (!validation.ok) {
  throw new Error(`P1-026 traceability validation failed:\n${validation.errors.join("\n")}`);
}

assertOutputPath(outputDir, ".project-evidence/tests/P1-026");
assertOutputPath(checkedTraceability, "traceability");

await mkdir(outputDir, { recursive: true });
await mkdir(path.dirname(checkedTraceability), { recursive: true });
await writeFile(checkedTraceability, `${JSON.stringify(traceability, null, 2)}\n`, "utf8");
await writeFile(path.join(outputDir, "phase1-traceability-check.json"), `${JSON.stringify(validation, null, 2)}\n`, "utf8");
await writeFile(path.join(outputDir, "PHASE1_TRACEABILITY_REPORT.md"), buildMarkdown(traceability, validation), "utf8");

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
