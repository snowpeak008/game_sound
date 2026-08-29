import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

test("root workspace pins Node and npm exactly", async () => {
  const root = resolve(import.meta.dirname, "..", "..");
  const document = JSON.parse(await readFile(resolve(root, "package.json"), "utf8"));
  assert.equal(document.engines.node, "24.18.0");
  assert.equal(document.engines.npm, "11.16.0");
  assert.equal(document.packageManager, "npm@11.16.0");
});
