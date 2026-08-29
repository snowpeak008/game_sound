import { readFile } from "node:fs/promises";

const [fixturePath, ...outputs] = process.argv.slice(2);
if (!fixturePath || outputs.length !== 4) {
  throw new Error("Expected one fixture and four language output paths.");
}

function canonical(value) {
  if (Array.isArray(value)) return value.map(canonical);
  if (value && typeof value === "object") {
    return Object.fromEntries(
      Object.entries(value)
        .sort(([left], [right]) => left.localeCompare(right))
        .map(([key, nested]) => [key, canonical(nested)]),
    );
  }
  return value;
}

async function readJson(path) {
  const source = (await readFile(path, "utf8")).replace(/^\uFEFF/u, "");
  return JSON.parse(source);
}

const fixture = canonical(await readJson(fixturePath));
for (const output of outputs) {
  const actual = canonical(await readJson(output));
  if (JSON.stringify(actual) !== JSON.stringify(fixture)) {
    throw new Error(`Round-trip mismatch: ${output}`);
  }
}

console.log("PASS TypeScript/Rust/Python/C# canonical round-trip");
