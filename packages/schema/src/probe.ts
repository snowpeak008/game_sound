import { readFile } from "node:fs/promises";

import { parseSchemaProbe } from "./generated/schema-probe.js";

const fixturePath = process.argv[2];
if (!fixturePath) {
  throw new Error("A canonical fixture path is required.");
}

const input: unknown = JSON.parse(await readFile(fixturePath, "utf8"));
const value = parseSchemaProbe(input);
process.stdout.write(JSON.stringify(value));
