import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DEFAULT_TECHNICAL_MANIFEST = ".project-evidence/tests/PX-064-sfx-technical-quality/manifest.json";
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-065-sfx-human-review-pack";
const TASK_ID = "PX-065";
const MANUAL_GATE_ID = "MG-003";

export const PX065_STATUS_BLOCKED = "px065_sfx_human_review_pack_blocked_no_technical_pass_sfx";
export const PX065_STATUS_READY = "px065_sfx_human_review_pack_ready_pending_human_listening";

export const PX065_REVIEW_ERROR = Object.freeze({
  INVALID_ARGUMENT: "PX065_REVIEW_INVALID_ARGUMENT",
  AI_APPROVAL_BLOCKED: "PX065_REVIEW_AI_APPROVAL_BLOCKED",
  UNKNOWN_ITEM: "PX065_REVIEW_UNKNOWN_ITEM",
  INVALID_DECISION: "PX065_REVIEW_INVALID_DECISION",
  INVALID_SCORE: "PX065_REVIEW_INVALID_SCORE",
  MISSING_NOTES: "PX065_REVIEW_MISSING_NOTES"
});

const SCORE_FIELDS = Object.freeze([
  "overall_sfx_quality_1_to_5",
  "clarity_transient_1_to_5",
  "timing_fit_1_to_5",
  "tail_or_loop_quality_1_to_5",
  "timbre_material_match_1_to_5",
  "mix_readiness_1_to_5",
  "risk_safety_acceptability_1_to_5"
]);

const DECISIONS = Object.freeze(["promote_for_source_asset_intake", "needs_regeneration_or_edit", "reject"]);

export class Px065SfxHumanReviewError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "Px065SfxHumanReviewError";
    this.code = code;
    this.details = details;
  }
}

