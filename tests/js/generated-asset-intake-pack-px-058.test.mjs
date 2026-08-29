import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import { buildPx058GeneratedAssetIntakePack } from "../../tools/reviews/generated-asset-intake-pack.mjs";
import { createProjectDocumentCodec } from "../../tools/project-document/project-document-codec.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const fixedNow = () => new Date("2026-07-19T08:15:00.000Z");

test("PX-058 prepares source-stage generated music assets as a dry-run ProjectDocument", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px058-intake-"));
  try {
    await writeAuditPack(tempRoot);
    const manifest = await buildPx058GeneratedAssetIntakePack({
      projectRoot: tempRoot,
      projectDocumentSchemaPath: resolve(root, "schemas/project/project-document.v1.schema.json"),
      projectFixturePath: resolve(root, "tests/fixtures/project-document/valid-minimal.json"),
      outputDir: ".project-evidence/tests/PX-058-generated-asset-intake",
      now: fixedNow
    });

    assert.equal(manifest.task, "PX-058");
    assert.equal(manifest.status, "px058_generated_asset_intake_dry_run_ready_bundle_blocked");
    assert.equal(manifest.summary.eligible_music_asset_count, 1);
    assert.equal(manifest.summary.blocked_music_item_count, 2);
    assert.equal(manifest.summary.dry_run_project_document_valid, true);
    assert.equal(manifest.summary.unity_bundle_ready, false);
    assert.equal(manifest.planned_assets[0].asset_record.kind, "generated");
    assert.equal(manifest.planned_assets[0].commit_gate.can_write_project_document_now, false);
    assert.ok(manifest.unity_bundle_readiness.blockers.some((item) => item.includes("kind=generated")));
    assert.equal(manifest.boundaries.user_project_modified, false);
    assert.equal(manifest.boundaries.audio_files_copied, false);
    assert.equal(manifest.boundaries.final_quality_claim, false);

    const dryRunPath = resolve(tempRoot, ".project-evidence/tests/PX-058-generated-asset-intake/project-document.dry-run.json");
    await stat(dryRunPath);
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-058-generated-asset-intake/manifest.json"));
    const schema = JSON.parse(await readFile(resolve(root, "schemas/project/project-document.v1.schema.json"), "utf8"));
    const codec = createProjectDocumentCodec(schema);
    const parsed = codec.parse(await readFile(dryRunPath, "utf8"));
    assert.equal(parsed.document.assets[manifest.planned_assets[0].asset_record.asset_id].kind, "generated");
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-058 source does not modify user projects, copy audio, spawn workers or call network APIs", async () => {
  const source = await readFile(resolve(root, "tools/reviews/generated-asset-intake-pack.mjs"), "utf8");
  assert.doesNotMatch(source, /\bcopyFile\b|\brename\b|\brm\b/u);
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.match(source, /dry_run_only: true/u);
  assert.match(source, /user_project_modified: false/u);
  assert.match(source, /final_quality_claim: false/u);
});

async function writeAuditPack(tempRoot) {
  const outputPath = resolve(tempRoot, ".project-evidence/tests/PX-057-audio-quality-audit/manifest.json");
  await mkdir(resolve(outputPath, ".."), { recursive: true });
  await writeFile(
    outputPath,
    JSON.stringify(
      {
        schema_version: 1,
        task: "PX-057",
        status: "px057_audio_quality_audit_ready_partial_sfx_blocked",
        music_items: [
          auditItem({
            id: "px-047-song-ready-rank-1",
            sourceTask: "PX-047",
            sha: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            riskFlags: []
          }),
          auditItem({
            id: "px-051-loop-risk-rank-1",
            sourceTask: "PX-051",
            sha: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            riskFlags: ["loop_proxy_risky_needs_edit"]
          }),
          auditItem({
            id: "px-047-song-risk-rank-2",
            sourceTask: "PX-047",
            sha: "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
            riskFlags: ["postprocess_attention"]
          })
        ],
        sfx_audit: { status: "blocked_no_real_sfx_audio_to_audit", generated_audio_count: 0 }
      },
      null,
      2
    ),
    "utf8"
  );
}

function auditItem({ id, sourceTask, sha, riskFlags }) {
  return {
    audit_item_id: id,
    source_task: sourceTask,
    track_id: id.replace(/-rank-.*/u, ""),
    title: id,
    rank: 1,
    source_audio_path: `.project-evidence/generated/${id}.wav`,
    sha256: sha,
    sha256_match: true,
    audio: {
      sample_rate_hz: 48000,
      channels: 2,
      bits_per_sample: 24,
      frame_count: 48000 * 60
    },
    risk_flags: riskFlags,
    review_boundary: {
      human_listening_required: true,
      final_quality_claim: false
    }
  };
}
