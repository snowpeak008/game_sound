import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  PX075_STATUS_BLOCKED,
  PX075_STATUS_READY_INTERNAL_ONLY,
  buildPx075SourceInternalBaselinePreflight
} from "../../tools/reviews/music-source-internal-baseline-preflight.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const fixedNow = () => new Date("2026-07-19T10:00:00.000Z");

test("PX-075 fails closed on the current source-stage evidence because human music review and real SFX are missing", async () => {
  const outputDir = await mkdtemp(join(tmpdir(), "px075-current-"));
  try {
    const result = await buildPx075SourceInternalBaselinePreflight({
      projectRoot: root,
      outputDir,
      now: fixedNow
    });

    assert.equal(result.status, PX075_STATUS_BLOCKED);
    assert.equal(result.manifest.summary.ready_for_source_internal_baseline, false);
    assert.equal(result.manifest.summary.accepted_internal, false);
    assert.equal(result.manifest.summary.release, false);
    assert.equal(result.manifest.boundaries.git_tag_created, false);
    assert.equal(result.manifest.boundaries.final_quality_claim, false);
    assert.equal(result.manifest.boundaries.provider_green, false);

    const blockerIds = new Set(result.manifest.blockers.map((blocker) => blocker.id));
    assert.ok(blockerIds.has("music_human_review_complete"));
    assert.ok(blockerIds.has("music_source_review_passed"));
    assert.ok(blockerIds.has("sfx_real_audio_generated"));
    assert.ok(blockerIds.has("sfx_reviewed_asset_intake_ready"));
  } finally {
    await rm(outputDir, { recursive: true, force: true });
  }
});