export async function buildPx065SfxHumanReviewPack({
  projectRoot = REPO_ROOT,
  technicalQualityManifestPath = DEFAULT_TECHNICAL_MANIFEST,
  outputDir = DEFAULT_OUTPUT,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const technicalPath = resolveInput(root, technicalQualityManifestPath);
  const outputRoot = resolve(root, outputDir);
  await mkdir(outputRoot, { recursive: true });

  const technical = await readJson(technicalPath);
  const items = (technical.candidates ?? [])
    .filter((candidate) => candidate.review_status === "technical_screen_pass_needs_human_review")
    .map((candidate, index) => buildReviewItem({ root, candidate, index }));
  const skipped = (technical.candidates ?? [])
    .filter((candidate) => candidate.review_status !== "technical_screen_pass_needs_human_review")
    .map((candidate) => ({
      candidate_id: candidate.candidate_id ?? null,
      review_status: candidate.review_status ?? null,
      risk_flags: candidate.risk_flags ?? [],
      reason: "not_technical_pass_needs_remediation_before_human_pack"
    }));
  const status = items.length > 0 ? PX065_STATUS_READY : PX065_STATUS_BLOCKED;
  const pack = {
    schema_version: 1,
    task: TASK_ID,
    status,
    generated_at: now().toISOString(),
    source: {
      technical_quality_manifest_path: toProjectPath(root, technicalPath),
      technical_quality_status: technical.status ?? null,
      technical_analyzed_audio_count: technical.summary?.analyzed_audio_count ?? 0,
      technical_pass_count: technical.summary?.technical_pass_count ?? 0,
      technical_attention_count: technical.summary?.attention_count ?? 0
    },
    pack_root: toProjectPath(root, outputRoot),
    manual_gate: {
      id: MANUAL_GATE_ID,
      status: "pending",
      ai_may_approve: false,
      required_reviewer_kind: "human",
      pass_required_for_quality_claim: true
    },
    review_policy: {
      score_fields: [...SCORE_FIELDS],
      score_range: [1, 5],
      decisions: [...DECISIONS],
      notes_required: true,
      ai_decision_allowed: false,
      final_quality_claim_allowed_without_human_review: false,
      high_risk_items_require_explicit_notes: true
    },
    items,
    skipped_items: skipped,
    summary: {
      review_item_count: items.length,
      skipped_item_count: skipped.length,
      human_nonverbal_count: items.filter((item) => item.review_profile === "human_nonverbal").length,
      loop_candidate_count: items.filter((item) => item.review_profile === "loop_ambience").length,
      final_quality_claim: false,
      provider_green: false
    },
    boundaries: {
      local_offline_source_development: true,
      audio_copied: false,
      model_generation_not_run_by_this_tool: true,
      active_model_inference_run: false,
      worker_spawned: false,
      ffmpeg_invoked: false,
      network_required: false,
      final_quality_claim: false,
      can_replace_mg003: false,
      provider_green: false
    }
  };
  const reviewTemplate = buildReviewTemplate(pack);
  await writeJson(join(outputRoot, "manifest.json"), pack);
  await writeJson(join(outputRoot, "human-review-template.json"), reviewTemplate);
  await writeFile(join(outputRoot, "score-sheet.csv"), buildScoreSheet(pack), "utf8");
  await writeFile(join(outputRoot, "README.md"), buildReadme(pack), "utf8");
  return {
    status,
    packRoot: outputRoot,
    manifestPath: join(outputRoot, "manifest.json"),
    reviewTemplatePath: join(outputRoot, "human-review-template.json"),
    scoreSheetPath: join(outputRoot, "score-sheet.csv"),
    readmePath: join(outputRoot, "README.md"),
    pack,
    reviewTemplate
  };
}

export function applyPx065SfxHumanReview({ pack, reviewer, decisions } = {}) {
  if (!pack || !Array.isArray(pack.items)) {
    throw new Px065SfxHumanReviewError(PX065_REVIEW_ERROR.INVALID_ARGUMENT, "pack with items is required");
  }
  if (!reviewer || reviewer.kind !== "human") {
    throw new Px065SfxHumanReviewError(PX065_REVIEW_ERROR.AI_APPROVAL_BLOCKED, "PX-065 SFX review requires a human reviewer", {
      reviewer_kind: reviewer?.kind ?? null
    });
  }
  const itemById = new Map(pack.items.map((item) => [item.item_id, item]));
  const next = structuredClone(pack);
  const nextItemById = new Map(next.items.map((item) => [item.item_id, item]));
  for (const decision of decisions ?? []) {
    const original = itemById.get(decision.item_id);
    const item = nextItemById.get(decision.item_id);
    if (!original || !item) {
      throw new Px065SfxHumanReviewError(PX065_REVIEW_ERROR.UNKNOWN_ITEM, `Unknown PX-065 review item: ${decision.item_id}`);
    }
    validateDecision(decision);
    item.review = {
      reviewer,
      decision: decision.decision,
      scores: normalizeScores(decision.scores),
      notes: decision.notes,
      reviewed_at: decision.reviewed_at ?? "manual_timestamp_required",
      asset_model_hash_linked: original.sha256
    };
    item.review_state =
      decision.decision === "promote_for_source_asset_intake" ? "passed_human_source_review" : "failed_needs_iteration";
    item.can_claim_final_quality = false;
  }
  const reviewed = next.items.filter((item) => item.review);
  const promoted = next.items.filter((item) => item.review?.decision === "promote_for_source_asset_intake");
  const failed = next.items.filter((item) => item.review?.decision && item.review.decision !== "promote_for_source_asset_intake");
  next.status =
    reviewed.length === 0
      ? pack.status
      : promoted.length > 0
        ? "human_source_review_recorded"
        : "all_reviewed_sfx_candidates_need_remediation";
  next.manual_gate.status = "pending";
  next.review_summary = {
    reviewed_count: reviewed.length,
    promoted_for_source_asset_intake_count: promoted.length,
    failed_or_rejected_count: failed.length,
    final_quality_claim: false,
    provider_green: false
  };
  return next;
}

function buildReviewItem({ root, candidate, index }) {
  const output = candidate.output ?? {};
  const metrics = candidate.technical_metrics ?? {};
  return {
    item_id: `${String(index + 1).padStart(2, "0")}-${safeId(candidate.candidate_id ?? "sfx-candidate")}`,
    candidate_id: candidate.candidate_id,
    brief_id: candidate.brief_id,
    unity_event_key: candidate.unity_event_key,
    display_name: candidate.display_name,
    provider_id: candidate.provider_id ?? null,
    modelpack_ref: candidate.modelpack_ref ?? null,
    family_id: candidate.family_id ?? null,
    review_profile: candidate.review_profile ?? "impact",
    source_audio_path: output.project_path ?? null,
    relative_path: output.project_path ?? null,
    sha256: output.sha256 ?? null,
    expected_sha256_match: output.sha256_match ?? null,
    audio: candidate.audio ?? null,
    technical_metrics: {
      peak_dbfs: metrics.peak_dbfs ?? null,
      rms_dbfs: metrics.rms_dbfs ?? null,
      crest_factor_db: metrics.crest_factor_db ?? null,
      attack_ms: metrics.attack_ms ?? null,
      tail_rms_dbfs: metrics.tail_rms_dbfs ?? null,
      loop_boundary_mismatch_dbfs: metrics.loop_boundary_mismatch_dbfs ?? null
    },
    inherited_risk_flags: candidate.risk_flags ?? [],
    review_state: "pending_human_review",
    human_review_required: true,
    can_claim_final_quality: false,
    required_listening_checks: checksForProfile(candidate.review_profile),
    source_path_display: output.project_path ? toProjectPath(root, resolveInput(root, output.project_path)) : null
  };
}

function checksForProfile(profile) {
  if (profile === "loop_ambience") {
    return ["loop_seam_audible", "steady_background_level", "no_melody_or_voice_intrusion", "non_fatiguing_timbre"];
  }
  if (profile === "human_nonverbal") {
    return ["nonverbal_only", "no_real_person_imitation", "no_age_or_identity_claim", "emotion_match", "safety_notes_required"];
  }
  if (profile === "weapon") {
    return ["clear_transient", "tail_not_overlong", "weapon_action_match", "not_excessively_cinematic"];
  }
  if (profile === "foley") {
    return ["single_action_clarity", "material_match", "variation_usability", "tail_not_overlong"];
  }
  return ["clear_transient", "material_match", "tail_not_overlong", "mix_headroom_ok"];
}

function buildReviewTemplate(pack) {
  return {
    schema_version: 1,
    task: TASK_ID,
    source_manifest: "manifest.json",
    reviewer: {
      kind: "human",
      id: "manual-reviewer",
      display_name: "",
      reviewed_at: "manual_timestamp_required"
    },
    decisions: pack.items.map((item) => ({
      item_id: item.item_id,
      decision: "needs_regeneration_or_edit",
      scores: Object.fromEntries(SCORE_FIELDS.map((field) => [field, null])),
      checklist_notes: Object.fromEntries(item.required_listening_checks.map((check) => [check, ""])),
      notes: "",
      reviewed_at: "manual_timestamp_required"
    })),
    boundary: {
      ai_may_approve: false,
      final_quality_claim: false,
      provider_green: false
    }
  };
}

function validateDecision(decision) {
  if (!DECISIONS.includes(decision.decision)) {
    throw new Px065SfxHumanReviewError(PX065_REVIEW_ERROR.INVALID_DECISION, `Invalid PX-065 decision: ${decision.decision}`, {
      item_id: decision.item_id
    });
  }
  if (typeof decision.notes !== "string" || decision.notes.trim().length === 0) {
    throw new Px065SfxHumanReviewError(PX065_REVIEW_ERROR.MISSING_NOTES, "PX-065 review notes are required", {
      item_id: decision.item_id
    });
  }
  normalizeScores(decision.scores);
}

function normalizeScores(scores = {}) {
  const normalized = {};
  for (const field of SCORE_FIELDS) {
    const value = Number(scores[field]);
    if (!Number.isInteger(value) || value < 1 || value > 5) {
      throw new Px065SfxHumanReviewError(PX065_REVIEW_ERROR.INVALID_SCORE, `Invalid PX-065 score for ${field}`, {
        field,
        value: scores[field]
      });
    }
    normalized[field] = value;
  }
  return normalized;
}

function buildScoreSheet(pack) {
  const header = [
    "item_id",
    "candidate_id",
    "unity_event_key",
    "review_profile",
    "source_audio_path",
    "decision",
    ...SCORE_FIELDS,
    "notes",
    "reviewed_at"
  ];
  const rows = pack.items.map((item) =>
    [
      item.item_id,
      item.candidate_id,
      item.unity_event_key,
      item.review_profile,
      item.source_audio_path,
      "",
      ...SCORE_FIELDS.map(() => ""),
      "",
      ""
    ]
      .map(csvCell)
      .join(",")
  );
  return `${header.join(",")}\n${rows.join("\n")}\n`;
}

function buildReadme(pack) {
  const rows =
    pack.items
      .map(
        (item) =>
          `| ${item.item_id} | ${item.unity_event_key} | ${item.review_profile} | ${item.source_audio_path} | ${item.sha256 ?? "unknown"} |`
      )
      .join("\n") || "| none | n/a | n/a | n/a | n/a |";
  return `# PX-065 SFX Human Review Pack

Status: \`${pack.status}\`

PX-065 prepares a human-only listening review pack from PX-064 technical-pass
SFX candidates. It references hash-linked audio paths from PX-064 and does not
copy audio, run model inference, invoke FFmpeg, access the network, approve
final quality, pass MG-003, or make any provider green.

| Item | Unity Event | Profile | Audio Path | SHA-256 |
|---|---|---|---|---|
${rows}

Use \`score-sheet.csv\` or \`human-review-template.json\` to record a human
source-stage decision. Technical-pass means only that PX-064 did not flag a
local metric blocker; subjective quality still depends on human listening.
`;
}

function csvCell(value) {
  const text = String(value ?? "");
  return /[",\n\r]/u.test(text) ? `"${text.replaceAll('"', '""')}"` : text;
}

function safeId(value) {
  return String(value)
    .toLowerCase()
    .replace(/[^a-z0-9._-]+/gu, "-")
    .replace(/^[._-]+|[._-]+$/gu, "")
    .slice(0, 128) || "sfx";
}

function resolveInput(root, input) {
  return isAbsolute(input) ? resolve(input) : resolve(root, input);
}

function toProjectPath(root, absolutePath) {
  return relative(root, absolutePath).replaceAll("\\", "/");
}

async function readJson(path) {
  return JSON.parse(await readFile(path, "utf8"));
}

async function writeJson(path, value) {
  await writeFile(path, JSON.stringify(value, null, 2) + "\n", "utf8");
}

function parseArgs(argv) {
  const args = {
    technicalQualityManifestPath: DEFAULT_TECHNICAL_MANIFEST,
    outputDir: DEFAULT_OUTPUT
  };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--technical-quality-manifest") args.technicalQualityManifestPath = argv[++index];
    else if (arg === "--output") args.outputDir = argv[++index];
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return args;
}

async function main() {
  const result = await buildPx065SfxHumanReviewPack(parseArgs(process.argv.slice(2)));
  console.log(JSON.stringify({ status: result.status, packRoot: result.packRoot, item_count: result.pack.items.length }, null, 2));
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
