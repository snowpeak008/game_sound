import assert from "node:assert/strict";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  LYRIC_REVIEW_ERROR,
  applyHumanLyricSelection,
  buildPx089LyricsQualityPack,
  checkLyricCandidate,
  makeBlankHumanSelection
} from "../../tools/music/lyrics-quality-pack.mjs";

const root = resolve(import.meta.dirname, "..", "..");

test("PX-089 creates three mechanically checked revisions per theme with human-only blank selection forms", async () => {
  const output = await mkdtemp(join(tmpdir(), "px089-lyrics-"));
  try {
    const result = await buildPx089LyricsQualityPack({ projectRoot: root, outputDir: output });
    assert.equal(result.manifest.status, "px089_lyrics_quality_pack_ready_pending_human_selection");
    assert.equal(result.themePacks.length, 2);
    for (const pack of result.themePacks) {
      assert.equal(pack.candidates.length, 3);
      assert.ok(pack.mechanical_checks.every((check) => check.passed));
      const template = makeBlankHumanSelection(pack);
      assert.equal(template.selected_candidate_id, null);
      assert.ok(template.reviews.every((review) => review.clarity_0_to_6 === null && review.reviewed_at === null));
    }
    const source = await readFile(resolve(root, "tools/music/lyrics-quality-pack.mjs"), "utf8");
    assert.doesNotMatch(source, /https?:|fetch\s*\(|node:child_process|run_acestep|ffmpeg/iu);
  } finally {
    await rm(output, { recursive: true, force: true });
  }
});

test("PX-089 blocks AI, stale, incomplete, missing-score and below-threshold selections", async () => {
  const output = await mkdtemp(join(tmpdir(), "px089-guard-"));
  try {
    const { themePacks } = await buildPx089LyricsQualityPack({ projectRoot: root, outputDir: output });
    const pack = themePacks[0];
    const template = makeBlankHumanSelection(pack);
    assert.throws(() => applyHumanLyricSelection({ themePack: pack, reviewInput: { ...template, reviewer: { kind: "ai", id: "codex" } } }), (error) => error.code === LYRIC_REVIEW_ERROR.AI_REVIEWER_BLOCKED);
    assert.throws(() => applyHumanLyricSelection({ themePack: pack, reviewInput: { ...template, pack_sha256: "0".repeat(64), reviewer: { kind: "human" } } }), (error) => error.code === LYRIC_REVIEW_ERROR.STALE_PACK);
    assert.throws(() => applyHumanLyricSelection({ themePack: pack, reviewInput: { ...template, review_complete: true } }), (error) => error.code === LYRIC_REVIEW_ERROR.SELECTION_REQUIRED);

    const completed = completedReview(pack, 5);
    completed.reviews[0].clarity_0_to_6 = null;
    assert.throws(() => applyHumanLyricSelection({ themePack: pack, reviewInput: completed }), (error) => error.code === LYRIC_REVIEW_ERROR.SCORE_REQUIRED);
    const below = completedReview(pack, 5);
    const blocked = applyHumanLyricSelection({ themePack: pack, reviewInput: below });
    assert.equal(blocked.status, "human_lyric_selected_below_27_of_30_generation_blocked");
    assert.equal(blocked.generation_eligible, false);
  } finally {
    await rm(output, { recursive: true, force: true });
  }
});

test("PX-089 accepts only a complete human 27/30 selection and detects broken candidate mechanics", async () => {
  const output = await mkdtemp(join(tmpdir(), "px089-selection-"));
  try {
    const { themePacks } = await buildPx089LyricsQualityPack({ projectRoot: root, outputDir: output });
    const pack = themePacks[1];
    const selected = applyHumanLyricSelection({ themePack: pack, reviewInput: completedReview(pack, 6) });
    assert.equal(selected.status, "human_lyric_selected_eligible_for_generation_planning");
    assert.equal(selected.selected_total_0_to_30, 30);
    const damaged = structuredClone(pack.candidates[0]);
    damaged.sections[0].lines = [];
    assert.equal(checkLyricCandidate(damaged, { sections: [{ section_id: damaged.sections[0].section_id, required_lines: 2 }], banned_cliches: [] }).passed, false);
  } finally {
    await rm(output, { recursive: true, force: true });
  }
});

function completedReview(pack, score) {
  const template = makeBlankHumanSelection(pack);
  return {
    ...template,
    reviewer: { kind: "human", id: "human-reviewer-1", display_name: "人工审核者" },
    review_complete: true,
    selected_candidate_id: pack.candidates[0].candidate_id,
    reviews: template.reviews.map((review) => ({
      ...review,
      clarity_0_to_6: score,
      imagery_0_to_6: score,
      narrative_progression_0_to_6: score,
      naturalness_0_to_6: score,
      singability_0_to_6: score,
      keep_lines: ["人工保留行"],
      replace_lines: [],
      reason: "人工完成审稿。",
      reviewed_at: "2026-07-30T10:00:00.000Z"
    }))
  };
}
