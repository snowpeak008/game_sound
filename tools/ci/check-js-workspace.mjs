import { readFile } from "node:fs/promises";
import { resolve } from "node:path";

const root = resolve(import.meta.dirname, "..", "..");
const expected = new Map([
  ["apps/desktop/package.json", "@timbre/desktop"],
  ["packages/schema/package.json", "@timbre/schema"],
]);

for (const [relativePath, expectedName] of expected) {
  const document = JSON.parse(await readFile(resolve(root, relativePath), "utf8"));
  if (document.name !== expectedName || document.private !== true) {
    throw new Error(`${relativePath} must be private and named ${expectedName}`);
  }
  if (document.license !== "LicenseRef-Proprietary") {
    throw new Error(`${relativePath} must retain the proprietary license marker`);
  }
}

console.log(`PASS ${expected.size} JavaScript workspace manifests`);
