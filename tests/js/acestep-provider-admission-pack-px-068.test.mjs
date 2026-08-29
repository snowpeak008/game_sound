import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  PX068_STATUS_BLOCKED,
  PX068_STATUS_READY,
  buildPx068AceStepProviderAdmissionPack
} from "../../tools/music/acestep-provider-admission-pack.mjs";
import { loadMusicProviderResultSchema, validateMusicProviderResult } from "../../tools/music/music-provider.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const fixedNow = () => new Date("2026-07-19T13:20:00.000Z");

test("PX-068 admits source-stage ACE-Step source-pack provider route and keeps active generation blocked", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px068-admission-"));
  try {
    await writeSourcePack(tempRoot);
    await writeSourceReview(tempRoot, { accepted: true });
    await writeRuntimeManifest(tempRoot);
    const manifest = await buildPx068AceStepProviderAdmissionPack({
      projectRoot: tempRoot,
      sourcePackPath: ".project-evidence/tests/PX-048-vocal-listening-pack/manifest.json",
      sourceReviewPath: "tools/music/vocal_quality_reviews/px-048-user-source-review.zh.json",
      runtimeManifestPath: "licenses/runtime/acestep-p0-020-runtime.v1.json",
      px049EvidencePath: ".project-evidence/tests/PX-049-acestep-source-pack-provider/manifest.json",
      outputDir: ".project-evidence/tests/PX-068-acestep-provider-admission",
      now: fixedNow
    });

    assert.equal(manifest.status, PX068_STATUS_READY);
    assert.equal(manifest.summary.source_stage_provider_ready, true);
    assert.equal(manifest.summary.active_generation_provider_ready, false);
    assert.equal(manifest.summary.default_generation_provider_still_blocked, true);
    assert.equal(manifest.summary.provider_result_smoke_count, 2);
    assert.equal(manifest.boundaries.model_generation_not_run_by_this_tool, true);
    assert.equal(manifest.boundaries.network_required, false);
    assert.equal(manifest.boundaries.final_quality_claim, false);
    assert.equal(manifest.boundaries.provider_green, false);
    assert.equal(manifest.provider_catalog.ready_source_stage_route_count, 2);
    assert.ok(manifest.source_stage_provider_routes.every((route) => route.output_mode === "source_pack_existing_audio"));

    const catalogPath = resolve(tempRoot, ".project-evidence/tests/PX-068-acestep-provider-admission/provider-catalog.source-stage.json");
    await stat(catalogPath);
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-068-acestep-provider-admission/manifest.json"));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-068-acestep-provider-admission/README.md"));

    const resultPath = resolve(tempRoot, manifest.smoke_results[0].provider_result_path);
    const result = JSON.parse(await readFile(resultPath, "utf8"));
    const schema = await loadMusicProviderResultSchema();
    const validation = validateMusicProviderResult(schema, result);
    assert.equal(validation.valid, true, validation.errors.join("; "));
    assert.equal(result.audio_contract.output_mode, "source_pack_existing_audio");
    assert.equal(result.candidates[0].source_kind, "modelpack_existing_audio");
    assert.equal(result.candidates[0].approval.human_approved, false);
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-068 blocks source-stage route when human source review is not accepted", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px068-blocked-"));
  try {
    await writeSourcePack(tempRoot);
    await writeSourceReview(tempRoot, { accepted: false });
    await writeRuntimeManifest(tempRoot);
    const manifest = await buildPx068AceStepProviderAdmissionPack({
      projectRoot: tempRoot,
      sourcePackPath: ".project-evidence/tests/PX-048-vocal-listening-pack/manifest.json",
      sourceReviewPath: "tools/music/vocal_quality_reviews/px-048-user-source-review.zh.json",
      runtimeManifestPath: "licenses/runtime/acestep-p0-020-runtime.v1.json",
      outputDir: ".project-evidence/tests/PX-068-acestep-provider-admission",
      now: fixedNow
    });

    assert.equal(manifest.status, PX068_STATUS_BLOCKED);
    assert.equal(manifest.summary.source_stage_provider_ready, false);
    assert.equal(manifest.summary.provider_result_smoke_count, 0);
    assert.ok(manifest.source_stage_provider_routes.every((route) => route.code === "MUSIC_PROVIDER_BLOCKED"));
    assert.equal(manifest.boundaries.active_model_inference_run, false);
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-068 source stays local-only and does not spawn workers, FFmpeg or network calls", async () => {
  const source = await readFile(resolve(root, "tools/music/acestep-provider-admission-pack.mjs"), "utf8");
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(source, /run_acestep_spike|run-vocal-quality-pack/iu);
  assert.match(source, /model_generation_not_run_by_this_tool: true/u);
  assert.match(source, /network_required: false/u);
  assert.match(source, /final_quality_claim: false/u);
});

