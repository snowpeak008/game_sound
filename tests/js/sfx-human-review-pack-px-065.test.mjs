import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  PX065_REVIEW_ERROR,
  PX065_STATUS_BLOCKED,
  PX065_STATUS_READY,
  applyPx065SfxHumanReview,
  buildPx065SfxHumanReviewPack
} from "../../tools/sfx/sfx-human-review-pack.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const fixedNow = () => new Date("2026-07-19T11:15:00.000Z");

test("PX-065 stays blocked when PX-064 has no technical-pass SFX audio", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px065-blocked-"));
  try {
    await writeBlockedTechnicalQualityManifest(tempRoot);
    const result = await buildPx065SfxHumanReviewPack({
      projectRoot: tempRoot,
      outputDir: ".project-evidence/tests/PX-065-sfx-human-review-pack",
      now: fixedNow
    });

    assert.equal(result.status, PX065_STATUS_BLOCKED);
    assert.equal(result.pack.summary.review_item_count, 0);
    assert.equal(result.pack.source.technical_analyzed_audio_count, 0);
    assert.equal(result.pack.boundaries.audio_copied, false);
    assert.equal(result.pack.boundaries.final_quality_claim, false);
    assert.equal(result.pack.boundaries.provider_green, false);
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-065 builds a human-only review pack from PX-064 technical-pass candidates", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px065-ready-"));
  try {
    await writeTechnicalQualityManifest(tempRoot);
    const result = await buildPx065SfxHumanReviewPack({
      projectRoot: tempRoot,
      outputDir: ".project-evidence/tests/PX-065-sfx-human-review-pack",
      now: fixedNow
    });

    assert.equal(result.status, PX065_STATUS_READY);
    assert.equal(result.pack.items.length, 2);
    assert.equal(result.pack.skipped_items.length, 1);
    assert.equal(result.pack.summary.human_nonverbal_count, 1);
    assert.equal(result.pack.manual_gate.ai_may_approve, false);
    assert.equal(result.pack.boundaries.model_generation_not_run_by_this_tool, true);
    assert.equal(result.reviewTemplate.decisions.length, 2);
    assert.ok(result.pack.items.some((item) => item.required_listening_checks.includes("no_real_person_imitation")));

    await stat(resolve(tempRoot, ".project-evidence/tests/PX-065-sfx-human-review-pack/manifest.json"));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-065-sfx-human-review-pack/human-review-template.json"));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-065-sfx-human-review-pack/score-sheet.csv"));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-065-sfx-human-review-pack/README.md"));
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-065 review application rejects AI reviewers and records human source-stage decisions only", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px065-review-"));
  try {
    await writeTechnicalQualityManifest(tempRoot);
    const result = await buildPx065SfxHumanReviewPack({
      projectRoot: tempRoot,
      outputDir: ".project-evidence/tests/PX-065-sfx-human-review-pack",
      now: fixedNow
    });

    assert.throws(
      () =>
        applyPx065SfxHumanReview({
          pack: result.pack,
          reviewer: { kind: "ai", id: "codex" },
          decisions: []
        }),
      (error) => error.code === PX065_REVIEW_ERROR.AI_APPROVAL_BLOCKED
    );

    const scores = {
      overall_sfx_quality_1_to_5: 4,
      clarity_transient_1_to_5: 4,
      timing_fit_1_to_5: 5,
      tail_or_loop_quality_1_to_5: 4,
      timbre_material_match_1_to_5: 4,
      mix_readiness_1_to_5: 4,
      risk_safety_acceptability_1_to_5: 5
    };
    const reviewed = applyPx065SfxHumanReview({
      pack: result.pack,
      reviewer: { kind: "human", id: "manual-reviewer" },
      decisions: [
        {
          item_id: result.pack.items[0].item_id,
          decision: "promote_for_source_asset_intake",
          scores,
          notes: "source-stage fixture accepted for next dry-run"
        }
      ]
    });

    assert.equal(reviewed.status, "human_source_review_recorded");
    assert.equal(reviewed.review_summary.promoted_for_source_asset_intake_count, 1);
    assert.equal(reviewed.review_summary.final_quality_claim, false);
    assert.equal(reviewed.items[0].can_claim_final_quality, false);
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-065 source stays local-only and does not copy audio, run workers, FFmpeg or network calls", async () => {
  const source = await readFile(resolve(root, "tools/sfx/sfx-human-review-pack.mjs"), "utf8");
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(source, /copyFile|from_pretrained|run_acestep_spike/iu);
  assert.match(source, /audio_copied: false/u);
  assert.match(source, /ffmpeg_invoked: false/u);
  assert.match(source, /network_required: false/u);
  assert.match(source, /final_quality_claim: false/u);
});

