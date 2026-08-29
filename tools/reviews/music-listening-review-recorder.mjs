import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const TASK_ID = "PX-074";
const DEFAULT_REPRESENTATIVE_MANIFEST = ".project-evidence/tests/PX-073-music-representative-quality-pack/manifest.json";
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-074-music-listening-review-recorder";

export const PX074_STATUS_READY = "px074_music_listening_review_recorder_ready_waiting_human_review_sfx_blocked";
export const PX074_STATUS_PARTIAL = "px074_partial_human_music_review_recorded_needs_more_items";
export const PX074_STATUS_REMEDIATION = "px074_human_music_review_recorded_needs_remediation_sfx_blocked";
export const PX074_STATUS_SOURCE_PASSED = "px074_human_music_source_review_passed_sfx_blocked";

export const PX074_REVIEW_ERROR = Object.freeze({
  INVALID_ARGUMENT: "PX074_REVIEW_INVALID_ARGUMENT",
  AI_REVIEWER_BLOCKED: "PX074_REVIEW_AI_REVIEWER_BLOCKED",
  STALE_PACK: "PX074_REVIEW_STALE_PACK",
  UNKNOWN_ITEM: "PX074_REVIEW_UNKNOWN_ITEM",
  HASH_MISMATCH: "PX074_REVIEW_HASH_MISMATCH",
  INVALID_DECISION: "PX074_REVIEW_INVALID_DECISION",
  INVALID_SCORE: "PX074_REVIEW_INVALID_SCORE",
  MISSING_NOTES: "PX074_REVIEW_MISSING_NOTES",
  MISSING_REVIEWED_AT: "PX074_REVIEW_MISSING_REVIEWED_AT",
  INCOMPLETE_REVIEW_CANNOT_COMPLETE: "PX074_REVIEW_INCOMPLETE_REVIEW_CANNOT_COMPLETE"
});

const SCORE_FIELDS = Object.freeze([
  "overall_music_quality_1_to_5",
  "musical_idea_1_to_5",
  "rhythm_and_motion_1_to_5",
  "timbre_and_mix_1_to_5",
  "structure_development_1_to_5",
  "emotion_or_scene_match_1_to_5"
]);

const DECISIONS = Object.freeze(["promote_for_next_iteration", "needs_remediation", "reject"]);
const REVIEWED_AT_PLACEHOLDER = "manual_timestamp_required";

export class Px074MusicListeningReviewError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "Px074MusicListeningReviewError";
    this.code = code;
    this.details = details;
  }
}

