import assert from "node:assert/strict";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  aggregateMusicQualityReviews,
  applyHumanMusicQualityReview,
  buildMusicQualityReviewPack,
  buildPx092MusicQualityReviewPack,
  makeBlankMusicQualityReviewRecord,
  writeSourceStageAssetIntakeDeltaDryRun
} from "../../tools/reviews/music-quality-review-pack.mjs";

const root = resolve(import.meta.dirname, "..", "..");

test("PX-092 remains blocked with no machine-passed audio and leaves every human score blank", async () => {
  const output = await mkdtemp(join(tmpdir(), "px092-empty-"));
  try {
    const result = await buildPx092MusicQualityReviewPack({ projectRoot: root, outputDir: output });
    assert.equal(result.manifest.status, "px092_review_pack_blocked_no_machine_passed_candidates");
    assert.equal(result.pack.items.length, 0);
    assert.equal(result.aggregateResult.status, "blocked_no_machine_passed_candidates");
    assert.equal(result.delta.project_document_modified, false);
    const source = await readFile(resolve(root, "tools/reviews/music-quality-review-pack.mjs"), "utf8");
    assert.doesNotMatch(source, /https?:|fetch\s*\(|node:child_process|run_acestep|ffmpeg\.exe/iu);
  } finally { await rm(output, { recursive: true, force: true }); }
});

test("PX-092 separates answer key, blocks AI/stale/incomplete/replaced inputs, and waits for the second independent reviewer", async () => {
  const { pack, answerKey } = await buildMusicQualityReviewPack({ machinePassedCandidates: candidates() });
  assert.equal(pack.status, "ready_for_human_provenance_blind_review");
  assert.equal(answerKey.items.length, pack.items.length);
  assert.ok(pack.items.every((item) => !Object.hasOwn(item, "seed") && !Object.hasOwn(item, "prompt") && !Object.hasOwn(item, "model") && !Object.hasOwn(item, "machine_rank") && !Object.hasOwn(item, "repair_route")));
  const template = makeBlankMusicQualityReviewRecord(pack);
  assert.ok(template.items.every((item) => item.lyrics_0_to_30 === null && item.disposition === null));
  assert.throws(() => applyHumanMusicQualityReview({ pack, reviewInput: { ...template, reviewer: { kind: "ai", id: "codex", display_name: "Codex" } } }), (error) => error.code === "MUSIC_QUALITY_AI_REVIEWER_BLOCKED");
  assert.throws(() => applyHumanMusicQualityReview({ pack, reviewInput: { ...template, pack_sha256: "0".repeat(64), reviewer: { kind: "human", id: "r", display_name: "R" } } }), (error) => error.code === "MUSIC_QUALITY_STALE_PACK");
  assert.throws(() => applyHumanMusicQualityReview({ pack, reviewInput: { ...template, review_complete: true, completed_without_access_to_other_review: true } }), (error) => error.code === "MUSIC_QUALITY_SCORE_OR_EVIDENCE_REQUIRED");
  const first = humanReview(pack, "user-1", 100);
  const replaced = structuredClone(first); replaced.items[0].audio_sha256 = "0".repeat(64);
  assert.throws(() => applyHumanMusicQualityReview({ pack, reviewInput: replaced }), (error) => error.code === "MUSIC_QUALITY_AUDIO_BINDING_MISMATCH");
  const accepted = applyHumanMusicQualityReview({ pack, reviewInput: first });
  assert.equal(aggregateMusicQualityReviews({ pack, reviews: [accepted] }).status, "user_90_candidate_pending_second_review");
});

test("PX-092 requires two independent 90-point reviews, fails closed on low scores and disagreement, and only emits a ProjectDocument delta dry-run", async () => {
  const { pack } = await buildMusicQualityReviewPack({ machinePassedCandidates: candidates() });
  const first = applyHumanMusicQualityReview({ pack, reviewInput: humanReview(pack, "user-1", 100) });
  const second = applyHumanMusicQualityReview({ pack, reviewInput: humanReview(pack, "reviewer-2", 100) });
  const passed = aggregateMusicQualityReviews({ pack, reviews: [first, second] });
  assert.equal(passed.status, "source_quality_90_candidate");
  assert.ok(passed.outcomes.every((item) => item.status === "source_quality_90_candidate"));
  const output = await mkdtemp(join(tmpdir(), "px092-delta-"));
  try {
    const delta = await writeSourceStageAssetIntakeDeltaDryRun({ projectRoot: root, aggregateResult: passed, outputDir: output });
    assert.equal(delta.status, "pending_manual_project_document_apply");
    assert.equal(delta.project_document_modified, false);
  } finally { await rm(output, { recursive: true, force: true }); }

  const lowFirst = applyHumanMusicQualityReview({ pack, reviewInput: humanReview(pack, "user-1", 80) });
  const low = applyHumanMusicQualityReview({ pack, reviewInput: humanReview(pack, "reviewer-2", 80) });
  const lowResult = aggregateMusicQualityReviews({ pack, reviews: [lowFirst, low] });
  assert.ok(lowResult.outcomes.every((item) => item.status === "needs_remediation"));
  const disagreementInput = humanReview(pack, "reviewer-2", 100); disagreementInput.items[0].lyrics_0_to_30 = 27;
  const disagreement = applyHumanMusicQualityReview({ pack, reviewInput: disagreementInput });
  const disagreementResult = aggregateMusicQualityReviews({ pack, reviews: [first, disagreement] });
  assert.equal(disagreementResult.status, "pending_human_consensus");
  const sameReviewer = aggregateMusicQualityReviews({ pack, reviews: [first, first] });
  assert.equal(sameReviewer.status, "pending_human_consensus");
});

function candidates() {
  return [
    { candidate_id: "candidate-alpha", machine_passed: true, audio_sha256: "a".repeat(64), audio_path: ".project-evidence/staging/music/a.wav", section_map_sha256: "b".repeat(64), seed: 1, prompt: "hidden" },
    { candidate_id: "candidate-beta", machine_passed: true, audio_sha256: "c".repeat(64), audio_path: ".project-evidence/staging/music/b.wav", section_map_sha256: "d".repeat(64), seed: 2, prompt: "hidden" }
  ];
}

function humanReview(pack, reviewerId, total) {
  const template = makeBlankMusicQualityReviewRecord(pack);
  const values = total >= 90 ? [30, 25, 20, 15, 10] : [24, 20, 16, 12, 8];
  return {
    ...template,
    reviewer: { kind: "human", id: reviewerId, display_name: reviewerId },
    review_complete: true,
    completed_without_access_to_other_review: true,
    items: template.items.map((item) => ({ ...item, lyrics_0_to_30: values[0], vocal_0_to_25: values[1], arrangement_0_to_20: values[2], mix_0_to_15: values[3], emotion_0_to_10: values[4], timestamps: [{ start_frame: 0, end_frame: 48000, observation: "人工听审记录" }], disposition: total >= 90 ? "keep" : "remediate", remediation_direction: total >= 90 ? "" : "回到对应整改分类", veto: false, notes: "人工完整听审。", reviewed_at: "2026-07-30T10:00:00.000Z" }))
  };
}
