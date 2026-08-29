import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import { createProjectDocumentCodec } from "../../tools/project-document/project-document-codec.mjs";
import {
  PX067_STATUS_BLOCKED,
  PX067_STATUS_READY,
  buildPx067SfxReviewedAssetIntakePack
} from "../../tools/reviews/sfx-reviewed-asset-intake-pack.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const fixedNow = () => new Date("2026-07-19T12:10:00.000Z");

test("PX-067 stays blocked when PX-065 has no human-promoted SFX item", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px067-blocked-"));
  try {
    await writeBlockedPx065ReviewPack(tempRoot);
    const manifest = await buildPx067SfxReviewedAssetIntakePack({
      projectRoot: tempRoot,
      projectDocumentSchemaPath: resolve(root, "schemas/project/project-document.v1.schema.json"),
      projectFixturePath: resolve(root, "tests/fixtures/project-document/valid-minimal.json"),
      outputDir: ".project-evidence/tests/PX-067-sfx-reviewed-asset-intake",
      now: fixedNow
    });

    assert.equal(manifest.status, PX067_STATUS_BLOCKED);
    assert.equal(manifest.summary.promoted_sfx_asset_count, 0);
    assert.equal(manifest.summary.dry_run_project_document_valid, true);
    assert.equal(manifest.boundaries.user_project_modified, false);
    assert.equal(manifest.boundaries.audio_files_copied, false);
    assert.equal(manifest.boundaries.network_required, false);
    assert.equal(manifest.boundaries.final_quality_claim, false);
    assert.equal(manifest.boundaries.provider_green, false);
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-067 plans ProjectDocument SFX assets only from human-promoted PX-065 items", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px067-ready-"));
  try {
    await writePx065ReviewPack(tempRoot);
    const manifest = await buildPx067SfxReviewedAssetIntakePack({
      projectRoot: tempRoot,
      projectDocumentSchemaPath: resolve(root, "schemas/project/project-document.v1.schema.json"),
      projectFixturePath: resolve(root, "tests/fixtures/project-document/valid-minimal.json"),
      outputDir: ".project-evidence/tests/PX-067-sfx-reviewed-asset-intake",
      now: fixedNow
    });

    assert.equal(manifest.task, "PX-067");
    assert.equal(manifest.status, PX067_STATUS_READY);
    assert.equal(manifest.summary.promoted_sfx_asset_count, 1);
    assert.equal(manifest.summary.blocked_review_item_count, 2);
    assert.equal(manifest.summary.unity_bundle_ready, false);
    assert.equal(manifest.export_profile.content_kind, "sfx");
    assert.equal(manifest.selection_policy.require_reviewer_kind, "human");
    assert.equal(manifest.boundaries.model_generation_not_run_by_this_tool, true);
    assert.equal(manifest.boundaries.audio_files_copied, false);

    const planned = manifest.planned_assets[0];
    assert.equal(planned.intake_source, "px065_sfx_human_source_review");
    assert.equal(planned.asset_record.kind, "generated");
    assert.equal(planned.asset_record.sample_rate_hz, 48000);
    assert.equal(planned.asset_record.media_sha256, "a".repeat(64));
    assert.equal(planned.bundle_file_draft.role, "sfx_one_shot");
    assert.equal(planned.review_evidence.reviewer_kind, "human");
    assert.equal(planned.review_evidence.decision, "promote_for_source_asset_intake");
    assert.equal(planned.review_evidence.final_quality_claim, false);
    assert.equal(planned.commit_gate.can_write_project_document_now, false);
    assert.equal(planned.commit_gate.source_stage_human_review_recorded, true);
    assert.equal(planned.commit_gate.final_quality_claim, false);

    const dryRunPath = resolve(tempRoot, ".project-evidence/tests/PX-067-sfx-reviewed-asset-intake/project-document.dry-run.json");
    await stat(dryRunPath);
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-067-sfx-reviewed-asset-intake/manifest.json"));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-067-sfx-reviewed-asset-intake/README.md"));

    const schema = JSON.parse(await readFile(resolve(root, "schemas/project/project-document.v1.schema.json"), "utf8"));
    const codec = createProjectDocumentCodec(schema);
    const parsed = codec.parse(await readFile(dryRunPath, "utf8"));
    assert.equal(parsed.document.assets[planned.asset_record.asset_id].media_sha256, "a".repeat(64));
    assert.equal(parsed.document.extensions["timbre.px067"].source_stage_human_review_recorded, true);
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-067 source stays dry-run local-only and does not copy audio, spawn workers or call network APIs", async () => {
  const source = await readFile(resolve(root, "tools/reviews/sfx-reviewed-asset-intake-pack.mjs"), "utf8");
  assert.doesNotMatch(source, /\bcopyFile\b|\brename\b|\brm\b/u);
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.match(source, /dry_run_only: true/u);
  assert.match(source, /user_project_modified: false/u);
  assert.match(source, /audio_files_copied: false/u);
  assert.match(source, /network_required: false/u);
  assert.match(source, /final_quality_claim: false/u);
});

