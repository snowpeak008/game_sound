import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

const root = resolve(import.meta.dirname, "..", "..");
const identitySchema = JSON.parse(
  await readFile(resolve(root, "schemas/modelpack/timbre-sfx-model-identity.v1.schema.json"), "utf8"),
);
const validateIdentity = new Ajv2020({ allErrors: true, strict: true }).compile(identitySchema);

function identity() {
  return {
    schema_version: "1.0.0",
    model_variant: "medium",
    model_revision: "0123456789abcdef0123456789abcdef01234567",
    runtime_revision: "89abcdef0123456789abcdef0123456789abcdef",
    model_sha256: "a".repeat(64),
    text_encoder_sha256: "b".repeat(64),
  };
}

test("Batch 19 freezes the manifest-bound Stable Audio 3 model identity", () => {
  assert.equal(validateIdentity(identity()), true, JSON.stringify(validateIdentity.errors));
  for (const mutate of [
    value => { delete value.model_variant; },
    value => { value.model_variant = "Medium"; },
    value => { value.model_sha256 = "A".repeat(64); },
    value => { value.text_encoder_sha256 = null; },
    value => { value.runtime_revision = "unsafe revision"; },
    value => { value.future = true; },
  ]) {
    const changed = structuredClone(identity());
    mutate(changed);
    assert.equal(validateIdentity(changed), false, JSON.stringify(changed));
  }
});

test("Batch 19 download helper never accepts credentials or gated terms", async () => {
  const sources = await Promise.all([
    readFile(resolve(root, "tools/sfx/download_stable_audio_3_medium.py"), "utf8"),
    readFile(resolve(root, "tools/sfx/download_stable_audio_3_medium_chunks.py"), "utf8"),
  ]);
  assert.match(sources[0], /stabilityai\/stable-audio-3-medium/u);
  assert.match(sources[0], /terms_accepted_by_ai["']?: False/u);
  for (const source of sources) {
    assert.doesNotMatch(source, /add_argument\([^\n]*(?:token|password|username)/iu);
    assert.doesNotMatch(source, /accept.*terms\s*=\s*True/iu);
  }
});

test("Batch 19 worker binds Medium to the provider-neutral envelope without fallback", async () => {
  const source = await readFile(resolve(root, "workers/sfx/worker.py"), "utf8");
  assert.match(source, /PROVIDER_ENGINE = "sfx_provider"/u);
  assert.match(source, /settings\["model_variant"\] != "medium"/u);
  assert.match(source, /timbre-model-identity\.v1\.json/u);
  assert.match(source, /identity\["model_sha256"\]/u);
  assert.doesNotMatch(source, /requests\.|urllib|http:\/\/|https:\/\//u);
});

test("Batch 19 real smoke is one bounded diagnostic with no qualification side effect", async () => {
  const source = await readFile(resolve(root, "tools/sfx/run_stable_audio_3_medium_smoke.py"), "utf8");
  assert.match(source, /diagnostic_smoke_only_not_qualification/u);
  assert.match(source, /"qualification_granted": False/u);
  assert.match(source, /"verify_model_hashes": True/u);
  assert.match(source, /"official_sfx"/u);
  assert.match(source, /TrackType: SFX/u);
  assert.match(source, /default=8, choices=range\(1, 101\)/u);
  assert.match(source, /default=1\.0/u);
  assert.doesNotMatch(source, /requests\.|urllib|http:\/\/|https:\/\//u);
});
