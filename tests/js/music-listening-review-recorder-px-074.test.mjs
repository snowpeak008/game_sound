import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  PX074_REVIEW_ERROR,
  PX074_STATUS_READY,
  PX074_STATUS_REMEDIATION,
  PX074_STATUS_SOURCE_PASSED,
  applyPx074MusicListeningReview,
  buildPx074MusicListeningReviewRecorder
} from "../../tools/reviews/music-listening-review-recorder.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const fixedNow = () => new Date("2026-07-19T09:00:00.000Z");

test("PX-074 prepares a human-only review recorder from the PX-073 representative pack", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px074-ready-"));
  try {
    await writeRepresentativeManifest(tempRoot);
    const result = await buildPx074MusicListeningReviewRecorder({
      projectRoot: tempRoot,
      now: fixedNow
    });

    assert.equal(result.status, PX074_STATUS_READY);
    assert.equal(result.manifest.review_items.length, 3);
    assert.equal(result.manifest.review_summary.reviewed_count, 0);
    assert.equal(result.manifest.review_summary.pending_count, 3);
    assert.equal(result.manifest.source.sfx_generated_audio_count, 0);
    assert.equal(result.manifest.manual_gate.ai_may_approve, false);
    assert.equal(result.manifest.boundaries.audio_copied, false);
    assert.equal(result.manifest.boundaries.audio_modified, false);
    assert.equal(result.manifest.boundaries.final_quality_claim, false);
    assert.equal(result.reviewTemplate.source_pack_sha256, result.manifest.source.representative_manifest_sha256);

    await stat(resolve(tempRoot, ".project-evidence/tests/PX-074-music-listening-review-recorder/manifest.json"));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-074-music-listening-review-recorder/listening-review-template.json"));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-074-music-listening-review-recorder/remediation-tasks.json"));
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-074 rejects AI reviewers, stale packs, missing notes and incomplete complete reviews", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px074-guards-"));
  try {
    await writeRepresentativeManifest(tempRoot);
    const result = await buildPx074MusicListeningReviewRecorder({
      projectRoot: tempRoot,
      now: fixedNow
    });
    const item = result.manifest.review_items[0];
    const scores = validScores(4);

    assert.throws(
      () =>
        applyPx074MusicListeningReview({
          pack: result.manifest,
          reviewInput: {
            source_pack_sha256: result.manifest.source.representative_manifest_sha256,
            reviewer: { kind: "ai", id: "codex" },
            decisions: []
          }
        }),
      (error) => error.code === PX074_REVIEW_ERROR.AI_REVIEWER_BLOCKED
    );

    assert.throws(
      () =>
        applyPx074MusicListeningReview({
          pack: result.manifest,
          reviewInput: {
            source_pack_sha256: "0".repeat(64),
            reviewer: { kind: "human", id: "manual" },
            decisions: []
          }
        }),
      (error) => error.code === PX074_REVIEW_ERROR.STALE_PACK
    );

    assert.throws(
      () =>
        applyPx074MusicListeningReview({
          pack: result.manifest,
          reviewInput: {
            source_pack_sha256: result.manifest.source.representative_manifest_sha256,
            reviewer: { kind: "human", id: "manual" },
            review_complete: true,
            decisions: [
              {
                blind_label: item.blind_label,
                sha256: item.sha256,
                decision: "promote_for_next_iteration",
                scores,
                notes: "source-stage passable",
                reviewed_at: "2026-07-19T09:10:00.000Z"
              }
            ]
          }
        }),
      (error) => error.code === PX074_REVIEW_ERROR.INCOMPLETE_REVIEW_CANNOT_COMPLETE
    );

    assert.throws(
      () =>
        applyPx074MusicListeningReview({
          pack: result.manifest,
          reviewInput: {
            source_pack_sha256: result.manifest.source.representative_manifest_sha256,
            reviewer: { kind: "human", id: "manual" },
            decisions: [
              {
                blind_label: item.blind_label,
                sha256: item.sha256,
                decision: "promote_for_next_iteration",
                scores,
                notes: "",
                reviewed_at: "2026-07-19T09:10:00.000Z"
              }
            ]
          }
        }),
      (error) => error.code === PX074_REVIEW_ERROR.MISSING_NOTES
    );
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-074 records complete human source-stage review and drafts remediation without final quality claims", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px074-review-"));
  try {
    await writeRepresentativeManifest(tempRoot);
    const base = await buildPx074MusicListeningReviewRecorder({
      projectRoot: tempRoot,
      now: fixedNow
    });
    const reviewInput = {
      schema_version: 1,
      task: "PX-074",
      source_pack_sha256: base.manifest.source.representative_manifest_sha256,
      review_complete: true,
      reviewer: { kind: "human", id: "manual-reviewer", display_name: "User" },
      decisions: base.manifest.review_items.map((item, index) => ({
        blind_label: item.blind_label,
        sha256: item.sha256,
        decision: index === 1 ? "needs_remediation" : "promote_for_next_iteration",
        scores: validScores(index === 1 ? 2 : 4),
        issue_tags: index === 1 ? ["vocal_timbre_bad", "lyrics_unclear"] : [],
        notes: index === 1 ? "source-stage usable direction, but voice and lyrics need work" : "source-stage passable for next iteration",
        reviewed_at: "2026-07-19T09:20:00.000Z"
      }))
    };
    await writeJson(resolve(tempRoot, "review-input.json"), reviewInput);

    const result = await buildPx074MusicListeningReviewRecorder({
      projectRoot: tempRoot,
      reviewInputPath: "review-input.json",
      now: fixedNow
    });

    assert.equal(result.status, PX074_STATUS_REMEDIATION);
    assert.equal(result.manifest.review_summary.complete_review_recorded, true);
    assert.equal(result.manifest.review_summary.reviewed_count, 3);
    assert.equal(result.manifest.review_summary.needs_remediation_count, 1);
    assert.equal(result.manifest.review_summary.source_development_passed, false);
    assert.equal(result.manifest.review_summary.final_quality_claim, false);
    assert.equal(result.manifest.boundaries.can_replace_mg003, false);
    assert.equal(result.remediationTasks.task_count, 1);
    assert.equal(result.remediationTasks.tasks[0].suggested_route, "rerun_ace_vocal_prompt_or_mix_iteration");
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-074 can record an all-pass source-stage review while keeping provider green false", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px074-pass-"));
  try {
    await writeRepresentativeManifest(tempRoot);
    const base = await buildPx074MusicListeningReviewRecorder({
      projectRoot: tempRoot,
      now: fixedNow
    });
    const reviewed = applyPx074MusicListeningReview({
      pack: base.manifest,
      now: fixedNow,
      reviewInput: {
        source_pack_sha256: base.manifest.source.representative_manifest_sha256,
        review_complete: true,
        reviewer: { kind: "human", id: "manual-reviewer" },
        decisions: base.manifest.review_items.map((item) => ({
          blind_label: item.blind_label,
          sha256: item.sha256,
          decision: "promote_for_next_iteration",
          scores: validScores(4),
          issue_tags: [],
          notes: "source-stage passable, continue iteration",
          reviewed_at: "2026-07-19T09:30:00.000Z"
        }))
      }
    });

    assert.equal(reviewed.status, PX074_STATUS_SOURCE_PASSED);
    assert.equal(reviewed.review_summary.source_development_passed, true);
    assert.equal(reviewed.review_summary.final_quality_claim, false);
    assert.equal(reviewed.boundaries.provider_green, false);
    assert.equal(reviewed.manual_gate.status, "source_stage_recorded");
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-074 source remains review-only and does not run models, FFmpeg, network or audio copying", async () => {
  const source = await readFile(resolve(root, "tools/reviews/music-listening-review-recorder.mjs"), "utf8");
  assert.doesNotMatch(source, /\bspawn\b|\bexecFile\b|\bexec\b|node:child_process/iu);
  assert.doesNotMatch(source, /\b(ffmpeg|ffprobe)\.exe\b|["']ffmpeg["']|["']ffprobe["']/iu);
  assert.doesNotMatch(source, /https?:|fetch\s*\(|XMLHttpRequest/iu);
  assert.doesNotMatch(source, /\bcopyFile\b|from_pretrained|run_acestep_spike/iu);
  assert.match(source, /audio_copied: false/u);
  assert.match(source, /network_required: false/u);
  assert.match(source, /final_quality_claim: false/u);
});

async function writeRepresentativeManifest(tempRoot) {
  const manifestPath = resolve(tempRoot, ".project-evidence/tests/PX-073-music-representative-quality-pack/manifest.json");
  await writeJson(manifestPath, {
    schema_version: 1,
    task: "PX-073",
    status: "px073_music_representative_quality_pack_ready_sfx_blocked",
    generated_at: "2026-07-19T08:00:00.000Z",
    blind_listening_index_path: "blind-listening-index.csv",
    answer_key_path: "answer-key.json",
    sfx_gap: {
      status: "blocked_no_real_sfx_audio",
      generated_audio_count: 0
    },
    summary: {
      selected_music_count: 3,
      sfx_generated_audio_count: 0,
      final_quality_claim: false,
      provider_green: false
    },
    blind_items: [
      musicItem("MUSIC-01", "vocal_music", "a"),
      musicItem("MUSIC-02", "vocal_music", "b"),
      musicItem("MUSIC-03", "instrumental_music", "c")
    ],
    boundaries: {
      final_quality_claim: false,
      provider_green: false
    }
  });
}

function musicItem(blindLabel, category, salt) {
  const bytes = Buffer.from(`px074-${salt}`);
  return {
    blind_label: blindLabel,
    blind_order: Number(blindLabel.slice(-2)),
    category,
    audio_path: `.project-evidence/tests/PX-074-fixture/${salt}.wav`,
    audio_exists: true,
    sha256: sha256(bytes),
    expected_sha256: sha256(bytes),
    sha256_match: true,
    bytes: bytes.byteLength,
    audio: {
      sample_rate_hz: 48000,
      channels: 2,
      duration_seconds: category === "vocal_music" ? 60 : 38,
      peak_dbfs: -3,
      rms_dbfs: -18
    },
    listen_focus: category === "vocal_music" ? ["vocal clarity", "emotion match"] : ["loop seam", "fatigue"],
    review_state: "pending_human_listening",
    human_review_required: true,
    final_quality_claim: false,
    provider_green: false
  };
}

function validScores(value) {
  return {
    overall_music_quality_1_to_5: value,
    musical_idea_1_to_5: value,
    rhythm_and_motion_1_to_5: value,
    timbre_and_mix_1_to_5: value,
    structure_development_1_to_5: value,
    emotion_or_scene_match_1_to_5: value
  };
}

async function writeJson(path, value) {
  await mkdir(resolve(path, ".."), { recursive: true });
  await writeFile(path, JSON.stringify(value, null, 2) + "\n", "utf8");
}

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}
