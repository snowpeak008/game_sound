import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdir, readdir, readFile, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const outputDir = path.join(root, ".project-evidence", "tests", "P0-030");
const checkedManifest = path.join(root, "baselines", "phase0-internal-baseline.p0-030.json");

function toRepoPath(absolutePath) {
  return path.relative(root, absolutePath).replaceAll(path.sep, "/");
}

function assertOutputPath(absolutePath, allowedPrefix) {
  const relative = toRepoPath(absolutePath);
  if (!relative.startsWith(allowedPrefix)) {
    throw new Error(`Refusing to write outside ${allowedPrefix}: ${relative}`);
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

function gitOutput(args) {
  try {
    return execFileSync("git", args, { cwd: root, encoding: "utf8", timeout: 10000 }).trim();
  } catch (error) {
    return null;
  }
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
    sample: lines.slice(0, 30),
  };
}

function buildKnownLimitations(providerDecisions, traceability, phase0Review) {
  return [
    {
      id: "release_ready_provider_count_zero",
      severity: "blocking_for_release_green",
      detail: `P0-027 release-ready provider count is ${providerDecisions.summary.release_ready_provider_count}.`,
    },
    {
      id: "phase0_technical_no_go",
      severity: "blocking_for_phase0_go",
      detail: `P0-029 technical result is ${phase0Review.decision.technical_result}.`,
    },
    {
      id: "manual_gates_pending",
      severity: "blocking_for_release",
      detail: "MG-003 voice/listening approval, MG-004 OS offline deny, and MG-005 legal/commercial approval are not granted.",
    },
    {
      id: "tts_blocked",
      severity: "blocking_for_tts_provider",
      detail: "zh-CN/en-US TTS providers remain blocked by missing selected voice tensors and MG-003.",
    },
    {
      id: "bgm_blocked",
      severity: "blocking_for_bgm_provider",
      detail: "ACE-Step BGM remains blocked by quality, 8GB VRAM margin, OOM, and cancellation recovery gates.",
    },
    {
      id: "unity_production_patch_unresolved",
      severity: "blocking_for_unity_release",
      detail: "Only local Unity 2022.3.62f3c1 thin-slice evidence exists; planned Unity 6000.3 LTS is unresolved.",
    },
    {
      id: "blocked_must_requirements",
      severity: "blocking_for_phase_gate",
      detail: `P0-028 blocked Phase 0 MUST IDs: ${traceability.summary.blocked_phase0_gate_ids.join(", ")}.`,
    },
  ];
}

const toolchainFiles = [
  ".node-version",
  ".python-version",
  "rust-toolchain.toml",
  "package.json",
  "package-lock.json",
  "Cargo.toml",
  "Cargo.lock",
  "pyproject.toml",
  "uv.lock",
  "uv.toml",
  "toolchain-lock.json",
];

const schemaFiles = [
  ...(await collectFiles("schemas", (file) => file.endsWith(".json"))),
  "unity/com.vendor.game-audio/Runtime/Generated/SchemaProbe.g.cs",
  "unity/com.vendor.game-audio/package.json",
  "sound_unity_editor/sound/ProjectSettings/ProjectVersion.txt",
  "sound_unity_editor/sound/Packages/manifest.json",
];

const phase0DecisionFiles = [
  "docs/adr/ADR-001-phase0-technical-no-go.md",
  "traceability/phase0-traceability.v1.json",
  "licenses/runtime/provider-decisions.p0-027.json",
  "licenses/runtime/phase0-sbom.p0-027.json",
  "licenses/runtime/P0-020_FINDINGS.md",
  "licenses/runtime/P0-021_FINDINGS.md",
  "licenses/runtime/P0-022_FINDINGS.md",
  "licenses/runtime/P0-023_FINDINGS.md",
  "licenses/runtime/P0-024_FINDINGS.md",
  "licenses/runtime/P0-025_FINDINGS.md",
  "licenses/runtime/P0-026_FINDINGS.md",
  "licenses/runtime/P0-027_FINDINGS.md",
  "licenses/runtime/P0-028_FINDINGS.md",
  "licenses/runtime/P0-029_FINDINGS.md",
  "licenses/runtime/acestep-p0-020-runtime.v1.json",
  "licenses/runtime/internal-dsp-p0-019.v1.json",
  "licenses/runtime/kokoro-en-p0-018-runtime.v1.json",
  "licenses/runtime/kokoro-zh-p0-017-runtime.v1.json",
  "licenses/runtime/llama-cpp-b9963.json",
  "licenses/runtime/qwen3-4b-instruct-2507-q4-k-m.json",
];

const phase0ToolFiles = [
  "tools/bench/build-p0-026-hardware-report.mjs",
  "tools/bundle/build-phase0-thin-slice.mjs",
  "tools/reports/build-p0-027-provider-decisions.mjs",
  "tools/reviews/build-p0-029-phase0-review.mjs",
  "tools/security/offline-security-fixture.mjs",
  "tools/traceability/build-p0-028-traceability.mjs",
  "tools/tts/build_blind_listening_pack.py",
  "tools/unity/Invoke-P0-024.ps1",
  "tools/unity/Invoke-P0-025.ps1",
];

const evidenceReportFiles = [
  ".project-evidence/tests/P0-013/license-matrix-audit.json",
  ".project-evidence/tests/P0-015/planner-evaluation.json",
  ".project-evidence/tests/P0-017/zh-spike/p0-017-report.json",
  ".project-evidence/tests/P0-018/en-spike/p0-018-report.json",
  ".project-evidence/tests/P0-019/p0-019-report.json",
  ".project-evidence/tests/P0-020/generation/acestep-metrics.json",
  ".project-evidence/tests/P0-020/variant-summary.json",
  ".project-evidence/tests/P0-021/blind-pack/pack-manifest.json",
  ".project-evidence/tests/P0-022/offline-security-audit.json",
  ".project-evidence/tests/P0-023/thin-slice/thin-slice-report.json",
  ".project-evidence/tests/P0-023/thin-slice/bundle/bundle.json",
  ".project-evidence/tests/P0-024/unity-validation-report.json",
  ".project-evidence/tests/P0-025/unity-import-play-report.json",
  ".project-evidence/tests/P0-025/windows-player-report.json",
  ".project-evidence/tests/P0-026/hardware-resource-report.json",
  ".project-evidence/tests/P0-027/phase0-composite-report.json",
  ".project-evidence/tests/P0-028/traceability-check.json",
  ".project-evidence/tests/P0-029/phase0-go-nogo-review.json",
];

const providerDecisions = await readJson("licenses/runtime/provider-decisions.p0-027.json");
const traceability = await readJson("traceability/phase0-traceability.v1.json");
const phase0Review = await readJson(".project-evidence/tests/P0-029/phase0-go-nogo-review.json");
const gitStatus = statusSummary(gitOutput(["status", "--short"]) ?? "");

const manifest = {
  schema_version: 1,
  task: "P0-030",
  generated_on: "2026-07-14",
  status: "internal_baseline_no_release",
  baseline_id: "phase0-internal-baseline-2026-07-14",
  source_revision: {
    git_head: gitOutput(["rev-parse", "HEAD"]),
    git_head_short: gitOutput(["rev-parse", "--short", "HEAD"]),
    worktree: gitStatus,
  },
  tag: {
    recommended_name: "phase0-internal-baseline-2026-07-14",
    git_tag_created: false,
    reason:
      "The worktree contains uncommitted/untracked Phase 0 artifacts. Tagging HEAD would omit the baseline content and be misleading.",
  },
  release: {
    release_candidate: false,
    publishable: false,
    reason: phase0Review.decision.technical_result,
  },
  p0_029_decision: phase0Review.decision,
  provider_summary: providerDecisions.summary,
  traceability_summary: traceability.summary,
  phase1_inputs: {
    allowed: [
      "ProjectDocument/schema and RenderPlan thin slices can feed Phase 1 editor/core work.",
      "P0-023 Unity-style bundle schema can feed Phase 1 minimal export builder work.",
      "P0-027 provider decisions and P0-028 traceability must remain gate inputs.",
      "P0-024/P0-025 Unity local fixture can be reused as development-only evidence.",
    ],
    blocked_until_later_gate: [
      "Release-ready AI provider registry.",
      "Commercial export claims.",
      "Approved zh-CN/en-US TTS voice presets.",
      "ACE-Step BGM provider green.",
      "Unity 6000.3 LTS production release claim.",
      "Absolute offline release claim.",
    ],
  },
  known_limitations: buildKnownLimitations(providerDecisions, traceability, phase0Review),
  hashes: [
    ...(await hashEntries(toolchainFiles, "toolchain")),
    ...(await hashEntries(schemaFiles, "schema_and_unity_contract")),
    ...(await hashEntries(phase0DecisionFiles, "phase0_decision_record")),
    ...(await hashEntries(phase0ToolFiles, "phase0_tool")),
    ...(await hashEntries(evidenceReportFiles, "phase0_evidence_report")),
  ],
};

assertOutputPath(outputDir, ".project-evidence/tests/P0-030");
assertOutputPath(checkedManifest, "baselines");

await mkdir(outputDir, { recursive: true });
await mkdir(path.dirname(checkedManifest), { recursive: true });
await writeFile(checkedManifest, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
await writeFile(path.join(outputDir, "baseline-report.json"), `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
await writeFile(
  path.join(outputDir, "BASELINE_REPORT.md"),
  `# P0-030 Internal Phase 0 Baseline

Date: 2026-07-14

Status: \`${manifest.status}\`.

Baseline ID: \`${manifest.baseline_id}\`.

Git HEAD: \`${manifest.source_revision.git_head_short}\`.

Git tag created: \`${manifest.tag.git_tag_created}\`.

Reason: ${manifest.tag.reason}

Release candidate: \`${manifest.release.release_candidate}\`.

Release-ready provider count: ${manifest.provider_summary.release_ready_provider_count}.

Hashed files: ${manifest.hashes.length}.

Known limitations:

${manifest.known_limitations.map((item) => `- ${item.id}: ${item.detail}`).join("\n")}
`,
  "utf8",
);

console.log(
  JSON.stringify(
    {
      status: manifest.status,
      baseline: toRepoPath(checkedManifest),
      evidence_dir: toRepoPath(outputDir),
      hashed_files: manifest.hashes.length,
      git_tag_created: manifest.tag.git_tag_created,
      release_candidate: manifest.release.release_candidate,
      release_ready_provider_count: manifest.provider_summary.release_ready_provider_count,
    },
    null,
    2,
  ),
);
