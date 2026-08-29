import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import { createProjectDocumentCodec } from "../../tools/project-document/project-document-codec.mjs";
import { buildPx060RepairedMusicAssetIntakePack } from "../../tools/reviews/repaired-music-asset-intake-pack.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const fixedNow = () => new Date("2026-07-19T09:05:00.000Z");

test("PX-060 carries forward vocal assets and adds repaired instrumental loop assets", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px060-repaired-intake-"));
  try {
    await writePx058Intake(tempRoot);
    await writePx059Repair(tempRoot);
    const manifest = await buildPx060RepairedMusicAssetIntakePack({
      projectRoot: tempRoot,
      projectDocumentSchemaPath: resolve(root, "schemas/project/project-document.v1.schema.json"),
      projectFixturePath: resolve(root, "tests/fixtures/project-document/valid-minimal.json"),
      outputDir: ".project-evidence/tests/PX-060-repaired-music-asset-intake",
      now: fixedNow
    });

    assert.equal(manifest.task, "PX-060");
    assert.equal(manifest.status, "px060_repaired_music_asset_intake_dry_run_ready_bundle_blocked");
    assert.equal(manifest.summary.carried_forward_vocal_asset_count, 1);
    assert.equal(manifest.summary.repaired_instrumental_asset_count, 1);
    assert.equal(manifest.summary.total_music_asset_count, 2);
    assert.equal(manifest.summary.blocked_repair_item_count, 1);
    assert.equal(manifest.summary.dry_run_project_document_valid, true);
    assert.equal(manifest.summary.unity_bundle_ready, false);
    assert.equal(manifest.planned_assets.some((asset) => asset.intake_source === "px058_vocal_asset_intake"), true);
    const repaired = manifest.planned_assets.find((asset) => asset.intake_source === "px059_instrumental_loop_repair");
    assert.ok(repaired);
    assert.equal(repaired.asset_record.kind, "generated");
    assert.equal(repaired.asset_record.media_sha256, "b".repeat(64));
    assert.equal(repaired.repair_evidence.wrapped_crossfade_boundary, "loop_boundary_crossfade_ok_needs_listening");
    assert.equal(repaired.commit_gate.can_write_project_document_now, false);
    assert.equal(manifest.boundaries.user_project_modified, false);
    assert.equal(manifest.boundaries.audio_files_copied, false);
    assert.equal(manifest.boundaries.final_quality_claim, false);

    const dryRunPath = resolve(tempRoot, ".project-evidence/tests/PX-060-repaired-music-asset-intake/project-document.dry-run.json");
    await stat(dryRunPath);
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-060-repaired-music-asset-intake/manifest.json"));
    const schema = JSON.parse(await readFile(resolve(root, "schemas/project/project-document.v1.schema.json"), "utf8"));
    const codec = createProjectDocumentCodec(schema);
    const parsed = codec.parse(await readFile(dryRunPath, "utf8"));
    assert.equal(Object.keys(parsed.document.assets).length >= 2, true);
    assert.equal(parsed.document.assets[repaired.asset_record.asset_id].media_sha256, "b".repeat(64));
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-060 source does not modify projects, copy audio, spawn workers or call network APIs", async () => {
  const source = await readFile(resolve(root, "tools/reviews/repaired-music-asset-intake-pack.mjs"), "utf8");
  assert.doesNotMatch(source, /\bcopyFile\b|\brename\b|\brm\b/u);
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.match(source, /dry_run_only: true/u);
  assert.match(source, /user_project_modified: false/u);
  assert.match(source, /final_quality_claim: false/u);
});

async function writePx058Intake(tempRoot) {
  const outputPath = resolve(tempRoot, ".project-evidence/tests/PX-058-generated-asset-intake/manifest.json");
  await mkdir(resolve(outputPath, ".."), { recursive: true });
  await writeFile(
    outputPath,
    JSON.stringify(
      {
        schema_version: 1,
        task: "PX-058",
        status: "px058_generated_asset_intake_dry_run_ready_bundle_blocked",
        planned_assets: [
          {
            intake_id: "px058-vocal-ready",
            source_audit_item_id: "px-047-vocal-ready-rank-1",
            source_audio_path: ".project-evidence/generated/vocal.wav",
            title: "Vocal Ready",
            asset_record: {
              asset_id: "11111111-1111-4111-8111-111111111111",
              kind: "generated",
              relative_path: "assets/generated/source-stage/music/vocal-ready.wav",
              media_sha256: "a".repeat(64),
              rights_record_id: "22222222-2222-4222-8222-222222222222",
              sample_rate_hz: 48000,
              channels: 2,
              frame_count: 48000
            },
            rights_record_draft: {
              rights_record_id: "22222222-2222-4222-8222-222222222222",
              status: "source_stage_candidate_only_not_release_approved",
              basis: "test"
            },
            bundle_file_draft: {
              asset_id: "11111111-1111-4111-8111-111111111111",
              role: "music_loop",
              unity_event_key: "bgm.vocal_ready.01",
              relative_path: "Audio/BGM/vocal-ready.wav",
              sha256: "a".repeat(64),
              audio: { codec: "pcm_s24le", sample_rate_hz: 48000, channels: 2, frame_count: 48000 },
              rights_record_id: "22222222-2222-4222-8222-222222222222"
            },
            commit_gate: {
              can_write_project_document_now: false,
              required_before_commit: ["human_final_quality_review"],
              final_quality_claim: false
            }
          }
        ]
      },
      null,
      2
    ),
    "utf8"
  );
}

async function writePx059Repair(tempRoot) {
  const outputPath = resolve(tempRoot, ".project-evidence/tests/PX-059-instrumental-loop-repair/manifest.json");
  await mkdir(resolve(outputPath, ".."), { recursive: true });
  await writeFile(
    outputPath,
    JSON.stringify(
      {
        schema_version: 1,
        task: "PX-059",
        status: "px059_instrumental_loop_repair_pack_ready_needs_listening",
        items: [
          repairItem({
            itemId: "px-051-loop-ready-rank-1",
            sha: "b".repeat(64),
            proxy: "machine_loop_proxy_ok_needs_listening",
            boundary: "loop_boundary_crossfade_ok_needs_listening"
          }),
          repairItem({
            itemId: "px-051-loop-blocked-rank-2",
            sha: "c".repeat(64),
            proxy: "machine_loop_proxy_risky_needs_edit",
            boundary: "loop_boundary_crossfade_attention_needs_listening"
          })
        ]
      },
      null,
      2
    ),
    "utf8"
  );
}

function repairItem({ itemId, sha, proxy, boundary }) {
  return {
    item_id: itemId,
    source_task: "PX-051",
    track_id: itemId.replace(/-rank-.*/u, ""),
    title: itemId,
    rank: 1,
    preset_id: `${itemId}-preset`,
    focus: "instrumental_bgm",
    seed: 123,
    output_audio_path: `.project-evidence/tests/PX-059/audio/${itemId}/loop-repaired-24bit.wav`,
    output_sha256: "d".repeat(64),
    listening_audio_path: `.project-evidence/tests/PX-059/audio/${itemId}/loop-wrapped-crossfade-listening-24bit.wav`,
    listening_sha256: sha,
    listening_audio: {
      sample_rate_hz: 48000,
      channels: 2,
      bits_per_sample: 24,
      frame_count: 48000,
      duration_seconds: 1,
      codec: "pcm_s24le"
    },
    repaired_loop_metrics: { classification: proxy },
    wrapped_crossfade_metrics: { classification: boundary },
    quality_gate: {
      human_listening_required: true,
      final_quality_claim: false,
      provider_green: false
    }
  };
}