test("PX-075 can pass a complete internal-only fixture while keeping release and provider green false", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px075-ready-"));
  try {
    await writeCompleteFixture(tempRoot);
    const result = await buildPx075SourceInternalBaselinePreflight({
      projectRoot: tempRoot,
      outputDir: ".project-evidence/tests/PX-075-source-internal-baseline-preflight",
      now: fixedNow
    });

    assert.equal(result.status, PX075_STATUS_READY_INTERNAL_ONLY);
    assert.equal(result.manifest.summary.blocking_condition_count, 0);
    assert.equal(result.manifest.summary.ready_for_source_internal_baseline, true);
    assert.equal(result.manifest.summary.accepted_internal, false);
    assert.equal(result.manifest.baseline_scope.release, false);
    assert.equal(result.manifest.baseline_scope.signing, false);
    assert.equal(result.manifest.baseline_scope.public_distribution, false);
    assert.equal(result.manifest.boundaries.git_tag_created, false);
    assert.equal(result.manifest.boundaries.release_material_created, false);
    assert.equal(result.manifest.boundaries.network_required, false);
    assert.equal(result.manifest.summary.final_quality_claim, false);
    assert.equal(result.manifest.summary.provider_green, false);

    await stat(resolve(tempRoot, ".project-evidence/tests/PX-075-source-internal-baseline-preflight/manifest.json"));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-075-source-internal-baseline-preflight/blockers.json"));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-075-source-internal-baseline-preflight/README.md"));
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-075 blocks an otherwise complete fixture when the music review is partial", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px075-partial-"));
  try {
    await writeCompleteFixture(tempRoot, {
      musicReview: {
        review_summary: {
          complete_review_recorded: false,
          source_development_passed: false,
          reviewed_count: 3,
          pending_count: 3
        }
      }
    });
    const result = await buildPx075SourceInternalBaselinePreflight({
      projectRoot: tempRoot,
      outputDir: ".project-evidence/tests/PX-075-source-internal-baseline-preflight",
      now: fixedNow
    });

    assert.equal(result.status, PX075_STATUS_BLOCKED);
    const blockerIds = new Set(result.manifest.blockers.map((blocker) => blocker.id));
    assert.ok(blockerIds.has("music_human_review_complete"));
    assert.ok(blockerIds.has("music_source_review_passed"));
    assert.equal(result.manifest.summary.release, false);
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-075 source remains preflight-only and does not run models, FFmpeg, network, git tag or release commands", async () => {
  const source = await readFile(resolve(root, "tools/reviews/music-source-internal-baseline-preflight.mjs"), "utf8");
  assert.doesNotMatch(source, /\bspawn\s*\(|\bexecFile\s*\(|\bexec\s*\(|node:child_process/iu);
  assert.doesNotMatch(source, /\b(ffmpeg|ffprobe)\.exe\b|["']ffmpeg["']|["']ffprobe["']/iu);
  assert.doesNotMatch(source, /https?:|fetch\s*\(|XMLHttpRequest/iu);
  assert.doesNotMatch(source, /\bcopyFile\b|from_pretrained|run_acestep_spike/iu);
  assert.doesNotMatch(source, /release_candidate:\s*true|publishable:\s*true/iu);
  assert.match(source, /git_tag_created: false/u);
  assert.match(source, /network_required: false/u);
  assert.match(source, /final_quality_claim: false/u);
});

async function writeCompleteFixture(tempRoot, overrides = {}) {
  const docs = {
    ".project-evidence/tests/PX-073-music-representative-quality-pack/manifest.json": {
      schema_version: 1,
      task: "PX-073",
      status: "px073_music_representative_quality_pack_ready_sfx_pending_review",
      summary: {
        music_representative_pack_ready: true,
        selected_music_count: 6,
        sfx_generated_audio_count: 5,
        final_quality_claim: false,
        provider_green: false
      }
    },
    ".project-evidence/tests/PX-074-music-listening-review-recorder/manifest.json": {
      schema_version: 1,
      task: "PX-074",
      status: "px074_human_music_source_review_passed_sfx_blocked",
      review_summary: {
        complete_review_recorded: true,
        source_development_passed: true,
        reviewed_count: 6,
        pending_count: 0,
        final_quality_claim: false,
        provider_green: false
      }
    },
    ".project-evidence/tests/PX-056-sfx-modelpack-batch/manifest.json": {
      schema_version: 1,
      task: "PX-056",
      status: "px056_sfx_modelpack_batch_generated",
      summary: {
        generated_audio_count: 5,
        final_quality_claim: false,
        provider_green: false
      }
    },
    ".project-evidence/tests/PX-064-sfx-technical-quality/manifest.json": {
      schema_version: 1,
      task: "PX-064",
      status: "px064_sfx_technical_quality_ready_needs_human_review",
      summary: {
        technical_pass_count: 5,
        final_quality_claim: false,
        provider_green: false
      }
    },
    ".project-evidence/tests/PX-065-sfx-human-review-pack/manifest.json": {
      schema_version: 1,
      task: "PX-065",
      status: "human_source_review_recorded",
      review_summary: {
        promoted_for_source_asset_intake_count: 5,
        final_quality_claim: false,
        provider_green: false
      }
    },
    ".project-evidence/tests/PX-067-sfx-reviewed-asset-intake/manifest.json": {
      schema_version: 1,
      task: "PX-067",
      status: "px067_sfx_reviewed_asset_intake_dry_run_ready_bundle_blocked",
      summary: {
        promoted_sfx_asset_count: 5,
        final_quality_claim: false,
        provider_green: false
      }
    },
    ".project-evidence/tests/PX-060-repaired-music-asset-intake/manifest.json": {
      schema_version: 1,
      task: "PX-060",
      status: "px060_repaired_music_asset_intake_dry_run_ready_bundle_blocked",
      summary: {
        total_music_asset_count: 8,
        final_quality_claim: false,
        provider_green: false
      }
    },
    ".project-evidence/tests/PX-070-acestep-generation-recovery/manifest.json": {
      schema_version: 1,
      task: "PX-070",
      status: "px070_acestep_generation_recovery_matrix_ready",
      summary: {
        ready_candidate_count: 64,
        final_quality_claim: false,
        provider_green: false
      }
    },
    ".project-evidence/tests/PX-071-acestep-lyrics-encoding/manifest.json": {
      schema_version: 1,
      task: "PX-071",
      status: "px071_acestep_lyrics_encoding_hardened_input_intact_legacy_log_warnings",
      summary: {
        input_integrity_failure_count: 0,
        final_quality_claim: false,
        provider_green: false
      }
    }
  };

  if (overrides.musicReview) {
    docs[".project-evidence/tests/PX-074-music-listening-review-recorder/manifest.json"] = {
      ...docs[".project-evidence/tests/PX-074-music-listening-review-recorder/manifest.json"],
      ...overrides.musicReview
    };
  }

  for (const [path, value] of Object.entries(docs)) {
    await writeJson(resolve(tempRoot, path), value);
  }
}

async function writeJson(path, value) {
  await mkdir(resolve(path, ".."), { recursive: true });
  await writeFile(path, JSON.stringify(value, null, 2) + "\n", "utf8");
}
