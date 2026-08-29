import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  PX076_STATUS_DRAFT_BLOCKED,
  PX076_STATUS_DRAFT_READY,
  PX076_STATUS_TEMPLATE_READY,
  buildPx076SfxModelpackIntakeKit
} from "../../tools/sfx/sfx-modelpack-intake-kit.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const fixedNow = () => new Date("2026-07-19T11:15:00.000Z");

test("PX-076 creates a template-only intake kit without a local source directory", async () => {
  const outputDir = await mkdtemp(join(tmpdir(), "px076-template-"));
  try {
    const result = await buildPx076SfxModelpackIntakeKit({
      projectRoot: root,
      outputDir,
      sourceDir: null,
      now: fixedNow
    });

    assert.equal(result.status, PX076_STATUS_TEMPLATE_READY);
    assert.equal(result.manifest.summary.source_file_count, 0);
    assert.equal(result.manifest.summary.ready_for_px061_file_preflight, false);
    assert.equal(result.manifest.boundaries.modelpack_installed, false);
    assert.equal(result.manifest.boundaries.terms_accepted_by_ai, false);
    assert.equal(result.manifest.boundaries.network_required, false);
    assert.equal(result.manifest.boundaries.generated_audio_count, 0);
    assert.equal(result.manifest.draft_outputs.modelpack_draft_path, null);

    await stat(resolve(outputDir, "drafts/modelpack.template.json"));
    await stat(resolve(outputDir, "drafts/mg002-acceptance-template.json"));
    await stat(resolve(outputDir, "manifest.json"));
    await stat(resolve(outputDir, "README.md"));
  } finally {
    await rm(outputDir, { recursive: true, force: true });
  }
});

test("PX-076 scans a local SFX source directory and emits a schema-valid draft without installing it", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px076-ready-"));
  try {
    const sourceDir = await writeFixtureSfxSource(tempRoot);
    const outputDir = join(tempRoot, "px076");
    const result = await buildPx076SfxModelpackIntakeKit({
      projectRoot: root,
      outputDir,
      sourceDir,
      packVersion: "2026.07.fixture",
      now: fixedNow
    });

    assert.equal(result.status, PX076_STATUS_DRAFT_READY);
    assert.equal(result.manifest.summary.modelpack_draft_schema_valid, true);
    assert.equal(result.manifest.summary.required_roles_present, true);
    assert.equal(result.manifest.summary.runtime_entrypoint_detected, true);
    assert.equal(result.manifest.summary.license_evidence_detected, true);
    assert.equal(result.manifest.summary.ready_for_px061_file_preflight, true);
    assert.equal(result.manifest.intake.mg002_acceptance_required, true);
    assert.equal(result.manifest.boundaries.modelpack_json_written_to_source, false);
    assert.equal(result.manifest.boundaries.modelpack_installed, false);
    assert.equal(result.manifest.boundaries.active_model_inference_run, false);

    const draft = JSON.parse(await readFile(resolve(outputDir, "drafts/modelpack.draft.json"), "utf8"));
    assert.equal(draft.pack_id, "stable-audio-3-small-sfx");
    assert.equal(draft.version, "2026.07.fixture");
    assert.equal(draft.runtime.entrypoint, "runtime/worker.py");
    assert.ok(draft.files.some((file) => file.path === "runtime/worker.py" && file.role === "worker-entrypoint"));
    assert.ok(draft.files.some((file) => file.path === "models/small-sfx.fixture.safetensors" && file.role === "model"));
    assert.ok(draft.files.some((file) => file.path === "LICENSES/rights.txt" && file.role === "license"));

    const inventory = await readFile(resolve(outputDir, "file-inventory.csv"), "utf8");
    assert.match(inventory, /runtime\/worker\.py,worker-entrypoint,/u);
    assert.match(inventory, /models\/small-sfx\.fixture\.safetensors,model,/u);
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-076 keeps a source draft blocked when required roles and executable safety are not satisfied", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px076-blocked-"));
  try {
    const sourceDir = join(tempRoot, "bad-source");
    await mkdir(sourceDir, { recursive: true });
    await writeFile(join(sourceDir, "readme.txt"), "no model or worker here\n", "utf8");
    await writeFile(join(sourceDir, "helper.exe"), "not allowed\n", "utf8");

    const result = await buildPx076SfxModelpackIntakeKit({
      projectRoot: root,
      outputDir: join(tempRoot, "px076"),
      sourceDir,
      packVersion: "2026.07.bad",
      now: fixedNow
    });

    assert.equal(result.status, PX076_STATUS_DRAFT_BLOCKED);
    assert.equal(result.manifest.summary.ready_for_px061_file_preflight, false);
    assert.equal(result.manifest.summary.required_roles_present, false);
    assert.ok(result.manifest.intake.draft_manifest.blocked_reasons.includes("missing_required_file_role:worker-entrypoint"));
    assert.ok(result.manifest.intake.draft_manifest.blocked_reasons.includes("missing_required_file_role:model"));
    assert.ok(result.manifest.intake.draft_manifest.blocked_reasons.includes("missing_required_file_role:license"));
    assert.ok(result.manifest.intake.draft_manifest.blocked_reasons.includes("unexpected_executable_like_file_present"));
    assert.equal(result.manifest.boundaries.modelpack_installed, false);
    assert.equal(result.manifest.boundaries.network_required, false);
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-076 source is local draft only and does not install, spawn, download, run inference or accept terms", async () => {
  const source = await readFile(resolve(root, "tools/sfx/sfx-modelpack-intake-kit.mjs"), "utf8");
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(source, /from_pretrained/iu);
  assert.doesNotMatch(source, /installModelPackFromDirectory/u);
  assert.match(source, /modelpack_installed: false/u);
  assert.match(source, /terms_accepted_by_ai: false/u);
  assert.match(source, /network_required: false/u);
  assert.match(source, /active_model_inference_run: false/u);
});

async function writeFixtureSfxSource(baseDir) {
  const sourceDir = join(baseDir, "source-pack");
  await mkdir(join(sourceDir, "runtime"), { recursive: true });
  await mkdir(join(sourceDir, "models"), { recursive: true });
  await mkdir(join(sourceDir, "LICENSES"), { recursive: true });

  const worker = "print('stable audio 3 small sfx worker fixture')\n";
  const model = "fixture safetensors bytes\n";
  const rights = "fixture rights and terms evidence\n";
  const config = JSON.stringify({ model_type: "stable-audio-3-small-sfx-fixture" }, null, 2);

  await writeFile(join(sourceDir, "runtime", "worker.py"), worker, "utf8");
  await writeFile(join(sourceDir, "models", "small-sfx.fixture.safetensors"), model, "utf8");
  await writeFile(join(sourceDir, "models", "config.json"), config, "utf8");
  await writeFile(join(sourceDir, "LICENSES", "rights.txt"), rights, "utf8");

  assert.equal(sha256Text(worker).length, 64);
  return sourceDir;
}

function sha256Text(value) {
  return createHash("sha256").update(value, "utf8").digest("hex");
}
