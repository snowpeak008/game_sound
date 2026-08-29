import { mkdir, writeFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { pathToFileURL } from "node:url";

import { loadMusicQualitySchema, validateMusicQualityContract } from "../music/music-quality-contracts.mjs";
import { sha256Canonical } from "../jobs/generation-job-ledger.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const dimensions = ["lyrics_0_to_30", "vocal_0_to_25", "arrangement_0_to_20", "mix_0_to_15", "emotion_0_to_10"];
const minimums = { lyrics_0_to_30: 27, vocal_0_to_25: 21, arrangement_0_to_20: 17, mix_0_to_15: 12, emotion_0_to_10: 8 };

export async function buildMusicQualityReviewPack({ projectRoot = root, machinePassedCandidates = [] } = {}) {
  const eligible = machinePassedCandidates.filter((candidate) => candidate.machine_passed === true);
  const publicItems = eligible
    .map((candidate) => ({ audio_sha256: candidate.audio_sha256, audio_path: candidate.audio_path, section_map_sha256: candidate.section_map_sha256, candidate_id: candidate.candidate_id }))
    .sort((left, right) => left.audio_sha256.localeCompare(right.audio_sha256))
    .map((candidate, index) => ({ blind_label: `MQ-${String(index + 1).padStart(2, "0")}`, audio_sha256: candidate.audio_sha256, audio_path: candidate.audio_path, section_map_sha256: candidate.section_map_sha256, candidate_id: candidate.candidate_id }));
  const status = publicItems.length === 0 ? "blocked_no_machine_passed_candidates" : "ready_for_human_provenance_blind_review";
  const publicWithoutHash = {
    schema_version: "1.0.0",
    pack_id: `music-review-pack-${sha256Canonical(publicItems.map(({ candidate_id, ...item }) => item)).slice(0, 16)}`,
    status,
    items: publicItems.map(({ candidate_id, ...item }) => item),
    answer_key_separate: true,
    boundaries: { seed_exposed: false, prompt_exposed: false, model_exposed: false, machine_rank_exposed: false, repair_route_exposed: false, human_scores_written: false, provider_green: false }
  };
  const pack = { ...publicWithoutHash, pack_sha256: sha256Canonical(publicWithoutHash) };
  const answerKey = { schema_version: 1, pack_sha256: pack.pack_sha256, items: publicItems.map((item) => ({ blind_label: item.blind_label, candidate_id: item.candidate_id, audio_sha256: item.audio_sha256 })), boundaries: { not_for_reviewer_distribution: true, human_scores_written: false } };
  return { pack, answerKey };
}

export function makeBlankMusicQualityReviewRecord(pack) {
  return {
    schema_version: "1.0.0",
    pack_sha256: pack.pack_sha256,
    reviewer: { kind: "human", id: "manual-reviewer-required", display_name: "待人工填写" },
    review_complete: false,
    completed_without_access_to_other_review: false,
    items: pack.items.map((item) => blankItem(item))
  };
}

export function applyHumanMusicQualityReview({ pack, reviewInput }) {
  if (reviewInput?.reviewer?.kind !== "human") throw reviewError("MUSIC_QUALITY_AI_REVIEWER_BLOCKED", "Only a human may score this listening pack.");
  if (reviewInput.pack_sha256 !== pack.pack_sha256) throw reviewError("MUSIC_QUALITY_STALE_PACK", "Review pack hash does not match.");
  if (reviewInput.review_complete !== true) throw reviewError("MUSIC_QUALITY_REVIEW_INCOMPLETE", "All candidates must be reviewed before completion.");
  if (reviewInput.completed_without_access_to_other_review !== true) throw reviewError("MUSIC_QUALITY_INDEPENDENCE_ATTESTATION_REQUIRED", "Reviewer must attest independent completion.");
  const expected = new Map(pack.items.map((item) => [item.blind_label, item]));
  if (reviewInput.items.length !== expected.size || new Set(reviewInput.items.map((item) => item.blind_label)).size !== expected.size) throw reviewError("MUSIC_QUALITY_REVIEW_INCOMPLETE", "Every blind item requires one review.");
  for (const item of reviewInput.items) {
    const expectedItem = expected.get(item.blind_label);
    if (!expectedItem || expectedItem.audio_sha256 !== item.audio_sha256) throw reviewError("MUSIC_QUALITY_AUDIO_BINDING_MISMATCH", "Audio hash has changed or does not belong to this blind item.");
    if (dimensions.some((key) => !Number.isInteger(item[key])) || !item.reviewed_at || !item.notes.trim() || item.timestamps.length === 0 || !["keep", "remediate", "reject"].includes(item.disposition)) {
      throw reviewError("MUSIC_QUALITY_SCORE_OR_EVIDENCE_REQUIRED", "Completed reviews require all human scores, timestamps, notes and disposition.");
    }
  }
  return structuredClone(reviewInput);
}

export function aggregateMusicQualityReviews({ pack, reviews = [] } = {}) {
  if (pack.items.length === 0) return aggregate(pack, "blocked_no_machine_passed_candidates", []);
  if (reviews.length < 2) return aggregate(pack, "user_90_candidate_pending_second_review", pack.items.map((item) => outcome(item.blind_label, "pending_second_review", "A second designated human review is required before a 90-point decision.")));
  if (reviews.length !== 2 || reviews.some((review) => review.review_complete !== true)) return aggregate(pack, "human_reviews_incomplete", pack.items.map((item) => outcome(item.blind_label, "pending_second_review", "Two complete human reviews are required.")));
  if (reviews[0].reviewer.id === reviews[1].reviewer.id || reviews.some((review) => review.completed_without_access_to_other_review !== true)) return aggregate(pack, "pending_human_consensus", pack.items.map((item) => outcome(item.blind_label, "pending_human_consensus", "Independent reviewer identity or attestation is missing.")));
  const outcomes = pack.items.map((publicItem) => {
    const [left, right] = reviews.map((review) => review.items.find((item) => item.blind_label === publicItem.blind_label));
    if (!left || !right) return outcome(publicItem.blind_label, "pending_human_consensus", "One reviewer omitted the blind item.");
    const leftTotal = total(left); const rightTotal = total(right);
    const disagreement = Math.abs(leftTotal - rightTotal) > 5 || dimensions.some((dimension) => Math.abs(left[dimension] - right[dimension]) > 2) || left.disposition !== right.disposition;
    if (disagreement) return outcome(publicItem.blind_label, "pending_human_consensus", "Human scores or dispositions diverge beyond the fail-closed threshold.");
    if (left.veto || right.veto || !individuallyPasses(left) || !individuallyPasses(right)) return outcome(publicItem.blind_label, "needs_remediation", "At least one independent human review has a veto or does not meet every 90-point minimum.");
    return outcome(publicItem.blind_label, "source_quality_90_candidate", "Both independent human reviews meet all weighted score minimums without a veto.");
  });
  const status = outcomes.some((item) => item.status === "pending_human_consensus") ? "pending_human_consensus" : outcomes.some((item) => item.status === "source_quality_90_candidate") ? "source_quality_90_candidate" : "human_reviews_incomplete";
  return aggregate(pack, status, outcomes);
}

export async function writeSourceStageAssetIntakeDeltaDryRun({ projectRoot = root, aggregateResult, outputDir } = {}) {
  const outputRoot = resolve(projectRoot, outputDir ?? ".project-evidence/tests/PX-092-music-quality-review-pack");
  const approved = aggregateResult.outcomes.filter((item) => item.status === "source_quality_90_candidate");
  const delta = {
    schema_version: 1,
    kind: "ProjectDocument_delta_dry_run_only",
    status: approved.length > 0 ? "pending_manual_project_document_apply" : "blocked_no_source_quality_90_candidate",
    approved_blind_labels: approved.map((item) => item.blind_label),
    project_document_modified: false,
    evidence_ledger_is_not_asset_ssot: true,
    provider_green: false,
    can_replace_mg003: false
  };
  await writeJson(resolve(outputRoot, "project-document.delta.dry-run.json"), delta);
  return delta;
}

export async function buildPx092MusicQualityReviewPack({ projectRoot = root, outputDir, machinePassedCandidates = [], now = () => new Date("2026-07-30T00:00:00.000Z") } = {}) {
  const outputRoot = resolve(projectRoot, outputDir ?? ".project-evidence/tests/PX-092-music-quality-review-pack");
  const { pack, answerKey } = await buildMusicQualityReviewPack({ projectRoot, machinePassedCandidates });
  const [packSchema, recordSchema, aggregateSchema] = await Promise.all(["music_quality_review_pack", "music_quality_review_record", "music_quality_review_aggregate"].map((name) => loadMusicQualitySchema(name, { projectRoot })));
  assertValid(packSchema, pack, "MusicQualityReviewPack");
  const template = makeBlankMusicQualityReviewRecord(pack);
  assertValid(recordSchema, template, "MusicQualityReviewRecord template");
  const aggregateResult = aggregateMusicQualityReviews({ pack, reviews: [] });
  assertValid(aggregateSchema, aggregateResult, "MusicQualityReviewAggregate");
  const delta = await writeSourceStageAssetIntakeDeltaDryRun({ projectRoot, aggregateResult, outputDir: outputRoot });
  const manifest = {
    schema_version: 1,
    task: "PX-092",
    status: pack.status === "blocked_no_machine_passed_candidates" ? "px092_review_pack_blocked_no_machine_passed_candidates" : "px092_review_pack_ready_pending_two_human_reviews",
    generated_at: now().toISOString(),
    review_pack_path: "review-pack.json",
    answer_key_path: "answer-key.separate.json",
    reviewer_template_path: "human-review-template.json",
    aggregate_path: "aggregate.dry-run.json",
    project_document_delta_path: "project-document.delta.dry-run.json",
    boundaries: { model_inference_run: false, human_scores_written: false, project_document_written: false, provider_green: false, can_replace_mg003: false }
  };
  await writeJson(resolve(outputRoot, "review-pack.json"), pack);
  await writeJson(resolve(outputRoot, "answer-key.separate.json"), answerKey);
  await writeJson(resolve(outputRoot, "human-review-template.json"), template);
  await writeJson(resolve(outputRoot, "aggregate.dry-run.json"), aggregateResult);
  await writeJson(resolve(outputRoot, "manifest.json"), manifest);
  return { outputRoot, manifest, pack, answerKey, template, aggregateResult, delta };
}

function blankItem(item) {
  return { blind_label: item.blind_label, audio_sha256: item.audio_sha256, lyrics_0_to_30: null, vocal_0_to_25: null, arrangement_0_to_20: null, mix_0_to_15: null, emotion_0_to_10: null, timestamps: [], issue_categories: [], disposition: null, remediation_direction: "", veto: false, notes: "", reviewed_at: null };
}
function total(item) { return dimensions.reduce((sum, key) => sum + item[key], 0); }
function individuallyPasses(item) { return total(item) >= 90 && dimensions.every((key) => item[key] >= minimums[key]) && item.disposition === "keep"; }
function outcome(blind_label, status, reason) { return { blind_label, status, reason }; }
function aggregate(pack, status, outcomes) { return { schema_version: "1.0.0", pack_sha256: pack.pack_sha256, status, outcomes, provider_green: false, can_replace_mg003: false }; }
function reviewError(code, message) { return Object.assign(new Error(message), { code }); }
function assertValid(schema, value, label) { const result = validateMusicQualityContract(schema, value); if (!result.valid) throw new Error(`${label} failed validation: ${result.errors.join("; ")}`); }
async function writeJson(path, value) { await mkdir(dirname(path), { recursive: true }); await writeFile(path, `${JSON.stringify(value, null, 2)}\n`, "utf8"); }

async function main() { const result = await buildPx092MusicQualityReviewPack(); console.log(JSON.stringify({ status: result.manifest.status, manifest_path: `${result.outputRoot.replaceAll("\\", "/")}/manifest.json` }, null, 2)); }
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main().catch((error) => { console.error(error); process.exitCode = 1; });