async function writeSourcePack(tempRoot) {
  const outputPath = resolve(tempRoot, ".project-evidence/tests/PX-048-vocal-listening-pack/manifest.json");
  await mkdir(resolve(outputPath, ".."), { recursive: true });
  await writeFile(
    outputPath,
    JSON.stringify(
      {
        schema_version: 1,
        task: "PX-048",
        pack_root: ".project-evidence/tests/PX-048-vocal-listening-pack",
        boundaries: {
          final_quality_claim: false,
          provider_green: false
        },
        items: [
          sourcePackItem({
            itemId: "party-reunion-60s-zh-rank-01",
            trackId: "party-reunion-60s-zh",
            title: "Tonight",
            rank: 1,
            seed: 2026098837,
            sha: "a".repeat(64)
          }),
          sourcePackItem({
            itemId: "party-reunion-60s-zh-rank-02",
            trackId: "party-reunion-60s-zh",
            title: "Tonight",
            rank: 2,
            seed: 2026109502,
            sha: "b".repeat(64)
          }),
          sourcePackItem({
            itemId: "love-after-separation-60s-zh-rank-01",
            trackId: "love-after-separation-60s-zh",
            title: "Rain",
            rank: 1,
            seed: 2026130523,
            sha: "c".repeat(64)
          })
        ]
      },
      null,
      2
    ),
    "utf8"
  );
}

function sourcePackItem({ itemId, trackId, title, rank, seed, sha }) {
  return {
    item_id: itemId,
    track_id: trackId,
    title,
    rank,
    focus: rank === 1 ? "hook_and_groove" : "vocal_clarity",
    seed,
    relative_path: `audio/${itemId}-seed-${seed}.wav`,
    sha256: sha,
    audio: {
      sample_rate_hz: 48000,
      channels: 2,
      frame_count: 2880000,
      duration_seconds: 60,
      codec: "pcm_s24le"
    }
  };
}

async function writeSourceReview(tempRoot, { accepted }) {
  const outputPath = resolve(tempRoot, "tools/music/vocal_quality_reviews/px-048-user-source-review.zh.json");
  await mkdir(resolve(outputPath, ".."), { recursive: true });
  await writeFile(
    outputPath,
    JSON.stringify(
      {
        schema_version: 1,
        task: "PX-048",
        accepted_for_next_development: accepted,
        final_quality_approved: false,
        mg003_passed: false,
        provider_green: false
      },
      null,
      2
    ),
    "utf8"
  );
}

async function writeRuntimeManifest(tempRoot) {
  const outputPath = resolve(tempRoot, "licenses/runtime/acestep-p0-020-runtime.v1.json");
  await mkdir(resolve(outputPath, ".."), { recursive: true });
  await writeFile(
    outputPath,
    JSON.stringify(
      {
        model: {
          repository: "ACE-Step/Ace-Step1.5",
          revision: "19671f406d603126926c1b7e2adc169acbcade22",
          artifacts: [{ name: "model.safetensors" }, { name: "vae.safetensors" }]
        },
        runtime: {
          performance: {
            rtf: 0.2,
            max_cuda_reserved_bytes: 7_200_000_000
          }
        }
      },
      null,
      2
    ),
    "utf8"
  );
}
