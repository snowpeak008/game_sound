import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import { compileProjectDocument } from "../../tools/schema/validate-project-document.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const readJson = async (relativePath) => JSON.parse(await readFile(resolve(root, relativePath), "utf8"));
const schema = await readJson("schemas/project/project-document.v1.schema.json");
const validFixture = await readJson("tests/fixtures/project-document/valid-minimal.json");
const invalidCases = await readJson("tests/fixtures/project-document/invalid-cases.json");
const validate = compileProjectDocument(schema);

function mutate(document, path, value) {
  let cursor = document;
  for (const segment of path.slice(0, -1)) cursor = cursor[segment];
  cursor[path.at(-1)] = value;
}

test("minimal ProjectDocument v1 is valid and uses a single 48 kHz frame clock", () => {
  const result = validate(structuredClone(validFixture));
  assert.deepEqual(result, { valid: true, errors: [] });
  assert.equal(validFixture.audio_settings.sample_rate_hz, 48000);
  assert.equal(validFixture.audio_settings.timeline_unit, "sample_frame");
});

for (const fixture of invalidCases) {
  test(fixture.name, () => {
    const document = structuredClone(validFixture);
    mutate(document, fixture.path, fixture.value);
    const result = validate(document);
    assert.equal(result.valid, false, `Expected rejection for ${fixture.name}`);
    assert.ok(result.errors.length > 0);
  });
}
