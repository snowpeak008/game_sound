import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import { buildPx093AceStepModelPackIntake, runAceStepModelPackIntake } from "../../tools/music/acestep-modelpack-intake.mjs";
import { sha256Canonical } from "../../tools/jobs/generation-job-ledger.mjs";

const root = resolve(import.meta.dirname, "..", "..");

test("PX-093 creates separate LM/base human-only intake templates and keeps both missing packs blocked", async () => {
  const output = await mkdtemp(join(tmpdir(), "px093-intake-"));
  try {
    const result = await buildPx093AceStepModelPackIntake({ projectRoot: root, outputDir: output });
    assert.equal(result.manifest.status, "px093_lm_base_modelpack_intake_blocked_missing_local_modelpacks");
    assert.deepEqual(result.intakes.map((item) => item.status), ["blocked_missing_local_modelpack", "blocked_missing_local_modelpack"]);
    const source = await readFile(resolve(root, "tools/music/acestep-modelpack-intake.mjs"), "utf8");
    assert.doesNotMatch(source, /https?:|fetch\s*\(|node:child_process|from_pretrained/iu);
  } finally { await rm(output, { recursive: true, force: true }); }
});

test("PX-093 intake closes hashes and requires an actual human license receipt independently for each pack", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px093-closure-"));
  try {
    await mkdir(resolve(tempRoot, "offline-cache/models/ACE-Step1.5/19671f406d603126926c1b7e2adc169acbcade22/acestep-5Hz-lm-0.6B"), { recursive: true });
    const manifest = { model_pack: "lm_0_6b", revision: "local", bytes: 9, sha256: "a".repeat(64), files: [{ path: "model.safetensors", bytes: 9, sha256: "b".repeat(64) }], closure_sha256: null };
    manifest.closure_sha256 = sha256Canonical(manifest);
    const blockedReceipt = await runAceStepModelPackIntake({ projectRoot: tempRoot, modelPack: "lm_0_6b", evidence: { modelpack_manifest: manifest, sbom: { sha256: "c".repeat(64) }, dependency_lock: { sha256: "d".repeat(64) }, runtime: { version: "1" }, runner: { version: "1" } } });
    assert.equal(blockedReceipt.status, "blocked_missing_license_receipt");
    const tampered = { ...manifest, closure_sha256: "0".repeat(64) };
    const blockedHash = await runAceStepModelPackIntake({ projectRoot: tempRoot, modelPack: "lm_0_6b", evidence: { modelpack_manifest: tampered } });
    assert.equal(blockedHash.status, "blocked_hash_closure");
  } finally { await rm(tempRoot, { recursive: true, force: true }); }
});
