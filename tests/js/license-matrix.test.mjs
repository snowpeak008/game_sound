import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import { validateLicenseMatrix } from "../../tools/licenses/validate-license-matrix.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const readJson = async (path) => JSON.parse(await readFile(resolve(root, path), "utf8"));
const schema = await readJson("schemas/licenses/component-license-matrix.v1.schema.json");
const matrix = await readJson("licenses/candidates/license-matrix.v1.json");

test("commercial candidate matrix remains a metadata-only audit snapshot", () => {
  assert.deepEqual(validateLicenseMatrix(schema, matrix), { valid: true, errors: [] });
  assert.equal(matrix.model_bytes_downloaded, 0);
  assert.ok(matrix.candidates.every((candidate) => Object.keys(candidate.lanes).length === 5));
  const planner = matrix.candidates.find((candidate) => candidate.candidate_id === "qwen3-4b-instruct-2507-q4-k-m");
  assert.equal(planner.revision, "cdbee75f17c01a7cc42f958dc650907174af0554");
  assert.equal(planner.decision, "approved_for_spike");
  assert.equal(planner.download_authorized, true);
});

test("gated models cannot be authorized before MG-002", () => {
  const invalid = structuredClone(matrix);
  const gated = invalid.candidates.find((candidate) => candidate.gated);
  gated.download_authorized = true;
  const result = validateLicenseMatrix(schema, invalid);
  assert.equal(result.valid, false);
  assert.ok(result.errors.some((error) => error.includes("gated-download policy")));
});

test("blocked lanes prevent an approved-for-spike decision", () => {
  const invalid = structuredClone(matrix);
  const blocked = invalid.candidates.find((candidate) => Object.values(candidate.lanes).some((lane) => lane.status === "blocked"));
  blocked.decision = "approved_for_spike";
  blocked.blockers = [];
  const result = validateLicenseMatrix(schema, invalid);
  assert.equal(result.valid, false);
});
