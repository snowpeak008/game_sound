import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import {
  createProjectDocumentCodec,
  PROJECT_DOCUMENT_CODEC_ERROR,
  ProjectDocumentCodecError,
} from "../../tools/project-document/project-document-codec.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const readJson = async (relativePath) => JSON.parse(await readFile(resolve(root, relativePath), "utf8"));
const schema = await readJson("schemas/project/project-document.v1.schema.json");
const validFixture = await readJson("tests/fixtures/project-document/valid-minimal.json");
const codec = createProjectDocumentCodec(schema);

function reverseObjectKeys(value) {
  if (Array.isArray(value)) return value.map(reverseObjectKeys);
  if (typeof value !== "object" || value === null) return value;
  return Object.fromEntries(Object.entries(value).reverse().map(([key, nested]) => [key, reverseObjectKeys(nested)]));
}

test("P1-008 serializes ProjectDocument v1 as stable canonical JSON", () => {
  const document = reverseObjectKeys(validFixture);
  const before = structuredClone(document);

  const first = codec.serialize(document);
  const second = codec.serialize(validFixture);

  assert.equal(first, second);
  assert.ok(first.endsWith("\n"));
  assert.deepEqual(document, before, "serialize must not mutate caller-owned state");
  assert.equal(codec.parse(first).status, "writable");
  assert.ok(first.indexOf('"schema_version"') < first.indexOf('"project_id"'));
  assert.ok(first.indexOf('"asset_id"') < first.indexOf('"relative_path"'));
});

test("P1-008 parses future-major ProjectDocument as read-only before v1 schema validation", () => {
  const futureMajor = structuredClone(validFixture);
  futureMajor.schema_version = "2.0.0";

  const parsed = codec.parse(JSON.stringify(futureMajor));

  assert.equal(parsed.status, "future_major_read_only");
  assert.equal(parsed.writable, false);
  assert.equal(parsed.readOnly, true);
  assert.equal(parsed.version.major, 2);
  assert.equal(parsed.validation.skipped, true);
});

test("P1-008 refuses to serialize future-major ProjectDocument", () => {
  const futureMajor = structuredClone(validFixture);
  futureMajor.schema_version = "2.0.0";

  assert.throws(
    () => codec.serialize(futureMajor),
    (error) =>
      error instanceof ProjectDocumentCodecError &&
      error.code === PROJECT_DOCUMENT_CODEC_ERROR.READ_ONLY_FUTURE_MAJOR,
  );
});

test("P1-008 stages failed writes without replacing previous canonical text", () => {
  const previousText = codec.serialize(validFixture);
  const invalidNext = structuredClone(validFixture);
  invalidNext.assets["2ecfcb1a-cd64-4474-b38d-aee76a5689c4"].relative_path = "C:/bad/path.wav";

  const staged = codec.stageWrite(previousText, invalidNext);

  assert.equal(staged.ok, false);
  assert.equal(staged.status, "preserved_previous");
  assert.equal(staged.text, previousText);
  assert.equal(staged.preservedText, previousText);
  assert.equal(staged.error.code, PROJECT_DOCUMENT_CODEC_ERROR.VALIDATION_FAILED);
});

test("P1-008 codec has no filesystem writer responsibility", async () => {
  const source = await readFile(resolve(root, "tools/project-document/project-document-codec.mjs"), "utf8");

  assert.doesNotMatch(source, /\bwriteFile\b|createWriteStream|rename|copyFile|appendFile|rm\(/u);
});