export async function buildPx074MusicListeningReviewRecorder({
  projectRoot = REPO_ROOT,
  representativeManifestPath = DEFAULT_REPRESENTATIVE_MANIFEST,
  reviewInputPath = null,
  outputDir = DEFAULT_OUTPUT,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const outputRoot = resolveInput(root, outputDir);
  await mkdir(outputRoot, { recursive: true });

  const representativePath = resolveInput(root, representativeManifestPath);
  const representative = await readJsonWithHash(representativePath);
  const pack = buildReviewPack({ root, representativePath, representative, outputRoot, now });
  const reviewInput = reviewInputPath ? await readJsonWithHash(resolveInput(root, reviewInputPath)) : null;
  const appliedReview = reviewInput
    ? applyPx074MusicListeningReview({
        pack,
        reviewInput: reviewInput.json,
        reviewInputPath: toProjectPath(root, resolveInput(root, reviewInputPath)),
        reviewInputSha256: reviewInput.sha256,
        now
      })
    : null;
  const manifest = appliedReview ?? pack;
  const reviewTemplate = buildReviewTemplate(pack);
  const remediationTasks = buildRemediationTasks(manifest);

  await writeJson(join(outputRoot, "manifest.json"), manifest);
  await writeJson(join(outputRoot, "listening-review-template.json"), reviewTemplate);
  await writeJson(join(outputRoot, "remediation-tasks.json"), remediationTasks);
  await writeFile(join(outputRoot, "README.md"), buildReadme(manifest), "utf8");

  return {
    status: manifest.status,
    outputRoot,
    manifestPath: join(outputRoot, "manifest.json"),
    reviewTemplatePath: join(outputRoot, "listening-review-template.json"),
    remediationTasksPath: join(outputRoot, "remediation-tasks.json"),
    manifest,
    reviewTemplate,
    remediationTasks
  };
}

export function applyPx074MusicListeningReview({ pack, reviewInput, reviewInputPath = null, reviewInputSha256 = null, now = () => new Date() } = {}) {
  if (!pack || !Array.isArray(pack.review_items)) {
    throw new Px074MusicListeningReviewError(PX074_REVIEW_ERROR.INVALID_ARGUMENT, "PX-074 pack with review_items is required");
  }
  if (!reviewInput || typeof reviewInput !== "object") {
    throw new Px074MusicListeningReviewError(PX074_REVIEW_ERROR.INVALID_ARGUMENT, "PX-074 review input is required");
  }
  const reviewer = reviewInput.reviewer ?? {};
  if (reviewer.kind !== "human") {
    throw new Px074MusicListeningReviewError(PX074_REVIEW_ERROR.AI_REVIEWER_BLOCKED, "PX-074 music review requires a human reviewer", {
      reviewer_kind: reviewer.kind ?? null
    });
  }
  if (reviewInput.source_pack_sha256 !== pack.source.representative_manifest_sha256) {
    throw new Px074MusicListeningReviewError(PX074_REVIEW_ERROR.STALE_PACK, "PX-074 review input does not match the current representative pack", {
      expected_sha256: pack.source.representative_manifest_sha256,
      actual_sha256: reviewInput.source_pack_sha256 ?? null
    });
  }

  const byLabel = new Map(pack.review_items.map((item) => [item.blind_label, item]));
  const decisions = reviewInput.decisions ?? [];
  const seen = new Set();
  const reviewedItems = [];
  for (const decision of decisions) {
    const item = byLabel.get(decision.blind_label);
    if (!item) {
      throw new Px074MusicListeningReviewError(PX074_REVIEW_ERROR.UNKNOWN_ITEM, `Unknown PX-074 blind label: ${decision.blind_label}`);
    }
    if (decision.sha256 !== item.sha256) {
      throw new Px074MusicListeningReviewError(PX074_REVIEW_ERROR.HASH_MISMATCH, "PX-074 review item hash does not match the representative pack", {
        blind_label: decision.blind_label,
        expected_sha256: item.sha256,
        actual_sha256: decision.sha256 ?? null
      });
    }
    validateDecision(decision);
    seen.add(item.blind_label);
    reviewedItems.push({
      ...item,
      review_state: decision.decision === "promote_for_next_iteration" ? "human_source_review_passed" : "human_review_failed_needs_iteration",
      human_review: {
        reviewer,
        decision: decision.decision,
        scores: normalizeScores(decision.scores),
        notes: decision.notes.trim(),
        issue_tags: normalizeIssueTags(decision.issue_tags),
        reviewed_at: decision.reviewed_at,
        source_pack_sha256: pack.source.representative_manifest_sha256,
        source_audio_sha256: item.sha256
      },
      final_quality_claim: false,
      provider_green: false
    });
  }
  if (reviewInput.review_complete === true && seen.size !== pack.review_items.length) {
    throw new Px074MusicListeningReviewError(
      PX074_REVIEW_ERROR.INCOMPLETE_REVIEW_CANNOT_COMPLETE,
      "PX-074 review_complete=true requires a decision for every item",
      {
        expected_count: pack.review_items.length,
        actual_count: seen.size
      }
    );
  }

  const reviewedByLabel = new Map(reviewedItems.map((item) => [item.blind_label, item]));
  const next = structuredClone(pack);
  next.status = statusForReview({ pack, decisions, reviewedCount: seen.size, reviewComplete: reviewInput.review_complete === true });
  next.generated_at = now().toISOString();
  next.review_input = {
    path: reviewInputPath,
    sha256: reviewInputSha256,
    source_pack_sha256: reviewInput.source_pack_sha256,
    review_complete: reviewInput.review_complete === true
  };
  next.review_items = next.review_items.map((item) => reviewedByLabel.get(item.blind_label) ?? item);
  next.review_summary = summarizeReview(next.review_items, reviewInput.review_complete === true);
  next.remediation_tasks = buildRemediationTasks(next).tasks;
  next.manual_gate.status = next.review_summary.complete_review_recorded ? "source_stage_recorded" : "pending";
  next.boundaries.final_quality_claim = false;
  next.boundaries.can_replace_mg003 = false;
  next.boundaries.provider_green = false;
  return next;
}

function buildReviewPack({ root, representativePath, representative, outputRoot, now }) {
  const manifest = representative.json;
  const items = (manifest.blind_items ?? []).map((item) => ({
    blind_label: item.blind_label,
    blind_order: item.blind_order,
    category: item.category,
    audio_path: item.audio_path,
    sha256: item.sha256,
    audio: item.audio,
    listen_focus: item.listen_focus ?? [],
    review_state: "pending_human_listening",
    human_review_required: true,
    final_quality_claim: false,
    provider_green: false
  }));
  return {
    schema_version: 1,
    task: TASK_ID,
    status: PX074_STATUS_READY,
    generated_at: now().toISOString(),
    source: {
      representative_manifest_path: toProjectPath(root, representativePath),
      representative_manifest_sha256: representative.sha256,
      representative_status: manifest.status ?? null,
      blind_listening_index_path: manifest.blind_listening_index_path ?? null,
      answer_key_path: manifest.answer_key_path ?? null,
      sfx_gap_status: manifest.sfx_gap?.status ?? null,
      sfx_generated_audio_count: manifest.summary?.sfx_generated_audio_count ?? 0
    },
    pack_root: toProjectPath(root, outputRoot),
    manual_gate: {
      id: "MG-003",
      status: "pending",
      required_reviewer_kind: "human",
      ai_may_approve: false,
      source_development_review_only: true,
      pass_required_for_final_quality_claim: true
    },
    review_policy: {
      score_fields: [...SCORE_FIELDS],
      score_range: [1, 5],
      decisions: [...DECISIONS],
      notes_required: true,
      reviewed_at_required: true,
      review_complete_requires_all_items: true,
      user_reject_overrides_machine_scores: true,
      final_quality_claim_allowed_without_human_review: false
    },
    review_items: items,
    review_summary: summarizeReview(items, false),
    boundaries: {
      local_offline_source_development: true,
      audio_copied: false,
      audio_modified: false,
      active_model_inference_run: false,
      worker_spawned: false,
      ffmpeg_invoked: false,
      network_required: false,
      ai_filled_user_conclusion: false,
      final_quality_claim: false,
      can_replace_mg003: false,
      provider_green: false,
      release_line_deferred: true
    }
  };
}

function buildReviewTemplate(pack) {
  return {
    schema_version: 1,
    task: TASK_ID,
    source_manifest: "manifest.json",
    source_pack_sha256: pack.source.representative_manifest_sha256,
    review_complete: false,
    reviewer: {
      kind: "human",
      id: "manual-reviewer",
      display_name: "",
      reviewed_at: REVIEWED_AT_PLACEHOLDER
    },
    score_fields: [...SCORE_FIELDS],
    decisions: pack.review_items.map((item) => ({
      blind_label: item.blind_label,
      category: item.category,
      sha256: item.sha256,
      decision: "needs_remediation",
      scores: Object.fromEntries(SCORE_FIELDS.map((field) => [field, null])),
      issue_tags: [],
      notes: "",
      reviewed_at: REVIEWED_AT_PLACEHOLDER
    })),
    boundaries: {
      ai_may_approve: false,
      source_development_review_only: true,
      final_quality_claim: false,
      can_replace_mg003: false,
      provider_green: false
    }
  };
}

function buildRemediationTasks(manifest) {
  const tasks = [];
  for (const item of manifest.review_items ?? []) {
    const review = item.human_review;
    if (!review || review.decision === "promote_for_next_iteration") continue;
    tasks.push({
      task_id: `${TASK_ID}-remediate-${item.blind_label.toLowerCase()}`,
      blind_label: item.blind_label,
      category: item.category,
      source_audio_sha256: item.sha256,
      decision: review.decision,
      issue_tags: review.issue_tags,
      notes: review.notes,
      suggested_route: suggestedRouteFor(item, review),
      status: "draft_not_started",
      final_quality_claim: false,
      provider_green: false
    });
  }
  return {
    schema_version: 1,
    task: TASK_ID,
    generated_from_status: manifest.status,
    source_pack_sha256: manifest.source?.representative_manifest_sha256 ?? null,
    task_count: tasks.length,
    tasks,
    boundaries: {
      generated_from_human_review_only: true,
      remediation_not_applied: true,
      final_quality_claim: false,
      provider_green: false
    }
  };
}

function suggestedRouteFor(item, review) {
  const tags = new Set(review.issue_tags ?? []);
  if (item.category === "vocal_music") {
    if (tags.has("lyrics_unclear") || tags.has("vocal_timbre_bad")) return "rerun_ace_vocal_prompt_or_mix_iteration";
    if (tags.has("emotion_mismatch")) return "rewrite_lyrics_and_vocal_prompt_then_regenerate";
    return "ace_vocal_quality_iteration";
  }
  if (tags.has("loop_issue")) return "rerun_instrumental_loop_repair_or_regenerate";
  if (tags.has("too_repetitive") || tags.has("no_structure")) return "instrumental_structure_iteration";
  return "instrumental_quality_iteration";
}

function statusForReview({ pack, decisions, reviewedCount, reviewComplete }) {
  if (reviewedCount === 0) return pack.status;
  const hasFailure = decisions.some((decision) => decision.decision !== "promote_for_next_iteration");
  if (!reviewComplete) return PX074_STATUS_PARTIAL;
  if (hasFailure) return PX074_STATUS_REMEDIATION;
  return PX074_STATUS_SOURCE_PASSED;
}

function summarizeReview(items, reviewComplete) {
  const reviewed = items.filter((item) => item.human_review);
  const promoted = reviewed.filter((item) => item.human_review.decision === "promote_for_next_iteration");
  const remediation = reviewed.filter((item) => item.human_review.decision === "needs_remediation");
  const rejected = reviewed.filter((item) => item.human_review.decision === "reject");
  return {
    review_item_count: items.length,
    reviewed_count: reviewed.length,
    pending_count: items.length - reviewed.length,
    promoted_for_next_iteration_count: promoted.length,
    needs_remediation_count: remediation.length,
    rejected_count: rejected.length,
    complete_review_recorded: reviewComplete && reviewed.length === items.length,
    source_development_passed: reviewComplete && reviewed.length === items.length && remediation.length === 0 && rejected.length === 0,
    final_quality_claim: false,
    can_replace_mg003: false,
    provider_green: false
  };
}

function validateDecision(decision) {
  if (!DECISIONS.includes(decision.decision)) {
    throw new Px074MusicListeningReviewError(PX074_REVIEW_ERROR.INVALID_DECISION, `Invalid PX-074 decision: ${decision.decision}`, {
      blind_label: decision.blind_label
    });
  }
  normalizeScores(decision.scores);
  if (typeof decision.notes !== "string" || decision.notes.trim().length === 0) {
    throw new Px074MusicListeningReviewError(PX074_REVIEW_ERROR.MISSING_NOTES, "PX-074 review notes are required", {
      blind_label: decision.blind_label
    });
  }
  if (typeof decision.reviewed_at !== "string" || decision.reviewed_at.trim().length === 0 || decision.reviewed_at === REVIEWED_AT_PLACEHOLDER) {
    throw new Px074MusicListeningReviewError(PX074_REVIEW_ERROR.MISSING_REVIEWED_AT, "PX-074 reviewed_at is required", {
      blind_label: decision.blind_label
    });
  }
}

function normalizeScores(scores = {}) {
  const normalized = {};
  for (const field of SCORE_FIELDS) {
    const value = Number(scores[field]);
    if (!Number.isInteger(value) || value < 1 || value > 5) {
      throw new Px074MusicListeningReviewError(PX074_REVIEW_ERROR.INVALID_SCORE, `Invalid PX-074 score for ${field}`, {
        field,
        value: scores[field]
      });
    }
    normalized[field] = value;
  }
  return normalized;
}

function normalizeIssueTags(tags) {
  if (!Array.isArray(tags)) return [];
  return tags.map((tag) => String(tag).trim()).filter(Boolean).slice(0, 12);
}

function buildReadme(manifest) {
  return `# PX-074 Music Listening Review Recorder

Status: \`${manifest.status}\`

PX-074 records human-only music listening review results against the hash-linked
PX-073 representative pack. Use \`listening-review-template.json\` as the input
shape, then pass a filled copy with \`--review-input\`.

Reviewed items: ${manifest.review_summary.reviewed_count}/${manifest.review_summary.review_item_count}
Pending items: ${manifest.review_summary.pending_count}
Remediation drafts: ${(manifest.remediation_tasks ?? []).length}

This recorder rejects AI reviewers, stale pack hashes, missing item hashes,
missing notes and incomplete reviews marked complete. It does not run models,
copy or modify audio, invoke FFmpeg, access the network, approve final quality,
replace MG-003 or make any provider green.
`;
}

function resolveInput(root, input) {
  return isAbsolute(input) ? resolve(input) : resolve(root, input);
}

function toProjectPath(root, absolutePath) {
  const rel = relative(root, absolutePath);
  return rel && !rel.startsWith("..") && !isAbsolute(rel) ? rel.replaceAll("\\", "/") : absolutePath;
}

async function readJsonWithHash(path) {
  const bytes = await readFile(path);
  return {
    json: JSON.parse(bytes.toString("utf8")),
    sha256: sha256Bytes(bytes)
  };
}

async function writeJson(path, value) {
  await writeFile(path, JSON.stringify(value, null, 2) + "\n", "utf8");
}

function sha256Bytes(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function parseArgs(argv) {
  const args = {};
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--project-root") args.projectRoot = argv[++index];
    else if (arg === "--representative-manifest") args.representativeManifestPath = argv[++index];
    else if (arg === "--review-input") args.reviewInputPath = argv[++index];
    else if (arg === "--output-dir") args.outputDir = argv[++index];
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return args;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  buildPx074MusicListeningReviewRecorder(parseArgs(process.argv.slice(2)))
    .then((result) => {
      console.log(
        JSON.stringify(
          {
            status: result.status,
            manifest_path: result.manifestPath,
            summary: result.manifest.review_summary
          },
          null,
          2
        )
      );
    })
    .catch((error) => {
      console.error(error);
      process.exitCode = 1;
    });
}