async function writePx065ReviewPack(tempRoot) {
  const outputPath = resolve(tempRoot, ".project-evidence/tests/PX-065-sfx-human-review-pack/manifest.json");
  await mkdir(resolve(outputPath, ".."), { recursive: true });
  await writeFile(
    outputPath,
    JSON.stringify(
      {
        schema_version: 1,
        task: "PX-065",
        status: "human_source_review_recorded",
        generated_at: "2026-07-19T12:00:00.000Z",
        summary: {
          review_item_count: 3,
          skipped_item_count: 0,
          final_quality_claim: false,
          provider_green: false
        },
        review_summary: {
          reviewed_count: 2,
          promoted_for_source_asset_intake_count: 1,
          failed_or_rejected_count: 1,
          final_quality_claim: false,
          provider_green: false
        },
        items: [
          reviewedItem({
            itemId: "01-sfx-crate-drop",
            candidateId: "sfx-crate-drop",
            eventKey: "sfx.object.crate_drop.01",
            sha: "a".repeat(64),
            decision: "promote_for_source_asset_intake",
            reviewState: "passed_human_source_review"
          }),
          reviewedItem({
            itemId: "02-sfx-aircon-loop",
            candidateId: "sfx-aircon-loop",
            eventKey: "sfx.ambience.aircon_loop.01",
            sha: "b".repeat(64),
            profile: "loop_ambience",
            decision: "needs_regeneration_or_edit",
            reviewState: "failed_needs_iteration"
          }),
          {
            ...reviewedItem({
              itemId: "03-sfx-human-cry",
              candidateId: "sfx-human-cry",
              eventKey: "sfx.human.nonverbal_cry_short.01",
              sha: "c".repeat(64),
              profile: "human_nonverbal",
              decision: "promote_for_source_asset_intake",
              reviewState: "passed_human_source_review"
            }),
            review: { reviewer: { kind: "ai", id: "codex" }, decision: "promote_for_source_asset_intake" }
          }
        ],
        boundaries: {
          audio_copied: false,
          final_quality_claim: false,
          provider_green: false
        }
      },
      null,
      2
    ),
    "utf8"
  );
}

async function writeBlockedPx065ReviewPack(tempRoot) {
  const outputPath = resolve(tempRoot, ".project-evidence/tests/PX-065-sfx-human-review-pack/manifest.json");
  await mkdir(resolve(outputPath, ".."), { recursive: true });
  await writeFile(
    outputPath,
    JSON.stringify(
      {
        schema_version: 1,
        task: "PX-065",
        status: "human_source_review_recorded",
        generated_at: "2026-07-19T12:00:00.000Z",
        summary: {
          review_item_count: 0,
          skipped_item_count: 0,
          final_quality_claim: false,
          provider_green: false
        },
        review_summary: {
          reviewed_count: 0,
          promoted_for_source_asset_intake_count: 0,
          failed_or_rejected_count: 0,
          final_quality_claim: false,
          provider_green: false
        },
        items: [],
        boundaries: {
          audio_copied: false,
          final_quality_claim: false,
          provider_green: false
        }
      },
      null,
      2
    ),
    "utf8"
  );
}

function reviewedItem({
  itemId,
  candidateId,
  eventKey,
  sha,
  profile = "impact",
  decision,
  reviewState,
  reviewerKind = "human"
}) {
  return {
    item_id: itemId,
    candidate_id: candidateId,
    brief_id: `brief-${candidateId}`,
    unity_event_key: eventKey,
    display_name: `${eventKey} fixture`,
    provider_id: "sfx.modelpack.audio_generation_candidate_v1",
    modelpack_ref: "modelpack://stable-audio-3-small-sfx-fixture",
    family_id: profile === "human_nonverbal" ? "human_nonverbal_voice_sfx" : "object_impact",
    review_profile: profile,
    source_audio_path: `.project-evidence/tests/PX-063-sfx-modelpack-batch/${candidateId}.wav`,
    relative_path: `.project-evidence/tests/PX-063-sfx-modelpack-batch/${candidateId}.wav`,
    sha256: sha,
    expected_sha256_match: true,
    audio: {
      codec: "pcm_s24le",
      sample_rate_hz: 48000,
      channels: 1,
      bits_per_sample: 24,
      frame_count: 24000,
      duration_ms: 500
    },
    inherited_risk_flags: profile === "human_nonverbal" ? ["human_nonverbal_manual_review_required"] : [],
    review_state: reviewState,
    human_review_required: true,
    can_claim_final_quality: false,
    review: {
      reviewer: { kind: reviewerKind, id: "manual-reviewer" },
      decision,
      reviewed_at: "2026-07-19T12:00:00.000Z",
      scores: {
        overall_sfx_quality_1_to_5: 4,
        clarity_transient_1_to_5: 4,
        timing_fit_1_to_5: 4,
        tail_or_loop_quality_1_to_5: 4,
        timbre_material_match_1_to_5: 4,
        mix_readiness_1_to_5: 4,
        risk_safety_acceptability_1_to_5: 4
      },
      notes: "source-stage fixture note"
    }
  };
}
