import { mkdir, writeFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { pathToFileURL } from "node:url";

import {
  buildPx088MusicQualityContracts,
  loadMusicQualitySchema,
  makeLyricCandidate,
  validateMusicQualityContract
} from "./music-quality-contracts.mjs";
import { sha256Canonical } from "../jobs/generation-job-ledger.mjs";

export const LYRIC_REVIEW_ERROR = Object.freeze({
  AI_REVIEWER_BLOCKED: "LYRIC_REVIEW_AI_REVIEWER_BLOCKED",
  STALE_PACK: "LYRIC_REVIEW_STALE_PACK",
  INCOMPLETE: "LYRIC_REVIEW_INCOMPLETE",
  SELECTION_REQUIRED: "LYRIC_REVIEW_SELECTION_REQUIRED",
  SCORE_REQUIRED: "LYRIC_REVIEW_SCORE_REQUIRED",
  UNKNOWN_CANDIDATE: "LYRIC_REVIEW_UNKNOWN_CANDIDATE"
});

const root = resolve(import.meta.dirname, "..", "..");
const scoreKeys = ["clarity_0_to_6", "imagery_0_to_6", "narrative_progression_0_to_6", "naturalness_0_to_6", "singability_0_to_6"];

export async function buildPx089LyricsQualityPack({ projectRoot = root, outputDir, now = () => new Date("2026-07-30T00:00:00.000Z") } = {}) {
  const outputRoot = resolve(projectRoot, outputDir ?? ".project-evidence/tests/PX-089-lyrics-quality-pack");
  const phaseA = await buildPx088MusicQualityContracts({ projectRoot });
  const candidateSchema = await loadMusicQualitySchema("lyric_candidate", { projectRoot });
  const selectionSchema = await loadMusicQualitySchema("lyric_human_selection", { projectRoot });
  const themePacks = phaseA.contracts.themes.map((entry) => buildThemePack(entry, candidateSchema));
  const manifest = {
    schema_version: 1,
    task: "PX-089",
    status: "px089_lyrics_quality_pack_ready_pending_human_selection",
    generated_at: now().toISOString(),
    source_phase_a_manifest: ".project-evidence/tests/PX-088-music-quality-contracts/manifest.json",
    theme_packs: themePacks.map((item) => ({
      theme_id: item.theme_id,
      lyric_design_brief_id: item.lyric_design_brief_id,
      candidate_count: item.candidates.length,
      candidate_pack_sha256: item.candidate_pack_sha256,
      human_selection_template_path: `human-selection-${item.theme_id}.json`,
      generation_eligible: false,
      blocked_reason: "blocked_lyric_not_human_selected"
    })),
    boundaries: { local_offline_source_development: true, model_inference_run: false, model_download_attempted: false, terms_accepted_by_ai: false, human_scores_written: false, project_document_written: false, provider_green: false, can_replace_mg003: false }
  };
  for (const themePack of themePacks) {
    const template = makeBlankHumanSelection(themePack);
    assertValid(selectionSchema, template, "LyricHumanSelection template");
    await writeJson(resolve(outputRoot, `candidates-${themePack.theme_id}.json`), themePack);
    await writeJson(resolve(outputRoot, `human-selection-${themePack.theme_id}.json`), template);
  }
  await writeJson(resolve(outputRoot, "manifest.json"), manifest);
  return { outputRoot, manifest, themePacks };
}

export function buildThemePack(entry, candidateSchema) {
  const candidates = [1, 2, 3].map((revision) => {
    const candidate = makeLyricCandidate({
      brief: entry.lyric_design_brief,
      revision,
      contentSource: `offline_local_lyric_draft_revision_${revision}`,
      sections: entry.lyric_design_brief.sections.map((section) => makeSection(section, entry.lyric_design_brief.theme_id, revision))
    });
    assertValid(candidateSchema, candidate, "LyricCandidate");
    const mechanical = checkLyricCandidate(candidate, entry.lyric_design_brief);
    if (!mechanical.passed) throw new Error(`Generated lyric candidate did not pass mechanical checks: ${mechanical.failures.join("; ")}`);
    return candidate;
  });
  return {
    schema_version: 1,
    theme_id: entry.theme_id,
    lyric_design_brief_id: entry.lyric_design_brief.brief_id,
    vocal_performance_brief_id: entry.vocal_performance_brief.brief_id,
    candidates,
    candidate_pack_sha256: sha256Canonical({ theme_id: entry.theme_id, lyric_design_brief_id: entry.lyric_design_brief.brief_id, candidates }),
    mechanical_checks: candidates.map((candidate) => ({ candidate_id: candidate.candidate_id, ...checkLyricCandidate(candidate, entry.lyric_design_brief) }))
  };
}

export function checkLyricCandidate(candidate, brief) {
  const expectedSections = new Map(brief.sections.map((section) => [section.section_id, section]));
  const failures = [];
  const seen = new Set();
  for (const section of candidate.sections) {
    const expected = expectedSections.get(section.section_id);
    if (!expected) failures.push(`unexpected_section:${section.section_id}`);
    if (seen.has(section.section_id)) failures.push(`duplicate_section:${section.section_id}`);
    seen.add(section.section_id);
    if (section.lines.some((line) => line.trim().length === 0)) failures.push(`blank_line:${section.section_id}`);
    if (expected && section.lines.length !== expected.required_lines) failures.push(`line_count_mismatch:${section.section_id}`);
    if (expected && section.estimated_phrase_count !== section.lines.length) failures.push(`phrase_count_mismatch:${section.section_id}`);
    for (const banned of brief.banned_cliches) if (section.lines.some((line) => line.includes(banned))) failures.push(`banned_phrase:${banned}`);
    for (const line of section.lines) if (/^(.)\1{3,}$/u.test(line.replaceAll(/\s/gu, ""))) failures.push(`meaningless_repeat:${section.section_id}`);
  }
  for (const sectionId of expectedSections.keys()) if (!seen.has(sectionId)) failures.push(`missing_section:${sectionId}`);
  const expectedHash = sha256Canonical({ ...candidate, candidate_sha256: null });
  if (candidate.candidate_sha256 !== expectedHash) failures.push("candidate_hash_not_closed");
  return { passed: failures.length === 0, failures };
}

export function makeBlankHumanSelection(themePack) {
  return {
    schema_version: "1.0.0",
    pack_sha256: themePack.candidate_pack_sha256,
    theme_id: themePack.theme_id,
    reviewer: { kind: "human", id: "manual-reviewer-required", display_name: "待人工填写" },
    review_complete: false,
    selected_candidate_id: null,
    reviews: themePack.candidates.map((candidate) => ({
      candidate_id: candidate.candidate_id,
      clarity_0_to_6: null,
      imagery_0_to_6: null,
      narrative_progression_0_to_6: null,
      naturalness_0_to_6: null,
      singability_0_to_6: null,
      keep_lines: [],
      replace_lines: [],
      reason: "",
      reviewed_at: null
    }))
  };
}

export function applyHumanLyricSelection({ themePack, reviewInput }) {
  if (reviewInput?.reviewer?.kind !== "human") throw lyricError(LYRIC_REVIEW_ERROR.AI_REVIEWER_BLOCKED, "Only a human may select a lyric revision.");
  if (reviewInput.pack_sha256 !== themePack.candidate_pack_sha256) throw lyricError(LYRIC_REVIEW_ERROR.STALE_PACK, "Human selection does not bind to this candidate pack.");
  if (reviewInput.review_complete !== true) throw lyricError(LYRIC_REVIEW_ERROR.INCOMPLETE, "A complete human lyric review is required.");
  const ids = new Set(themePack.candidates.map((candidate) => candidate.candidate_id));
  if (!ids.has(reviewInput.selected_candidate_id)) throw lyricError(LYRIC_REVIEW_ERROR.SELECTION_REQUIRED, "Exactly one existing lyric candidate must be selected.");
  if (reviewInput.reviews.length !== ids.size || new Set(reviewInput.reviews.map((review) => review.candidate_id)).size !== ids.size) {
    throw lyricError(LYRIC_REVIEW_ERROR.INCOMPLETE, "Every lyric candidate must have one human review.");
  }
  const scores = new Map();
  for (const review of reviewInput.reviews) {
    if (!ids.has(review.candidate_id)) throw lyricError(LYRIC_REVIEW_ERROR.UNKNOWN_CANDIDATE, "Review references a candidate outside this pack.");
    if (scoreKeys.some((key) => !Number.isInteger(review[key]) || review[key] < 0 || review[key] > 6) || !review.reason.trim() || !review.reviewed_at) {
      throw lyricError(LYRIC_REVIEW_ERROR.SCORE_REQUIRED, "Completed human selection requires all five scores, reason and timestamp.");
    }
    scores.set(review.candidate_id, scoreKeys.reduce((total, key) => total + review[key], 0));
  }
  const selectedTotal = scores.get(reviewInput.selected_candidate_id);
  return {
    status: selectedTotal >= 27 ? "human_lyric_selected_eligible_for_generation_planning" : "human_lyric_selected_below_27_of_30_generation_blocked",
    generation_eligible: selectedTotal >= 27,
    selected_candidate_id: reviewInput.selected_candidate_id,
    selected_total_0_to_30: selectedTotal,
    scores: Object.fromEntries(scores),
    boundaries: { automated_quality_judgment: false, provider_green: false, can_replace_mg003: false }
  };
}

function makeSection(section, themeId, revision) {
  const bank = lyricLineBank(themeId, revision, section.section_id);
  const lines = Array.from({ length: section.required_lines }, (_, index) => bank[index % bank.length]);
  return {
    section_id: section.section_id,
    lines,
    narrative_progression: section.function,
    core_imagery: bank.slice(0, Math.min(2, bank.length)),
    rhyme_hint: "以可唱的近韵收束",
    estimated_phrase_count: lines.length
  };
}

function lyricLineBank(themeId, revision, sectionId) {
  const party = ["门厅的灯先照亮笑脸", "厨房的热气绕过杯沿", "旧照片把昨天翻到眼前", "我们把心跳交给同一拍", "把忙碌留在门外", "今晚的名字都被叫得很亲切"];
  const separation = ["雨线在窗上慢慢写下夜", "晚灯照着没人坐的那边", "你的杯子还停在原来的位置", "我把没说完的话放进风里", "沉默没有替我告别", "名字被吹远以后房间更安静"];
  const base = themeId === "party-reunion-60s-zh" ? party : separation;
  const variation = revision === 1 ? "" : revision === 2 ? "，这一刻不必解释" : "，让画面慢慢停靠";
  return base.map((line) => `${line}${variation}`.slice(0, 110)).concat(sectionId === "Chorus" ? base.slice(0, 2) : []);
}

function assertValid(schema, value, label) {
  const result = validateMusicQualityContract(schema, value);
  if (!result.valid) throw new Error(`${label} failed validation: ${result.errors.join("; ")}`);
}

function lyricError(code, message) {
  return Object.assign(new Error(message), { code });
}

async function writeJson(path, value) {
  await mkdir(dirname(path), { recursive: true });
  await writeFile(path, `${JSON.stringify(value, null, 2)}\n`, "utf8");
}

async function main() {
  const result = await buildPx089LyricsQualityPack();
  console.log(JSON.stringify({ status: result.manifest.status, manifest_path: `${result.outputRoot.replaceAll("\\", "/")}/manifest.json` }, null, 2));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main().catch((error) => { console.error(error); process.exitCode = 1; });
