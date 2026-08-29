import { mkdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const outputDir = path.join(root, ".project-evidence", "tests", "P0-029");
const adrPath = path.join(root, "docs", "adr", "ADR-001-phase0-technical-no-go.md");

const evidence = {
  provider_decisions: "licenses/runtime/provider-decisions.p0-027.json",
  phase0_sbom: "licenses/runtime/phase0-sbom.p0-027.json",
  traceability: "traceability/phase0-traceability.v1.json",
  hardware: ".project-evidence/tests/P0-026/hardware-resource-report.json",
  security: ".project-evidence/tests/P0-022/offline-security-audit.json",
  unity: ".project-evidence/tests/P0-025/unity-import-play-report.json",
  roadmap: "plan/22_ROADMAP.md",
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

async function readJson(relativePath) {
  const raw = await readFile(path.join(root, relativePath), "utf8");
  return JSON.parse(raw.replace(/^\uFEFF/, ""));
}

function decisionByProvider(providerDecisions, providerId) {
  const decision = providerDecisions.decisions.find((item) => item.provider_id === providerId);
  if (!decision) {
    throw new Error(`Missing provider decision: ${providerId}`);
  }
  return decision;
}

function traceEntry(traceability, requirementId) {
  const entry = traceability.entries.find((item) => item.requirement_id === requirementId);
  if (!entry) {
    throw new Error(`Missing traceability entry: ${requirementId}`);
  }
  return entry;
}

function buildReview(reports) {
  const providerDecisions = reports.provider_decisions;
  const traceability = reports.traceability;
  const hardware = reports.hardware;
  const security = reports.security;
  const unity = reports.unity;

  const goConditions = [
    {
      id: "sfx_or_bgm_approvable_path",
      roadmap_text: "At least one approvable SFX/BGM path.",
      status: "partial_not_release_green",
      go: false,
      evidence_paths: [
        evidence.provider_decisions,
        "licenses/runtime/P0-019_FINDINGS.md",
        "licenses/runtime/P0-020_FINDINGS.md",
      ],
      finding:
        "Internal procedural DSP is approved only for Phase 0 fallback/fixture use; ACE-Step BGM remains blocked.",
      linked_requirements: ["FR-003", "FR-004", "UX-004"],
      linked_traceability_status: {
        "FR-003": traceEntry(traceability, "FR-003").status,
        "FR-004": traceEntry(traceability, "FR-004").status,
        "UX-004": traceEntry(traceability, "UX-004").status,
      },
    },
    {
      id: "zh_en_tts_approvable_presets",
      roadmap_text: "zh-CN and en-US TTS each have approvable preset candidates.",
      status: "fail_blocked_by_MG_003_and_missing_voice_assets",
      go: false,
      evidence_paths: [evidence.provider_decisions, "licenses/runtime/P0-021_FINDINGS.md"],
      finding:
        "Both Kokoro TTS providers are blocked; the blind pack has only one local voice per locale and MG-003 cannot complete.",
      linked_requirements: ["FR-005", "COM-004"],
      linked_traceability_status: {
        "FR-005": traceEntry(traceability, "FR-005").status,
        "COM-004": traceEntry(traceability, "COM-004").status,
      },
    },
    {
      id: "ffmpeg_lgpl_closure",
      roadmap_text: "FFmpeg LGPL closure.",
      status: "partial_development_closure_release_review_pending",
      go: false,
      evidence_paths: [evidence.phase0_sbom, "licenses/toolchain/ffmpeg.json"],
      finding:
        "The LGPL shared build is approved for development, but final notices/source-offer/release artifact alignment remain Phase 5/MG-005 work.",
      linked_requirements: ["COM-002", "FR-009"],
      linked_traceability_status: {
        "COM-002": traceEntry(traceability, "COM-002").status,
        "FR-009": traceEntry(traceability, "FR-009").status,
      },
    },
    {
      id: "worker_cancel_isolation",
      roadmap_text: "Local worker can be cancelled and isolated.",
      status: "partial_fake_worker_and_job_object_only",
      go: false,
      evidence_paths: [
        ".project-evidence/tests/P0-010/worker-protocol-audit.json",
        ".project-evidence/tests/P0-011/job-object-audit.json",
        evidence.hardware,
      ],
      finding:
        "Worker protocol and Job Object cleanup passed, but model-specific cancellation/OOM recovery is still pending.",
      linked_requirements: ["FR-008", "NFR-004", "SEC-006"],
      linked_traceability_status: {
        "FR-008": traceEntry(traceability, "FR-008").status,
        "NFR-004": traceEntry(traceability, "NFR-004").status,
        "SEC-006": traceEntry(traceability, "SEC-006").status,
      },
    },
    {
      id: "unity_6000_3_bundle_slice",
      roadmap_text: "Unity 6.3 LTS Bundle thin slice.",
      status: "fail_only_local_unity_2022_3_fixture_passed",
      go: false,
      evidence_paths: [evidence.unity, "licenses/runtime/P0-024_FINDINGS.md", "licenses/runtime/P0-025_FINDINGS.md"],
      finding: `Unity import/player thin slice passed on ${unity.unity_version}, not on the planned Unity 6000.3 LTS production family.`,
      linked_requirements: ["UNI-001", "FR-011", "FR-012"],
      linked_traceability_status: {
        "UNI-001": traceEntry(traceability, "UNI-001").status,
        "FR-011": traceEntry(traceability, "FR-011").status,
        "FR-012": traceEntry(traceability, "FR-012").status,
      },
    },
    {
      id: "recommended_hardware_performance",
      roadmap_text: "Recommended hardware performance is acceptable.",
      status: "fail_yellow_baseline_not_provider_green",
      go: false,
      evidence_paths: [evidence.hardware, "licenses/runtime/P0-026_FINDINGS.md"],
      finding: `P0-026 status is ${hardware.status}; minimum tier is ${hardware.resource_tiers.minimum_target_16gb_ram_8gb_vram.status}.`,
      linked_requirements: ["NFR-005", "FR-004"],
      linked_traceability_status: {
        "NFR-005": traceEntry(traceability, "NFR-005").status,
        "FR-004": traceEntry(traceability, "FR-004").status,
      },
    },
    {
      id: "absolute_offline_no_hidden_requests",
      roadmap_text: "Absolute offline behavior has no hidden requests.",
      status: "partial_app_level_pass_os_deny_pending_MG_004",
      go: false,
      evidence_paths: [evidence.security, "licenses/runtime/P0-022_FINDINGS.md"],
      finding: `App-level security passed, but OS non-loopback block is ${security.assertions.os_firewall_non_loopback_block}.`,
      linked_requirements: ["SEC-001", "SEC-002", "SEC-003"],
      linked_traceability_status: {
        "SEC-001": traceEntry(traceability, "SEC-001").status,
        "SEC-002": traceEntry(traceability, "SEC-002").status,
        "SEC-003": traceEntry(traceability, "SEC-003").status,
      },
    },
  ];

  return {
    schema_version: 1,
    task: "P0-029",
    generated_on: "2026-07-14",
    status: "phase0_technical_no_go_for_release_green_continue_development",
    adr_path: toRepoPath(adrPath),
    source_evidence: evidence,
    provider_summary: providerDecisions.summary,
    traceability_summary: traceability.summary,
    go_conditions: goConditions,
    decision: {
      technical_result: "no_go_for_phase0_release_green",
      development_result: "continue_to_P0_030_and_engineering_baseline",
      release_ready_provider_count: providerDecisions.summary.release_ready_provider_count,
      product_scope_change: "not_decided_requires_separate_user_approved_ADR",
      manual_approvals_granted_by_this_review: [],
    },
    blocked_phase0_must_ids: traceability.summary.blocked_phase0_gate_ids,
    allowed_continuation: [
      "Freeze current evidence as an internal baseline in P0-030.",
      "Continue Phase 1 editor/core work because it does not require approved AI providers.",
      "Keep BGM/TTS/Unity 6000.3 as planned capabilities until a separate user-approved scope ADR changes them.",
    ],
    prohibited_claims: [
      "Do not call Phase 0 complete for release-green AI/commercial approval.",
      "Do not treat planner/internal DSP Phase 0 approval as release registry approval.",
      "Do not approve MG-003, MG-004, MG-005, Unity 6000.3, or ACE-Step BGM by technical inference.",
      "Do not silently replace blocked local providers with cloud providers or gated models.",
    ],
  };
}

function conditionTable(review) {
  return review.go_conditions
    .map((item) => `| ${item.id} | ${item.status} | ${item.go ? "yes" : "no"} | ${item.finding} |`)
    .join("\n");
}

function buildAdr(review) {
  return `# ADR-001: Phase 0 Technical No-Go For Release Green

Date: 2026-07-14

Status: Accepted for technical record

Approved by: P0-029 technical review automation. This does not grant user,
legal, audio, or operating-system manual approvals.

## Context

Phase 0 was intended to close high-risk feasibility areas before full product
development: local model/provider viability, commercial licensing, offline
security, worker isolation, performance tiering, FFmpeg closure, schema
contracts, and Unity thin-slice integration.

P0-027 generated provider decisions and a Phase 0 SBOM. P0-028 expanded every
MUST requirement into machine-readable traceability. Those records show useful
technical progress, but not enough evidence to declare Phase 0 release-green.

## Decision Drivers

- Phase 0 Go requires every Go condition from \`plan/22_ROADMAP.md\` to have
  direct evidence.
- Human approval gates cannot be replaced by technical inference.
- A scope reduction such as removing BGM generation or lowering Unity target
  family requires a separate user-approved ADR.
- Blocked or rejected providers cannot enter the ready registry.

## Considered Options

1. Declare Phase 0 Go.
2. Declare Phase 0 technical No-Go for release green, then freeze the current
   internal baseline and continue engineering work that does not depend on
   approved AI providers.
3. Change product scope now to an editor/import/export-only alpha.

## Decision

Choose option 2.

Phase 0 is a **technical No-Go for release-green provider/commercial approval**.
The project may continue to P0-030 and later engineering phases as an internal
baseline, but it must not claim AI provider readiness, commercial release
readiness, Unity 6000.3 readiness, or completed manual approvals.

This ADR does not change product scope. Option 3 remains available only through
a separate user-approved scope ADR.

## Go Condition Review

| Condition | Status | Go | Finding |
|---|---|---|---|
${conditionTable(review)}

## Provider Decision Summary

- Approved for limited Phase 0 continuation: ${review.provider_summary.approved_provider_ids.join(", ")}.
- Blocked: ${review.provider_summary.blocked_provider_ids.join(", ")}.
- Rejected: ${review.provider_summary.rejected_provider_ids.join(", ")}.
- Release-ready provider count: ${review.provider_summary.release_ready_provider_count}.

## Traceability Summary

- MUST requirements: ${review.traceability_summary.must_requirement_count}.
- covered_phase0: ${review.traceability_summary.by_status.covered_phase0}.
- partially_covered_phase0: ${review.traceability_summary.by_status.partially_covered_phase0}.
- blocked_phase0_gate: ${review.traceability_summary.by_status.blocked_phase0_gate}.
- planned_future_phase: ${review.traceability_summary.by_status.planned_future_phase}.
- blocked Phase 0 MUST IDs: ${review.blocked_phase0_must_ids.join(", ")}.

## Consequences

Positive:

- Current evidence remains usable as an internal engineering baseline.
- Phase 1 editor/core work can continue without pretending AI providers are
  approved.
- Blocked manual gates stay visible instead of being buried in implementation.

Negative:

- Phase 0 cannot be presented as complete for release-green AI/commercial scope.
- TTS, BGM, Unity production patch, OS-level offline deny, and model-specific
  fault injection remain blockers for later gates.
- Any alpha scope reduction still requires an explicit user decision.

## Follow-Up

- P0-030 freezes the current tool/model/schema/evidence baseline for internal
  continuation only.
- MG-003 must approve voice presets before TTS release use.
- MG-004 must prove OS-level non-loopback deny before absolute offline release
  claims.
- Unity 6000.3 LTS production patch must be frozen or changed by ADR.
- BGM provider green requires additional quality, hardware, OOM, and
  cancellation evidence.

## Rollback

If later evidence satisfies all Go conditions, supersede this ADR with a new
Phase 0 Go ADR that references the updated provider decisions, traceability, and
manual gate evidence.

## Affected Requirements And Tasks

Requirements: ${review.blocked_phase0_must_ids.join(", ")} plus all linked
partial/future entries in \`traceability/phase0-traceability.v1.json\`.

Tasks: P0-029, P0-030, MG-003, MG-004, P2-005, P2-023, P3-005, P4-001, P5-020.

Evidence:

- \`${evidence.provider_decisions}\`
- \`${evidence.traceability}\`
- \`${evidence.hardware}\`
- \`${evidence.security}\`
- \`${evidence.unity}\`
`;
}

function buildMarkdownReport(review) {
  return `# P0-029 Phase 0 Go/No-Go Technical Review

Date: 2026-07-14

## Status

\`${review.status}\`.

ADR:

\`\`\`text
${review.adr_path}
\`\`\`

## Result

- Technical result: \`${review.decision.technical_result}\`.
- Development result: \`${review.decision.development_result}\`.
- Release-ready provider count: ${review.decision.release_ready_provider_count}.
- Product scope change: \`${review.decision.product_scope_change}\`.

## Go Conditions

| Condition | Status | Go |
|---|---|---|
${review.go_conditions.map((item) => `| ${item.id} | ${item.status} | ${item.go ? "yes" : "no"} |`).join("\n")}

## Prohibited Claims

${review.prohibited_claims.map((item) => `- ${item}`).join("\n")}
`;
}

const reports = {
  provider_decisions: await readJson(evidence.provider_decisions),
  phase0_sbom: await readJson(evidence.phase0_sbom),
  traceability: await readJson(evidence.traceability),
  hardware: await readJson(evidence.hardware),
  security: await readJson(evidence.security),
  unity: await readJson(evidence.unity),
};

const review = buildReview(reports);
assertOutputPath(outputDir, ".project-evidence/tests/P0-029");
assertOutputPath(adrPath, "docs/adr");

await mkdir(outputDir, { recursive: true });
await writeFile(adrPath, buildAdr(review), "utf8");
await writeFile(path.join(outputDir, "phase0-go-nogo-review.json"), `${JSON.stringify(review, null, 2)}\n`, "utf8");
await writeFile(path.join(outputDir, "PHASE0_GO_NOGO_REVIEW.md"), buildMarkdownReport(review), "utf8");

console.log(
  JSON.stringify(
    {
      status: review.status,
      adr: review.adr_path,
      release_ready_provider_count: review.decision.release_ready_provider_count,
      go_conditions: review.go_conditions.length,
      all_go_conditions_passed: review.go_conditions.every((item) => item.go),
      evidence_dir: toRepoPath(outputDir),
    },
    null,
    2,
  ),
);