async function writeTechnicalQualityManifest(tempRoot) {
  const outputPath = resolve(tempRoot, ".project-evidence/tests/PX-064-sfx-technical-quality/manifest.json");
  await mkdir(resolve(outputPath, ".."), { recursive: true });
  await writeFile(
    outputPath,
    JSON.stringify(
      {
        schema_version: 1,
        task: "PX-064",
        status: "px064_sfx_technical_quality_attention_needs_edit_or_regeneration",
        summary: {
          analyzed_audio_count: 3,
          technical_pass_count: 2,
          attention_count: 1,
          final_quality_claim: false,
          provider_green: false
        },
        candidates: [
          technicalCandidate({
            candidateId: "sfx-impact-pass",
            unityEventKey: "sfx.object.crate_drop.01",
            profile: "impact",
            riskFlags: []
          }),
          technicalCandidate({
            candidateId: "sfx-human-pass",
            unityEventKey: "sfx.human.nonverbal_cry_short.01",
            profile: "human_nonverbal",
            riskFlags: ["human_nonverbal_manual_review_required"]
          }),
          technicalCandidate({
            candidateId: "sfx-impact-attention",
            unityEventKey: "sfx.object.metal_drop.01",
            profile: "impact",
            reviewStatus: "technical_attention_needs_edit_or_regeneration",
            riskFlags: ["weak_or_slow_transient_one_shot_proxy"]
          })
        ]
      },
      null,
      2
    ),
    "utf8"
  );
}

async function writeBlockedTechnicalQualityManifest(tempRoot) {
  const outputPath = resolve(tempRoot, ".project-evidence/tests/PX-064-sfx-technical-quality/manifest.json");
  await mkdir(resolve(outputPath, ".."), { recursive: true });
  await writeFile(
    outputPath,
    JSON.stringify(
      {
        schema_version: 1,
        task: "PX-064",
        status: "px064_sfx_technical_quality_attention_needs_edit_or_regeneration",
        summary: {
          analyzed_audio_count: 0,
          technical_pass_count: 0,
          attention_count: 0,
          final_quality_claim: false,
          provider_green: false
        },
        candidates: []
      },
      null,
      2
    ),
    "utf8"
  );
}

function technicalCandidate({ candidateId, unityEventKey, profile, reviewStatus = "technical_screen_pass_needs_human_review", riskFlags }) {
  return {
    audit_item_id: `${candidateId}-px064`,
    candidate_id: candidateId,
    brief_id: `brief-${candidateId}`,
    unity_event_key: unityEventKey,
    display_name: `${unityEventKey} fixture`,
    provider_id: "sfx.modelpack.audio_generation_candidate_v1",
    modelpack_ref: "modelpack://stable-audio-3-small-sfx-fixture",
    family_id: profile === "human_nonverbal" ? "human_nonverbal_voice_sfx" : "object_impact",
    review_profile: profile,
    source_kind: "modelpack_generated_audio",
    output: {
      relative_path: `staging/sfx/${candidateId}.wav`,
      project_path: `.project-evidence/tests/PX-063-sfx-modelpack-batch/${candidateId}.wav`,
      expected_sha256: "4".repeat(64),
      sha256: "4".repeat(64),
      sha256_match: true,
      expected_bytes: 2048,
      bytes: 2048,
      bytes_match: true
    },
    audio: {
      codec: "pcm_s24le",
      sample_rate_hz: 48000,
      channels: 1,
      bits_per_sample: 24,
      frame_count: 24000,
      duration_ms: 500
    },
    technical_metrics: {
      peak_dbfs: -3,
      rms_dbfs: -18,
      crest_factor_db: 15,
      attack_ms: 12,
      tail_rms_dbfs: -48,
      loop_boundary_mismatch_dbfs: -60
    },
    risk_flags: riskFlags,
    review_status: reviewStatus,
    review_boundary: {
      human_listening_required: true,
      high_risk_human_review_required: profile === "human_nonverbal",
      final_quality_claim: false,
      provider_green: false
    }
  };
}
