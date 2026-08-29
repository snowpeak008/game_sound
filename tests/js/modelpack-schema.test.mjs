import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

const root = resolve(import.meta.dirname, "..", "..");
const schema = JSON.parse(await readFile(resolve(root, "schemas/modelpack/modelpack.v1.schema.json"), "utf8"));
const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);

function approvedLicense() {
  return { identifier: "MIT", status: "approved", evidence_path: "LICENSES/rights.txt" };
}

function manifest() {
  const rights = approvedLicense();
  return {
    schema_version: 1,
    pack_id: "fixture.safe-pack",
    version: "1.0.0",
    tasks: ["tts"],
    languages: ["zh-CN", "en-US"],
    source: "offline-fixture:P0-012",
    runtime: {
      kind: "python-3.11-worker",
      version: "3.11.15",
      entrypoint: "runtime/worker.py",
      protocol_version: 1,
    },
    licenses: { code: rights, weights: rights, voices: rights, dependencies: rights, outputs: rights },
    minimum_hardware: { ram_mib: 1024, vram_mib: 0 },
    files: [
      {
        path: "runtime/worker.py",
        sha256: "0".repeat(64),
        size_bytes: 1,
        role: "worker-entrypoint",
      },
    ],
    known_limitations: [],
    security: { network: "none", install_scripts: "forbidden", write_scope: "job-staging-only" },
  };
}

test("ModelPack v1 schema accepts an offline, script-free declaration", () => {
  assert.equal(validate(manifest()), true, JSON.stringify(validate.errors));
});

test("ModelPack v1 schema accepts a generic isolated Python 3.12 runtime kind", () => {
  const candidate = manifest();
  candidate.runtime.kind = "python-3.12-worker";
  candidate.runtime.version = "3.12.10";
  assert.equal(validate(candidate), true, JSON.stringify(validate.errors));
});

test("ModelPack v1 schema blocks unknown license status", () => {
  const candidate = manifest();
  candidate.licenses.weights = { ...candidate.licenses.weights, status: "unknown" };
  assert.equal(validate(candidate), false);
});

test("ModelPack v1 schema blocks traversal and network-enabled declarations", () => {
  const candidate = manifest();
  candidate.files[0].path = "../escape.bin";
  candidate.security.network = "required";
  assert.equal(validate(candidate), false);
});

test("ModelPack v1 schema blocks Windows separators", () => {
  const candidate = manifest();
  candidate.files[0].path = "runtime\\worker.py";
  assert.equal(validate(candidate), false);
});
